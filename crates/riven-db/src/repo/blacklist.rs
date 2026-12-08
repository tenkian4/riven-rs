//! Browsing and lifting stream blacklist entries.
//!
//! A blacklist row says "never pick this release for this item again". Plain
//! rows are cleared by the item's next scrape; `permanent` ones (a rejected
//! download, a release the health check found broken) survive it. This module
//! backs the UI that lists them and lets a person take one back.

use anyhow::Result;
use riven_core::entities::media_item_blacklisted_streams as blacklist;
use sea_orm::{
    ColumnTrait, Condition, DbBackend, EntityTrait, FromQueryResult, QueryFilter, Statement,
};

use crate::orm;

/// Why a release was blacklisted, as shown on the Blacklist page. Stored as the
/// text itself, so these are what a person reads; rows written before reasons
/// were recorded have none.
pub mod reason {
    /// The person rejected the downloaded file.
    pub const REJECTED_BY_USER: &str = "Rejected from the file panel";
    /// The same release, blacklisted at season/show level because it is a pack
    /// shared with the episode that was rejected.
    pub const REJECTED_PACK: &str = "Rejected for an episode that shares this pack";
    /// The usenet availability scanner kept finding articles missing.
    pub const HEALTH_CHECK: &str = "Usenet health check: too many missing articles";
    /// A usenet release failed ingest/verification when downloaded.
    pub const USENET_VERIFY_FAILED: &str = "Usenet download failed verification";
    /// A re-grab replaced the item's existing releases.
    pub const REGRAB: &str = "Replaced by a re-grab";
    /// Every configured provider either didn't have it cached or failed.
    pub const NO_USABLE_PROVIDER: &str =
        "No provider could use this release (not cached or failed)";
    pub const NO_MOVIE_FILE: &str = "No movie video file found in the release";
    pub const NO_PLAYABLE_URL: &str = "The matched file has no playable link";
    pub const NO_EPISODE_MATCH: &str = "No file in the release matched this episode";
    pub const PACK_NO_ENTRIES: &str = "Season pack matched episodes but none could be saved";
    pub const SHOW_PACK_NO_MATCH: &str = "Show pack matched no episodes";
}

/// Where a release comes from. Usenet releases are keyed by an `nzb-` hash; every
/// other hash is a torrent info hash.
pub const USENET: &str = "usenet";
pub const TORRENT: &str = "torrent";

/// One blacklist entry joined with the item and release it names.
#[derive(Debug, Clone, FromQueryResult)]
pub struct BlacklistedStreamRow {
    pub media_item_id: i64,
    pub stream_id: i64,
    /// What the person would call the item: the show's title for a season or
    /// episode (an episode's own `title` is just its name, e.g. "Episode 5"),
    /// else the movie or show's own title.
    pub item_title: String,
    /// `movie`, `show`, `season` or `episode`.
    pub item_type: String,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub info_hash: String,
    /// The release's raw name as the scraper saw it.
    pub release_title: Option<String>,
    pub rank: Option<i64>,
    pub file_size_bytes: Option<i64>,
    pub permanent: bool,
    /// Why it was blacklisted; `None` for rows from before reasons were kept.
    pub reason: Option<String>,
    /// [`USENET`] or [`TORRENT`], from the release's hash.
    pub source: String,
}

#[derive(Debug, Default, Clone)]
pub struct BlacklistFilter {
    /// Matches the item title, the release name or the info hash.
    pub search: Option<String>,
    /// `Some(true)` permanent only, `Some(false)` temporary only, `None` both.
    pub permanent: Option<bool>,
    /// Only entries for this item and the items beneath it (a show brings its
    /// seasons and episodes; a season its episodes).
    pub media_item_id: Option<i64>,
    /// [`USENET`] or [`TORRENT`].
    pub source: Option<&'static str>,
}

/// `ILIKE` pattern matching `search` literally anywhere in a column.
fn like_pattern(search: &str) -> String {
    let escaped = search
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

// An episode's parent is its season and the season's parent is the show, so the
// show title is two hops up for an episode and one for a season.
const FROM_WHERE: &str = r#"
    FROM media_item_blacklisted_streams b
    JOIN media_items m ON m.id = b.media_item_id
    LEFT JOIN media_items p ON p.id = m.parent_id
    LEFT JOIN media_items g ON g.id = p.parent_id
    JOIN streams s ON s.id = b.stream_id
    WHERE ($1::text IS NULL
           OR COALESCE(g.title, p.title, m.title) ILIKE $1
           OR m.title ILIKE $1
           OR s.parsed_data->>'raw_title' ILIKE $1
           OR s.info_hash ILIKE $1
           OR b.reason ILIKE $1)
      AND ($2::bool IS NULL OR b.permanent = $2)
      AND ($3::bigint IS NULL OR m.id = $3 OR m.parent_id = $3 OR p.parent_id = $3)
      AND ($4::text IS NULL
           OR (CASE WHEN s.info_hash LIKE 'nzb-%' THEN 'usenet' ELSE 'torrent' END) = $4)
"#;

/// One page of blacklist entries (permanent first, then newest streams), plus
/// the total number matching the filter.
pub async fn list_blacklisted_streams(
    filter: &BlacklistFilter,
    limit: i64,
    offset: i64,
) -> Result<(Vec<BlacklistedStreamRow>, i64)> {
    let search = filter
        .search
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(like_pattern);

    // Raw statement: a join across three tables with an optional text search
    // and a JSON field read; `item_type` is cast to text so it decodes into a
    // plain String instead of needing the Postgres enum's decoder.
    let rows = BlacklistedStreamRow::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        format!(
            r#"
            SELECT b.media_item_id,
                   b.stream_id,
                   CASE m.item_type::text
                       WHEN 'episode' THEN COALESCE(g.title, m.title)
                       WHEN 'season' THEN COALESCE(p.title, m.title)
                       ELSE m.title
                   END AS item_title,
                   m.item_type::text AS item_type,
                   m.season_number,
                   m.episode_number,
                   s.info_hash,
                   s.parsed_data->>'raw_title' AS release_title,
                   s.rank,
                   s.file_size_bytes,
                   b.permanent,
                   b.reason,
                   CASE WHEN s.info_hash LIKE 'nzb-%' THEN 'usenet' ELSE 'torrent' END AS source
            {FROM_WHERE}
            ORDER BY b.permanent DESC, s.created_at DESC, b.stream_id DESC, b.media_item_id
            LIMIT $5 OFFSET $6
            "#
        ),
        [
            search.clone().into(),
            filter.permanent.into(),
            filter.media_item_id.into(),
            filter.source.into(),
            limit.into(),
            offset.into(),
        ],
    ))
    .all(orm())
    .await?;

    #[derive(FromQueryResult)]
    struct Total {
        total: i64,
    }
    let total = Total::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        format!("SELECT COUNT(*) AS total {FROM_WHERE}"),
        [
            search.into(),
            filter.permanent.into(),
            filter.media_item_id.into(),
            filter.source.into(),
        ],
    ))
    .one(orm())
    .await?
    .map_or(0, |t| t.total);

    Ok((rows, total))
}

/// Items whose blacklist entries a bulk removal lifted.
#[derive(FromQueryResult)]
struct RemovedItem {
    media_item_id: i64,
}

/// Lift every entry matching `filter` in one statement — the "select all N" of
/// the Blacklist page, which can span thousands of rows across many pages. The
/// match is the same `FROM_WHERE` the listing uses, so what is removed is exactly
/// what the filter showed. Returns the number removed and the (distinct) items
/// they belonged to; their state is recomputed, as for [`remove_blacklisted_streams`].
pub async fn remove_blacklisted_streams_matching(
    filter: &BlacklistFilter,
) -> Result<(u64, Vec<i64>)> {
    let search = filter
        .search
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(like_pattern);

    // Raw statement: a CTE reuses the listing's joins and filters, then deletes
    // the matched pairs and reports each one's item.
    let removed = RemovedItem::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        format!(
            r#"
            WITH matched AS (
                SELECT b.media_item_id, b.stream_id
                {FROM_WHERE}
            )
            DELETE FROM media_item_blacklisted_streams t
            USING matched
            WHERE t.media_item_id = matched.media_item_id
              AND t.stream_id = matched.stream_id
            RETURNING t.media_item_id
            "#
        ),
        [
            search.into(),
            filter.permanent.into(),
            filter.media_item_id.into(),
            filter.source.into(),
        ],
    ))
    .all(orm())
    .await?;

    let count = removed.len() as u64;
    let mut item_ids: Vec<i64> = removed.into_iter().map(|r| r.media_item_id).collect();
    item_ids.sort_unstable();
    item_ids.dedup();
    super::state::recompute(&item_ids).await?;
    Ok((count, item_ids))
}

/// Lift the given `(media_item_id, stream_id)` blacklist entries and recompute
/// the affected items' state (taking a release off the blacklist can move an
/// item back to `Scraped`). Returns how many entries were removed.
pub async fn remove_blacklisted_streams(entries: &[(i64, i64)]) -> Result<u64> {
    if entries.is_empty() {
        return Ok(0);
    }
    let mut any = Condition::any();
    for &(item_id, stream_id) in entries {
        any = any.add(
            Condition::all()
                .add(blacklist::Column::MediaItemId.eq(item_id))
                .add(blacklist::Column::StreamId.eq(stream_id)),
        );
    }
    let removed = blacklist::Entity::delete_many()
        .filter(any)
        .exec(orm())
        .await?
        .rows_affected;

    let mut item_ids: Vec<i64> = entries.iter().map(|&(item_id, _)| item_id).collect();
    item_ids.sort_unstable();
    item_ids.dedup();
    super::state::recompute(&item_ids).await?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn like_pattern_matches_the_text_literally() {
        assert_eq!(like_pattern("  Dune "), "%Dune%");
        // `%`, `_` and the escape character itself must not act as wildcards.
        assert_eq!(like_pattern("100%_ok\\"), "%100\\%\\_ok\\\\%");
    }
}
