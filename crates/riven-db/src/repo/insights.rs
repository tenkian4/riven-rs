//! Aggregates for the dashboard's insight panels: what is flowing in, where the
//! space goes, what quality the library is, how fast items arrive, and which
//! wanted items are stuck. Everything here is read-only.

use anyhow::Result;
use chrono::NaiveDate;
use sea_orm::{DbBackend, FromQueryResult, Statement};

use crate::orm;

/// Resolution of a stored file: the entry's own value, else the one parsed from
/// its release name. Many entries have only the latter.
const RESOLUTION: &str =
    "COALESCE(NULLIF(fe.resolution, ''), s.parsed_data->>'resolution', 'unknown')";

/// When an item started being wanted: added, or aired, whichever is later.
const WANTED_SINCE: &str =
    "GREATEST(m.created_at, COALESCE(m.aired_at_utc, m.aired_at::timestamptz, m.created_at))";

/// Files that arrived on one day from one source.
#[derive(Debug, Clone, FromQueryResult)]
pub struct DailyDownloads {
    pub day: NaiveDate,
    pub source: String,
    pub files: i64,
}

/// Downloads per day over the last `days` days, by where they came from.
pub async fn downloads_per_day(days: i32) -> Result<Vec<DailyDownloads>> {
    Ok(
        DailyDownloads::find_by_statement(Statement::from_sql_and_values(
            DbBackend::Postgres,
            r#"SELECT created_at::date AS day,
                  COALESCE(provider, plugin, 'unknown') AS source,
                  COUNT(*)::bigint AS files
           FROM filesystem_entries
           WHERE entry_type = 'media' AND created_at >= CURRENT_DATE - make_interval(days => $1)
           GROUP BY 1, 2
           ORDER BY 1, 2"#,
            vec![(days.max(1) - 1).into()],
        ))
        .all(orm())
        .await?,
    )
}

/// Files and bytes under one label (a resolution, a source, a profile…).
#[derive(Debug, Clone, FromQueryResult)]
pub struct LabelTotals {
    pub label: String,
    pub files: i64,
    pub bytes: i64,
}

/// Library files and bytes by resolution.
pub async fn totals_by_resolution() -> Result<Vec<LabelTotals>> {
    let sql = format!(
        r#"SELECT {RESOLUTION} AS label, COUNT(*)::bigint AS files,
                  COALESCE(SUM(fe.file_size), 0)::bigint AS bytes
           FROM filesystem_entries fe LEFT JOIN streams s ON s.id = fe.stream_id
           WHERE fe.entry_type = 'media' GROUP BY 1 ORDER BY bytes DESC"#
    );
    Ok(
        LabelTotals::find_by_statement(Statement::from_string(DbBackend::Postgres, sql))
            .all(orm())
            .await?,
    )
}

/// Library files and bytes by ranking profile.
pub async fn totals_by_profile() -> Result<Vec<LabelTotals>> {
    Ok(LabelTotals::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        r#"SELECT COALESCE(ranking_profile_name, 'none') AS label, COUNT(*)::bigint AS files,
                  COALESCE(SUM(file_size), 0)::bigint AS bytes
           FROM filesystem_entries WHERE entry_type = 'media' GROUP BY 1 ORDER BY bytes DESC"#,
    ))
    .all(orm())
    .await?)
}

/// Library files by release source (WEB-DL, BluRay…); bytes unused.
pub async fn totals_by_source() -> Result<Vec<LabelTotals>> {
    Ok(LabelTotals::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        r#"SELECT COALESCE(NULLIF(s.parsed_data->>'quality', ''), 'Unknown') AS label,
                  COUNT(*)::bigint AS files, COALESCE(SUM(fe.file_size), 0)::bigint AS bytes
           FROM filesystem_entries fe LEFT JOIN streams s ON s.id = fe.stream_id
           WHERE fe.entry_type = 'media' GROUP BY 1 ORDER BY files DESC"#,
    ))
    .all(orm())
    .await?)
}

/// Library files by HDR format (a file with none counts as `SDR`).
pub async fn totals_by_hdr() -> Result<Vec<LabelTotals>> {
    Ok(LabelTotals::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        r#"SELECT CASE
                    WHEN jsonb_typeof(s.parsed_data->'hdr') = 'array'
                         AND jsonb_array_length(s.parsed_data->'hdr') > 0
                    THEN CASE WHEN s.parsed_data->'hdr' ? 'DV' THEN 'Dolby Vision' ELSE 'HDR' END
                    ELSE 'SDR' END AS label,
                  COUNT(*)::bigint AS files, COALESCE(SUM(fe.file_size), 0)::bigint AS bytes
           FROM filesystem_entries fe LEFT JOIN streams s ON s.id = fe.stream_id
           WHERE fe.entry_type = 'media' GROUP BY 1 ORDER BY files DESC"#,
    ))
    .all(orm())
    .await?)
}

/// File counts per (profile, resolution), for checking against each profile's cutoff.
#[derive(Debug, Clone, FromQueryResult)]
pub struct ProfileResolution {
    pub profile: String,
    pub resolution: String,
    pub files: i64,
}

pub async fn files_by_profile_resolution() -> Result<Vec<ProfileResolution>> {
    let sql = format!(
        r#"SELECT COALESCE(fe.ranking_profile_name, 'none') AS profile,
                  {RESOLUTION} AS resolution, COUNT(*)::bigint AS files
           FROM filesystem_entries fe LEFT JOIN streams s ON s.id = fe.stream_id
           WHERE fe.entry_type = 'media' GROUP BY 1, 2"#
    );
    Ok(
        ProfileResolution::find_by_statement(Statement::from_string(DbBackend::Postgres, sql))
            .all(orm())
            .await?,
    )
}

/// A title and the space its files take.
#[derive(Debug, Clone, FromQueryResult)]
pub struct TitleSize {
    pub media_item_id: i64,
    pub title: String,
    pub item_type: String,
    pub files: i64,
    pub bytes: i64,
}

/// The `limit` movies and shows that take the most space (episodes roll up to their show).
pub async fn biggest_titles(limit: i64) -> Result<Vec<TitleSize>> {
    Ok(TitleSize::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        r#"SELECT COALESCE(g.id, m.id) AS media_item_id,
                  COALESCE(g.title, m.title) AS title,
                  COALESCE(g.item_type, m.item_type)::text AS item_type,
                  COUNT(*)::bigint AS files, SUM(fe.file_size)::bigint AS bytes
           FROM filesystem_entries fe
           JOIN media_items m ON m.id = fe.media_item_id
           LEFT JOIN media_items p ON p.id = m.parent_id AND m.item_type::text = 'episode'
           LEFT JOIN media_items g ON g.id = p.parent_id
           WHERE fe.entry_type = 'media'
           GROUP BY 1, 2, 3 ORDER BY bytes DESC LIMIT $1"#,
        vec![limit.into()],
    ))
    .all(orm())
    .await?)
}

/// Bytes added in one week.
#[derive(Debug, Clone, FromQueryResult)]
pub struct WeeklyBytes {
    pub week: NaiveDate,
    pub bytes: i64,
}

/// Bytes of files first stored in each week, oldest first.
pub async fn bytes_added_per_week() -> Result<Vec<WeeklyBytes>> {
    Ok(WeeklyBytes::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        r#"SELECT date_trunc('week', created_at)::date AS week, SUM(file_size)::bigint AS bytes
           FROM filesystem_entries WHERE entry_type = 'media' GROUP BY 1 ORDER BY 1"#,
    ))
    .all(orm())
    .await?)
}

/// How long items added in the last 30 days took to get their first file.
#[derive(Debug, Clone, FromQueryResult)]
pub struct TimeToAvailable {
    pub items: i64,
    pub median_hours: Option<f64>,
    pub p90_hours: Option<f64>,
}

/// Among items added in the last 30 days that have a file: the median and 90th
/// percentile of the time from being wanted to the first file. Older items are
/// left out on purpose: files recreated after a provider change (hundreds at
/// once) would otherwise read as very slow downloads. Items still waiting are
/// not counted either; the stuck list covers them.
pub async fn time_to_available() -> Result<TimeToAvailable> {
    let sql = format!(
        r#"WITH first_file AS (
               SELECT media_item_id, MIN(created_at) AS at
               FROM filesystem_entries WHERE entry_type = 'media' GROUP BY 1
           ), waits AS (
               SELECT EXTRACT(EPOCH FROM f.at - {WANTED_SINCE}) / 3600.0 AS hours
               FROM first_file f JOIN media_items m ON m.id = f.media_item_id
               WHERE m.item_type::text IN ('movie', 'episode')
                 AND m.created_at > NOW() - INTERVAL '30 days'
                 AND f.at > {WANTED_SINCE}
           )
           SELECT COUNT(*)::bigint AS items,
                  (percentile_cont(0.5) WITHIN GROUP (ORDER BY hours))::float8 AS median_hours,
                  (percentile_cont(0.9) WITHIN GROUP (ORDER BY hours))::float8 AS p90_hours
           FROM waits"#
    );
    Ok(
        TimeToAvailable::find_by_statement(Statement::from_string(DbBackend::Postgres, sql))
            .one(orm())
            .await?
            .unwrap_or(TimeToAvailable {
                items: 0,
                median_hours: None,
                p90_hours: None,
            }),
    )
}

/// A wanted item that has been waiting for a file.
#[derive(Debug, Clone, FromQueryResult)]
pub struct WaitingItem {
    pub media_item_id: i64,
    pub title: String,
    pub item_type: String,
    pub state: String,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    /// `movie` or `show`, for building the item's page link, and the ids it uses.
    pub link_type: String,
    pub tmdb_id: Option<String>,
    pub tvdb_id: Option<String>,
    pub waiting_hours: f64,
}

/// Wanted, released movies and episodes with no file yet that are failed,
/// scraped without a download, or only partly complete — longest wait first —
/// and how many there are in total.
pub async fn stuck_items(limit: i64) -> Result<(Vec<WaitingItem>, i64)> {
    let filter = r#"m.item_type::text IN ('movie', 'episode')
          AND m.is_requested AND NOT m.manual_scrape_only
          AND m.state::text IN ('failed', 'scraped', 'indexed', 'partially_completed')
          AND COALESCE(m.aired_at, CURRENT_DATE) <= CURRENT_DATE
          AND NOT EXISTS (SELECT 1 FROM filesystem_entries fe
                          WHERE fe.media_item_id = m.id AND fe.entry_type = 'media')"#;
    let sql = format!(
        r#"SELECT m.id AS media_item_id,
                  COALESCE(g.title, p.title, m.title) AS title,
                  m.item_type::text AS item_type, m.state::text AS state,
                  p.season_number, m.episode_number,
                  CASE m.item_type::text WHEN 'movie' THEN 'movie' ELSE 'show' END AS link_type,
                  COALESCE(g.tmdb_id, m.tmdb_id) AS tmdb_id,
                  COALESCE(g.tvdb_id, m.tvdb_id) AS tvdb_id,
                  GREATEST(EXTRACT(EPOCH FROM NOW() - {WANTED_SINCE}) / 3600.0, 0)::float8 AS waiting_hours
           FROM media_items m
           LEFT JOIN media_items p ON p.id = m.parent_id AND m.item_type::text = 'episode'
           LEFT JOIN media_items g ON g.id = p.parent_id
           WHERE {filter}
           ORDER BY (m.state::text = 'failed') DESC, waiting_hours DESC
           LIMIT $1"#
    );
    let rows = WaitingItem::find_by_statement(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        vec![limit.into()],
    ))
    .all(orm())
    .await?;

    #[derive(FromQueryResult)]
    struct Count {
        n: i64,
    }
    let total = Count::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        format!("SELECT COUNT(*)::bigint AS n FROM media_items m WHERE {filter}"),
    ))
    .one(orm())
    .await?
    .map_or(0, |c| c.n);
    Ok((rows, total))
}
