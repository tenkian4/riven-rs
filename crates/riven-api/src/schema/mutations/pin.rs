use std::sync::Arc;

use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use riven_db::repo;

use crate::pin_manager::{PinDirMigrationAction as CoreMigrationAction, PinManager};
use crate::schema::auth::{Capability, require};

#[derive(SimpleObject, Debug, Clone)]
pub struct PinActionResult {
    pub affected_count: i32,
    pub entry_ids: Vec<i64>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq, Debug)]
pub enum PinDirMigrationAction {
    /// Move existing pinned files to the new path (rename or cross-disk copy + verify).
    Move,
    /// Cancel in-flight pins, delete local copies, reset entries to virtual streaming, and switch path.
    DeleteAndUnpin,
}

impl From<PinDirMigrationAction> for CoreMigrationAction {
    fn from(value: PinDirMigrationAction) -> Self {
        match value {
            PinDirMigrationAction::Move => Self::Move,
            PinDirMigrationAction::DeleteAndUnpin => Self::DeleteAndUnpin,
        }
    }
}

#[derive(SimpleObject, Debug, Clone)]
pub struct PinDirMigrationResult {
    pub new_dir: String,
    pub moved_count: i32,
    pub removed_count: i32,
}

#[derive(SimpleObject, Debug, Clone)]
pub struct PinConcurrencyResult {
    pub max_concurrent_items: i32,
}

#[derive(Default)]
pub struct PinMutations;

#[Object]
impl PinMutations {
    /// Queue specific media `filesystem_entries` rows to be pinned to local disk (Admin only).
    async fn pin_filesystem_entries(
        &self,
        ctx: &Context<'_>,
        entry_ids: Vec<i64>,
    ) -> Result<PinActionResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let queued = manager.queue_entries(&entry_ids).await?;
        Ok(PinActionResult {
            affected_count: i32::try_from(queued.len()).unwrap_or(i32::MAX),
            entry_ids: queued,
        })
    }

    /// Cancel/unpin specific media `filesystem_entries` rows and remove local copies (Admin only).
    async fn unpin_filesystem_entries(
        &self,
        ctx: &Context<'_>,
        entry_ids: Vec<i64>,
    ) -> Result<PinActionResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let count = manager.unpin_entries(&entry_ids).await?;
        Ok(PinActionResult {
            affected_count: i32::try_from(count).unwrap_or(i32::MAX),
            entry_ids,
        })
    }

    /// Pin all completed media entries belonging to the given movies, shows, seasons, or episodes,
    /// optionally filtered to a specific `rankingProfile` (Admin only).
    async fn pin_media_items(
        &self,
        ctx: &Context<'_>,
        ids: Vec<i64>,
        ranking_profile: Option<String>,
    ) -> Result<PinActionResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let entry_ids =
            repo::resolve_media_entry_ids_for_items(&ids, ranking_profile.as_deref()).await?;
        let queued = manager.queue_entries(&entry_ids).await?;
        Ok(PinActionResult {
            affected_count: i32::try_from(queued.len()).unwrap_or(i32::MAX),
            entry_ids: queued,
        })
    }

    /// Unpin all media entries belonging to the given movies, shows, seasons, or episodes (Admin only).
    async fn unpin_media_items(&self, ctx: &Context<'_>, ids: Vec<i64>) -> Result<PinActionResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let entry_ids = repo::resolve_media_entry_ids_for_items(&ids, None).await?;
        let count = manager.unpin_entries(&entry_ids).await?;
        Ok(PinActionResult {
            affected_count: i32::try_from(count).unwrap_or(i32::MAX),
            entry_ids,
        })
    }

    /// Change the configured pinned-storage directory while explicitly moving or deleting
    /// existing pinned files (Admin only).
    async fn migrate_pin_dir(
        &self,
        ctx: &Context<'_>,
        new_dir: String,
        action: PinDirMigrationAction,
    ) -> Result<PinDirMigrationResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let res = manager.migrate_pin_dir(&new_dir, action.into()).await?;
        Ok(PinDirMigrationResult {
            new_dir: res.new_dir,
            moved_count: res.moved_count,
            removed_count: res.removed_count,
        })
    }

    /// Update the maximum number of simultaneous pin downloads (1–8) on the fly (Admin only).
    async fn set_pin_concurrency(
        &self,
        ctx: &Context<'_>,
        max_concurrent_items: i32,
    ) -> Result<PinConcurrencyResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let clamped = manager
            .set_pin_concurrency(u32::try_from(max_concurrent_items.max(1)).unwrap_or(1))
            .await?;
        Ok(PinConcurrencyResult {
            max_concurrent_items: clamped,
        })
    }

    /// Re-order active and queued pin items; promoting an item above the active
    /// limit cleanly pauses/flushes the preempted download and resumes it later (Admin only).
    async fn reorder_pin_queue(
        &self,
        ctx: &Context<'_>,
        entry_ids: Vec<i64>,
    ) -> Result<PinActionResult> {
        require(ctx, Capability::ManageSettings)?;
        let manager = ctx.data::<Arc<PinManager>>()?;
        let updated = manager.reorder_queue(&entry_ids).await?;
        Ok(PinActionResult {
            affected_count: i32::try_from(updated.len()).unwrap_or(i32::MAX),
            entry_ids: updated,
        })
    }
}
