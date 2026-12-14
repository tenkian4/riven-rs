//! One usenet availability scan, persisted — shared by `rescanUsenetHealth`,
//! `checkItemHealth`, and the background health scanner in `riven-app`.

use riven_usenet::{StreamerError, UsenetStreamer};

/// Outcome counts from a single usenet availability + video-header scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsenetScanStats {
    pub status: &'static str,
    pub total_segments: i32,
    pub sampled_segments: i32,
    pub missing_segments: i32,
    pub error_segments: i32,
}

/// Resolve the in-process usenet target `(info_hash, file_index)` for an entry,
/// preferring the explicit columns and falling back to parsing a `usenet://`
/// stream URL (mirrors the VFS open path).
pub(crate) fn usenet_target(
    entry: &riven_db::entities::FileSystemEntry,
) -> Option<(String, usize)> {
    if let (Some(info_hash), Some(idx)) =
        (entry.usenet_info_hash.as_deref(), entry.usenet_file_index)
    {
        return Some((info_hash.to_string(), usize::try_from(idx).unwrap_or(0)));
    }
    let candidate = entry
        .stream_url
        .as_deref()
        .or(entry.download_url.as_deref())?;
    parse_usenet_url(candidate)
}

pub(crate) fn parse_usenet_url(url: &str) -> Option<(String, usize)> {
    let rest = url.strip_prefix("usenet://")?;
    let (hash, idx) = rest.split_once('/')?;
    if hash.is_empty() {
        return None;
    }
    Some((hash.to_string(), idx.parse().ok()?))
}

/// Scan one file and upsert its health row. Returns the detailed scan counts
/// alongside the upsert's outcome, so a caller can report segment counts or act
/// on the status even when persisting it failed.
pub async fn rescan_file_detailed(
    streamer: &UsenetStreamer,
    info_hash: &str,
    file_index: i32,
    media_item_id: Option<i64>,
    sample_percent: usize,
) -> (UsenetScanStats, anyhow::Result<()>) {
    let idx = usize::try_from(file_index).unwrap_or(0);
    let (status, total, sampled, missing, errors) = match streamer
        .scan_availability(info_hash, idx, sample_percent)
        .await
    {
        Ok(scan) => (
            scan.status(),
            scan.total_segments as i32,
            scan.sampled_segments as i32,
            scan.missing_segments as i32,
            scan.error_segments as i32,
        ),
        Err(StreamerError::NotIngested(_)) => ("not_ingested", 0, 0, 0, 0),
        Err(error) => {
            tracing::debug!(info_hash, file_index, %error, "usenet health: scan failed");
            ("unknown", 0, 0, 0, 0)
        }
    };
    // Every article present says nothing about what they decode to. A probe
    // that fails leaves the verdict alone: that is the provider, not the file.
    let status = if status == "healthy" {
        match streamer.head_is_media(info_hash, idx).await {
            Ok(true) => status,
            Ok(false) => "not_media",
            Err(error) => {
                tracing::debug!(info_hash, file_index, %error, "usenet health: head probe failed");
                status
            }
        }
    } else {
        status
    };

    let saved = riven_db::repo::upsert_usenet_file_health(riven_db::repo::UsenetHealthUpdate {
        info_hash,
        file_index,
        media_item_id,
        status,
        total_segments: total,
        sampled_segments: sampled,
        missing_segments: missing,
        error_segments: errors,
    })
    .await;

    (
        UsenetScanStats {
            status,
            total_segments: total,
            sampled_segments: sampled,
            missing_segments: missing,
            error_segments: errors,
        },
        saved,
    )
}

/// Scan one file and upsert its health row. Returns the status (`healthy` /
/// `unhealthy` / `not_media` / `not_ingested` / `unknown`) alongside the upsert's outcome, so
/// a caller can act on the status even when persisting it failed.
pub async fn rescan_file(
    streamer: &UsenetStreamer,
    info_hash: &str,
    file_index: i32,
    media_item_id: Option<i64>,
    sample_percent: usize,
) -> (&'static str, anyhow::Result<()>) {
    let (stats, saved) = rescan_file_detailed(
        streamer,
        info_hash,
        file_index,
        media_item_id,
        sample_percent,
    )
    .await;
    (stats.status, saved)
}
