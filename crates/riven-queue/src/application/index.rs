use chrono::{Duration, Utc};
use riven_core::events::RivenEvent;
use riven_core::types::*;

use riven_db::repo;

use crate::context::{load_media_item_or_log, load_requested_season_rule};
use crate::indexing::apply_indexed_media_item;
use crate::{IndexJob, JobQueue};

fn index_event(job: &IndexJob) -> RivenEvent {
    RivenEvent::MediaItemIndexRequested {
        id: job.id,
        item_type: job.item_type,
        imdb_id: job.imdb_id.clone(),
        tvdb_id: job.tvdb_id.clone(),
        tmdb_id: job.tmdb_id.clone(),
    }
}

pub async fn start(job: &IndexJob, queue: &JobQueue) {
    let id = job.id;
    // A season or episode is indexed through its show; no metadata provider
    // describes one on its own, so this job could only fail and reschedule
    // itself a day out — forever, for one queued before reindexes stopped
    // being scheduled for them. Drop it, and any schedule it left behind.
    if matches!(
        job.item_type,
        MediaItemType::Season | MediaItemType::Episode
    ) {
        tracing::debug!(
            id,
            item_type = ?job.item_type,
            "index: seasons and episodes are indexed through their show; dropping this job"
        );
        queue.clear_scheduled_index(id).await;
        return;
    }
    let Some(item) = load_media_item_or_log(id, "indexing").await else {
        return;
    };

    tracing::debug!(
        id,
        title = %item.title,
        item_type = ?job.item_type,
        imdb_id = job.imdb_id.as_deref().unwrap_or("-"),
        tmdb_id = job.tmdb_id.as_deref().unwrap_or("-"),
        "index: asking the metadata providers to describe this item"
    );
    let outcomes = queue.fan_out_and_collect(&index_event(job)).await;
    if outcomes.is_empty() {
        tracing::warn!(
            id,
            title = %item.title,
            "index: no metadata provider is enabled, so this item cannot be indexed"
        );
    }
    // Every child was skipped: each provider already has a request for this
    // item queued or running (or the item is gone). That request will apply
    // the result, so this one must not count as a failure or reschedule.
    if !outcomes.is_empty()
        && outcomes
            .iter()
            .all(|(_, outcome)| matches!(outcome, crate::jobs::HookOutcome::Skipped))
    {
        tracing::debug!(
            id,
            "index: already in flight; leaving it to the queued request"
        );
        return;
    }
    // Every provider erroring or rate-limiting is an infrastructure problem,
    // not "nothing recognises this item": it must not cost a failed attempt or
    // a 24h deferral.
    let all_unavailable = !outcomes.is_empty()
        && crate::dispatch::count_infrastructure_failures(&outcomes) == outcomes.len();
    let responses: Vec<IndexedMediaItem> = crate::dispatch::decode_hook_responses(outcomes);

    // Reload: the indexers took wall-clock time and the item may have moved.
    let Some(item) = load_media_item_or_log(id, "index finalize").await else {
        return;
    };
    let season_rule = load_requested_season_rule(&item).await;

    if responses.is_empty() {
        if all_unavailable {
            tracing::warn!(
                id,
                title = %item.title,
                "index: every metadata provider errored or was rate-limited, so nothing is known about this item yet; retrying in 15m"
            );
            queue
                .notify(RivenEvent::MediaItemIndexError {
                    id,
                    error: "every indexer plugin failed or was rate limited".into(),
                })
                .await;
            queue
                .schedule_index_at(
                    IndexJob::from_item(&item),
                    Utc::now() + Duration::minutes(15),
                )
                .await;
            return;
        }

        tracing::warn!(
            id,
            title = %item.title,
            imdb_id = item.imdb_id.as_deref().unwrap_or("-"),
            tmdb_id = item.tmdb_id.as_deref().unwrap_or("-"),
            "index: no metadata provider recognised this item (usually a missing or wrong external id); retrying in 24h"
        );
        if let Err(err) = repo::increment_failed_attempts(id).await {
            tracing::warn!(
                id,
                %err,
                "index: could not record the failed attempt, so this item's retry backoff will not grow"
            );
        }
        queue
            .notify(RivenEvent::MediaItemIndexError {
                id,
                error: "no indexer plugin responded".into(),
            })
            .await;
        queue
            .schedule_index_at(IndexJob::from_item(&item), Utc::now() + Duration::hours(24))
            .await;
        return;
    }

    let merged = responses
        .into_iter()
        .fold(IndexedMediaItem::default(), |acc, indexed| {
            acc.merge(indexed)
        });

    if let Err(e) = apply_indexed_media_item(
        &item,
        &merged,
        season_rule.seasons.as_deref(),
        season_rule.include_future_seasons_from,
    )
    .await
    {
        tracing::error!(
            id,
            title = %item.title,
            error = %e,
            "index: metadata was fetched but could not be saved; the item stays un-indexed"
        );
        if let Err(err) = repo::increment_failed_attempts(id).await {
            tracing::warn!(
                id,
                %err,
                "index: could not record the failed attempt, so this item's retry backoff will not grow"
            );
        }
        queue
            .notify(RivenEvent::MediaItemIndexError {
                id,
                error: e.to_string(),
            })
            .await;
        // Without this the half-saved metadata (a season with no episodes, say)
        // stays that way until the next scheduled reindex, which can be days
        // away. Back off on the same tiers as every other retry.
        let delay = repo::cooldown_for_failed_attempts(item.failed_attempts + 1);
        queue
            .schedule_index_at(IndexJob::from_item(&item), Utc::now() + delay)
            .await;
        return;
    }

    let fresh = match riven_db::repo::get_media_item(id).await {
        Ok(Some(item)) => item,
        _ => item,
    };

    let title = merged.title.clone().unwrap_or_else(|| fresh.title.clone());
    queue
        .notify(RivenEvent::MediaItemIndexSuccess {
            id,
            title: title.clone(),
            item_type: fresh.item_type,
            tmdb_id: fresh.tmdb_id.clone(),
            tvdb_id: fresh.tvdb_id.clone(),
        })
        .await;
    tracing::info!(
        id,
        title = %title,
        item_type = ?fresh.item_type,
        "index: metadata saved, the item is ready to scrape"
    );
}
