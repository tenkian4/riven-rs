//! The stream blacklist, browsable: every release riven has been told never to
//! pick again for an item, with the reason it can be lifted.
//!
//! Gated on [`Capability::DeleteItems`], the same capability that creates a
//! permanent entry (rejecting a downloaded file), so whoever can blacklist can
//! also see and undo it.

use async_graphql::{Context, Object, Result, SimpleObject};
use riven_db::repo::{self, BlacklistFilter, BlacklistedStreamRow};

use crate::schema::auth::{Capability, require};

const DEFAULT_PAGE_SIZE: i64 = 50;
const MAX_PAGE_SIZE: i64 = 200;

/// One blacklisted release for one item.
#[derive(SimpleObject)]
pub struct BlacklistedStream {
    pub media_item_id: i64,
    pub stream_id: i64,
    /// The title to show: the show's for a season or episode, else the movie's
    /// or show's own. Pair it with `seasonNumber` / `episodeNumber`.
    pub item_title: String,
    /// `movie`, `show`, `season` or `episode`.
    pub item_type: String,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub info_hash: String,
    /// The release's name as the scraper saw it.
    pub release_title: Option<String>,
    pub rank: Option<i64>,
    pub file_size_bytes: Option<i64>,
    /// Survives the item's next scrape. Temporary entries are cleared by it.
    pub permanent: bool,
}

impl From<BlacklistedStreamRow> for BlacklistedStream {
    fn from(row: BlacklistedStreamRow) -> Self {
        Self {
            media_item_id: row.media_item_id,
            stream_id: row.stream_id,
            item_title: row.item_title,
            item_type: row.item_type,
            season_number: row.season_number,
            episode_number: row.episode_number,
            info_hash: row.info_hash,
            release_title: row.release_title,
            rank: row.rank,
            file_size_bytes: row.file_size_bytes,
            permanent: row.permanent,
        }
    }
}

#[derive(SimpleObject)]
pub struct BlacklistedStreamPage {
    pub items: Vec<BlacklistedStream>,
    pub total: i64,
    pub page: i32,
    pub page_size: i32,
}

#[derive(Default)]
pub struct BlacklistQuery;

#[Object]
impl BlacklistQuery {
    /// One page of blacklist entries, permanent ones first. `search` matches the
    /// item title, the release name or the info hash; `permanent` narrows to
    /// permanent (`true`) or temporary (`false`) entries.
    async fn blacklisted_streams(
        &self,
        ctx: &Context<'_>,
        search: Option<String>,
        permanent: Option<bool>,
        #[graphql(default = 1)] page: i32,
        page_size: Option<i32>,
    ) -> Result<BlacklistedStreamPage> {
        require(ctx, Capability::DeleteItems)?;
        let page = i64::from(page.max(1));
        let page_size = page_size
            .map_or(DEFAULT_PAGE_SIZE, i64::from)
            .clamp(1, MAX_PAGE_SIZE);

        let (rows, total) = repo::list_blacklisted_streams(
            &BlacklistFilter { search, permanent },
            page_size,
            (page - 1) * page_size,
        )
        .await?;

        Ok(BlacklistedStreamPage {
            items: rows.into_iter().map(Into::into).collect(),
            total,
            page: i32::try_from(page).unwrap_or(i32::MAX),
            page_size: i32::try_from(page_size).unwrap_or(i32::MAX),
        })
    }
}
