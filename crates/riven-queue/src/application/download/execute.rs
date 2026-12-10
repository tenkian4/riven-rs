use std::time::Instant;

use riven_core::events::{HookResponse, RivenEvent};
use riven_core::types::{CachedStoreEntry, DownloadResult, MediaItemType};
use riven_db::entities::Stream;
use riven_db::repo;

use super::helpers::{stream_raw_title, stream_resolution};
use super::persist::{
    SeasonPersistOutcome, persist_episode, persist_movie, persist_season, persist_show,
};
use crate::JobQueue;
use crate::context::DownloadHierarchyContext;

pub enum DownloadAttemptOutcome {
    Failed,
    Succeeded {
        plugin_name: String,
        provider: Option<String>,
    },
    /// Season/Show only: this stream filled in at least one still-missing
    /// episode, but the item isn't fully complete yet — unlike
    /// `TerminalHandled`, the caller should keep trying further candidates
    /// for the same profile instead of stopping, so a single download pass
    /// can fill every episode a good release exists for rather than one per
    /// retry cycle (which, for an item with a large `failed_attempts`
    /// count, can be a day apart under the escalating backoff).
    Progressed,
    TerminalHandled,
    /// No plugin could say anything about the release: one was rate-limited,
    /// or could not judge it at all (a provider at its own connection
    /// limit). This is a fact about *now*, not about
    /// the stream, and the two must never be conflated: recording it as
    /// `Failed` counts toward `failed_attempts` and — once every provider
    /// "fails" — permanently blacklists a release nobody actually looked at.
    /// The caller leaves this candidate un-blacklisted and, if nothing else
    /// in the walk works out, requeues the whole job.
    Deferred,
    /// The plugin that could fetch the release has no handle left for it (an
    /// NZB whose URL expired). No verdict, so — like `Deferred` — never
    /// blacklisted; but requeueing the same download would find the same
    /// missing handle forever. If nothing else in the walk works out, the
    /// caller re-scrapes the item, which writes the handle back.
    HandleLost,
}

/// What a dispatch that produced no download says about the *stream*.
#[derive(Debug, PartialEq, Eq)]
enum Judgement {
    /// Nobody looked: a plugin was rate-limited, or could not judge the
    /// release at all. The caller must not record this against the stream —
    /// the walk permanently blacklists anything it considers judged and
    /// failed, so judging here is how a release nobody asked about gets
    /// ruled out for good.
    Deferred,
    /// The release can't be asked about until a scrape restores its handle.
    /// Not judged either, for the same reason as `Deferred`.
    HandleLost,
    /// Every plugin that looked said it cannot provide the release.
    Failed,
}

/// Deferral outranks every no-result verdict: with a rate-limited or undecided
/// plugin in the mix, "unavailable" from the others is at best a partial
/// answer. Only an actual accepted download supersedes it. A lost handle
/// outranks "unavailable" for the same reason — the plugin able to fetch the
/// release never got to — but yields to deferral, since a requeue may well
/// find the release fetchable without the cost of a re-scrape.
fn judges_the_release(
    saw_rate_limited: bool,
    saw_undecidable: bool,
    saw_handle_lost: bool,
) -> Judgement {
    if saw_rate_limited || saw_undecidable {
        Judgement::Deferred
    } else if saw_handle_lost {
        Judgement::HandleLost
    } else {
        Judgement::Failed
    }
}

/// Whether an "unavailable" verdict is worth a second offer with the cached
/// store entries cleared. That second pass exists for debrid stores, whose
/// cached availability can be stale; a usenet release has no such cache, and
/// its plugin has already verified the release against the providers and
/// blacklisted it, so offering it again only repeats the NZB fetch and the
/// verification and gets the same answer.
fn should_reoffer_after_unavailable(info_hash: &str) -> bool {
    !riven_core::nzb::is_nzb_info_hash(info_hash)
}

pub async fn attempt_download(
    id: i64,
    queue: &JobQueue,
    stream: &Stream,
    stores: Vec<CachedStoreEntry>,
    profile: Option<&str>,
    start_time: Instant,
    hierarchy: Option<&DownloadHierarchyContext>,
    bitrate: Option<riven_core::downloader::BitrateLimits>,
) -> DownloadAttemptOutcome {
    let info_hash = &stream.info_hash;
    let stream_id = Some(stream.id);
    let resolution = stream_resolution(stream).to_owned();
    let resolution_ref: Option<&str> = Some(resolution.as_str());
    let raw_title = stream_raw_title(stream);

    tracing::debug!(
        id,
        info_hash,
        raw_title,
        resolution,
        profile,
        "download: offering this release to the download plugins"
    );

    let event = RivenEvent::MediaItemDownloadRequested {
        id,
        info_hash: info_hash.clone(),
        magnet: stream.magnet.clone(),
        cached_stores: stores.clone(),
    };

    #[derive(Default)]
    struct DispatchVerdict {
        result: Option<Box<DownloadResult>>,
        saw_unavailable: bool,
        saw_rate_limited: bool,
        /// A plugin could not judge the release at all (no fetch handle left,
        /// provider at its own connection limit). Grouped with
        /// `saw_rate_limited` by the caller: both mean "nobody looked".
        saw_undecidable: bool,
        /// A plugin has no handle left to fetch the release with.
        saw_handle_lost: bool,
    }

    async fn dispatch_once(
        queue: &JobQueue,
        event: &RivenEvent,
        info_hash: &str,
        raw_title: &str,
    ) -> DispatchVerdict {
        let results = queue.registry.dispatch(event).await;
        let mut verdict = DispatchVerdict::default();
        for (plugin_name, result) in results {
            match result {
                Ok(HookResponse::Download(download)) => {
                    tracing::debug!(
                        plugin = plugin_name,
                        info_hash,
                        raw_title,
                        files = download.files.len(),
                        "download: plugin accepted the release and returned its file list"
                    );
                    verdict.result = Some(download);
                    break;
                }
                Ok(HookResponse::DownloadStreamUnavailable) => {
                    verdict.saw_unavailable = true;
                    tracing::debug!(
                        plugin = plugin_name,
                        info_hash,
                        raw_title,
                        "download: plugin reported this release as available earlier but can no longer provide it"
                    );
                }
                Ok(HookResponse::DownloadHandleLost) => {
                    verdict.saw_handle_lost = true;
                    tracing::debug!(
                        plugin = plugin_name,
                        info_hash,
                        raw_title,
                        "download: plugin has no handle left to fetch this release; it needs a fresh scrape, not a blacklist"
                    );
                }
                Ok(HookResponse::DownloadCandidateUndecidable) => {
                    verdict.saw_undecidable = true;
                    tracing::debug!(
                        plugin = plugin_name,
                        info_hash,
                        raw_title,
                        "download: plugin could not judge this release; the candidate will be deferred rather than blacklisted"
                    );
                }
                Ok(_) => {}
                // A rate-limited plugin said nothing about the release — it
                // never got as far as looking. Kept apart from real errors so
                // the caller defers the job instead of letting the walk fall
                // through to "no provider could fetch it", which blacklists.
                Err(ref error) if error.is::<riven_core::http::RateLimitedError>() => {
                    verdict.saw_rate_limited = true;
                    tracing::debug!(
                        plugin = plugin_name,
                        info_hash,
                        raw_title,
                        "download: plugin is rate-limited; the job will requeue rather than judge this release"
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        plugin = plugin_name,
                        info_hash,
                        raw_title,
                        error = %error,
                        "download: plugin errored on this release; moving on to the next provider or stream"
                    );
                }
            }
        }
        verdict
    }

    let mut verdict = dispatch_once(queue, &event, info_hash, raw_title).await;

    // The plugin dropped its stale availability entries when it answered
    // "unavailable", so a second offer re-checks the stores from scratch.
    if verdict.result.is_none()
        && verdict.saw_unavailable
        && should_reoffer_after_unavailable(info_hash)
        && !verdict.saw_rate_limited
        && !verdict.saw_undecidable
        && !verdict.saw_handle_lost
    {
        tracing::debug!(
            id,
            info_hash,
            raw_title,
            "download: availability entry was stale, offering the release again"
        );
        let retry_event = RivenEvent::MediaItemDownloadRequested {
            id,
            info_hash: info_hash.clone(),
            magnet: stream.magnet.clone(),
            cached_stores: Vec::new(),
        };
        verdict = dispatch_once(queue, &retry_event, info_hash, raw_title).await;
    }

    if verdict.result.is_none() {
        match judges_the_release(
            verdict.saw_rate_limited,
            verdict.saw_undecidable,
            verdict.saw_handle_lost,
        ) {
            Judgement::Deferred => return DownloadAttemptOutcome::Deferred,
            Judgement::HandleLost => return DownloadAttemptOutcome::HandleLost,
            Judgement::Failed => {}
        }
    }

    let Some(download) = verdict.result else {
        tracing::debug!(
            id,
            info_hash,
            raw_title,
            "download: no download plugin could provide this release"
        );
        return DownloadAttemptOutcome::Failed;
    };
    let download = *download;

    let fresh_item = match repo::get_media_item(id).await {
        Ok(Some(fresh)) => fresh,
        Ok(None) => {
            tracing::debug!(
                id,
                info_hash,
                raw_title,
                "download: item was deleted while the download was being set up; discarding it"
            );
            return DownloadAttemptOutcome::Failed;
        }
        Err(error) => {
            tracing::error!(
                id,
                info_hash,
                raw_title,
                %error,
                "download: could not re-read the item from the database before saving the files; discarding this download"
            );
            return DownloadAttemptOutcome::Failed;
        }
    };
    let item = &fresh_item;

    match item.item_type {
        MediaItemType::Movie => {
            if persist_movie(
                item,
                &download,
                info_hash,
                queue,
                stream_id,
                resolution_ref,
                profile,
                bitrate,
            )
            .await
            {
                tracing::debug!(
                    id,
                    info_hash,
                    raw_title,
                    "download: movie files saved and linked to the item"
                );
                DownloadAttemptOutcome::Succeeded {
                    plugin_name: download.plugin_name,
                    provider: download.provider,
                }
            } else {
                tracing::debug!(
                    id,
                    info_hash,
                    raw_title,
                    "download: release rejected, its files did not match this movie (wrong title, no video file, or size outside the limits)"
                );
                DownloadAttemptOutcome::Failed
            }
        }
        MediaItemType::Episode => {
            if persist_episode(
                item,
                &download,
                info_hash,
                queue,
                hierarchy.expect("episode downloads require hierarchy context"),
                stream_id,
                raw_title,
                resolution_ref,
                profile,
                bitrate,
            )
            .await
            {
                tracing::debug!(
                    id,
                    info_hash,
                    raw_title,
                    "download: episode files saved and linked to the item"
                );
                DownloadAttemptOutcome::Succeeded {
                    plugin_name: download.plugin_name,
                    provider: download.provider,
                }
            } else {
                tracing::debug!(
                    id,
                    info_hash,
                    raw_title,
                    "download: release rejected, its files did not match this episode (wrong episode, no video file, or size outside the limits)"
                );
                DownloadAttemptOutcome::Failed
            }
        }
        MediaItemType::Season => {
            match persist_season(
                item,
                download,
                info_hash,
                queue,
                hierarchy.expect("season downloads require hierarchy context"),
                start_time,
                stream_id,
                raw_title,
                profile,
            )
            .await
            {
                SeasonPersistOutcome::Complete => {
                    tracing::debug!(
                        id,
                        info_hash,
                        raw_title,
                        "download: season pack processed, season fully complete"
                    );
                    DownloadAttemptOutcome::TerminalHandled
                }
                SeasonPersistOutcome::Partial => {
                    tracing::debug!(
                        id,
                        info_hash,
                        raw_title,
                        "download: season pack processed, matching episodes saved (season still incomplete)"
                    );
                    DownloadAttemptOutcome::Progressed
                }
                SeasonPersistOutcome::Failed => {
                    tracing::debug!(
                        id,
                        info_hash,
                        raw_title,
                        "download: season pack rejected, none of its files matched the episodes of this season"
                    );
                    DownloadAttemptOutcome::Failed
                }
            }
        }
        MediaItemType::Show => {
            match persist_show(
                item,
                download,
                info_hash,
                queue,
                hierarchy.expect("show downloads require hierarchy context"),
                start_time,
                stream_id,
                profile,
            )
            .await
            {
                SeasonPersistOutcome::Complete => {
                    tracing::debug!(
                        id,
                        info_hash,
                        raw_title,
                        "download: show pack processed, show fully complete"
                    );
                    DownloadAttemptOutcome::TerminalHandled
                }
                SeasonPersistOutcome::Partial => {
                    tracing::debug!(
                        id,
                        info_hash,
                        raw_title,
                        "download: show pack processed, matching episodes saved (show still incomplete)"
                    );
                    DownloadAttemptOutcome::Progressed
                }
                SeasonPersistOutcome::Failed => {
                    tracing::debug!(
                        id,
                        info_hash,
                        raw_title,
                        "download: show pack rejected, none of its files matched the episodes of this show"
                    );
                    DownloadAttemptOutcome::Failed
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Judgement, judges_the_release, should_reoffer_after_unavailable};

    /// The walk blacklists a stream permanently once an attempt comes back
    /// `Failed`, so "no plugin could judge this release" must never land
    /// there. It did once: NZB fetch URLs live in a cache that expires a week
    /// after the scrape, and a cache miss was reported as unavailability —
    /// which burned every good release for an item whose streams had simply
    /// been sitting around longer than that.
    #[test]
    fn a_release_nobody_judged_is_deferred_not_failed() {
        assert_eq!(judges_the_release(false, true, false), Judgement::Deferred);
        assert_eq!(judges_the_release(true, false, false), Judgement::Deferred);
        assert_eq!(judges_the_release(true, true, false), Judgement::Deferred);
        // Every plugin looked and none could provide it: a real verdict.
        assert_eq!(judges_the_release(false, false, false), Judgement::Failed);
    }

    /// Deferring a release with no handle left only re-finds the missing
    /// handle on every requeue — an item whose NZB URLs all expired looped on
    /// the rate-limit ladder indefinitely and was never re-scraped. It needs
    /// its own outcome, still never `Failed`.
    #[test]
    fn a_release_with_no_handle_left_needs_a_rescrape_not_a_verdict() {
        assert_eq!(
            judges_the_release(false, false, true),
            Judgement::HandleLost
        );
        // A busy plugin in the mix may still fetch it on a plain requeue,
        // which is cheaper than re-scraping.
        assert_eq!(judges_the_release(true, false, true), Judgement::Deferred);
        assert_eq!(judges_the_release(false, true, true), Judgement::Deferred);
    }

    #[test]
    fn usenet_releases_are_not_offered_a_second_time() {
        let nzb = riven_core::nzb::nzb_info_hash("https://indexer.example/getnzb/abc.nzb");
        assert!(!should_reoffer_after_unavailable(&nzb));
    }

    #[test]
    fn debrid_hashes_still_get_a_second_offer() {
        assert!(should_reoffer_after_unavailable(
            "0123456789abcdef0123456789abcdef01234567"
        ));
    }
}
