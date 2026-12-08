//! The activity history: what happened to which item, and when.
//!
//! A recorder in `riven-queue` turns library events (a request, a scrape that
//! found nothing, a finished download) into rows here, and the Activity page
//! reads them back. Rows copy the item's title in when written, so history
//! survives the item being removed.

use anyhow::Result;
use sea_orm::{DbBackend, FromQueryResult, Statement, Value};

use crate::orm;

/// What happened. Stored as these strings; the API exposes them as an enum.
pub mod kind {
    pub const REQUESTED: &str = "requested";
    pub const SCRAPED: &str = "scraped";
    pub const NO_RELEASES: &str = "no_releases";
    pub const SCRAPE_FAILED: &str = "scrape_failed";
    pub const DOWNLOADED: &str = "downloaded";
    pub const DOWNLOAD_FAILED: &str = "download_failed";
    pub const INDEX_FAILED: &str = "index_failed";

    pub const ALL: [&str; 7] = [
        REQUESTED,
        SCRAPED,
        NO_RELEASES,
        SCRAPE_FAILED,
        DOWNLOADED,
        DOWNLOAD_FAILED,
        INDEX_FAILED,
    ];
}

/// How long history is kept.
pub const RETENTION_DAYS: i64 = 90;

/// A repeat of the same thing for the same item (an item that keeps finding no
/// releases, say) is recorded once per this window instead of every retry.
const DEDUP_WINDOW_MINUTES: i64 = 60;

/// What a person would call the item: the show's title for a season or episode
/// (an episode's own `title` is just its name), else the movie or show's own.
const ITEM_TITLE: &str = r#"CASE m.item_type::text
                       WHEN 'episode' THEN COALESCE(g.title, m.title)
                       WHEN 'season' THEN COALESCE(p.title, m.title)
                       ELSE m.title
                   END"#;

/// One event to record. `title` and `item_type` are fallbacks for an item that
/// can no longer be found; when it exists its own title (resolved to the show
/// for a season or episode) and numbers are used.
pub struct NewActivity<'a> {
    pub kind: &'a str,
    pub media_item_id: i64,
    pub item_type: &'a str,
    pub title: &'a str,
    pub detail: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

/// Record an event, unless the same kind with the same detail was already
/// recorded for this item within the last hour. Returns whether a row was added.
pub async fn record_activity(event: NewActivity<'_>) -> Result<bool> {
    let sql = format!(
        r#"
        INSERT INTO activity_events
            (kind, media_item_id, item_type, title, season_number, episode_number, detail, metadata)
        SELECT $1, $2::bigint, COALESCE(m.item_type::text, $3), COALESCE({ITEM_TITLE}, $4),
               m.season_number, m.episode_number, $5, $6::jsonb
        FROM (SELECT 1) one
        LEFT JOIN media_items m ON m.id = $2::bigint
        LEFT JOIN media_items p ON p.id = m.parent_id
        LEFT JOIN media_items g ON g.id = p.parent_id
        WHERE NOT EXISTS (
            SELECT 1 FROM activity_events a
            WHERE a.media_item_id = $2::bigint
              AND a.kind = $1
              AND a.detail IS NOT DISTINCT FROM $5
              AND a.created_at > NOW() - make_interval(mins => {DEDUP_WINDOW_MINUTES})
        )
        "#
    );
    let result = sea_orm::ConnectionTrait::execute_raw(
        orm(),
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            vec![
                event.kind.into(),
                event.media_item_id.into(),
                event.item_type.into(),
                event.title.into(),
                event.detail.into(),
                event.metadata.map(|m| m.to_string()).into(),
            ],
        ),
    )
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Delete history older than [`RETENTION_DAYS`]. Returns how many rows went.
pub async fn prune_activity() -> Result<u64> {
    let result = sea_orm::ConnectionTrait::execute_raw(
        orm(),
        Statement::from_sql_and_values(
            DbBackend::Postgres,
            "DELETE FROM activity_events WHERE created_at < NOW() - make_interval(days => $1)",
            vec![(RETENTION_DAYS as i32).into()],
        ),
    )
    .await?;
    Ok(result.rows_affected())
}

/// Which events to list. `None`/empty means no restriction on that field.
#[derive(Debug, Default, Clone)]
pub struct ActivityFilter {
    pub kinds: Vec<String>,
    /// Case-insensitive match on title, detail or the `S01E02` tag.
    pub search: Option<String>,
    /// Only events for this item, or — for a show — its seasons and episodes
    /// (history is keyed by the item the event named, so a show's own events and
    /// its episodes' are both included).
    pub media_item_id: Option<i64>,
}

impl ActivityFilter {
    fn values(&self) -> Vec<Value> {
        // Kinds travel as one comma-separated text and are split in SQL, which
        // sidesteps array binding.
        let kinds = (!self.kinds.is_empty()).then(|| self.kinds.join(","));
        let search = self
            .search
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(like_pattern);
        vec![kinds.into(), search.into(), self.media_item_id.into()]
    }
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

/// One event, with where to link it (the movie or show, resolved if it still exists).
#[derive(Debug, Clone, FromQueryResult)]
pub struct ActivityRow {
    pub id: i64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub kind: String,
    pub media_item_id: i64,
    pub item_type: String,
    pub title: String,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub detail: Option<String>,
    /// `movie` or `show` — the page the event links to — if the item still exists.
    pub link_type: Option<String>,
    pub tmdb_id: Option<String>,
    pub tvdb_id: Option<String>,
}

const FROM_WHERE: &str = r#"
    FROM activity_events a
    LEFT JOIN media_items m ON m.id = a.media_item_id
    LEFT JOIN media_items p ON p.id = m.parent_id
    LEFT JOIN media_items g ON g.id = p.parent_id
    WHERE ($1::text IS NULL OR a.kind = ANY(string_to_array($1, ',')))
      AND ($2::text IS NULL OR a.title ILIKE $2
           OR COALESCE(a.detail, '') ILIKE $2
           OR CASE WHEN a.season_number IS NOT NULL AND a.episode_number IS NOT NULL
                   THEN 'S' || LPAD(a.season_number::text, 2, '0')
                        || 'E' || LPAD(a.episode_number::text, 2, '0')
                   ELSE '' END ILIKE $2)
      AND ($3::bigint IS NULL
           OR a.media_item_id = $3
           OR m.parent_id = $3
           OR p.parent_id = $3)
"#;

/// One page of history, newest first, plus the total matching the filter.
pub async fn list_activity(
    filter: &ActivityFilter,
    limit: i64,
    offset: i64,
) -> Result<(Vec<ActivityRow>, i64)> {
    let mut values = filter.values();
    values.push(limit.into());
    values.push(offset.into());
    let rows = ActivityRow::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        format!(
            r#"
            SELECT a.id, a.created_at, a.kind, a.media_item_id, a.item_type, a.title,
                   a.season_number, a.episode_number, a.detail,
                   CASE WHEN m.id IS NULL THEN NULL
                        WHEN m.item_type::text = 'movie' THEN 'movie'
                        ELSE 'show' END AS link_type,
                   CASE m.item_type::text WHEN 'episode' THEN g.tmdb_id
                                          WHEN 'season' THEN p.tmdb_id
                                          ELSE m.tmdb_id END AS tmdb_id,
                   CASE m.item_type::text WHEN 'episode' THEN g.tvdb_id
                                          WHEN 'season' THEN p.tvdb_id
                                          ELSE m.tvdb_id END AS tvdb_id
            {FROM_WHERE}
            ORDER BY a.created_at DESC, a.id DESC
            LIMIT $4 OFFSET $5
            "#
        ),
        values,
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
        filter.values(),
    ))
    .one(orm())
    .await?
    .map_or(0, |t| t.total);

    Ok((rows, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_escapes_like_wildcards() {
        assert_eq!(like_pattern(" 100%_x "), "%100\\%\\_x%");
    }

    #[test]
    fn blank_filters_bind_null() {
        let null_text: Value = Option::<String>::None.into();
        let values = ActivityFilter::default().values();
        assert_eq!(values[0], null_text);
        assert_eq!(values[1], null_text);
        let blank = ActivityFilter {
            search: Some("   ".into()),
            ..Default::default()
        };
        assert_eq!(blank.values()[1], null_text);
    }

    #[test]
    fn every_kind_is_listed() {
        assert_eq!(kind::ALL.len(), 7);
    }
}
