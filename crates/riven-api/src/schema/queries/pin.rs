use std::sync::Arc;

use async_graphql::{Context, Object, Result, SimpleObject};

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
}

#[derive(SimpleObject, Debug, Clone)]
pub struct PinDirDiskSpace {
    pub path: String,
    pub disk_total_bytes: i64,
    pub disk_free_bytes: i64,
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
}
