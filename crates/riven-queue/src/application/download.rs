mod candidates;
pub(crate) mod event_match;
mod execute;
pub(crate) mod helpers;
pub(crate) mod persist;

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use riven_core::downloader::BitrateLimits;
use riven_core::events::{EventType, HookResponse, RivenEvent};
use riven_core::types::*;
use riven_db::entities::{MediaItem, Stream};
use riven_db::repo;
use riven_rank::RankSettings;

use crate::application::process_media_item::scrape_job_for;
use crate::context::{
    DownloadHierarchyContext, load_download_hierarchy_context, load_media_item_or_log,
    notification_tvdb_id,
};
use crate::discovery::load_active_profiles;
use crate::{DownloadJob, JobQueue, ProcessMediaItemJob, RankStreamsJob};

use self::persist::finalize_download_success;

use self::candidates::{TitleMatchContext, rank_streams_for_profile};
use self::execute::{DownloadAttemptOutcome, attempt_download};

/// Step 1 of the download flow: validate the item is in a processable state
/// and hand off to `download::run`. Cache-check used to live here (bulk
/// upfront across every hash + every provider in parallel) but moved into
/// `download::run`'s per-iteration loop so an early hit on the first provider
/// short-circuits slower providers.
pub async fn run_rank_streams(id: i64, job: &RankStreamsJob, queue: &JobQueue) {
    let Some(item) = load_media_item_or_log(id, "rank-streams").await else {
        return;
    };

    tracing::debug!(
        id,
        title = %item.title,
        manual_info_hash = job.preferred_info_hash.as_deref().unwrap_or("-"),
        "download: picking which stream to try"
    );

    // `Completed` is only allowed through when the caller asked for a
    // specific stream (`preferred_info_hash` set): that's an explicit manual
    // pick (e.g. `downloadDiscoveredStream`), not the automatic best-stream
    // path, and it's how a second profile/version gets added to an item that
    // already has one. The automatic pipeline still treats `Completed` as
    // terminal (see `process_media_item`), so an unattended re-run here would
    // otherwise fight that design decision.
    if !matches!(
        item.state,
        MediaItemState::Scraped | MediaItemState::Ongoing | MediaItemState::PartiallyCompleted
    ) && !(item.state == MediaItemState::Completed && job.preferred_info_hash.is_some())
    {
        tracing::debug!(
            id,
            title = %item.title,
            state = ?item.state,
            "download: skipped, the item is not waiting for a download (needs Scraped/Ongoing/PartiallyCompleted, or Completed with a manually chosen stream)"
        );
        queue
            .notify(RivenEvent::MediaItemDownloadErrorIncorrectState { id })
            .await;
        return;
    }

    let preferred = job.preferred_info_hash.clone();
    let magnet_for_preferred = if let Some(hash) = preferred.as_ref() {
        let ranks = queue.resolution_ranks.read().await.clone();
        repo::get_non_blacklisted_streams(id, &ranks)
            .await
            .ok()
            .and_then(|streams| {
                streams
                    .into_iter()
                    .find(|s| s.info_hash.eq_ignore_ascii_case(hash))
                    .map(|s| s.magnet)
            })
    } else {
        None
    };

    let download_job = DownloadJob {
        id,
        info_hash: preferred.clone().unwrap_or_default(),
        magnet: magnet_for_preferred.unwrap_or_default(),
        preferred_info_hash: preferred,
        preferred_profile_name: job.preferred_profile_name.clone(),
        rate_limit_retries: 0,
    };
    queue.push_download(download_job).await;
}

/// Bump `failed_attempts` on a failed download attempt — the same counter
/// (and `FAILED_ATTEMPTS_COOLDOWN_SQL` escalating backoff) a scrape that
/// finds no new streams uses. Without this, an item stuck in `Scraped`
/// state with a ranked-but-never-downloadable stream (e.g. cinema-only CAM
/// releases) never re-enters the scrape flow at all: `handle_scrape`'s
/// "already scraped, try download instead" shortcut keeps retrying the
/// same failing download every `retry_library()` tick forever, since only
/// an actual scrape completion stamps `last_scrape_attempt_at`.
/// Re-scrape an item whose download walk found only candidates with no fetch
/// handle left. A scrape upserts each release's stream row with the handle it
/// found, so the same releases come back fetchable. The first such round runs
/// at once — one scrape normally restores every handle. It is recorded as a
/// failed attempt all the same, so that if the handles don't come back (the
/// indexer has dropped the release) later rounds back off on the same
/// escalating tiers as every other retry instead of looping.
async fn rescrape_for_lost_handles(item: &MediaItem, queue: &JobQueue) {
    let prior_failures = item.failed_attempts;
    record_download_failure(item.id).await;

    let Some(scrape) = scrape_job_for(item).await else {
        // A show scrapes through its seasons and episodes.
        queue
            .push_process_media_item(ProcessMediaItemJob::new(item.id))
            .await;
        return;
    };
    if prior_failures == 0 {
        tracing::info!(
            id = item.id,
            title = %item.title,
            "download: candidates had no fetch handle left; re-scraping now to restore them"
        );
        queue.push_scrape(scrape).await;
    } else {
        let delay = repo::cooldown_for_failed_attempts(prior_failures)
            .to_std()
            .unwrap_or(std::time::Duration::from_secs(30 * 60));
        tracing::info!(
            id = item.id,
            title = %item.title,
            failed_attempts = prior_failures,
            retry_in_secs = delay.as_secs(),
            "download: candidates still have no fetch handle after a re-scrape; re-scraping again later"
        );
        queue.push_scrape_after(scrape, delay).await;
    }
}

async fn record_download_failure(id: i64) {
    if let Err(err) = repo::increment_failed_attempts(id).await {
        tracing::warn!(
            id,
            %err,
            "download: could not record the failed attempt, so this item's retry backoff will not grow"
        );
    }
}

/// find-valid-torrent + download-item fused. Reloads the item (matches
/// `findOneOrFail` semantics at the step boundary), iterates ranked streams
/// per profile, and per stream walks `(plugin, provider)` combinations with
/// per-iteration cache-check + early exit on the first hit.
pub async fn run(id: i64, job: &DownloadJob, queue: &JobQueue) {
    let start_time = Instant::now();

    let Some(item) = load_media_item_or_log(id, "download").await else {
        return;
    };

    // Same `Completed` carve-out as `run_rank_streams` above: only a manually
    // chosen stream (`preferred_info_hash`) may add a download to an item
    // that's already `Completed`, so a second profile/version can be added
    // alongside the first. The automatic best-stream path stays blocked,
    // matching `process_media_item`'s treatment of `Completed` as terminal.
    if !matches!(
        item.state,
        MediaItemState::Scraped | MediaItemState::Ongoing | MediaItemState::PartiallyCompleted
    ) && !(item.state == MediaItemState::Completed && job.preferred_info_hash.is_some())
    {
        tracing::debug!(
            id,
            title = %item.title,
            state = ?item.state,
            "download: skipped, the item is not waiting for a download (needs Scraped/Ongoing/PartiallyCompleted, or Completed with a manually chosen stream)"
        );
        queue
            .notify(RivenEvent::MediaItemDownloadErrorIncorrectState { id })
            .await;
        return;
    }

    let hierarchy = match item.item_type {
        MediaItemType::Episode | MediaItemType::Season | MediaItemType::Show => {
            Some(load_download_hierarchy_context(&item).await)
        }
        _ => None,
    };

    let active_profiles: Vec<(String, RankSettings)> = load_active_profiles().await;

    let ranks = queue.resolution_ranks.read().await.clone();
    let all_streams = match repo::get_non_blacklisted_streams(id, &ranks).await {
        Ok(streams) => streams,
        Err(error) => {
            tracing::error!(
                id,
                title = %item.title,
                error = %error,
                "download: could not read this item's streams from the database, giving up on this attempt"
            );
            return;
        }
    };

    if all_streams.is_empty() {
        tracing::debug!(
            id,
            title = %item.title,
            "download: no usable streams left, every scraped stream has already been tried and blacklisted"
        );
        record_download_failure(id).await;
        queue
            .notify(RivenEvent::MediaItemDownloadError {
                id,
                title: item.title.clone(),
                item_type: item.item_type,
                error: "no streams available for download".into(),
                tmdb_id: item.tmdb_id.clone(),
                tvdb_id: notification_tvdb_id(&item, hierarchy.as_ref()),
            })
            .await;
        return;
    }

    let plugin_providers = build_plugin_provider_iterations(queue).await;
    let mut cache = CacheMemo::new(all_streams.iter().map(|s| s.info_hash.clone()).collect());

    tracing::debug!(
        id,
        title = %item.title,
        candidate_streams = all_streams.len(),
        profiles = active_profiles.len(),
        providers = plugin_providers.len(),
        "download: trying candidate streams best-first until one is cached and matches"
    );

    let outcome = if let Some(preferred_info_hash) = job.preferred_info_hash.as_ref() {
        run_preferred_stream(
            id,
            &item,
            queue,
            start_time,
            preferred_info_hash,
            job.preferred_profile_name.as_deref(),
            &all_streams,
            &plugin_providers,
            &mut cache,
            hierarchy.as_ref(),
        )
        .await
    } else {
        // Releases nothing enabled can fetch are left out, not tried and
        // blacklisted: they would only use up attempts. If that leaves
        // nothing, search again for something that can be fetched.
        let methods = download_methods(queue).await;
        let fetchable: Vec<Stream> = all_streams
            .iter()
            .filter(|s| methods.can_fetch(&s.info_hash))
            .cloned()
            .collect();
        if fetchable.is_empty() {
            tracing::info!(
                id,
                title = %item.title,
                candidates = all_streams.len(),
                torrents_enabled = methods.torrent,
                usenet_enabled = methods.usenet,
                "download: none of the scraped releases can be fetched by an enabled downloader; searching again"
            );
            rescrape_for_lost_handles(&item, queue).await;
            return;
        }
        run_downloads(
            id,
            &item,
            queue,
            start_time,
            &active_profiles,
            &fetchable,
            &plugin_providers,
            &mut cache,
            hierarchy.as_ref(),
        )
        .await
    };

    // A deferred walk learned nothing about any stream: requeue the whole job
    // on the shared rate-limit ladder and record nothing against the item —
    // no `failed_attempts`, no blacklist, no error event. Mirrors what
    // `handle_scrape` does when every scraper is rate-limited, and riven-ts's
    // `Worker.RateLimitError()` (hand the job back un-attempted). No retry
    // ceiling on purpose: the ladder tops out at 24h, and the only thing a
    // ceiling could add is converting "provider busy for a long time" into a
    // recorded failure.
    if matches!(outcome, DownloadWalkOutcome::NeedsRescrape) {
        rescrape_for_lost_handles(&item, queue).await;
        return;
    }

    if matches!(outcome, DownloadWalkOutcome::Deferred) {
        let backoff = super::scrape::rate_limit_backoff(job.rate_limit_retries);
        tracing::warn!(
            id,
            title = %item.title,
            attempt = job.rate_limit_retries + 1,
            retry_in_secs = backoff.as_secs(),
            "download: a provider is rate-limited right now; requeueing this download rather than judging its streams"
        );
        queue
            .push_download_after(
                DownloadJob {
                    rate_limit_retries: job.rate_limit_retries + 1,
                    ..job.clone()
                },
                backoff,
            )
            .await;
    }
}

/// Whether the item currently has a stream that would actually pass
/// title/year/quality-profile filtering for at least one active profile,
/// i.e. a real download candidate exists right now — as opposed to merely
/// "a non-blacklisted stream exists", which is all `get_best_stream` /
/// `push_download_from_best_stream` check. Quality and title-match
/// rejections at download time never blacklist the stream (only "no
/// provider could fetch it" does), so an item whose scraped candidates are
/// all wrong-title or wrong-quality releases would otherwise keep passing
/// that cheaper check forever, letting `handle_scrape` skip re-scraping
/// indefinitely instead of ever looking for a better release. Mirrors the
/// hierarchy/profile/stream assembly `run` uses for a real download attempt.
pub async fn has_realistic_download_candidate(item: &MediaItem, queue: &JobQueue) -> bool {
    let hierarchy = match item.item_type {
        MediaItemType::Episode | MediaItemType::Season | MediaItemType::Show => {
            Some(load_download_hierarchy_context(item).await)
        }
        _ => None,
    };

    let ranks = queue.resolution_ranks.read().await.clone();
    let streams = match repo::get_non_blacklisted_streams(item.id, &ranks).await {
        Ok(streams) => streams,
        Err(error) => {
            tracing::warn!(
                id = item.id,
                title = %item.title,
                %error,
                "download: could not read this item's streams to check for a realistic candidate; assuming none"
            );
            return false;
        }
    };
    let methods = download_methods(queue).await;
    let streams: Vec<Stream> = streams
        .into_iter()
        .filter(|s| methods.can_fetch(&s.info_hash))
        .collect();
    if streams.is_empty() {
        return false;
    }

    let active_profiles: Vec<(String, RankSettings)> = load_active_profiles().await;
    let title_ctx = TitleMatchContext::new(item, hierarchy.as_ref());
    // The walk skips a release outside the profile's size limits without
    // blacklisting it, so the same limits must apply here. Otherwise an
    // oversized pack (a 50 GB multi-season torrent for a 22 minute episode)
    // counts as a candidate forever, the walk never uses it up, and the item
    // is never searched again.
    active_profiles.iter().any(|(_, settings)| {
        let (max_size_bytes, min_size_bytes) =
            profile_size_bounds(&profile_bitrate_limits(settings), item);
        rank_streams_for_profile(&streams, item, settings, &title_ctx)
            .iter()
            .any(|stream| fits_size_bounds(stream, max_size_bytes, min_size_bytes))
    })
}

/// Whether a release's size is within a profile's limits. A release with no
/// known size always fits: there is nothing to judge it by.
fn fits_size_bounds(
    stream: &Stream,
    max_size_bytes: Option<u64>,
    min_size_bytes: Option<u64>,
) -> bool {
    match stream.file_size_bytes {
        Some(size) if size >= 0 => {
            passes_size_bounds(size.unsigned_abs(), max_size_bytes, min_size_bytes)
        }
        _ => true,
    }
}

/// Memoizes cache-check results per `(plugin, provider)` so the same provider
/// is never queried twice per item flow. The download loop calls
/// `lookup` once per `(stream, plugin, provider)`; we lazily fetch the full
/// hash list the first time and reuse the response for every subsequent
/// stream that asks for the same provider.
/// A provider's cache-check (or a download plugin mid-walk) was rate-limited:
/// nothing was learned about any stream, and the whole job should requeue.
struct WalkDeferred;

/// How a download walk ended. `Finished` means it ran to a verdict — the
/// walk's own success/failure handling (blacklists, `failed_attempts`, the
/// events) has already run by the time it returns. `Deferred` means it
/// stopped early because a service was rate-limited, and none of that
/// verdict-recording happened: the caller owns requeueing the job.
/// `NeedsRescrape` means nothing worked and at least one candidate was only
/// skipped for having no fetch handle left — no requeue can change that, so
/// the caller re-scrapes the item to write the handles back.
enum DownloadWalkOutcome {
    Finished,
    Deferred,
    NeedsRescrape,
}

struct CacheMemo {
    hashes: Vec<String>,
    /// `(plugin, provider)` → `hash → cached files`. An empty inner Vec is
    /// stored so we know we already asked and the hash isn't cached.
    results: HashMap<(String, Option<String>), HashMap<String, Vec<CacheCheckFile>>>,
}

impl CacheMemo {
    fn new(hashes: Vec<String>) -> Self {
        Self {
            hashes,
            results: HashMap::new(),
        }
    }

    /// Look up `info_hash` in the `(plugin, provider)` cache, fetching from
    /// the plugin if we haven't asked yet. Returns the cached files only when
    /// the hash is positively cached on this provider — an empty file list
    /// still counts as "cached," it just means the plugin didn't surface
    /// per-file metadata at cache-check time (the usenet plugin does this
    /// deliberately to skip the per-candidate NZB-XML fetch).
    async fn lookup(
        &mut self,
        queue: &JobQueue,
        plugin_name: &str,
        provider: Option<&str>,
        info_hash: &str,
        attempt_unknown: bool,
    ) -> Result<Option<Vec<CacheCheckFile>>, WalkDeferred> {
        let key = (plugin_name.to_string(), provider.map(str::to_string));
        if !self.results.contains_key(&key) {
            // A deferred fetch is deliberately not memoized: nothing was
            // learned, and the requeued job should ask again.
            let map =
                fetch_provider_cache(queue, plugin_name, provider, &self.hashes, attempt_unknown)
                    .await?;
            self.results.insert(key.clone(), map);
        }
        Ok(self
            .results
            .get(&key)
            .and_then(|map| map.get(&info_hash.to_lowercase()).cloned()))
    }
}

/// Issue one provider-scoped `MediaItemDownloadCacheCheckRequested` to a
/// single plugin and reduce the response to `hash → files`. Hashes whose
/// status is `Unknown` are kept only when `attempt_unknown` is on (matches
/// the historical bulk-check behaviour).
async fn fetch_provider_cache(
    queue: &JobQueue,
    plugin_name: &str,
    provider: Option<&str>,
    hashes: &[String],
    attempt_unknown: bool,
) -> Result<HashMap<String, Vec<CacheCheckFile>>, WalkDeferred> {
    let event = RivenEvent::MediaItemDownloadCacheCheckRequested {
        hashes: hashes.to_vec(),
        provider: provider.map(str::to_string),
    };
    let response = queue.registry.dispatch_to_plugin(plugin_name, &event).await;
    let mut out: HashMap<String, Vec<CacheCheckFile>> = HashMap::new();
    match response {
        Some(Ok(HookResponse::CacheCheck(results))) => {
            for result in results {
                let keep = matches!(
                    result.status,
                    TorrentStatus::Cached | TorrentStatus::Downloaded
                ) || (attempt_unknown && result.status == TorrentStatus::Unknown);
                if keep {
                    out.insert(result.hash.to_lowercase(), result.files);
                }
            }
        }
        Some(Ok(_)) | None => {}
        // Rate-limited is not "unavailable": an empty map here makes every
        // stream look uncached, the walk skips them all, and the per-stream
        // fallthrough blacklists releases nobody could actually check.
        Some(Err(ref error)) if error.is::<riven_core::http::RateLimitedError>() => {
            tracing::debug!(
                plugin = plugin_name,
                provider,
                hashes = hashes.len(),
                "download: this provider's cache-check is rate-limited; requeueing the job"
            );
            return Err(WalkDeferred);
        }
        Some(Err(error)) => {
            tracing::warn!(
                plugin = plugin_name,
                provider,
                hashes = hashes.len(),
                error = %error,
                "download: could not ask this provider which releases it has available; treating them all as unavailable"
            );
        }
    }
    Ok(out)
}

/// Which kinds of release the enabled downloaders can actually fetch right now.
///
/// A release that nothing enabled can fetch (a torrent when no debrid store is
/// configured, say) can never be downloaded, and trying it only burns failed
/// attempts and blacklists it. Counting it as a candidate also stops the item
/// from being searched again, so a Usenet copy that an indexer could find is
/// never looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DownloadMethods {
    pub torrent: bool,
    pub usenet: bool,
}

impl DownloadMethods {
    /// Whether some enabled downloader could fetch a release with this hash.
    pub fn can_fetch(&self, info_hash: &str) -> bool {
        if riven_core::nzb::is_nzb_info_hash(info_hash) {
            self.usenet
        } else {
            self.torrent
        }
    }

    /// Fold each downloader's answer into what is fetchable. `providers` is
    /// `None` when the plugin didn't answer with a provider list (it then
    /// isn't broken out per store, so it is assumed to handle anything).
    pub fn from_plugins(plugins: &[(String, Option<usize>)]) -> Self {
        let mut methods = Self {
            torrent: false,
            usenet: false,
        };
        for (name, providers) in plugins {
            let configured = providers.is_none_or(|n| n > 0);
            if name == USENET_PLUGIN {
                methods.usenet |= configured;
            } else {
                // The other downloader (StremThru) fetches torrents through the
                // debrid stores it lists, and NZBs through separately
                // configured newz stores that its list doesn't include, so
                // being enabled at all is what makes an NZB fetchable.
                methods.torrent |= configured;
                methods.usenet = true;
            }
        }
        methods
    }
}

/// The Usenet downloader's plugin name.
const USENET_PLUGIN: &str = "usenet";

async fn download_methods(queue: &JobQueue) -> DownloadMethods {
    let names = queue
        .registry
        .subscriber_names(EventType::MediaItemDownloadRequested)
        .await;
    let mut plugins = Vec::with_capacity(names.len());
    for name in names {
        let response = queue
            .registry
            .dispatch_to_plugin(&name, &RivenEvent::MediaItemDownloadProviderListRequested)
            .await;
        let providers = match response {
            Some(Ok(HookResponse::ProviderList(list))) => Some(list.len()),
            _ => None,
        };
        plugins.push((name, providers));
    }
    DownloadMethods::from_plugins(&plugins)
}

/// Build the flat `(plugin, provider)` iteration order used by the download
/// loop. Plugins that subscribe to `MediaItemDownloadRequested` are the
/// downloader candidates; for each one we ask `MediaItemDownloadProviderListRequested`
/// for its providers, falling back to a single `None` provider when the
/// plugin doesn't break itself out per-store.
async fn build_plugin_provider_iterations(queue: &JobQueue) -> Vec<(String, Option<String>)> {
    let plugins = queue
        .registry
        .subscriber_names(EventType::MediaItemDownloadRequested)
        .await;
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for plugin in plugins {
        let response = queue
            .registry
            .dispatch_to_plugin(&plugin, &RivenEvent::MediaItemDownloadProviderListRequested)
            .await;
        let providers: Vec<Option<String>> = match response {
            Some(Ok(HookResponse::ProviderList(list))) if !list.is_empty() => {
                list.into_iter().map(|p| Some(p.store)).collect()
            }
            _ => vec![None],
        };
        for provider in providers {
            out.push((plugin.clone(), provider));
        }
    }
    out
}

/// Convert a ranking profile's bitrate settings into runtime [`BitrateLimits`].
fn profile_bitrate_limits(settings: &RankSettings) -> BitrateLimits {
    BitrateLimits {
        minimum_average_bitrate_movies: settings.bitrate.minimum_average_bitrate_movies,
        minimum_average_bitrate_episodes: settings.bitrate.minimum_average_bitrate_episodes,
        maximum_average_bitrate_movies: settings.bitrate.maximum_average_bitrate_movies,
        maximum_average_bitrate_episodes: settings.bitrate.maximum_average_bitrate_episodes,
    }
}

/// Resolve the min/max file-size bounds (in bytes) that a profile's bitrate
/// limits imply for this item, given its type and runtime. `None` for either
/// bound means "no limit".
fn profile_size_bounds(limits: &BitrateLimits, item: &MediaItem) -> (Option<u64>, Option<u64>) {
    let bound = |movies: Option<u32>, episodes: Option<u32>| {
        let mbps = match item.item_type {
            MediaItemType::Movie => movies,
            MediaItemType::Episode => episodes,
            _ => None,
        };
        mbps.zip(item.runtime)
            .map(|(m, rt)| BitrateLimits::threshold_bytes(m, rt))
    };

    let max_size_bytes = bound(
        limits.maximum_average_bitrate_movies,
        limits.maximum_average_bitrate_episodes,
    );
    let min_size_bytes = bound(
        limits.minimum_average_bitrate_movies,
        limits.minimum_average_bitrate_episodes,
    );
    (max_size_bytes, min_size_bytes)
}

async fn run_preferred_stream(
    id: i64,
    item: &MediaItem,
    queue: &JobQueue,
    start_time: Instant,
    preferred_info_hash: &str,
    preferred_profile_name: Option<&str>,
    streams: &[Stream],
    plugin_providers: &[(String, Option<String>)],
    cache: &mut CacheMemo,
    hierarchy: Option<&DownloadHierarchyContext>,
) -> DownloadWalkOutcome {
    let Some(stream) = streams
        .iter()
        .find(|s| s.info_hash.eq_ignore_ascii_case(preferred_info_hash))
    else {
        tracing::warn!(
            id,
            title = %item.title,
            info_hash = preferred_info_hash,
            "download: the manually chosen stream is not among this item's streams; it may have been blacklisted or re-scraped away"
        );
        queue
            .notify(RivenEvent::MediaItemDownloadError {
                id,
                title: item.title.clone(),
                item_type: item.item_type,
                error: "selected stream is not linked to this item".into(),
                tmdb_id: item.tmdb_id.clone(),
                tvdb_id: notification_tvdb_id(item, hierarchy),
            })
            .await;
        return DownloadWalkOutcome::Finished;
    };

    let attempt_unknown = queue
        .attempt_unknown_downloads
        .load(std::sync::atomic::Ordering::SeqCst);

    for (plugin, provider) in plugin_providers {
        let cached_files = match cache
            .lookup(
                queue,
                plugin,
                provider.as_deref(),
                &stream.info_hash,
                attempt_unknown,
            )
            .await
        {
            Ok(files) => files,
            Err(WalkDeferred) => return DownloadWalkOutcome::Deferred,
        };
        let stores = stores_for_attempt(provider, cached_files);

        match attempt_download(
            id,
            queue,
            stream,
            stores,
            preferred_profile_name,
            start_time,
            hierarchy,
            None,
        )
        .await
        {
            DownloadAttemptOutcome::Failed => continue,
            DownloadAttemptOutcome::Deferred => return DownloadWalkOutcome::Deferred,
            DownloadAttemptOutcome::HandleLost => return DownloadWalkOutcome::NeedsRescrape,
            DownloadAttemptOutcome::TerminalHandled | DownloadAttemptOutcome::Progressed => {
                return DownloadWalkOutcome::Finished;
            }
            DownloadAttemptOutcome::Succeeded {
                plugin_name,
                provider,
            } => {
                finalize_download_success(
                    id,
                    item,
                    queue,
                    start_time,
                    provider,
                    Some(plugin_name),
                    hierarchy,
                )
                .await;
                return DownloadWalkOutcome::Finished;
            }
        }
    }

    tracing::warn!(
        id,
        title = %item.title,
        info_hash = preferred_info_hash,
        providers = plugin_providers.len(),
        "download: the manually chosen stream could not be downloaded from any configured provider"
    );
    queue
        .notify(RivenEvent::MediaItemDownloadError {
            id,
            title: item.title.clone(),
            item_type: item.item_type,
            error: "selected stream could not be downloaded from any provider".into(),
            tmdb_id: item.tmdb_id.clone(),
            tvdb_id: notification_tvdb_id(item, hierarchy),
        })
        .await;
    DownloadWalkOutcome::Finished
}

async fn run_downloads(
    id: i64,
    item: &MediaItem,
    queue: &JobQueue,
    start_time: Instant,
    profiles: &[(String, RankSettings)],
    streams: &[Stream],
    plugin_providers: &[(String, Option<String>)],
    cache: &mut CacheMemo,
    hierarchy: Option<&DownloadHierarchyContext>,
) -> DownloadWalkOutcome {
    let mut done_profiles: HashSet<String> = fetch_done_profiles(id, item.item_type)
        .await
        .into_iter()
        .collect();
    let mut any_success = false;
    let mut last_plugin_name: Option<String> = None;
    let mut last_provider: Option<String> = None;
    // A candidate deferred (rate-limited) rather than genuinely failing says
    // nothing about the *other* candidates — they may come from an entirely
    // different indexer or provider that isn't limited at all right now. So
    // a deferral no longer aborts the walk; it only ever changes what happens
    // if nothing else works out (see the `!any_success` branch below).
    let mut any_deferred = false;
    let mut any_handle_lost = false;
    let mut matched_any_profile = false;
    let mut any_passed_size = false;
    let mut attempted: HashSet<(String, String, Option<String>)> = HashSet::new();
    let attempt_unknown = queue
        .attempt_unknown_downloads
        .load(std::sync::atomic::Ordering::SeqCst);
    let title_ctx = TitleMatchContext::new(item, hierarchy);

    for (profile_name, profile_settings) in profiles {
        if done_profiles.contains(profile_name.as_str()) {
            tracing::debug!(
                id,
                title = %item.title,
                profile = profile_name,
                "download: this quality profile is already satisfied for the item"
            );
            continue;
        }

        let ranked = rank_streams_for_profile(streams, item, profile_settings, &title_ctx);
        if ranked.is_empty() {
            tracing::debug!(
                id,
                title = %item.title,
                profile = profile_name,
                candidates = streams.len(),
                "download: none of the scraped streams meet this quality profile's requirements"
            );
            continue;
        }
        matched_any_profile = true;

        let bitrate_limits = profile_bitrate_limits(profile_settings);
        let (max_size_bytes, min_size_bytes) = profile_size_bounds(&bitrate_limits, item);

        let mut profile_done = false;
        'streams: for stream in ranked {
            if profile_done {
                break;
            }
            if queue.is_cancelled(id).await {
                tracing::debug!(
                    id,
                    title = %item.title,
                    "download: cancelled by the user, stopping without trying the remaining streams"
                );
                return DownloadWalkOutcome::Finished;
            }

            if profile_satisfied_mid_walk(id, item.item_type, profile_name).await {
                tracing::debug!(
                    id,
                    title = %item.title,
                    profile = profile_name,
                    "download: this quality profile was satisfied mid-walk, stopping"
                );
                done_profiles.insert(profile_name.clone());
                any_success = true;
                break;
            }

            if !fits_size_bounds(stream, max_size_bytes, min_size_bytes) {
                tracing::debug!(
                    id,
                    info_hash = %stream.info_hash,
                    title = %item.title,
                    file_size = stream.file_size_bytes,
                    max_size_bytes,
                    min_size_bytes,
                    "download: skipping stream, its file size is outside the configured bitrate limits"
                );
                continue;
            }

            // Whether *this* stream hit a deferral on every provider it was
            // offered to. A deferred provider taught us nothing about the
            // stream, so unlike a genuine failure it must not count toward
            // blacklisting the stream below.
            let mut stream_deferred = false;

            for (plugin, provider) in plugin_providers {
                let key = (stream.info_hash.clone(), plugin.clone(), provider.clone());
                if attempted.contains(&key) {
                    continue;
                }

                let cached_files = match cache
                    .lookup(
                        queue,
                        plugin,
                        provider.as_deref(),
                        &stream.info_hash,
                        attempt_unknown,
                    )
                    .await
                {
                    Ok(files) => files,
                    // This provider/indexer is rate-limited right now — try
                    // the next provider or stream rather than abandoning the
                    // whole walk, since it may come from an entirely
                    // different, non-limited source.
                    Err(WalkDeferred) => {
                        any_deferred = true;
                        stream_deferred = true;
                        continue;
                    }
                };

                let is_cached = cached_files.is_some();
                if !is_cached && !attempt_unknown {
                    any_passed_size = true;
                    continue;
                }

                if let Some(files) = &cached_files
                    && !passes_bitrate_filter(files, max_size_bytes, min_size_bytes)
                {
                    continue;
                }
                any_passed_size = true;

                let stores = stores_for_attempt(provider, cached_files);

                match attempt_download(
                    id,
                    queue,
                    stream,
                    stores,
                    Some(profile_name.as_str()),
                    start_time,
                    hierarchy,
                    Some(bitrate_limits),
                )
                .await
                {
                    DownloadAttemptOutcome::Failed => {
                        attempted.insert(key);
                    }
                    DownloadAttemptOutcome::Deferred => {
                        any_deferred = true;
                        stream_deferred = true;
                    }
                    // No verdict either, so skipped the same way — but
                    // tracked apart, since requeueing can't restore a lost
                    // handle and only a re-scrape can.
                    DownloadAttemptOutcome::HandleLost => {
                        any_handle_lost = true;
                        stream_deferred = true;
                    }
                    DownloadAttemptOutcome::Succeeded {
                        plugin_name,
                        provider,
                    } => {
                        done_profiles.insert(profile_name.clone());
                        any_success = true;
                        last_plugin_name = Some(plugin_name);
                        last_provider = provider;
                        profile_done = true;
                        continue 'streams;
                    }
                    DownloadAttemptOutcome::TerminalHandled => {
                        done_profiles.insert(profile_name.clone());
                        any_success = true;
                        profile_done = true;
                        continue 'streams;
                    }
                    DownloadAttemptOutcome::Progressed => {
                        // Season/Show made progress but isn't fully done —
                        // keep going with the next candidate stream instead
                        // of stopping, so this pass can fill every episode a
                        // good release exists for right now.
                        any_success = true;
                        continue 'streams;
                    }
                }
            }

            // A stream that only ever hit deferrals taught us nothing —
            // skip the blacklist so it gets a fair try again once whatever
            // paused it clears, exactly as the old whole-walk deferral did.
            if stream_deferred {
                continue;
            }

            // Every configured (plugin, provider) combination was either not
            // cached or failed outright — this release doesn't work.
            // Blacklist it permanently: `clear_blacklisted_streams` wipes
            // non-permanent entries at the start of the item's very next
            // scrape (its normal job is letting a fresh scrape re-evaluate
            // previously-rejected streams), which runs constantly on the
            // retry cycle — a temporary entry here would be undone before it
            // ever stopped this stream from being re-selected, defeating the
            // point of blacklisting it at all.
            if let Err(err) = repo::blacklist_stream_permanent_by_hash(
                id,
                &stream.info_hash,
                repo::blacklist::reason::NO_USABLE_PROVIDER,
            )
            .await
            {
                tracing::warn!(
                    id,
                    info_hash = %stream.info_hash,
                    title = %item.title,
                    %err,
                    "download: could not blacklist an unusable stream, it may be reselected next cycle"
                );
            }
        }
    }

    if !any_success && any_deferred {
        // At least one candidate was only ever rate-limited, never actually
        // judged — requeue the whole job on the shared rate-limit ladder,
        // same as a whole-walk deferral used to, rather than recording this
        // as a real failure against the item.
        tracing::debug!(
            id,
            title = %item.title,
            candidates = streams.len(),
            attempts = attempted.len(),
            "download: every remaining candidate was rate-limited; requeueing rather than judging"
        );
        return DownloadWalkOutcome::Deferred;
    }

    if !any_success && any_handle_lost {
        tracing::debug!(
            id,
            title = %item.title,
            candidates = streams.len(),
            attempts = attempted.len(),
            "download: nothing worked and some candidates have no fetch handle left; re-scraping rather than judging"
        );
        return DownloadWalkOutcome::NeedsRescrape;
    }

    if !any_success {
        let error =
            download_failure_reason(matched_any_profile, any_passed_size, !attempted.is_empty());
        tracing::debug!(
            id,
            title = %item.title,
            candidates = streams.len(),
            attempts = attempted.len(),
            matched_any_profile,
            any_passed_size,
            reason = error,
            "download: no candidate worked"
        );
        record_download_failure(id).await;
        queue
            .notify(RivenEvent::MediaItemDownloadError {
                id,
                title: item.title.clone(),
                item_type: item.item_type,
                error: error.into(),
                tmdb_id: item.tmdb_id.clone(),
                tvdb_id: notification_tvdb_id(item, hierarchy),
            })
            .await;
        return DownloadWalkOutcome::Finished;
    }

    // Season/Show persists already emit their own Success/PartialSuccess events
    // and library-state updates per profile (see persist_season/persist_show);
    // the notify+finalize below is the Movie/Episode-only completion path.
    if matches!(item.item_type, MediaItemType::Season | MediaItemType::Show) {
        return DownloadWalkOutcome::Finished;
    }

    if !profiles
        .iter()
        .all(|(name, _)| done_profiles.contains(name.as_str()))
    {
        tracing::debug!(
            id,
            title = %item.title,
            satisfied_profiles = done_profiles.len(),
            total_profiles = profiles.len(),
            "download: downloaded something, but not every quality profile is satisfied yet"
        );
        queue
            .notify(RivenEvent::MediaItemDownloadPartialSuccess { id })
            .await;
    }

    finalize_download_success(
        id,
        item,
        queue,
        start_time,
        last_provider,
        last_plugin_name,
        hierarchy,
    )
    .await;
    DownloadWalkOutcome::Finished
}

fn stores_for_attempt(
    provider: &Option<String>,
    cached_files: Option<Vec<CacheCheckFile>>,
) -> Vec<CachedStoreEntry> {
    cached_files
        .map(|files| {
            vec![CachedStoreEntry {
                store: provider.clone().unwrap_or_default(),
                files,
            }]
        })
        .unwrap_or_default()
}

fn passes_bitrate_filter(
    files: &[CacheCheckFile],
    max_size_bytes: Option<u64>,
    min_size_bytes: Option<u64>,
) -> bool {
    if max_size_bytes.is_none() && min_size_bytes.is_none() {
        return true;
    }
    if files.is_empty() {
        return true;
    }
    let total: u64 = files.iter().filter_map(|f| f.size).sum();
    passes_size_bounds(total, max_size_bytes, min_size_bytes)
}

fn download_failure_reason(
    matched_profile: bool,
    passed_size_limits: bool,
    tried_any_candidate: bool,
) -> &'static str {
    if !matched_profile {
        "no scraped releases matched active quality profile rules"
    } else if !passed_size_limits {
        "no candidate releases matched configured size/bitrate limits"
    } else if !tried_any_candidate {
        "no candidate releases were available or cached on configured providers"
    } else {
        "no usable release found after trying available candidates"
    }
}

fn passes_size_bounds(size: u64, max_size_bytes: Option<u64>, min_size_bytes: Option<u64>) -> bool {
    if max_size_bytes.is_some_and(|m| size > m) {
        return false;
    }
    if min_size_bytes.is_some_and(|m| size < m) {
        return false;
    }
    true
}

async fn profile_satisfied_mid_walk(id: i64, item_type: MediaItemType, profile: &str) -> bool {
    match item_type {
        MediaItemType::Season => fetch_done_profiles(id, item_type)
            .await
            .iter()
            .any(|p| p == profile),
        MediaItemType::Show => {
            let Ok(seasons) = repo::list_seasons_excluding_specials(id).await else {
                return false;
            };
            let season_ids: Vec<i64> = seasons.iter().map(|s| s.id).collect();
            let (Ok(episodes), Ok(have)) = (
                repo::list_episodes_for_seasons(&season_ids).await,
                repo::get_episode_ids_with_profile_for_show(id, profile).await,
            ) else {
                return false;
            };
            let mut episodes = episodes.values().flatten().peekable();
            episodes.peek().is_some() && episodes.all(|ep| have.contains(&ep.id))
        }
        _ => false,
    }
}

async fn fetch_done_profiles(id: i64, item_type: MediaItemType) -> Vec<String> {
    let result = if item_type == MediaItemType::Season {
        repo::get_downloaded_profile_names_for_season(id).await
    } else {
        repo::get_downloaded_profile_names(id).await
    };
    result.unwrap_or_default()
}

#[cfg(test)]
mod download_methods_tests {
    use super::DownloadMethods;

    fn plugins(list: &[(&str, Option<usize>)]) -> Vec<(String, Option<usize>)> {
        list.iter().map(|(n, p)| (n.to_string(), *p)).collect()
    }

    #[test]
    fn a_debrid_downloader_with_no_stores_fetches_no_torrents() {
        let m =
            DownloadMethods::from_plugins(&plugins(&[("stremthru", Some(0)), ("usenet", Some(1))]));
        assert!(!m.can_fetch("c5933e80dcd75a1234"));
        assert!(m.can_fetch("nzb-c21f5b5add"));
    }

    #[test]
    fn a_debrid_store_makes_torrents_fetchable() {
        let m = DownloadMethods::from_plugins(&plugins(&[("stremthru", Some(2))]));
        assert!(m.can_fetch("c5933e80dcd75a1234"));
    }

    #[test]
    fn usenet_without_an_nntp_provider_fetches_no_nzbs() {
        let m = DownloadMethods::from_plugins(&plugins(&[("usenet", Some(0))]));
        assert!(!m.can_fetch("nzb-c21f5b5add"));
        assert!(!m.can_fetch("c5933e80dcd75a1234"));
    }

    #[test]
    fn a_downloader_that_lists_no_providers_is_assumed_to_fetch_anything() {
        let m = DownloadMethods::from_plugins(&plugins(&[("other", None)]));
        assert!(m.can_fetch("c5933e80dcd75a1234"));
        assert!(m.can_fetch("nzb-c21f5b5add"));
    }

    #[test]
    fn no_downloaders_fetch_nothing() {
        let m = DownloadMethods::from_plugins(&[]);
        assert!(!m.can_fetch("c5933e80dcd75a1234"));
        assert!(!m.can_fetch("nzb-c21f5b5add"));
    }
}

#[cfg(test)]
mod size_bounds_tests {
    use super::*;

    fn stream(size: Option<i64>) -> Stream {
        Stream {
            id: 1,
            info_hash: "abc".into(),
            parsed_data: None,
            rank: None,
            file_size_bytes: size,
            magnet: String::new(),
            created_at: chrono::Utc::now(),
            updated_at: None,
        }
    }

    const GB: i64 = 1_000_000_000;

    #[test]
    fn an_oversized_pack_does_not_fit_an_episode_limit() {
        assert!(!fits_size_bounds(
            &stream(Some(50 * GB)),
            Some(4 * GB as u64),
            None
        ));
    }

    #[test]
    fn a_release_inside_the_limits_fits() {
        assert!(fits_size_bounds(
            &stream(Some(2 * GB)),
            Some(4 * GB as u64),
            None
        ));
    }

    #[test]
    fn an_undersized_release_does_not_fit_a_minimum() {
        assert!(!fits_size_bounds(
            &stream(Some(GB / 10)),
            None,
            Some(GB as u64)
        ));
    }

    #[test]
    fn a_release_of_unknown_size_always_fits() {
        assert!(fits_size_bounds(&stream(None), Some(1), Some(u64::MAX)));
    }
}

#[cfg(test)]
mod failure_reason_tests {
    use super::download_failure_reason;

    #[test]
    fn reports_profile_mismatch_when_nothing_ranked() {
        let msg = download_failure_reason(false, false, false);
        assert!(msg.contains("quality profile"));
        assert!(!msg.to_ascii_lowercase().contains("torrent"));
    }

    #[test]
    fn reports_size_limit_rejection_when_all_excluded_by_bitrate() {
        let msg = download_failure_reason(true, false, false);
        assert!(msg.contains("size/bitrate"));
        assert!(!msg.to_ascii_lowercase().contains("torrent"));
    }

    #[test]
    fn reports_unavailable_when_none_available_on_providers() {
        let msg = download_failure_reason(true, true, false);
        assert!(msg.contains("available or cached"));
        assert!(!msg.to_ascii_lowercase().contains("torrent"));
    }

    #[test]
    fn reports_provider_agnostic_failure_when_candidates_were_tried() {
        let msg = download_failure_reason(true, true, true);
        assert_eq!(
            msg,
            "no usable release found after trying available candidates"
        );
        assert!(!msg.to_ascii_lowercase().contains("torrent"));
    }
}
