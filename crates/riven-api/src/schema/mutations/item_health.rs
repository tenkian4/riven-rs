//! On-demand per-item health check mutation (`checkItemHealth`).

use std::sync::Arc;

use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use riven_core::plugin::PluginRegistry;

use crate::item_health::{
    FileHealthResultData, ItemHealthKind as CoreKind, ItemHealthReportData,
    ItemHealthStatus as CoreStatus, check_media_item_health,
};
use crate::schema::StreamHttpClient;
use crate::schema::auth::{Capability, require};

#[derive(Enum, Copy, Clone, Eq, PartialEq, Debug)]
pub enum ItemHealthStatus {
    /// Confirmed playable: NNTP segments/header passed or debrid URL responded cleanly.
    Healthy,
    /// Cached debrid link expired or was absent, was freshly generated, and verified playable.
    Refreshed,
    /// Confirmed broken: missing NNTP data, non-media header, uningested NZB, or dead debrid link.
    Unhealthy,
    /// Could not verify right now (provider unreachable, rate-limited, or missing source URL).
    Unknown,
}

impl From<CoreStatus> for ItemHealthStatus {
    fn from(value: CoreStatus) -> Self {
        match value {
            CoreStatus::Healthy => Self::Healthy,
            CoreStatus::Refreshed => Self::Refreshed,
            CoreStatus::Unhealthy => Self::Unhealthy,
            CoreStatus::Unknown => Self::Unknown,
        }
    }
}

#[derive(Enum, Copy, Clone, Eq, PartialEq, Debug)]
pub enum ItemHealthKind {
    Usenet,
    Debrid,
    Local,
    Unknown,
}

impl From<CoreKind> for ItemHealthKind {
    fn from(value: CoreKind) -> Self {
        match value {
            CoreKind::Usenet => Self::Usenet,
            CoreKind::Debrid => Self::Debrid,
            CoreKind::Local => Self::Local,
            CoreKind::Unknown => Self::Unknown,
        }
    }
}

/// Live health probe result for a single `filesystem_entries` media row.
#[derive(SimpleObject, Debug)]
pub struct FileHealthResult {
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

impl From<FileHealthResultData> for FileHealthResult {
    fn from(v: FileHealthResultData) -> Self {
        Self {
            entry_id: v.entry_id,
            media_item_id: v.media_item_id,
            filename: v.filename,
            item_label: v.item_label,
            provider: v.provider,
            kind: v.kind.into(),
            status: v.status.into(),
            detail: v.detail,
            total_segments: v.total_segments,
            sampled_segments: v.sampled_segments,
            missing_segments: v.missing_segments,
            missing_pct: v.missing_pct,
            http_status: v.http_status,
            stream_refreshed: v.stream_refreshed,
        }
    }
}

/// Live health check summary across all media files for a movie, episode,
/// season, or show.
#[derive(SimpleObject, Debug)]
pub struct ItemHealthReport {
    pub media_item_id: i64,
    pub overall_status: ItemHealthStatus,
    pub total_files: i32,
    pub checked_files: i32,
    pub healthy_count: i32,
    pub refreshed_count: i32,
    pub unhealthy_count: i32,
    pub unknown_count: i32,
    pub truncated: bool,
    pub files: Vec<FileHealthResult>,
}

impl From<ItemHealthReportData> for ItemHealthReport {
    fn from(v: ItemHealthReportData) -> Self {
        Self {
            media_item_id: v.media_item_id,
            overall_status: v.overall_status.into(),
            total_files: v.total_files,
            checked_files: v.checked_files,
            healthy_count: v.healthy_count,
            refreshed_count: v.refreshed_count,
            unhealthy_count: v.unhealthy_count,
            unknown_count: v.unknown_count,
            truncated: v.truncated,
            files: v.files.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Default)]
pub struct ItemHealthMutations;

#[Object]
impl ItemHealthMutations {
    /// Force-check the live health of all media files attached to an item (or
    /// its child episodes for a season/show): runs NNTP availability + video
    /// header probes for Usenet files, and HTTP range + StremThru refresh checks
    /// for Debrid files.
    async fn check_item_health(
        &self,
        ctx: &Context<'_>,
        media_item_id: i64,
    ) -> Result<ItemHealthReport> {
        require(ctx, Capability::ScrapeItems)?;
        let registry = ctx.data::<Arc<PluginRegistry>>()?;
        let stream_client = ctx.data::<StreamHttpClient>()?;
        let report = check_media_item_health(media_item_id, &stream_client.0, registry).await?;
        Ok(report.into())
    }
}
