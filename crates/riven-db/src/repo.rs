pub mod activity;
pub mod blacklist;
pub mod diagnostics;
pub mod hierarchy;
pub mod indexer_priority;
pub mod indexer_stats;
pub mod insights;
pub mod media;
pub mod pin;
pub mod requests;
pub mod state;
pub mod stats;
pub mod streams;
pub mod upgrades;
pub mod usenet_health;
pub mod usenet_traffic;

pub use activity::*;
pub use blacklist::*;
pub use diagnostics::*;
pub use hierarchy::*;
pub use indexer_priority::*;
pub use indexer_stats::*;
pub use insights::*;
pub use media::*;
pub use pin::*;
pub use requests::*;
pub use state::*;
pub use stats::*;
pub use streams::*;
pub use upgrades::*;
pub use usenet_health::*;
pub use usenet_traffic::*;

use anyhow::Result;
use riven_core::entities::{item_requests, media_items};
use riven_core::types::MediaItemState;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveEnum, ColumnTrait, ConnectionTrait, DbBackend, EntityTrait, PaginatorTrait, QueryFilter,
    QuerySelect, Statement,
};

use crate::orm;

pub async fn reset_library() -> Result<u64> {
    let count = media_items::Entity::find().count(orm()).await?;

    // SeaORM has no TRUNCATE builder; keep the multi-table reset raw.
    orm()
        .execute_raw(Statement::from_string(
            DbBackend::Postgres,
            "TRUNCATE TABLE media_items, streams, item_requests, usenet_meta \
             RESTART IDENTITY CASCADE",
        ))
        .await?;

    Ok(count)
}

pub async fn reset_items_by_ids(ids: Vec<i64>) -> Result<u64> {
    if ids.is_empty() {
        return Ok(0);
    }
    let result = media_items::Entity::update_many()
        .col_expr(
            media_items::Column::State,
            MediaItemState::Indexed.as_enum(),
        )
        .col_expr(media_items::Column::FailedAttempts, Expr::value(0))
        // An explicit reset through the library UI is the user opting these
        // items back into automatic handling — clear any `manual_scrape_only`
        // a prior Manual Scrape pick left set, or `get_pending_items_for_retry`
        // would keep excluding them from the very automatic retry this reset
        // is supposed to restore.
        .col_expr(media_items::Column::ManualScrapeOnly, Expr::value(false))
        .col_expr(media_items::Column::UpdatedAt, Expr::cust("NOW()"))
        .filter(media_items::Column::Id.is_in(ids.iter().copied()))
        .exec(orm())
        .await?;
    state::recompute(&ids).await?;
    Ok(result.rows_affected)
}

pub async fn retry_items_by_ids(ids: Vec<i64>) -> Result<u64> {
    if ids.is_empty() {
        return Ok(0);
    }
    let result = media_items::Entity::update_many()
        .col_expr(media_items::Column::FailedAttempts, Expr::value(0))
        // A manual retry must take effect on the very next `retry_library()`
        // tick, not remain subject to `FAILED_ATTEMPTS_COOLDOWN_SQL`'s
        // recency check — that cooldown exists to throttle *automatic*
        // re-attempts, not a user's explicit "retry now". Clearing
        // `last_scrape_attempt_at` alongside `failed_attempts` is what
        // actually restores eligibility; resetting `failed_attempts` alone
        // does nothing if the item was scraped within the last 30 minutes.
        .col_expr(media_items::Column::LastScrapeAttemptAt, Expr::cust("NULL"))
        // Same reasoning as `reset_items_by_ids`: an explicit "retry now"
        // is the user re-opting these items into automatic handling.
        .col_expr(media_items::Column::ManualScrapeOnly, Expr::value(false))
        .col_expr(media_items::Column::UpdatedAt, Expr::cust("NOW()"))
        .filter(media_items::Column::Id.is_in(ids.iter().copied()))
        .exec(orm())
        .await?;
    state::recompute(&ids).await?;
    Ok(result.rows_affected)
}

/// Pause `ids` and everything beneath them. A paused show whose seasons and
/// episodes keep their own states is still scraped, because the scheduler
/// works on the leaves; so pausing a show or season has to reach its
/// unfinished descendants. Completed and unreleased descendants are left
/// alone: they have nothing to scrape, and `unpause_items_by_ids` would only
/// derive them straight back.
pub async fn pause_items_by_ids(ids: Vec<i64>) -> Result<u64> {
    if ids.is_empty() {
        return Ok(0);
    }
    let rows = orm()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "WITH RECURSIVE tree AS ( \
                 SELECT id FROM media_items WHERE id = ANY($1) \
                 UNION \
                 SELECT mi.id FROM media_items mi JOIN tree t ON mi.parent_id = t.id \
             ) \
             UPDATE media_items SET state = 'paused', updated_at = NOW() \
             WHERE id IN (SELECT id FROM tree) \
               AND (id = ANY($1) OR state NOT IN ('completed', 'unreleased', 'paused')) \
             RETURNING id",
            [ids.clone().into()],
        ))
        .await?;
    let changed: Vec<i64> = rows
        .iter()
        .filter_map(|row| row.try_get::<i64>("", "id").ok())
        .collect();
    state::recompute(&changed).await?;
    Ok(changed.len() as u64)
}

pub async fn unpause_items_by_ids(ids: Vec<i64>) -> Result<u64> {
    state::unpause_items(&ids).await?;
    Ok(ids.len() as u64)
}

pub async fn delete_items_by_ids(ids: Vec<i64>) -> Result<u64> {
    if ids.is_empty() {
        return Ok(0);
    }
    // Capture parents before the DELETE: deleting children fires no recompute
    // on the parent, so they must be recomputed explicitly afterward.
    let parent_ids: Vec<i64> = media_items::Entity::find()
        .filter(media_items::Column::Id.is_in(ids.iter().copied()))
        .filter(media_items::Column::ParentId.is_not_null())
        .select_only()
        .column(media_items::Column::ParentId)
        .distinct()
        .into_tuple::<Option<i64>>()
        .all(orm())
        .await
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();

    // Collect every usenet info_hash the about-to-be-deleted subtree
    // references before the cascade runs. `media_items.parent_id` and
    // `filesystem_entries.media_item_id` are both `ON DELETE CASCADE`, so a
    // show delete removes seasons/episodes/entries at the DB level directly —
    // never going through `streams::delete_filesystem_entry`, which is where
    // the equivalent orphan check normally lives. Without this, a deleted
    // show's info_hashes are left permanently cached in `usenet_meta`, and a
    // later re-scrape that lands back on the same (deterministic-hash)
    // release silently reuses whatever was parsed before — skipping every
    // ingest-time check, including PAR2 block verification — instead of
    // re-validating it.
    let info_hashes: Vec<String> = orm()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "WITH RECURSIVE descendants AS ( \
                 SELECT id FROM media_items WHERE id = ANY($1) \
                 UNION ALL \
                 SELECT mi.id FROM media_items mi \
                 JOIN descendants d ON mi.parent_id = d.id \
             ) \
             SELECT DISTINCT fe.usenet_info_hash AS info_hash \
             FROM filesystem_entries fe \
             JOIN descendants d ON fe.media_item_id = d.id \
             WHERE fe.usenet_info_hash IS NOT NULL",
            [ids.clone().into()],
        ))
        .await?
        .into_iter()
        .filter_map(|row| row.try_get::<String>("", "info_hash").ok())
        .collect();

    let pinned_paths: Vec<String> = orm()
        .query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "WITH RECURSIVE descendants AS ( \
                 SELECT id FROM media_items WHERE id = ANY($1) \
                 UNION ALL \
                 SELECT mi.id FROM media_items mi \
                 JOIN descendants d ON mi.parent_id = d.id \
             ) \
             SELECT DISTINCT fe.pinned_path AS pinned_path \
             FROM filesystem_entries fe \
             JOIN descendants d ON fe.media_item_id = d.id \
             WHERE fe.pinned_path IS NOT NULL",
            [ids.clone().into()],
        ))
        .await?
        .into_iter()
        .filter_map(|row| row.try_get::<String>("", "pinned_path").ok())
        .collect();

    let result = media_items::Entity::delete_many()
        .filter(media_items::Column::Id.is_in(ids.iter().copied()))
        .exec(orm())
        .await?;

    pin::remove_pinned_files_best_effort(&pinned_paths);

    if let Err(e) = streams::delete_orphaned_usenet_metas(&info_hashes).await {
        tracing::warn!(
            hashes = info_hashes.len(),
            error = %e,
            "failed to clean up orphaned usenet_meta"
        );
    }

    // Prune item_requests no longer referenced by any media_item. The
    // `NOT IN (SELECT ...)` correlated subquery stays raw inside the filter.
    if let Err(e) = item_requests::Entity::delete_many()
        .filter(Expr::cust(
            "id NOT IN ( \
                 SELECT DISTINCT item_request_id FROM media_items \
                 WHERE item_request_id IS NOT NULL \
             )",
        ))
        .exec(orm())
        .await
    {
        tracing::warn!(error = %e, "failed to prune orphaned item_requests");
    }

    state::recompute(&parent_ids).await?;

    Ok(result.rows_affected)
}
