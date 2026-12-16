//! "Why wasn't this found?" for one item: a plain-words reading of what the last
//! search turned up and what is stopping the download, with the numbers behind it.
//!
//! Gated on [`Capability::RetryItems`], a manager-level item action: it exposes
//! how the pipeline treated the item, and its suggestions are things a manager
//! does (retry, manual scrape, loosen ranking).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use chrono::{DateTime, Utc};
use riven_db::repo::{self, DiagnosisFacts, Severity};
use riven_queue::JobQueue;

use crate::schema::auth::{Capability, require};

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum DiagnosisSeverity {
    /// Nothing wrong: fine, or not time yet.
    Info,
    /// Something a person can probably change is stopping it.
    Warning,
    /// Something is broken or Riven has given up.
    Problem,
}

impl From<Severity> for DiagnosisSeverity {
    fn from(severity: Severity) -> Self {
        match severity {
            Severity::Info => Self::Info,
            Severity::Warning => Self::Warning,
            Severity::Problem => Self::Problem,
        }
    }
}

/// Where the last search's candidates went.
#[derive(SimpleObject)]
pub struct ScrapeFunnel {
    pub scraped_at: Option<DateTime<Utc>>,
    /// Scraper plugins asked, how many never answered, how many had results.
    pub scrapers_asked: i32,
    pub scrapers_failed: i32,
    pub scrapers_with_results: i32,
    /// Releases returned, how many passed ranking for this item, how many were new.
    pub candidates: i32,
    pub accepted: i32,
    pub new_streams: i32,
}

#[derive(SimpleObject)]
pub struct Diagnosis {
    pub severity: DiagnosisSeverity,
    /// The most likely reason, in one line.
    pub headline: String,
    /// What was found, in order.
    pub details: Vec<String>,
    /// What a person could try.
    pub suggestions: Vec<String>,
    /// The last search's numbers. `null` if it predates reports or never ran.
    pub funnel: Option<ScrapeFunnel>,
    /// Releases attached to the item / still usable / blacklisted for it.
    pub linked_streams: i64,
    pub usable_streams: i64,
    pub blacklisted_streams: i64,
    pub failed_attempts: i32,
    /// Failed searches before Riven gives up; `0` means no limit.
    pub max_attempts: i32,
}

fn funnel(f: &DiagnosisFacts) -> Option<ScrapeFunnel> {
    Some(ScrapeFunnel {
        scraped_at: f.report_at,
        scrapers_asked: f.scrapers_asked?,
        scrapers_failed: f.scrapers_failed.unwrap_or(0),
        scrapers_with_results: f.scrapers_with_results.unwrap_or(0),
        candidates: f.candidates.unwrap_or(0),
        accepted: f.accepted.unwrap_or(0),
        new_streams: f.new_streams.unwrap_or(0),
    })
}

#[derive(Default)]
pub struct DiagnosticsQuery;

#[Object]
impl DiagnosticsQuery {
    /// Diagnosis of why an item hasn't downloaded. `null` if there is no such item.
    async fn diagnosis(&self, ctx: &Context<'_>, media_item_id: i64) -> Result<Option<Diagnosis>> {
        require(ctx, Capability::RetryItems)?;
        let queue = ctx.data::<Arc<JobQueue>>()?;
        let max_attempts = queue.maximum_scrape_attempts.load(Ordering::Relaxed);
        let wait_for_streaming = queue
            .reindex_config
            .read()
            .await
            .movie_streaming
            .wait_for_streaming_date;

        let Some(facts) = repo::diagnosis_facts(media_item_id).await? else {
            return Ok(None);
        };
        let diagnosis = repo::diagnose_for(
            &facts,
            Utc::now().date_naive(),
            max_attempts,
            wait_for_streaming,
        );

        Ok(Some(Diagnosis {
            severity: diagnosis.severity.into(),
            headline: diagnosis.headline,
            details: diagnosis.details,
            suggestions: diagnosis.suggestions,
            funnel: funnel(&facts),
            linked_streams: facts.linked_streams,
            usable_streams: facts.usable_streams,
            blacklisted_streams: facts.blacklisted_streams,
            failed_attempts: facts.failed_attempts,
            max_attempts: i32::try_from(max_attempts).unwrap_or(i32::MAX),
        }))
    }
}
