//! The activity history: a readable log of what happened to library items —
//! requests, scrapes, downloads and their failures.
//!
//! Gated on [`Capability::RetryItems`], a manager-level item action: the page
//! exists to see what happened and decide what to retry, and it shows titles of
//! everything in the library.

use async_graphql::{Context, Enum, Object, Result, SimpleObject};
use chrono::{DateTime, Utc};
use riven_db::repo::activity::kind;
use riven_db::repo::{self, ActivityFilter, ActivityRow};

use crate::schema::auth::{Capability, require};

const DEFAULT_PAGE_SIZE: i64 = 50;
const MAX_PAGE_SIZE: i64 = 200;

/// What happened.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ActivityKind {
    /// Someone asked for the item.
    Requested,
    /// A scrape found releases.
    Scraped,
    /// A scrape found nothing new.
    NoReleases,
    /// A scrape errored.
    ScrapeFailed,
    /// A download finished.
    Downloaded,
    /// A download failed.
    DownloadFailed,
    /// Looking the item up in the metadata source failed.
    IndexFailed,
}

impl ActivityKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Requested => kind::REQUESTED,
            Self::Scraped => kind::SCRAPED,
            Self::NoReleases => kind::NO_RELEASES,
            Self::ScrapeFailed => kind::SCRAPE_FAILED,
            Self::Downloaded => kind::DOWNLOADED,
            Self::DownloadFailed => kind::DOWNLOAD_FAILED,
            Self::IndexFailed => kind::INDEX_FAILED,
        }
    }

    fn parse(value: &str) -> Option<Self> {
        [
            Self::Requested,
            Self::Scraped,
            Self::NoReleases,
            Self::ScrapeFailed,
            Self::Downloaded,
            Self::DownloadFailed,
            Self::IndexFailed,
        ]
        .into_iter()
        .find(|k| k.as_str() == value)
    }
}

/// One thing that happened to an item.
#[derive(SimpleObject)]
pub struct ActivityEvent {
    pub id: i64,
    pub at: DateTime<Utc>,
    pub kind: ActivityKind,
    pub media_item_id: i64,
    /// `movie`, `show`, `season` or `episode`.
    pub item_type: String,
    /// The title to show: the show's for a season or episode. Pair it with
    /// `seasonNumber` / `episodeNumber`.
    pub title: String,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    /// What happened in words (an error message, "Found 12 releases", …).
    pub detail: Option<String>,
    /// `movie` or `show`: the details page this links to. `null` once the item
    /// has been removed.
    pub link_type: Option<String>,
    pub tmdb_id: Option<String>,
    pub tvdb_id: Option<String>,
}

impl From<ActivityRow> for ActivityEvent {
    fn from(row: ActivityRow) -> Self {
        Self {
            id: row.id,
            at: row.created_at,
            // A kind this build doesn't know (a row from a newer version) reads as
            // the closest neutral thing rather than failing the whole page.
            kind: ActivityKind::parse(&row.kind).unwrap_or(ActivityKind::Scraped),
            media_item_id: row.media_item_id,
            item_type: row.item_type,
            title: row.title,
            season_number: row.season_number,
            episode_number: row.episode_number,
            detail: row.detail,
            link_type: row.link_type,
            tmdb_id: row.tmdb_id,
            tvdb_id: row.tvdb_id,
        }
    }
}

#[derive(SimpleObject)]
pub struct ActivityPage {
    pub items: Vec<ActivityEvent>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Default)]
pub struct ActivityQuery;

#[Object]
impl ActivityQuery {
    /// Library history, newest first. `kinds` limits to those events (none = all);
    /// `search` matches the title, the detail text or an `S01E02` tag;
    /// `mediaItemId` limits to one item and everything beneath it.
    async fn activity_events(
        &self,
        ctx: &Context<'_>,
        kinds: Option<Vec<ActivityKind>>,
        search: Option<String>,
        media_item_id: Option<i64>,
        #[graphql(default = 1)] page: i32,
        page_size: Option<i32>,
    ) -> Result<ActivityPage> {
        require(ctx, Capability::RetryItems)?;
        let page = i64::from(page.max(1));
        let page_size = page_size
            .map_or(DEFAULT_PAGE_SIZE, i64::from)
            .clamp(1, MAX_PAGE_SIZE);

        let (rows, total) = repo::list_activity(
            &ActivityFilter {
                kinds: kinds
                    .unwrap_or_default()
                    .into_iter()
                    .map(|k| k.as_str().to_owned())
                    .collect(),
                search,
                media_item_id,
            },
            page_size,
            (page - 1) * page_size,
        )
        .await?;

        Ok(ActivityPage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page: i32::try_from(page).unwrap_or(i32::MAX),
            page_size: i32::try_from(page_size).unwrap_or(i32::MAX),
        })
    }
}
