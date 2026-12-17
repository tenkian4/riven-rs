//! On-demand per-item health check across all attached `media` filesystem
//! entries (Usenet NNTP segment/header probes and Debrid HTTP/link verification).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use futures::stream::{self, StreamExt};
use reqwest::header::{ACCEPT_ENCODING, RANGE};
use riven_core::events::{HookResponse, RivenEvent};
use riven_core::plugin::PluginRegistry;
use riven_db::entities::{FileSystemEntry, MediaItem};
use riven_db::repo;
use riven_usenet::UsenetStreamer;
use tokio::sync::Semaphore;

use crate::usenet_health::{UsenetScanStats, rescan_file_detailed, usenet_target};

/// Ceiling on files checked in one GraphQL call so a show with hundreds of
/// episodes cannot push the HTTP request into reverse-proxy timeouts.
pub const MAX_FILES_PER_CHECK: usize = 100;

const USENET_CONCURRENCY: usize = 4;
const DEBRID_CONCURRENCY: usize = 8;
const USENET_PROBE_TIMEOUT: Duration = Duration::from_secs(25);
const DEBRID_PROBE_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemHealthStatus {
    Healthy,
    Refreshed,
    Unhealthy,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemHealthKind {
    Usenet,
    Debrid,
    Local,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileHealthResultData {
    pub entry_id: i64,
    pub media_item_id: i64,
    pub filename: String,
    pub item_label: Option<String>,
    pub provider: Option<String>,
    pub kind: ItemHealthKind,
    pub status: ItemHealthStatus,
    pub detail: String,
    pub total_segments: Option<i32>,
    pub sampled_segments: Option<i32>,
    pub missing_segments: Option<i32>,
    pub missing_pct: Option<f64>,
    pub http_status: Option<i32>,
    pub stream_refreshed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemHealthReportData {
    pub media_item_id: i64,
    pub overall_status: ItemHealthStatus,
    pub total_files: i32,
    pub checked_files: i32,
    pub healthy_count: i32,
    pub refreshed_count: i32,
    pub unhealthy_count: i32,
    pub unknown_count: i32,
    pub truncated: bool,
    pub files: Vec<FileHealthResultData>,
}

pub(crate) fn is_expired_stream_status(status: reqwest::StatusCode) -> bool {
    matches!(
        status,
        reqwest::StatusCode::UNAUTHORIZED
            | reqwest::StatusCode::FORBIDDEN
            | reqwest::StatusCode::NOT_FOUND
            | reqwest::StatusCode::GONE
    )
}

#[derive(Debug, Clone)]
enum HttpProbeError {
    HttpStatus(reqwest::StatusCode),
    Transport(&'static str),
}

impl HttpProbeError {
    fn http_code(&self) -> Option<i32> {
        match self {
            Self::HttpStatus(status) => Some(i32::from(status.as_u16())),
            Self::Transport(_) => None,
        }
    }

    fn summary(&self) -> String {
        match self {
            Self::HttpStatus(status) => format!("HTTP {}", status.as_u16()),
            Self::Transport(msg) => (*msg).to_string(),
        }
    }
}

fn display_filename(entry: &FileSystemEntry) -> String {
    if let Some(name) = entry
        .original_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return name.to_string();
    }
    Path::new(&entry.path)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&entry.path)
        .to_string()
}

fn format_episode_label(item: &MediaItem) -> Option<String> {
    match (item.season_number, item.episode_number) {
        (Some(season), Some(episode)) => {
            let code = format!("S{season:02}E{episode:02}");
            let title = item.title.trim();
            if title.is_empty() {
                Some(code)
            } else {
                Some(format!("{code} · {title}"))
            }
        }
        _ => {
            let title = item.title.trim();
            (!title.is_empty()).then(|| title.to_string())
        }
    }
}

fn classify_usenet_scan(stats: UsenetScanStats) -> (ItemHealthStatus, String) {
    match stats.status {
        "healthy" => (
            ItemHealthStatus::Healthy,
            format!(
                "NNTP check passed ({}/{} sampled segments present, video header OK)",
                stats
                    .sampled_segments
                    .saturating_sub(stats.missing_segments),
                stats.sampled_segments
            ),
        ),
        "unhealthy" => {
            let pct = if stats.sampled_segments > 0 {
                (stats.missing_segments as f64 / stats.sampled_segments as f64) * 100.0
            } else {
                0.0
            };
            (
                ItemHealthStatus::Unhealthy,
                format!(
                    "Missing NNTP data: {}/{} sampled segments missing ({pct:.1}%)",
                    stats.missing_segments, stats.sampled_segments
                ),
            )
        }
        "not_media" => (
            ItemHealthStatus::Unhealthy,
            "NNTP articles present, but the file header is not a valid video".to_string(),
        ),
        "not_ingested" => (
            ItemHealthStatus::Unhealthy,
            "Usenet NZB has no ingested segment map".to_string(),
        ),
        _ => (
            ItemHealthStatus::Unknown,
            format!(
                "Could not verify with NNTP provider ({}/{} segment probes errored)",
                stats.error_segments, stats.sampled_segments
            ),
        ),
    }
}

async fn probe_http_range(client: &reqwest::Client, url: &str) -> Result<u16, HttpProbeError> {
    let response = client
        .get(url)
        .header(RANGE, "bytes=0-0")
        .header(ACCEPT_ENCODING, "identity")
        .send()
        .await
        .map_err(|err| {
            if err.is_timeout() {
                HttpProbeError::Transport("connection timed out")
            } else if err.is_connect() {
                HttpProbeError::Transport("connection refused or unreachable")
            } else {
                HttpProbeError::Transport("request failed")
            }
        })?;

    let status = response.status();
    // Do not read a full body if an origin ignores Range and returns 200.
    drop(response);

    if status.is_success() {
        Ok(status.as_u16())
    } else {
        Err(HttpProbeError::HttpStatus(status))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DebridRefreshOutcome {
    Link {
        link: String,
        provider: Option<String>,
    },
    Dead,
    Unavailable,
}

async fn request_debrid_link(
    registry: &PluginRegistry,
    download_url: &str,
    provider: Option<&str>,
) -> DebridRefreshOutcome {
    let event = RivenEvent::MediaItemStreamLinkRequested {
        magnet: download_url.to_string(),
        info_hash: String::new(),
        provider: provider.map(str::to_string),
    };
    let results = registry.dispatch(&event).await;
    let mut saw_dead = false;
    for (_, result) in results {
        match result {
            Ok(HookResponse::StreamLink(sl)) => {
                return DebridRefreshOutcome::Link {
                    link: sl.link,
                    provider: sl.provider,
                };
            }
            Ok(HookResponse::StreamLinkDead) => {
                saw_dead = true;
            }
            Ok(_) | Err(_) => {}
        }
    }
    if saw_dead {
        DebridRefreshOutcome::Dead
    } else {
        DebridRefreshOutcome::Unavailable
    }
}

async fn probe_usenet_entry(
    entry: &FileSystemEntry,
    info_hash: &str,
    file_index: usize,
    item_label: Option<String>,
) -> FileHealthResultData {
    let filename = display_filename(entry);
    let provider = entry
        .provider
        .clone()
        .or_else(|| Some("usenet".to_string()));

    let Some(streamer) = UsenetStreamer::existing_shared() else {
        return FileHealthResultData {
            entry_id: entry.id,
            media_item_id: entry.media_item_id,
            filename,
            item_label,
            provider,
            kind: ItemHealthKind::Usenet,
            status: ItemHealthStatus::Unknown,
            detail: "Usenet streamer is not configured or not running".to_string(),
            total_segments: None,
            sampled_segments: None,
            missing_segments: None,
            missing_pct: None,
            http_status: None,
            stream_refreshed: false,
        };
    };

    let idx_i32 = i32::try_from(file_index).unwrap_or(0);
    let scan_result = tokio::time::timeout(
        USENET_PROBE_TIMEOUT,
        rescan_file_detailed(
            &streamer,
            info_hash,
            idx_i32,
            Some(entry.media_item_id),
            riven_usenet::DEFAULT_AVAILABILITY_SAMPLE_PERCENT,
        ),
    )
    .await;

    match scan_result {
        Err(_) => FileHealthResultData {
            entry_id: entry.id,
            media_item_id: entry.media_item_id,
            filename,
            item_label,
            provider,
            kind: ItemHealthKind::Usenet,
            status: ItemHealthStatus::Unknown,
            detail: "Usenet health scan timed out".to_string(),
            total_segments: None,
            sampled_segments: None,
            missing_segments: None,
            missing_pct: None,
            http_status: None,
            stream_refreshed: false,
        },
        Ok((stats, saved)) => {
            if let Err(err) = saved {
                tracing::warn!(
                    entry_id = entry.id,
                    info_hash,
                    file_index,
                    %err,
                    "item health: failed to persist usenet scan result"
                );
            }
            let (status, detail) = classify_usenet_scan(stats);
            let missing_pct = (stats.sampled_segments > 0)
                .then(|| (stats.missing_segments as f64 / stats.sampled_segments as f64) * 100.0);
            FileHealthResultData {
                entry_id: entry.id,
                media_item_id: entry.media_item_id,
                filename,
                item_label,
                provider,
                kind: ItemHealthKind::Usenet,
                status,
                detail,
                total_segments: Some(stats.total_segments),
                sampled_segments: Some(stats.sampled_segments),
                missing_segments: Some(stats.missing_segments),
                missing_pct,
                http_status: None,
                stream_refreshed: false,
            }
        }
    }
}

async fn probe_debrid_entry(
    entry: &FileSystemEntry,
    item_label: Option<String>,
    stream_client: &reqwest::Client,
    registry: &PluginRegistry,
) -> FileHealthResultData {
    let filename = display_filename(entry);
    let mut provider = entry.provider.clone();

    let cached_http_url = entry
        .stream_url
        .as_deref()
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"));

    let mut prev_err: Option<HttpProbeError> = None;
    if let Some(url) = cached_http_url {
        match probe_http_range(stream_client, url).await {
            Ok(code) => {
                return FileHealthResultData {
                    entry_id: entry.id,
                    media_item_id: entry.media_item_id,
                    filename,
                    item_label,
                    provider,
                    kind: ItemHealthKind::Debrid,
                    status: ItemHealthStatus::Healthy,
                    detail: format!("Debrid stream link is valid (HTTP {code})"),
                    total_segments: None,
                    sampled_segments: None,
                    missing_segments: None,
                    missing_pct: None,
                    http_status: Some(i32::from(code)),
                    stream_refreshed: false,
                };
            }
            Err(err) => {
                prev_err = Some(err);
            }
        }
    }

    let source_url = entry
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("usenet://"));

    let Some(download_url) = source_url else {
        let (status, detail) = match &prev_err {
            Some(HttpProbeError::HttpStatus(http_status))
                if is_expired_stream_status(*http_status) =>
            {
                (
                    ItemHealthStatus::Unhealthy,
                    format!(
                        "Stream link returned HTTP {} and no source URL is stored to refresh",
                        http_status.as_u16()
                    ),
                )
            }
            Some(err) => (
                ItemHealthStatus::Unknown,
                format!(
                    "Cached stream link could not be verified ({}); no source URL stored to refresh",
                    err.summary()
                ),
            ),
            None => (
                ItemHealthStatus::Unknown,
                "No source URL or stream URL recorded on this file".to_string(),
            ),
        };
        return FileHealthResultData {
            entry_id: entry.id,
            media_item_id: entry.media_item_id,
            filename,
            item_label,
            provider,
            kind: if prev_err.is_some() {
                ItemHealthKind::Debrid
            } else {
                ItemHealthKind::Unknown
            },
            status,
            detail,
            total_segments: None,
            sampled_segments: None,
            missing_segments: None,
            missing_pct: None,
            http_status: prev_err.as_ref().and_then(HttpProbeError::http_code),
            stream_refreshed: false,
        };
    };

    match request_debrid_link(registry, download_url, provider.as_deref()).await {
        DebridRefreshOutcome::Link {
            link,
            provider: new_provider,
        } => {
            if let Some(p) = new_provider {
                provider = Some(p);
            }
            if let Err(err) = riven_db::repo::update_stream_url(entry.id, &link).await {
                tracing::warn!(
                    entry_id = entry.id,
                    %err,
                    "item health: failed to persist refreshed stream url"
                );
            }
            match probe_http_range(stream_client, &link).await {
                Ok(code) => FileHealthResultData {
                    entry_id: entry.id,
                    media_item_id: entry.media_item_id,
                    filename,
                    item_label,
                    provider,
                    kind: ItemHealthKind::Debrid,
                    status: ItemHealthStatus::Refreshed,
                    detail: if prev_err.is_some() {
                        format!("Expired link refreshed via debrid and verified (HTTP {code})")
                    } else {
                        format!("Generated debrid link and verified playable (HTTP {code})")
                    },
                    total_segments: None,
                    sampled_segments: None,
                    missing_segments: None,
                    missing_pct: None,
                    http_status: Some(i32::from(code)),
                    stream_refreshed: true,
                },
                Err(HttpProbeError::HttpStatus(http_status))
                    if is_expired_stream_status(http_status) =>
                {
                    FileHealthResultData {
                        entry_id: entry.id,
                        media_item_id: entry.media_item_id,
                        filename,
                        item_label,
                        provider,
                        kind: ItemHealthKind::Debrid,
                        status: ItemHealthStatus::Unhealthy,
                        detail: format!(
                            "Debrid generated a link, but CDN returned HTTP {}",
                            http_status.as_u16()
                        ),
                        total_segments: None,
                        sampled_segments: None,
                        missing_segments: None,
                        missing_pct: None,
                        http_status: Some(i32::from(http_status.as_u16())),
                        stream_refreshed: true,
                    }
                }
                Err(err) => FileHealthResultData {
                    entry_id: entry.id,
                    media_item_id: entry.media_item_id,
                    filename,
                    item_label,
                    provider,
                    kind: ItemHealthKind::Debrid,
                    status: ItemHealthStatus::Unknown,
                    detail: format!(
                        "Debrid generated a link, but CDN check failed ({})",
                        err.summary()
                    ),
                    total_segments: None,
                    sampled_segments: None,
                    missing_segments: None,
                    missing_pct: None,
                    http_status: err.http_code(),
                    stream_refreshed: true,
                },
            }
        }
        DebridRefreshOutcome::Dead => FileHealthResultData {
            entry_id: entry.id,
            media_item_id: entry.media_item_id,
            filename,
            item_label,
            provider,
            kind: ItemHealthKind::Debrid,
            status: ItemHealthStatus::Unhealthy,
            detail: "Debrid provider reports this release or link is dead".to_string(),
            total_segments: None,
            sampled_segments: None,
            missing_segments: None,
            missing_pct: None,
            http_status: prev_err.as_ref().and_then(HttpProbeError::http_code),
            stream_refreshed: false,
        },
        DebridRefreshOutcome::Unavailable => FileHealthResultData {
            entry_id: entry.id,
            media_item_id: entry.media_item_id,
            filename,
            item_label,
            provider,
            kind: ItemHealthKind::Debrid,
            status: ItemHealthStatus::Unknown,
            detail: match &prev_err {
                Some(err) => format!(
                    "Cached link failed ({}); debrid provider unavailable or rate-limited",
                    err.summary()
                ),
                None => "Debrid provider did not return a link (unavailable or rate-limited)"
                    .to_string(),
            },
            total_segments: None,
            sampled_segments: None,
            missing_segments: None,
            missing_pct: None,
            http_status: prev_err.as_ref().and_then(HttpProbeError::http_code),
            stream_refreshed: false,
        },
    }
}

fn summarize_report(
    media_item_id: i64,
    total_files: usize,
    truncated: bool,
    files: Vec<FileHealthResultData>,
) -> ItemHealthReportData {
    let mut healthy_count = 0_i32;
    let mut refreshed_count = 0_i32;
    let mut unhealthy_count = 0_i32;
    let mut unknown_count = 0_i32;

    for file in &files {
        match file.status {
            ItemHealthStatus::Healthy => healthy_count += 1,
            ItemHealthStatus::Refreshed => refreshed_count += 1,
            ItemHealthStatus::Unhealthy => unhealthy_count += 1,
            ItemHealthStatus::Unknown => unknown_count += 1,
        }
    }

    let overall_status = if unhealthy_count > 0 {
        ItemHealthStatus::Unhealthy
    } else if unknown_count > 0 {
        ItemHealthStatus::Unknown
    } else if refreshed_count > 0 {
        ItemHealthStatus::Refreshed
    } else if healthy_count > 0 {
        ItemHealthStatus::Healthy
    } else {
        ItemHealthStatus::Unknown
    };

    ItemHealthReportData {
        media_item_id,
        overall_status,
        total_files: i32::try_from(total_files).unwrap_or(i32::MAX),
        checked_files: i32::try_from(files.len()).unwrap_or(i32::MAX),
        healthy_count,
        refreshed_count,
        unhealthy_count,
        unknown_count,
        truncated,
        files,
    }
}

/// Probe all `media` filesystem entries rooted at `media_item_id` (movie,
/// episode, season, or show) using live NNTP / Debrid checks.
pub async fn check_media_item_health(
    media_item_id: i64,
    stream_client: &reqwest::Client,
    registry: &PluginRegistry,
) -> anyhow::Result<ItemHealthReportData> {
    if repo::get_media_item(media_item_id).await?.is_none() {
        anyhow::bail!("media item {media_item_id} not found");
    }

    let mut entries = repo::get_media_entries_recursive(media_item_id).await?;
    let total_files = entries.len();
    if entries.is_empty() {
        return Ok(summarize_report(media_item_id, 0, false, Vec::new()));
    }

    let owner_ids: Vec<i64> = entries
        .iter()
        .filter(|e| e.media_item_id != media_item_id)
        .map(|e| e.media_item_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let owners: HashMap<i64, MediaItem> = if owner_ids.is_empty() {
        HashMap::new()
    } else {
        repo::list_media_items_by_ids(&owner_ids)
            .await?
            .into_iter()
            .map(|item| (item.id, item))
            .collect()
    };

    entries.sort_by(|a, b| {
        let oa = owners.get(&a.media_item_id);
        let ob = owners.get(&b.media_item_id);
        let key_a = (
            oa.and_then(|m| m.season_number).unwrap_or(i32::MAX),
            oa.and_then(|m| m.episode_number).unwrap_or(i32::MAX),
            display_filename(a),
            a.id,
        );
        let key_b = (
            ob.and_then(|m| m.season_number).unwrap_or(i32::MAX),
            ob.and_then(|m| m.episode_number).unwrap_or(i32::MAX),
            display_filename(b),
            b.id,
        );
        key_a.cmp(&key_b)
    });

    let truncated = entries.len() > MAX_FILES_PER_CHECK;
    entries.truncate(MAX_FILES_PER_CHECK);

    let usenet_sem = Arc::new(Semaphore::new(USENET_CONCURRENCY));
    let debrid_sem = Arc::new(Semaphore::new(DEBRID_CONCURRENCY));

    let mut indexed_results: Vec<(usize, FileHealthResultData)> =
        stream::iter(entries.into_iter().enumerate().map(|(idx, entry)| {
            let item_label = (entry.media_item_id != media_item_id)
                .then(|| {
                    owners
                        .get(&entry.media_item_id)
                        .and_then(format_episode_label)
                })
                .flatten();
            let usenet_sem = Arc::clone(&usenet_sem);
            let debrid_sem = Arc::clone(&debrid_sem);
            async move {
                let result = if entry.pin_state == "pinned"
                    && let Some(local_path) = entry.pinned_path.as_deref()
                {
                    let filename = display_filename(&entry);
                    let expected = u64::try_from(entry.file_size).unwrap_or(0);
                    let (status, detail) = match std::fs::metadata(local_path) {
                        Ok(meta) if expected == 0 || meta.len() == expected => (
                            ItemHealthStatus::Healthy,
                            "Verified on local pinned disk".to_string(),
                        ),
                        Ok(meta) => (
                            ItemHealthStatus::Unhealthy,
                            format!(
                                "Pinned file size mismatch on disk ({} vs {} bytes)",
                                meta.len(),
                                expected
                            ),
                        ),
                        Err(_) => (
                            ItemHealthStatus::Unhealthy,
                            "Pinned file missing on disk (will fall back to virtual streaming)"
                                .to_string(),
                        ),
                    };
                    FileHealthResultData {
                        entry_id: entry.id,
                        media_item_id: entry.media_item_id,
                        filename,
                        item_label,
                        provider: Some("Pinned (Local)".to_string()),
                        kind: ItemHealthKind::Local,
                        status,
                        detail,
                        total_segments: None,
                        sampled_segments: None,
                        missing_segments: None,
                        missing_pct: None,
                        http_status: None,
                        stream_refreshed: false,
                    }
                } else if let Some((info_hash, file_index)) = usenet_target(&entry) {
                    let _permit = usenet_sem.acquire().await;
                    probe_usenet_entry(&entry, &info_hash, file_index, item_label).await
                } else {
                    let _permit = debrid_sem.acquire().await;
                    let filename = display_filename(&entry);
                    let provider = entry.provider.clone();
                    let entry_id = entry.id;
                    let item_id = entry.media_item_id;
                    let label_copy = item_label.clone();
                    match tokio::time::timeout(
                        DEBRID_PROBE_TIMEOUT,
                        probe_debrid_entry(&entry, item_label, stream_client, registry),
                    )
                    .await
                    {
                        Ok(res) => res,
                        Err(_) => FileHealthResultData {
                            entry_id,
                            media_item_id: item_id,
                            filename,
                            item_label: label_copy,
                            provider,
                            kind: ItemHealthKind::Debrid,
                            status: ItemHealthStatus::Unknown,
                            detail: "Debrid health check timed out".to_string(),
                            total_segments: None,
                            sampled_segments: None,
                            missing_segments: None,
                            missing_pct: None,
                            http_status: None,
                            stream_refreshed: false,
                        },
                    }
                };
                (idx, result)
            }
        }))
        .buffer_unordered(USENET_CONCURRENCY + DEBRID_CONCURRENCY)
        .collect()
        .await;

    indexed_results.sort_by_key(|(idx, _)| *idx);
    let files = indexed_results.into_iter().map(|(_, res)| res).collect();
    Ok(summarize_report(
        media_item_id,
        total_files,
        truncated,
        files,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_file_result(status: ItemHealthStatus) -> FileHealthResultData {
        FileHealthResultData {
            entry_id: 1,
            media_item_id: 10,
            filename: "Movie.mkv".to_string(),
            item_label: None,
            provider: Some("realdebrid".to_string()),
            kind: ItemHealthKind::Debrid,
            status,
            detail: String::new(),
            total_segments: None,
            sampled_segments: None,
            missing_segments: None,
            missing_pct: None,
            http_status: None,
            stream_refreshed: false,
        }
    }

    #[test]
    fn summarize_report_prioritizes_unhealthy_then_unknown_then_refreshed_then_healthy() {
        let report = summarize_report(
            42,
            4,
            false,
            vec![
                sample_file_result(ItemHealthStatus::Healthy),
                sample_file_result(ItemHealthStatus::Refreshed),
                sample_file_result(ItemHealthStatus::Unknown),
                sample_file_result(ItemHealthStatus::Unhealthy),
            ],
        );
        assert_eq!(report.overall_status, ItemHealthStatus::Unhealthy);
        assert_eq!(report.healthy_count, 1);
        assert_eq!(report.refreshed_count, 1);
        assert_eq!(report.unknown_count, 1);
        assert_eq!(report.unhealthy_count, 1);

        let unknown = summarize_report(
            42,
            2,
            false,
            vec![
                sample_file_result(ItemHealthStatus::Healthy),
                sample_file_result(ItemHealthStatus::Unknown),
            ],
        );
        assert_eq!(unknown.overall_status, ItemHealthStatus::Unknown);

        let refreshed = summarize_report(
            42,
            2,
            false,
            vec![
                sample_file_result(ItemHealthStatus::Healthy),
                sample_file_result(ItemHealthStatus::Refreshed),
            ],
        );
        assert_eq!(refreshed.overall_status, ItemHealthStatus::Refreshed);

        let healthy = summarize_report(
            42,
            1,
            false,
            vec![sample_file_result(ItemHealthStatus::Healthy)],
        );
        assert_eq!(healthy.overall_status, ItemHealthStatus::Healthy);
    }

    #[test]
    fn classify_usenet_scan_maps_all_statuses() {
        let (s, d) = classify_usenet_scan(UsenetScanStats {
            status: "healthy",
            total_segments: 100,
            sampled_segments: 20,
            missing_segments: 0,
            error_segments: 0,
        });
        assert_eq!(s, ItemHealthStatus::Healthy);
        assert!(d.contains("20/20"), "{d}");

        let (s, d) = classify_usenet_scan(UsenetScanStats {
            status: "unhealthy",
            total_segments: 100,
            sampled_segments: 20,
            missing_segments: 5,
            error_segments: 0,
        });
        assert_eq!(s, ItemHealthStatus::Unhealthy);
        assert!(d.contains("25.0%"), "{d}");

        let (s, _) = classify_usenet_scan(UsenetScanStats {
            status: "not_media",
            total_segments: 10,
            sampled_segments: 10,
            missing_segments: 0,
            error_segments: 0,
        });
        assert_eq!(s, ItemHealthStatus::Unhealthy);

        let (s, _) = classify_usenet_scan(UsenetScanStats {
            status: "unknown",
            total_segments: 10,
            sampled_segments: 10,
            missing_segments: 0,
            error_segments: 3,
        });
        assert_eq!(s, ItemHealthStatus::Unknown);
    }

    #[test]
    fn expired_stream_status_matches_expected_codes() {
        assert!(is_expired_stream_status(reqwest::StatusCode::UNAUTHORIZED));
        assert!(is_expired_stream_status(reqwest::StatusCode::FORBIDDEN));
        assert!(is_expired_stream_status(reqwest::StatusCode::NOT_FOUND));
        assert!(is_expired_stream_status(reqwest::StatusCode::GONE));
        assert!(!is_expired_stream_status(
            reqwest::StatusCode::SERVICE_UNAVAILABLE
        ));
    }
}
