use async_graphql::*;
use riven_core::events::RivenEvent;
use riven_core::types::MediaItemType;
use riven_db::repo;
use riven_queue::{IndexJob, JobQueue};
use std::sync::Arc;

use crate::schema::auth::{Capability, require, require_settings_access};
use crate::schema::queries::StreamSource;
use riven_db::repo::BlacklistFilter;

/// Identifies one blacklist entry: a release blacklisted for an item.
#[derive(InputObject)]
pub struct BlacklistedStreamKey {
    pub media_item_id: i64,
    pub stream_id: i64,
}

#[derive(Default)]
pub struct LibraryMutations;

#[Object]
impl LibraryMutations {
    /// Delete a specific filesystem entry (a single downloaded version) by its ID.
    /// Returns true if the entry was found and deleted. The DB trigger on
    /// `filesystem_entries` recomputes the owning item's state automatically.
    async fn delete_filesystem_entry(&self, ctx: &Context<'_>, id: i64) -> Result<bool> {
        require(ctx, Capability::DeleteItems)?;
        let (deleted, _item_id) = repo::delete_filesystem_entry(id).await?;
        Ok(deleted)
    }

    /// Reject a downloaded file: permanently blacklist the release behind it
    /// and remove its tracked entry, then clear the owning item's retry
    /// backoff so a replacement is searched for on the next scheduler pass.
    /// Use when a download turned out wrong — mismatched title, bad quality,
    /// wrong language, etc.
    async fn blacklist_filesystem_entry(&self, ctx: &Context<'_>, id: i64) -> Result<bool> {
        require(ctx, Capability::DeleteItems)?;
        Ok(repo::blacklist_and_remove_filesystem_entry(id).await?)
    }

    /// Take releases off the blacklist so they can be picked again. Each entry is
    /// an item/release pair from `blacklistedStreams`. With `retry` (the default)
    /// the affected items also get their retry backoff cleared, so the next
    /// scheduler pass looks for them straight away instead of waiting out a
    /// cooldown. Returns how many entries were removed.
    async fn remove_blacklisted_streams(
        &self,
        ctx: &Context<'_>,
        entries: Vec<BlacklistedStreamKey>,
        #[graphql(default = true)] retry: bool,
    ) -> Result<i64> {
        // Both, because this can do both: lift the blacklist entry and clear the
        // item's retry backoff. (They are the same role today, so asking for
        // both costs nothing and keeps the guard honest if that ever changes.)
        require(ctx, Capability::DeleteItems)?;
        require(ctx, Capability::RetryItems)?;
        let pairs: Vec<(i64, i64)> = entries
            .iter()
            .map(|entry| (entry.media_item_id, entry.stream_id))
            .collect();
        let removed = repo::remove_blacklisted_streams(&pairs).await?;
        if retry && removed > 0 {
            let mut item_ids: Vec<i64> = pairs.iter().map(|&(item_id, _)| item_id).collect();
            item_ids.sort_unstable();
            item_ids.dedup();
            repo::retry_items_by_ids(item_ids).await?;
        }
        Ok(i64::try_from(removed).unwrap_or(i64::MAX))
    }

    /// Take every blacklist entry matching a filter off the blacklist in one go —
    /// the "select all N" behind the Blacklist page, which can span thousands of
    /// entries. The filter is the one `blacklistedStreams` takes and matches the
    /// same rows; leave every argument empty to clear the whole blacklist. `streamIds`
    /// limits it to those releases (an empty list removes nothing).
    /// `retry` works as for `removeBlacklistedStreams`. Returns how many entries
    /// were removed.
    async fn remove_blacklisted_streams_matching(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        permanent: Option<bool>,
        source: Option<StreamSource>,
        media_item_id: Option<i64>,
        stream_ids: Option<Vec<i64>>,
        #[graphql(default = true)] retry: bool,
    ) -> Result<i64> {
        require(ctx, Capability::DeleteItems)?;
        require(ctx, Capability::RetryItems)?;
        let (removed, item_ids) = repo::remove_blacklisted_streams_matching(&BlacklistFilter {
            search,
            permanent,
            media_item_id,
            source: source.map(StreamSource::as_str),
            stream_ids,
        })
        .await?;
        if retry && removed > 0 {
            repo::retry_items_by_ids(item_ids).await?;
        }
        Ok(i64::try_from(removed).unwrap_or(i64::MAX))
    }

    async fn reset_library(&self, ctx: &Context<'_>) -> Result<i64> {
        require_settings_access(ctx)?;
        Ok(repo::reset_library().await? as i64)
    }

    /// Reset items to Indexed state and clear failed_attempts.
    async fn reset_items(&self, ctx: &Context<'_>, ids: Vec<i64>) -> Result<i64> {
        require(ctx, Capability::ResetItems)?;
        Ok(repo::reset_items_by_ids(ids).await? as i64)
    }

    /// Clear failed_attempts for items so they will be retried.
    async fn retry_items(&self, ctx: &Context<'_>, ids: Vec<i64>) -> Result<i64> {
        require(ctx, Capability::RetryItems)?;
        Ok(repo::retry_items_by_ids(ids).await? as i64)
    }

    /// Remove items by ID.
    async fn remove_items(&self, ctx: &Context<'_>, ids: Vec<i64>) -> Result<i64> {
        require(ctx, Capability::DeleteItems)?;
        let job_queue = ctx.data::<Arc<JobQueue>>()?;

        let deleted_paths = repo::get_media_entry_paths_for_items(&ids)
            .await
            .unwrap_or_default();
        let external_request_ids = repo::get_external_request_ids_for_items(&ids)
            .await
            .unwrap_or_default();

        let count = repo::delete_items_by_ids(ids.clone()).await? as i64;

        if !ids.is_empty() {
            job_queue.cancel_items(&ids).await;
            job_queue
                .notify(RivenEvent::MediaItemsDeleted {
                    item_ids: ids,
                    external_request_ids,
                    deleted_paths,
                })
                .await;
        }

        Ok(count)
    }

    /// Fetch a show's or movie's metadata again now, including its seasons and
    /// episodes, instead of waiting for the next scheduled refresh. Returns
    /// `false` if there is no such item.
    async fn refresh_metadata(&self, ctx: &Context<'_>, media_item_id: i64) -> Result<bool> {
        require(ctx, Capability::RetryItems)?;
        let queue = ctx.data::<Arc<JobQueue>>()?;
        let Some(item) = repo::get_media_item(media_item_id).await? else {
            return Ok(false);
        };
        if !matches!(item.item_type, MediaItemType::Show | MediaItemType::Movie) {
            return Err(Error::new(
                "Only a show or a movie can be refreshed; use the show's id for a season or episode",
            ));
        }
        queue
            .schedule_index_at(IndexJob::from_item(&item), chrono::Utc::now())
            .await;
        Ok(true)
    }

    /// Pause items.
    async fn pause_items(&self, ctx: &Context<'_>, ids: Vec<i64>) -> Result<i64> {
        require(ctx, Capability::PauseItems)?;
        Ok(repo::pause_items_by_ids(ids).await? as i64)
    }

    /// Unpause items (derives next state from current facts).
    async fn unpause_items(&self, ctx: &Context<'_>, ids: Vec<i64>) -> Result<i64> {
        require(ctx, Capability::PauseItems)?;
        Ok(repo::unpause_items_by_ids(ids).await? as i64)
    }
}
