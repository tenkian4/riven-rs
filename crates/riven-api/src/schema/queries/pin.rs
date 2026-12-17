use std::sync::Arc;

use async_graphql::{Context, Object, Result, SimpleObject};
use chrono::{DateTime, Utc};
use riven_db::repo;

use crate::pin_manager::{PinManager, disk_space_for_path, validate_pin_dir};
use crate::schema::auth::{Capability, require};

#[derive(SimpleObject, Debug, Clone)]
pub struct PinnedStorageSummary {
    pub pin_dir: String,
    pub pinned_bytes: i64,
    pub file_count: i64,
    pub max_pin_bytes: i64,
    pub min_free_bytes: i64,
    pub disk_total_bytes: i64,
    pub disk_free_bytes: i64,
    pub max_concurrent_items: i32,
    pub parallel_chunks: i32,
}

#[derive(SimpleObject, Debug, Clone)]
pub struct PinDirDiskSpace {
    pub path: String,
    pub disk_total_bytes: i64,
    pub disk_free_bytes: i64,
}

#[derive(SimpleObject, Debug, Clone)]
pub struct PinQueueItem {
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
    pub updated_at: Option<DateTime<Utc>>,
    pub pin_priority: i32,
}

#[derive(Default)]
pub struct PinQuery;

#[Object]
impl PinQuery {
    /// Live storage budget and disk-capacity breakdown for pinned media (Admin only).
    async fn pinned_storage_summary(&self, ctx: &Context<'_>) -> Result<PinnedStorageSummary> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let data = manager.storage_summary().await?;
        Ok(PinnedStorageSummary {
            pin_dir: data.pin_dir,
            pinned_bytes: data.pinned_bytes,
            file_count: data.file_count,
            max_pin_bytes: data.max_pin_bytes,
            min_free_bytes: data.min_free_bytes,
            disk_total_bytes: data.disk_total_bytes,
            disk_free_bytes: data.disk_free_bytes,
            max_concurrent_items: data.max_concurrent_items,
            parallel_chunks: data.parallel_chunks,
        })
    }

    /// Inspect `statvfs` disk capacity for a candidate pin directory before saving (Admin only).
    async fn pin_dir_disk_space(&self, ctx: &Context<'_>, path: String) -> Result<PinDirDiskSpace> {
        require(ctx, Capability::ManageSettings)?;
        let validated = validate_pin_dir(&path)?;
        let disk = disk_space_for_path(&validated);
        Ok(PinDirDiskSpace {
            path: validated,
            disk_total_bytes: i64::try_from(disk.total_bytes).unwrap_or(i64::MAX),
            disk_free_bytes: i64::try_from(disk.free_bytes).unwrap_or(i64::MAX),
        })
    }

    /// List active (`pinning`), waiting (`queued`), and `failed` pin downloads (Admin only).
    async fn pin_queue(&self, ctx: &Context<'_>, limit: Option<i64>) -> Result<Vec<PinQueueItem>> {
        require(ctx, Capability::ManageSettings)?;
        let rows = repo::list_pin_queue(limit.unwrap_or(100)).await?;
        Ok(rows
            .into_iter()
            .map(|r| PinQueueItem {
                entry_id: r.entry_id,
                media_item_id: r.media_item_id,
                title: r.title,
                item_type: r.item_type,
                season_number: r.season_number,
                episode_number: r.episode_number,
                show_title: r.show_title,
                pin_state: r.pin_state,
                file_size: r.file_size,
                pinned_bytes: r.pinned_bytes,
                pin_error: r.pin_error,
                provider: r.provider,
                updated_at: r.updated_at,
                pin_priority: r.pin_priority,
            })
            .collect())
    }
}
