use std::collections::HashMap;
use std::time::{Duration, Instant};

use riven_core::plugin::ContentCollection;
use riven_core::settings::PluginSettings;
use riven_core::types::ExternalIds;
use serde::Deserialize;

use crate::DISCOVER_PROFILE;
use crate::client::urlencoding;

pub(crate) const PLEX_DISCOVER_URL: &str = "https://discover.provider.plex.tv";
pub(crate) const WATCHLIST_PAGE_SIZE: usize = 100;
pub(crate) const MAX_GUID_CACHE_ENTRIES: usize = 2048;
pub(crate) const DEFAULT_WATCHLIST_INTERVAL_MINS: u64 = 10;
const REQUESTED_BY_LABEL: &str = "Plex Watchlist";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WatchlistGuids {
    pub(crate) imdb_id: Option<String>,
    pub(crate) tmdb_id: Option<String>,
    pub(crate) tvdb_id: Option<String>,
}

impl WatchlistGuids {
    pub(crate) fn is_empty(&self) -> bool {
        self.imdb_id.is_none() && self.tmdb_id.is_none() && self.tvdb_id.is_none()
    }

    pub(crate) fn has_movie_id(&self) -> bool {
        self.imdb_id.is_some() || self.tmdb_id.is_some()
    }

    pub(crate) fn has_show_id(&self) -> bool {
        self.imdb_id.is_some() || self.tvdb_id.is_some()
    }

    pub(crate) fn to_external_ids(&self) -> ExternalIds {
        // Leave `external_request_id` as `None` so Plex Watchlist stays additive-only:
        // removing a watched item from the watchlist won't delete it from Riven, and
        // won't trigger deletion of historical externally-sourced requests.
        ExternalIds {
            imdb_id: self.imdb_id.clone(),
            tmdb_id: self.tmdb_id.clone(),
            tvdb_id: self.tvdb_id.clone(),
            external_request_id: None,
            requested_by: Some(REQUESTED_BY_LABEL.to_string()),
            requested_seasons: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PlexGuid {
    pub(crate) id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PlexWatchlistItem {
    #[serde(rename = "ratingKey")]
    pub(crate) rating_key: String,
    #[serde(rename = "type", default)]
    pub(crate) item_type: String,
    #[serde(default)]
    pub(crate) title: String,
    #[serde(rename = "guid")]
    pub(crate) primary_guid: Option<String>,
    #[serde(rename = "Guid", default)]
    pub(crate) guids: Vec<PlexGuid>,
}

#[derive(Deserialize)]
struct PlexWatchlistResponse {
    #[serde(rename = "MediaContainer")]
    media_container: PlexWatchlistContainer,
}

#[derive(Deserialize)]
struct PlexWatchlistContainer {
    #[serde(rename = "totalSize")]
    total_size: Option<usize>,
    #[serde(rename = "Metadata", default)]
    metadata: Vec<PlexWatchlistItem>,
}

/// Read a boolean plugin setting, falling back to `default` when unset.
///
/// `PluginSettings::get_bool` treats missing keys as `false`, which would
/// disable opt-out defaults such as `watchlistmovies`/`watchlistshows` when a
/// user only sets `watchlist = true` via environment variables.
pub(crate) fn get_bool_or(settings: &PluginSettings, key: &str, default: bool) -> bool {
    match settings.get(key) {
        Some(v) => matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        None => default,
    }
}

pub(crate) fn should_poll(last_poll: Option<Instant>, now: Instant, interval: Duration) -> bool {
    match last_poll {
        Some(prev) => now.saturating_duration_since(prev) >= interval,
        None => true,
    }
}

/// Parse external IDs (`imdb://`, `tmdb://`, `tvdb://`) from Plex `Guid[]` entries
/// and, as a fallback, the primary `guid` string.
pub(crate) fn parse_guids(guids: &[PlexGuid], primary_guid: Option<&str>) -> WatchlistGuids {
    let mut parsed = WatchlistGuids::default();
    let iter = guids.iter().map(|g| g.id.as_str()).chain(primary_guid);

    for raw in iter {
        let trimmed = raw.trim();
        if parsed.imdb_id.is_none()
            && let Some(id) = trimmed.strip_prefix("imdb://")
            && !id.is_empty()
        {
            parsed.imdb_id = Some(id.to_string());
        } else if parsed.tmdb_id.is_none()
            && let Some(id) = trimmed.strip_prefix("tmdb://")
            && !id.is_empty()
        {
            parsed.tmdb_id = Some(id.to_string());
        } else if parsed.tvdb_id.is_none()
            && let Some(id) = trimmed.strip_prefix("tvdb://")
            && !id.is_empty()
        {
            parsed.tvdb_id = Some(id.to_string());
        }
    }

    parsed
}

pub(crate) fn needs_metadata_lookup(
    item_type: &str,
    guids: &WatchlistGuids,
    include_movies: bool,
    include_shows: bool,
) -> bool {
    match item_type {
        "movie" => include_movies && !guids.has_movie_id(),
        "show" => include_shows && !guids.has_show_id(),
        _ => false,
    }
}

pub(crate) fn insert_watchlist_item(
    content: &mut ContentCollection,
    item_type: &str,
    guids: &WatchlistGuids,
    include_movies: bool,
    include_shows: bool,
) -> bool {
    match item_type {
        "movie" if include_movies && guids.has_movie_id() => {
            content.insert_movie(guids.to_external_ids());
            true
        }
        "show" if include_shows && guids.has_show_id() => {
            content.insert_show(guids.to_external_ids());
            true
        }
        _ => false,
    }
}

pub(crate) async fn fetch_watchlist_items(
    http: &riven_core::http::HttpClient,
    token: &str,
    base_url: &str,
) -> anyhow::Result<Vec<PlexWatchlistItem>> {
    let base = base_url.trim_end_matches('/');
    let mut all_items = Vec::new();
    let mut start = 0usize;

    loop {
        let url = format!(
            "{base}/library/sections/watchlist/all?includeGuids=1&X-Plex-Container-Start={start}&X-Plex-Container-Size={WATCHLIST_PAGE_SIZE}"
        );
        tracing::debug!(start, "fetching plex discover watchlist page");
        let resp: PlexWatchlistResponse = http
            .get_json(DISCOVER_PROFILE, url.clone(), |client| {
                client
                    .get(&url)
                    .header("x-plex-token", token)
                    .header("accept", "application/json")
            })
            .await?;

        let container = resp.media_container;
        let page_len = container.metadata.len();
        if page_len == 0 {
            break;
        }

        all_items.extend(container.metadata);
        start += page_len;

        if page_len < WATCHLIST_PAGE_SIZE {
            break;
        }
        if let Some(total) = container.total_size
            && start >= total
        {
            break;
        }
    }

    Ok(all_items)
}

pub(crate) async fn fetch_discover_guids(
    http: &riven_core::http::HttpClient,
    token: &str,
    base_url: &str,
    rating_key: &str,
) -> anyhow::Result<WatchlistGuids> {
    let base = base_url.trim_end_matches('/');
    let encoded_key = urlencoding::encode_query_value(rating_key);
    let url = format!("{base}/library/metadata/{encoded_key}");
    tracing::debug!(
        rating_key,
        "fetching plex discover metadata for external IDs"
    );
    let resp: PlexWatchlistResponse = http
        .get_json(DISCOVER_PROFILE, url.clone(), |client| {
            client
                .get(&url)
                .header("x-plex-token", token)
                .header("accept", "application/json")
        })
        .await?;

    let item = resp.media_container.metadata.into_iter().next();
    Ok(item
        .map(|m| parse_guids(&m.guids, m.primary_guid.as_deref()))
        .unwrap_or_default())
}

pub(crate) fn cache_guids(
    cache: &mut HashMap<String, WatchlistGuids>,
    rating_key: String,
    guids: WatchlistGuids,
) {
    if guids.is_empty() {
        return;
    }
    if cache.len() >= MAX_GUID_CACHE_ENTRIES && !cache.contains_key(&rating_key) {
        cache.clear();
    }
    cache.insert(rating_key, guids);
}
