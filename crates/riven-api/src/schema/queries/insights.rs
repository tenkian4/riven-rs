//! Dashboard insight panels: downloads per day by source, storage, quality mix,
//! time to available, and wanted items that are stuck.
//!
//! These show library sizes, the biggest titles and which wanted items are
//! stuck, so they are for the people who can act on them: the same capability
//! as the item page's "Diagnosis" box, which also supplies a stuck item's
//! one-line reason.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use async_graphql::{Context, Object, Result, SimpleObject};
use chrono::{NaiveDate, Utc};
use riven_db::repo;
use riven_queue::JobQueue;

use super::diagnostics::DiagnosisSeverity;
use crate::schema::auth::{Capability, require};

/// How many stuck items the dashboard lists.
const STUCK_LIMIT: i64 = 8;
const BIGGEST_TITLES: i64 = 8;
const DOWNLOAD_DAYS: i32 = 30;

#[derive(SimpleObject)]
pub struct DailyDownload {
    pub day: NaiveDate,
    /// `usenet`, or the debrid store's name.
    pub source: String,
    pub files: i64,
}

#[derive(SimpleObject)]
pub struct LabelTotal {
    pub label: String,
    pub files: i64,
    pub bytes: i64,
}

#[derive(SimpleObject)]
pub struct TitleSize {
    pub media_item_id: i64,
    pub title: String,
    pub item_type: String,
    pub files: i64,
    pub bytes: i64,
}

#[derive(SimpleObject)]
pub struct StoragePoint {
    pub week: NaiveDate,
    /// Library size at the end of that week, from the files' creation dates.
    pub cumulative_bytes: i64,
    pub added_bytes: i64,
}

#[derive(SimpleObject)]
pub struct StorageInsights {
    pub total_bytes: i64,
    pub total_files: i64,
    pub by_resolution: Vec<LabelTotal>,
    pub by_profile: Vec<LabelTotal>,
    pub biggest_titles: Vec<TitleSize>,
    pub growth: Vec<StoragePoint>,
}

/// A profile whose files are partly below its upgrade cutoff.
#[derive(SimpleObject)]
pub struct BelowCutoff {
    pub profile: String,
    pub cutoff: String,
    pub below: i64,
    pub files: i64,
}

#[derive(SimpleObject)]
pub struct QualityInsights {
    pub resolutions: Vec<LabelTotal>,
    pub sources: Vec<LabelTotal>,
    pub hdr: Vec<LabelTotal>,
    /// One entry per profile that has an upgrade cutoff.
    pub below_cutoff: Vec<BelowCutoff>,
}

#[derive(SimpleObject)]
pub struct TimeToAvailable {
    /// Items added in the last 30 days that have a file.
    pub items: i64,
    pub median_hours: Option<f64>,
    pub p90_hours: Option<f64>,
}

#[derive(SimpleObject)]
pub struct StuckItem {
    pub media_item_id: i64,
    /// The movie, or the show an episode belongs to.
    pub title: String,
    pub item_type: String,
    /// `S01E02` for an episode.
    pub episode_tag: Option<String>,
    /// `movie` or `show`, with the ids its page is addressed by.
    pub link_type: String,
    pub tmdb_id: Option<String>,
    pub tvdb_id: Option<String>,
    pub state: String,
    pub waiting_hours: f64,
    pub severity: DiagnosisSeverity,
    /// Why it hasn't downloaded, in one line.
    pub reason: String,
}

#[derive(SimpleObject)]
pub struct NeedsAttention {
    /// Every wanted, released item with no file that is failed or stuck.
    pub total: i64,
    pub items: Vec<StuckItem>,
}

#[derive(SimpleObject)]
pub struct LibraryInsights {
    pub downloads: Vec<DailyDownload>,
    pub storage: StorageInsights,
    pub quality: QualityInsights,
    pub time_to_available: TimeToAvailable,
    pub needs_attention: NeedsAttention,
}

fn label(t: repo::LabelTotals) -> LabelTotal {
    LabelTotal {
        label: t.label,
        files: t.files,
        bytes: t.bytes,
    }
}

async fn storage() -> Result<StorageInsights> {
    let by_resolution = repo::totals_by_resolution().await?;
    let total_bytes = by_resolution.iter().map(|t| t.bytes).sum();
    let total_files = by_resolution.iter().map(|t| t.files).sum();
    let mut running = 0i64;
    let growth = repo::bytes_added_per_week()
        .await?
        .into_iter()
        .map(|w| {
            running += w.bytes;
            StoragePoint {
                week: w.week,
                cumulative_bytes: running,
                added_bytes: w.bytes,
            }
        })
        .collect();
    Ok(StorageInsights {
        total_bytes,
        total_files,
        by_resolution: by_resolution.into_iter().map(label).collect(),
        by_profile: repo::totals_by_profile()
            .await?
            .into_iter()
            .map(label)
            .collect(),
        biggest_titles: repo::biggest_titles(BIGGEST_TITLES)
            .await?
            .into_iter()
            .map(|t| TitleSize {
                media_item_id: t.media_item_id,
                title: t.title,
                item_type: t.item_type,
                files: t.files,
                bytes: t.bytes,
            })
            .collect(),
        growth,
    })
}

async fn quality() -> Result<QualityInsights> {
    let cutoffs = repo::profile_cutoffs().await?;
    let mut below: std::collections::BTreeMap<String, (i64, i64)> = Default::default();
    for row in repo::files_by_profile_resolution().await? {
        if let Some(cutoff) = cutoffs.get(&row.profile) {
            let entry = below.entry(row.profile.clone()).or_default();
            entry.1 += row.files;
            if repo::is_below_cutoff(Some(&row.resolution), cutoff) {
                entry.0 += row.files;
            }
        }
    }
    Ok(QualityInsights {
        resolutions: repo::totals_by_resolution()
            .await?
            .into_iter()
            .map(label)
            .collect(),
        sources: repo::totals_by_source()
            .await?
            .into_iter()
            .map(label)
            .collect(),
        hdr: repo::totals_by_hdr()
            .await?
            .into_iter()
            .map(label)
            .collect(),
        below_cutoff: below
            .into_iter()
            .map(|(profile, (below, files))| BelowCutoff {
                cutoff: cutoffs.get(&profile).cloned().unwrap_or_default(),
                profile,
                below,
                files,
            })
            .collect(),
    })
}

async fn needs_attention(max_attempts: u32, wait_for_streaming: bool) -> Result<NeedsAttention> {
    let (rows, total) = repo::stuck_items(STUCK_LIMIT).await?;
    let today = Utc::now().date_naive();
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let (severity, reason) = match repo::diagnosis_facts(row.media_item_id).await? {
            Some(facts) => {
                let d = repo::diagnose_for(&facts, today, max_attempts, wait_for_streaming);
                (d.severity.into(), d.headline)
            }
            None => (DiagnosisSeverity::Info, "No details".to_string()),
        };
        let episode_tag = match (row.season_number, row.episode_number) {
            (Some(s), Some(e)) => Some(format!("S{s:02}E{e:02}")),
            _ => None,
        };
        items.push(StuckItem {
            media_item_id: row.media_item_id,
            title: row.title,
            item_type: row.item_type,
            episode_tag,
            link_type: row.link_type,
            tmdb_id: row.tmdb_id,
            tvdb_id: row.tvdb_id,
            state: row.state,
            waiting_hours: row.waiting_hours,
            severity,
            reason,
        });
    }
    Ok(NeedsAttention { total, items })
}

#[derive(Default)]
pub struct InsightsQuery;

#[Object]
impl InsightsQuery {
    /// Everything the dashboard's insight panels show, in one round trip.
    async fn library_insights(&self, ctx: &Context<'_>) -> Result<LibraryInsights> {
        require(ctx, Capability::RetryItems)?;
        let queue = ctx.data::<Arc<JobQueue>>()?;
        let max_attempts = queue.maximum_scrape_attempts.load(Ordering::Relaxed);
        let wait_for_streaming = queue
            .reindex_config
            .read()
            .await
            .movie_streaming
            .wait_for_streaming_date;
        let tta = repo::time_to_available().await?;
        Ok(LibraryInsights {
            downloads: repo::downloads_per_day(DOWNLOAD_DAYS)
                .await?
                .into_iter()
                .map(|d| DailyDownload {
                    day: d.day,
                    source: d.source,
                    files: d.files,
                })
                .collect(),
            storage: storage().await?,
            quality: quality().await?,
            time_to_available: TimeToAvailable {
                items: tta.items,
                median_hours: tta.median_hours,
                p90_hours: tta.p90_hours,
            },
            needs_attention: needs_attention(max_attempts, wait_for_streaming).await?,
        })
    }
}
