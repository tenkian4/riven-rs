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
}

#[derive(Debug, Default, Clone)]
pub struct BlacklistFilter {
    /// Matches the item title, the release name or the info hash.
    pub search: Option<String>,
    /// `Some(true)` permanent only, `Some(false)` temporary only, `None` both.
    pub permanent: Option<bool>,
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
           OR s.info_hash ILIKE $1)
      AND ($2::bool IS NULL OR b.permanent = $2)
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
                   b.permanent
            {FROM_WHERE}
            ORDER BY b.permanent DESC, s.created_at DESC, b.stream_id DESC, b.media_item_id
            LIMIT $3 OFFSET $4
            "#
        ),
        [
            search.clone().into(),
            filter.permanent.into(),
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
        [search.into(), filter.permanent.into()],
    ))
    .one(orm())
    .await?
    .map_or(0, |t| t.total);

    Ok((rows, total))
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
