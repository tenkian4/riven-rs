use anyhow::Result;
use chrono::Utc;
use riven_core::entities::filesystem_entries;
use riven_core::types::FileSystemEntryType;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, FromQueryResult, QueryFilter, QueryOrder,
    Statement,
};

use crate::entities::FileSystemEntry;
use crate::orm;

pub const PIN_STATE_UNPINNED: &str = "unpinned";
pub const PIN_STATE_QUEUED: &str = "queued";
pub const PIN_STATE_PINNING: &str = "pinning";
pub const PIN_STATE_PINNED: &str = "pinned";
pub const PIN_STATE_FAILED: &str = "failed";

#[derive(Debug, Clone, Default, FromQueryResult)]
pub struct PinnedStorageTotals {
    pub pinned_bytes: i64,
    pub file_count: i64,
}

#[derive(Debug, Clone, FromQueryResult)]
pub struct PinQueueRow {
    pub entry_id: i64,
    pub media_item_id: i64,
    pub title: String,
    pub item_type: String,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub show_title: Option<String>,
    pub pin_state: String,
    pub file_size: i64,
    pub pinned_bytes: i64,
    pub pin_error: Option<String>,
    pub provider: Option<String>,
    pub updated_at: Option<chrono::DateTime<Utc>>,
    pub pin_priority: i32,
}

/// Active, queued, and failed pin jobs. Active (`pinning`) and waiting (`queued`)
/// items share one unified priority order (`pin_priority ASC, id ASC`), with
/// `failed` items listed below them.
pub async fn list_pin_queue(limit: i64) -> Result<Vec<PinQueueRow>> {
    let limit = limit.clamp(1, 200);
    let sql = format!(
        "SELECT fe.id AS entry_id, \
                fe.media_item_id AS media_item_id, \
                mi.title AS title, \
                mi.item_type::text AS item_type, \
                COALESCE(mi.season_number, parent_season.season_number) AS season_number, \
                mi.episode_number AS episode_number, \
                resolved_show.title AS show_title, \
                fe.pin_state AS pin_state, \
                fe.file_size AS file_size, \
                fe.pinned_bytes AS pinned_bytes, \
                fe.pin_error AS pin_error, \
                NULLIF(TRIM(COALESCE(NULLIF(fe.provider, ''), fe.plugin)), '') AS provider, \
                fe.updated_at AS updated_at, \
                fe.pin_priority AS pin_priority \
         FROM filesystem_entries fe \
         JOIN media_items mi ON mi.id = fe.media_item_id \
         LEFT JOIN media_items parent_season \
           ON mi.item_type = 'episode' AND parent_season.id = mi.parent_id \
         LEFT JOIN media_items resolved_show \
           ON (mi.item_type = 'episode' AND resolved_show.id = parent_season.parent_id) \
           OR (mi.item_type = 'season' AND resolved_show.id = mi.parent_id) \
         WHERE fe.entry_type = 'media' \
           AND fe.pin_state IN ('pinning', 'queued', 'failed') \
         ORDER BY CASE WHEN fe.pin_state = 'failed' THEN 1 ELSE 0 END, \
                  fe.pin_priority ASC, \
                  fe.id ASC \
         LIMIT {limit}"
    );
    Ok(
        PinQueueRow::find_by_statement(Statement::from_string(DbBackend::Postgres, sql))
            .all(orm())
            .await?,
    )
}

/// Re-order active and queued pin entries according to `entry_ids`.
/// Any other active/queued entries not listed are placed after them.
pub async fn reorder_pin_queue(entry_ids: &[i64]) -> Result<Vec<i64>> {
    if entry_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut updated = Vec::with_capacity(entry_ids.len());
    for (idx, &entry_id) in entry_ids.iter().enumerate() {
        let prio = i32::try_from(idx).unwrap_or(i32::MAX);
        let res = orm()
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "UPDATE filesystem_entries \
                 SET pin_priority = $2, updated_at = NOW() \
                 WHERE id = $1 \
                   AND entry_type = 'media' \
                   AND pin_state IN ('pinning', 'queued')",
                [entry_id.into(), prio.into()],
            ))
            .await?;
        if res.rows_affected() > 0 {
            updated.push(entry_id);
        }
    }
    let tail_prio = i32::try_from(entry_ids.len()).unwrap_or(i32::MAX);
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_priority = $2 + id::integer, updated_at = NOW() \
             WHERE entry_type = 'media' \
               AND pin_state IN ('pinning', 'queued') \
               AND NOT (id = ANY($1))",
            [entry_ids.to_vec().into(), tail_prio.into()],
        ))
        .await?;
    Ok(updated)
}

/// Move a preempted `pinning` entry back to `queued` while preserving its
/// `pinned_bytes` progress and `.part` file on disk so it resumes seamlessly.
pub async fn requeue_entry_preserving_progress(entry_id: i64) -> Result<()> {
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'queued', updated_at = NOW() \
             WHERE id = $1 AND pin_state = 'pinning'",
            [entry_id.into()],
        ))
        .await?;
    Ok(())
}

/// Best-effort deletion of local pinned files (and any companion `.part` file).
pub fn remove_pinned_files_best_effort(paths: &[String]) {
    for path in paths {
        if path.is_empty() {
            continue;
        }
        if let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(path = %path, error = %e, "failed to remove pinned file from disk");
        }
        let part = format!("{path}.part");
        drop(std::fs::remove_file(&part));
    }
}

/// Queue specific media filesystem entries for pinning. Entries already
/// `queued`, `pinning`, or `pinned` are left untouched; returns the IDs that
/// transitioned into `queued`.
pub async fn queue_entries_for_pin(entry_ids: &[i64]) -> Result<Vec<i64>> {
    if entry_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = orm()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "WITH next_prio AS ( \
                 SELECT COALESCE(MAX(pin_priority) + 1, 0) AS base \
                 FROM filesystem_entries \
                 WHERE entry_type = 'media' AND pin_state IN ('pinning', 'queued') \
             ) \
             UPDATE filesystem_entries \
             SET pin_state = 'queued', \
                 pin_error = NULL, \
                 pin_priority = (SELECT base FROM next_prio), \
                 pinned_bytes = CASE WHEN pin_state = 'failed' THEN 0 ELSE pinned_bytes END, \
                 updated_at = NOW() \
             WHERE id = ANY($1) \
               AND entry_type = 'media' \
               AND pin_state IN ('unpinned', 'failed') \
             RETURNING id",
            [entry_ids.to_vec().into()],
        ))
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| r.try_get::<i64>("", "id").ok())
        .collect())
}

/// Resolve all descendant media filesystem entry IDs for a list of media item
/// IDs (movies, shows, seasons, episodes), optionally filtered to a single
/// `ranking_profile_name`.
pub async fn resolve_media_entry_ids_for_items(
    item_ids: &[i64],
    ranking_profile: Option<&str>,
) -> Result<Vec<i64>> {
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut values: Vec<sea_orm::Value> = vec![item_ids.to_vec().into()];
    let profile_clause = if let Some(profile) = ranking_profile
        && !profile.trim().is_empty()
    {
        values.push(profile.trim().to_string().into());
        format!(" AND fe.ranking_profile_name = ${}", values.len())
    } else {
        String::new()
    };

    let sql = format!(
        "WITH RECURSIVE descendants AS ( \
             SELECT id FROM media_items WHERE id = ANY($1) \
             UNION ALL \
             SELECT mi.id FROM media_items mi \
             JOIN descendants d ON mi.parent_id = d.id \
         ) \
         SELECT fe.id \
         FROM filesystem_entries fe \
         JOIN descendants d ON fe.media_item_id = d.id \
         WHERE fe.entry_type = 'media'{profile_clause} \
         ORDER BY fe.id ASC"
    );

    let rows = orm()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            values,
        ))
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| r.try_get::<i64>("", "id").ok())
        .collect())
}

/// Reset the given entries to `unpinned` and return any previously stored
/// `pinned_path` values so the caller can remove them from disk.
pub async fn unpin_entries(entry_ids: &[i64]) -> Result<Vec<String>> {
    if entry_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = orm()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'unpinned', \
                 pinned_path = NULL, \
                 pinned_bytes = 0, \
                 pinned_at = NULL, \
                 pin_error = NULL, \
                 updated_at = NOW() \
             WHERE id = ANY($1) AND entry_type = 'media' \
             RETURNING pinned_path",
            [entry_ids.to_vec().into()],
        ))
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            r.try_get::<Option<String>>("", "pinned_path")
                .ok()
                .flatten()
        })
        .collect())
}

/// Reset a single entry back to `unpinned` (e.g. when VFS detects a pinned file
/// disappeared from disk).
pub async fn reset_missing_pinned_entry(entry_id: i64) -> Result<()> {
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'unpinned', \
                 pinned_path = NULL, \
                 pinned_bytes = 0, \
                 pinned_at = NULL, \
                 pin_error = 'Local pinned file missing on disk; fell back to virtual streaming', \
                 updated_at = NOW() \
             WHERE id = $1 AND pin_state = 'pinned'",
            [entry_id.into()],
        ))
        .await?;
    Ok(())
}

/// Mark an entry as actively `pinning`.
pub async fn mark_entry_pinning(entry_id: i64, pinned_bytes: i64) -> Result<()> {
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'pinning', \
                 pinned_bytes = $2, \
                 pin_error = NULL, \
                 updated_at = NOW() \
             WHERE id = $1 AND pin_state IN ('queued', 'pinning')",
            [entry_id.into(), pinned_bytes.into()],
        ))
        .await?;
    Ok(())
}

/// Update live download byte progress while `pinning`.
pub async fn update_entry_pin_progress(entry_id: i64, pinned_bytes: i64) -> Result<()> {
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pinned_bytes = $2, updated_at = NOW() \
             WHERE id = $1 AND pin_state = 'pinning'",
            [entry_id.into(), pinned_bytes.into()],
        ))
        .await?;
    Ok(())
}

/// Mark an entry as finalized `pinned` with its local path.
pub async fn mark_entry_pinned(entry_id: i64, pinned_path: &str, file_size: i64) -> Result<()> {
    let now = Utc::now();
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'pinned', \
                 pinned_path = $2, \
                 pinned_bytes = $3, \
                 pinned_at = $4, \
                 pin_error = NULL, \
                 updated_at = $4 \
             WHERE id = $1 AND pin_state IN ('queued', 'pinning')",
            [
                entry_id.into(),
                pinned_path.to_string().into(),
                file_size.into(),
                now.into(),
            ],
        ))
        .await?;
    Ok(())
}

/// Mark an entry as `failed` with an error message (unless it was already
/// unpinned while in flight).
pub async fn mark_entry_pin_failed(entry_id: i64, error: &str) -> Result<()> {
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'failed', \
                 pin_error = $2, \
                 updated_at = NOW() \
             WHERE id = $1 AND pin_state IN ('queued', 'pinning')",
            [entry_id.into(), error.to_string().into()],
        ))
        .await?;
    Ok(())
}

/// Update `pinned_path` after moving a pinned file to a new directory.
pub async fn update_entry_pinned_path(entry_id: i64, new_path: &str) -> Result<()> {
    orm()
        .execute_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pinned_path = $2, updated_at = NOW() \
             WHERE id = $1 AND pin_state = 'pinned'",
            [entry_id.into(), new_path.to_string().into()],
        ))
        .await?;
    Ok(())
}

/// On startup, any entry stuck in `pinning` from a previous crash/restart is
/// put back to `queued` so the pin worker resumes it cleanly.
pub async fn requeue_interrupted_pins() -> Result<u64> {
    let res = orm()
        .execute_raw(Statement::from_string(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'queued', updated_at = NOW() \
             WHERE pin_state = 'pinning'",
        ))
        .await?;
    Ok(res.rows_affected())
}

/// Fetch queued entries ready for the pin worker, respecting `pin_priority`.
pub async fn list_queued_pin_entries(limit: u64) -> Result<Vec<FileSystemEntry>> {
    use sea_orm::QuerySelect;
    Ok(filesystem_entries::Entity::find()
        .filter(filesystem_entries::Column::EntryType.eq(FileSystemEntryType::Media))
        .filter(filesystem_entries::Column::PinState.eq(PIN_STATE_QUEUED))
        .order_by_asc(filesystem_entries::Column::PinPriority)
        .order_by_asc(filesystem_entries::Column::Id)
        .limit(limit)
        .all(orm())
        .await?)
}

/// Fetch all currently finalized pinned entries.
pub async fn list_pinned_entries() -> Result<Vec<FileSystemEntry>> {
    Ok(filesystem_entries::Entity::find()
        .filter(filesystem_entries::Column::EntryType.eq(FileSystemEntryType::Media))
        .filter(filesystem_entries::Column::PinState.eq(PIN_STATE_PINNED))
        .order_by_asc(filesystem_entries::Column::Id)
        .all(orm())
        .await?)
}

/// Reset ALL pinned/queued/pinning/failed entries to `unpinned` and return
/// their previously stored `pinned_path` values.
pub async fn unpin_all_entries() -> Result<Vec<String>> {
    let rows = orm()
        .query_all_raw(Statement::from_string(
            DbBackend::Postgres,
            "UPDATE filesystem_entries \
             SET pin_state = 'unpinned', \
                 pinned_path = NULL, \
                 pinned_bytes = 0, \
                 pinned_at = NULL, \
                 pin_error = NULL, \
                 updated_at = NOW() \
             WHERE entry_type = 'media' AND pin_state <> 'unpinned' \
             RETURNING pinned_path",
        ))
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            r.try_get::<Option<String>>("", "pinned_path")
                .ok()
                .flatten()
        })
        .collect())
}

/// Total bytes and count of finalized + in-flight pinned media files.
pub async fn get_pinned_storage_totals() -> Result<PinnedStorageTotals> {
    let row = PinnedStorageTotals::find_by_statement(Statement::from_string(
        DbBackend::Postgres,
        "SELECT COALESCE(SUM(CASE WHEN pin_state = 'pinned' THEN file_size ELSE pinned_bytes END), 0)::bigint AS pinned_bytes, \
                COUNT(*) FILTER (WHERE pin_state = 'pinned')::bigint AS file_count \
         FROM filesystem_entries \
         WHERE entry_type = 'media' AND pin_state IN ('pinned', 'pinning')",
    ))
    .one(orm())
    .await?;
    Ok(row.unwrap_or_default())
}
