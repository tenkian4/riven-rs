//! Per-item state-machine processor.
//!
//! Each item in the library moves through a small state machine:
//!
//! ```text
//!     Scrape ──(success)──► Download ──(success)──► Validate ──► (Completed)
//!       ▲                       │                       │
//!       │                       └──(error)─►            │
//!       │                              push Validate    │
//!       └──────────────(reschedule +30 min)─────────────┘
//! ```
//!
//! Each `step` is its own apalis job execution; child flows (scrape /
//! rank-streams + download) re-push this job at the next step on completion.
//!
//! Single-owner model: no other code path may push scrape / download jobs
//! directly. The retry-library, fan-out, and event handlers all go through
//! `push_process_media_item`. This prevents multiple writers re-scheduling
//! the same scrape into the future indefinitely.

use chrono::{DateTime, Utc};
use riven_core::types::{MediaItemState, MediaItemType};
use riven_db::entities::MediaItem;
use riven_db::repo;

use crate::application::download::has_realistic_download_candidate;
use crate::context::load_show_context;
use crate::{JobQueue, ProcessMediaItemJob, ProcessStep, ScrapeJob};

/// Worker entry point. Returns quickly: each step either fans out child jobs
/// or schedules a future-dated re-push of itself.
pub async fn run(job: &ProcessMediaItemJob, queue: &JobQueue) {
    let id = job.id;

    let Some(item) = repo::get_media_item(id).await.ok().flatten() else {
        tracing::debug!(
            id,
            step = ?job.step,
            "pipeline: item no longer exists (deleted or unrequested), abandoning it"
        );
        return;
    };

    if matches!(item.state, MediaItemState::Failed | MediaItemState::Paused) {
        tracing::debug!(
            id,
            title = %item.title,
            state = ?item.state,
            "pipeline: stopping, the item is failed or paused and will not be retried automatically"
        );
        return;
    }

    if item.state == MediaItemState::Completed {
        log_completion(&item, job.started_at);
        return;
    }

    // A movie that has not reached streaming is not searched yet: movies are
    // rarely downloadable until then, so searching at the normal rate only
    // finds nothing. Come back when it is due.
    if job.step == ProcessStep::Scrape
        && item.item_type == MediaItemType::Movie
        && let Some(delay) = movie_hold_delay(&item, queue).await
    {
        let at = Utc::now() + delay;
        tracing::debug!(
            id,
            title = %item.title,
            streaming_at = ?item.streaming_at,
            retry_at = %at,
            "pipeline: movie has not reached streaming; searching again when it is due"
        );
        queue
            .schedule_process_media_item_retry(job.clone(), at)
            .await;
        return;
    }

    tracing::debug!(
        id,
        title = %item.title,
        step = ?job.step,
        state = ?item.state,
        "pipeline: advancing item to its next step"
    );

    match job.step {
        ProcessStep::Scrape => handle_scrape(&item, queue).await,
        ProcessStep::Download => handle_download(job, &item, queue).await,
        ProcessStep::Validate => handle_validate(job, &item, queue).await,
    }
}

/// Step 1: enqueue scrape children. The scrape flow's finalize advances us
/// to `Download` on success or stops on no-new-streams (the per-item failure
/// counter handles backoff via `FAILED_ATTEMPTS_COOLDOWN_SQL`).
async fn handle_scrape(item: &MediaItem, queue: &JobQueue) {
    if item.state == MediaItemState::Scraped {
        if has_realistic_download_candidate(item, queue).await {
            if queue.push_download_from_best_stream(item.id).await {
                tracing::debug!(
                    id = item.id,
                    title = %item.title,
                    "pipeline: already has untried streams from an earlier scrape, downloading one instead of scraping again"
                );
                return;
            }
        } else {
            tracing::debug!(
                id = item.id,
                title = %item.title,
                "pipeline: has untried streams from an earlier scrape, but none would pass title/quality filtering; scraping again instead of retrying them"
            );
        }
    }

    match scrape_job_for(item).await {
        Some(scrape) => queue.push_scrape(scrape).await,
        None => fan_out_to_children(item, queue).await,
    }
}

/// How long an automatic search for this movie should still wait under the
/// movie streaming policy, or `None` to search now.
async fn movie_hold_delay(item: &MediaItem, queue: &JobQueue) -> Option<chrono::Duration> {
    let policy = queue.reindex_config.read().await.movie_streaming.clone();
    policy.check_delay(
        item.streaming_at,
        item.aired_at,
        item.last_scrape_attempt_at,
        Utc::now(),
    )
}

/// The scrape job for a movie, season or episode. `None` for a show, which
/// is scraped through its seasons and episodes rather than as a whole.
pub(crate) async fn scrape_job_for(item: &MediaItem) -> Option<ScrapeJob> {
    match item.item_type {
        MediaItemType::Movie => Some(ScrapeJob::for_movie(item)),
        MediaItemType::Season | MediaItemType::Episode => {
            let ctx = load_show_context(item).await;
            Some(ScrapeJob::for_episode_or_season(
                item,
                ctx.title,
                ctx.imdb_id,
                ctx.tvdb_id,
            ))
        }
        MediaItemType::Show => None,
    }
}

/// Step 2: enqueue the download flow (rank-streams → find-valid-torrent →
/// persist). The persist step advances us to `Validate` on success/failure;
/// if no streams are available right now, jump straight to `Validate` so the
/// next-scrape backoff kicks in.
async fn handle_download(job: &ProcessMediaItemJob, item: &MediaItem, queue: &JobQueue) {
    if !queue.push_download_from_best_stream(item.id).await {
        tracing::debug!(
            id = item.id,
            title = %item.title,
            "pipeline: nothing left to download (no untried streams), checking whether the item is complete"
        );
        queue
            .push_process_media_item(job.clone().at_step(ProcessStep::Validate))
            .await;
    }
}

/// Step 3: post-download triage. Decides between completion log, fan-out to
/// incomplete children, and re-scrape-after-failure.
async fn handle_validate(job: &ProcessMediaItemJob, item: &MediaItem, queue: &JobQueue) {
    // The download flow's filesystem_entries inserts already triggered a
    // recompute; just re-load the row to read the post-write state.
    let item = match repo::get_media_item(item.id).await {
        Ok(Some(i)) => i,
        _ => return,
    };

    match item.state {
        MediaItemState::Completed => log_completion(&item, job.started_at),
        MediaItemState::PartiallyCompleted | MediaItemState::Ongoing => {
            fan_out_to_children(&item, queue).await;
        }
        MediaItemState::Failed | MediaItemState::Paused => {}
        MediaItemState::Scraped | MediaItemState::Indexed | MediaItemState::Unreleased
            if item.manual_scrape_only =>
        {
            tracing::debug!(
                id = item.id,
                title = %item.title,
                state = ?item.state,
                "pipeline: item still isn't complete after the download step, but it was manually scraped; not scheduling an automatic retry"
            );
        }
        MediaItemState::Scraped | MediaItemState::Indexed | MediaItemState::Unreleased => {
            // Mirrors `FAILED_ATTEMPTS_COOLDOWN_SQL`'s escalating tiers — this
            // job-level re-push doesn't go through `get_pending_items_for_retry`,
            // so without this it would keep retrying every 30 minutes forever
            // regardless of how many times the item has already failed.
            let mut cooldown = repo::cooldown_for_failed_attempts(item.failed_attempts);
            // A movie still short of its streaming date waits for that too, if
            // it is longer.
            if item.item_type == MediaItemType::Movie
                && let Some(hold) = movie_hold_delay(&item, queue).await
            {
                cooldown = cooldown.max(hold);
            }
            let at = Utc::now() + cooldown;
            tracing::debug!(
                id = item.id,
                title = %item.title,
                state = ?item.state,
                failed_attempts = item.failed_attempts,
                retry_at = %at,
                "pipeline: item still isn't complete after the download step; scheduling another scrape once its cooldown expires"
            );
            // One pending retry per item: a fresh delayed job per failure stacked
            // up hundreds of copies for an item that never succeeds.
            queue
                .schedule_process_media_item_retry(job.clone().at_step(ProcessStep::Scrape), at)
                .await;
        }
    }
}

/// Push a `ProcessMediaItemJob` for every requested season of `show_id` that
/// hasn't already reached a terminal state. Shared by `fan_out_to_children`
/// (the Show branch of a completed item's normal fan-out) and
/// `MainOrchestrator::process_media_item` (the Show branch of the top-level
/// dispatch), since both need the identical "which seasons still need work"
/// gate.
pub(crate) async fn push_requested_seasons(show_id: i64, queue: &JobQueue) {
    let seasons = repo::get_all_requested_seasons_for_show(show_id)
        .await
        .unwrap_or_default();
    let now = Utc::now();
    for season in seasons {
        if matches!(
            season.state,
            MediaItemState::Completed | MediaItemState::Failed | MediaItemState::Paused
        ) {
            continue;
        }
        // A show itself never accrues failures — its children do — so it passes
        // the library sweep's cooldown every pass, and this fan-out used to
        // push every unfinished season, then (via the season's scrape) every
        // episode, whatever their own backoff said: a show nothing could be
        // found for searched all its episodes on every sweep, ten minutes
        // apart, until the indexers rate-limited the whole instance. The sweep
        // retries seasons and episodes directly, each under its own cooldown,
        // so skipping one that is still cooling down loses nothing.
        if repo::is_in_retry_cooldown(season.failed_attempts, season.last_scrape_attempt_at, now) {
            tracing::debug!(
                id = season.id,
                failed_attempts = season.failed_attempts,
                "fan-out: season is still in its retry cooldown; leaving it to the library sweep"
            );
            continue;
        }
        queue
            .push_process_media_item(ProcessMediaItemJob::new(season.id))
            .await;
    }
}

pub(crate) async fn fan_out_to_children(parent: &MediaItem, queue: &JobQueue) {
    match parent.item_type {
        MediaItemType::Show => {
            push_requested_seasons(parent.id, queue).await;
        }
        MediaItemType::Season => {
            let episodes = repo::get_incomplete_episodes_for_season(parent.id)
                .await
                .unwrap_or_default();
            let now = Utc::now();
            for ep in episodes {
                // See `push_requested_seasons`: an episode keeps its own
                // backoff however often its season is reprocessed.
                if repo::is_in_retry_cooldown(ep.failed_attempts, ep.last_scrape_attempt_at, now) {
                    tracing::debug!(
                        id = ep.id,
                        failed_attempts = ep.failed_attempts,
                        "fan-out: episode is still in its retry cooldown; leaving it to the library sweep"
                    );
                    continue;
                }
                queue
                    .push_process_media_item(ProcessMediaItemJob::new(ep.id))
                    .await;
            }
        }
        MediaItemType::Movie | MediaItemType::Episode => {}
    }
}

fn log_completion(item: &MediaItem, started_at: DateTime<Utc>) {
    let elapsed = Utc::now().signed_duration_since(started_at);
    let secs = elapsed.num_seconds().max(0);
    tracing::info!(
        id = item.id,
        title = %item.title,
        item_type = ?item.item_type,
        took_secs = secs,
        "pipeline: item is complete and available"
    );
}
