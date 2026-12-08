//! Quality upgrades: looking again, for items already downloaded, for a release
//! at or above the resolution their ranking profile wants.
//!
//! A profile names a cutoff (`ranking_profiles.upgrade_cutoff`). Once an hour a
//! few recently released, completed movies and episodes whose file for that
//! profile is below it are scraped again ([`ScrapeJob::upgrade`]). If the
//! results hold a release at or above the cutoff — and better than what the
//! item has — it is handed to the same "download this release for this profile"
//! path a manual pick uses. That writes to the same path as the current file, so
//! the file is replaced only once the new download has succeeded; a failed
//! upgrade leaves the old one in place.

use riven_db::entities::Stream;
use riven_db::repo::{self, resolution_rank};

use crate::JobQueue;
use crate::application::process_media_item::scrape_job_for;
use crate::{RankStreamsJob, ScrapeJob};

/// Items searched per pass. With a pass an hour this keeps the extra indexer
/// traffic small however many items qualify.
const BATCH: usize = 5;

/// The release to upgrade to: the best-ranked one (streams arrive best first) at
/// or above `cutoff` and strictly above the file's current resolution, that
/// isn't the release the file already came from. `None` when the cutoff or the
/// current resolution isn't a known resolution — an unknown file is left alone.
pub fn choose_upgrade<'a>(
    streams: &'a [Stream],
    current_resolution: Option<&str>,
    current_stream_id: Option<i64>,
    cutoff: &str,
) -> Option<&'a Stream> {
    let want = resolution_rank(cutoff)?;
    let have = current_resolution.and_then(resolution_rank)?;
    streams.iter().find(|stream| {
        Some(stream.id) != current_stream_id
            && stream_resolution(stream).is_some_and(|r| r >= want && r > have)
    })
}

fn stream_resolution(stream: &Stream) -> Option<i32> {
    stream
        .parsed_data
        .as_ref()?
        .get("resolution")?
        .as_str()
        .and_then(resolution_rank)
}

/// One hourly pass: start an upgrade search for the items that are due.
pub async fn run_pass(queue: &JobQueue) {
    let candidates = match repo::upgrade_candidates(BATCH).await {
        Ok(candidates) => candidates,
        Err(error) => {
            tracing::warn!(%error, "upgrade: could not look for items to upgrade");
            return;
        }
    };
    if candidates.is_empty() {
        return;
    }
    tracing::info!(
        items = candidates.len(),
        "upgrade: searching for better releases"
    );

    for candidate in candidates {
        let id = candidate.media_item_id;
        // Marked first, so an item that can't be searched isn't picked again next pass.
        if let Err(error) = repo::mark_upgrade_checked(id).await {
            tracing::warn!(id, %error, "upgrade: could not note the check");
        }
        let Ok(Some(item)) = repo::get_media_item(id).await else {
            continue;
        };
        let Some(job) = scrape_job_for(&item).await else {
            continue;
        };
        tracing::debug!(
            id,
            title = %item.title,
            profile = %candidate.profile_name,
            current = candidate.current_resolution.as_deref().unwrap_or("-"),
            cutoff = %candidate.cutoff,
            "upgrade: searching"
        );
        queue
            .push_scrape(ScrapeJob {
                upgrade: true,
                ..job
            })
            .await;
    }
}

/// After an upgrade search has stored its results: pick a release that raises the
/// item's file towards the cutoff and download it, or do nothing.
pub async fn choose_and_download(id: i64, queue: &JobQueue) {
    let target = match repo::item_upgrade_target(id).await {
        Ok(Some(target)) => target,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(id, %error, "upgrade: could not read the item's current file");
            return;
        }
    };
    let ranks = queue.resolution_ranks.read().await.clone();
    let streams = match repo::get_non_blacklisted_streams(id, &ranks).await {
        Ok(streams) => streams,
        Err(error) => {
            tracing::warn!(id, %error, "upgrade: could not list the item's releases");
            return;
        }
    };
    let Some(stream) = choose_upgrade(
        &streams,
        target.current_resolution.as_deref(),
        target.current_stream_id,
        &target.cutoff,
    ) else {
        tracing::debug!(
            id,
            profile = %target.profile_name,
            cutoff = %target.cutoff,
            "upgrade: no better release yet"
        );
        return;
    };

    tracing::info!(
        id,
        profile = %target.profile_name,
        from = target.current_resolution.as_deref().unwrap_or("-"),
        cutoff = %target.cutoff,
        release = %stream.info_hash,
        "upgrade: downloading a better release"
    );
    queue
        .push_rank_streams(RankStreamsJob {
            id,
            preferred_info_hash: Some(stream.info_hash.clone()),
            preferred_profile_name: Some(target.profile_name),
        })
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn stream(id: i64, resolution: &str) -> Stream {
        Stream {
            id,
            info_hash: format!("hash{id}"),
            parsed_data: Some(serde_json::json!({ "resolution": resolution })),
            rank: None,
            file_size_bytes: None,
            magnet: String::new(),
            created_at: Utc::now(),
            updated_at: None,
        }
    }

    #[test]
    fn picks_the_first_release_that_reaches_the_cutoff() {
        // Best first, as the query returns them.
        let streams = [stream(1, "720p"), stream(2, "1080p"), stream(3, "2160p")];
        let pick = choose_upgrade(&streams, Some("720p"), Some(9), "1080p").unwrap();
        assert_eq!(pick.id, 2);
    }

    #[test]
    fn never_picks_the_release_the_file_came_from() {
        let streams = [stream(1, "1080p"), stream(2, "1080p")];
        let pick = choose_upgrade(&streams, Some("720p"), Some(1), "1080p").unwrap();
        assert_eq!(pick.id, 2);
    }

    #[test]
    fn a_release_must_beat_the_current_file_not_just_meet_the_cutoff() {
        // Cutoff 720p, file is 1080p-below-nothing: already above, nothing to do.
        let streams = [stream(1, "1080p")];
        assert!(choose_upgrade(&streams, Some("1080p"), None, "720p").is_none());
        // Same resolution as the file is not an upgrade.
        assert!(choose_upgrade(&streams, Some("1080p"), None, "1080p").is_none());
    }

    #[test]
    fn nothing_is_picked_when_the_file_or_cutoff_is_unknown() {
        let streams = [stream(1, "2160p")];
        assert!(choose_upgrade(&streams, None, None, "1080p").is_none());
        assert!(choose_upgrade(&streams, Some("unknown"), None, "1080p").is_none());
        assert!(choose_upgrade(&streams, Some("720p"), None, "best").is_none());
    }

    #[test]
    fn releases_below_the_cutoff_or_of_unknown_resolution_are_skipped() {
        let streams = [stream(1, "480p"), stream(2, "unknown"), stream(3, "1080p")];
        assert_eq!(
            choose_upgrade(&streams, Some("480p"), None, "1080p")
                .unwrap()
                .id,
            3
        );
        assert!(choose_upgrade(&streams[..2], Some("480p"), None, "720p").is_none());
    }
}
