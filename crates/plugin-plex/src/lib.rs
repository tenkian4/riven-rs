use async_trait::async_trait;
use serde::Deserialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

use riven_core::events::{DownloadSuccessInfo, EventType, HookResponse};
use riven_core::http::HttpServiceProfile;
use riven_core::plugin::{ContentCollection, Plugin, PluginContext};
use riven_core::settings::{FilesystemSettings, LibraryProfileMembership, PluginSettings};
use riven_core::types::{ActivePlaybackSession, PlaybackMethod, PlaybackState, artwork_path};
use riven_db::repo;

mod client;
mod paths;
mod watchlist;

use client::{
    PlexSection, find_rating_key_by_title_year, get_active_sessions, get_artwork,
    get_library_sections, get_machine_identifier, refresh_section, urlencoding,
};
#[cfg(test)]
use client::{map_playback_method, map_playback_state};
use paths::{effective_library_path, entry_vfs_dirs, load_filesystem_settings};
use watchlist::{
    DEFAULT_WATCHLIST_INTERVAL_MINS, PLEX_DISCOVER_URL, WatchlistGuids, cache_guids,
    fetch_discover_guids, fetch_watchlist_items, get_bool_or, insert_watchlist_item,
    needs_metadata_lookup, parse_guids, should_poll,
};

const SECTIONS_CACHE_TTL: Duration = Duration::from_secs(300);

pub(crate) const PROFILE: HttpServiceProfile = HttpServiceProfile::new("plex");
/// Separate profile so a 429 or outage from `discover.provider.plex.tv` never
/// pauses local Plex library refreshes or playback session checks.
pub(crate) const DISCOVER_PROFILE: HttpServiceProfile = HttpServiceProfile::new("plex_discover");

#[derive(Default)]
pub struct PlexPlugin {
    sections_cache: RwLock<Option<(Instant, Vec<PlexSection>)>>,
    last_watchlist_poll: RwLock<Option<Instant>>,
    watchlist_guid_cache: RwLock<HashMap<String, WatchlistGuids>>,
}

#[async_trait]
impl Plugin for PlexPlugin {
    fn name(&self) -> &'static str {
        "plex"
    }

    fn category(&self) -> &'static str {
        "media"
    }

    fn subscribed_events(&self) -> &[EventType] {
        &[
            EventType::ContentServiceRequested,
            EventType::MediaItemDownloadSuccess,
            EventType::ActivePlaybackSessionsRequested,
            EventType::ArtworkRequested,
            EventType::MediaServerDeepLinkRequested,
        ]
    }

    async fn validate(
        &self,
        settings: &PluginSettings,
        _http: &riven_core::http::HttpClient,
    ) -> anyhow::Result<bool> {
        Ok(settings.has("plextoken") && settings.has("plexserverurl"))
    }

    fn settings_schema(&self) -> Vec<riven_core::plugin::SettingField> {
        use riven_core::plugin::{FieldType, SettingField};
        vec![
            SettingField::new("plextoken", "Plex Token", FieldType::Password).required(),
            SettingField::new("plexserverurl", "Server URL", FieldType::Url)
                .required()
                .with_placeholder("http://localhost:32400"),
            SettingField::new("plexlibrarypath", "Library Path", FieldType::Text)
                .with_default("/mount")
                .with_placeholder("/mount")
                .with_description("Path Plex uses to reference the VFS mount."),
            SettingField::new("watchlist", "Enable Watchlist Sync", FieldType::Boolean)
                .with_default("false")
                .with_description(
                    "Sync items from your Plex Watchlist into Riven (additive only: removing from the watchlist will not delete items).",
                ),
            SettingField::new("watchlistmovies", "Watchlist Movies", FieldType::Boolean)
                .with_default("true")
                .with_description("Auto-add movies from your Plex Watchlist."),
            SettingField::new("watchlistshows", "Watchlist TV Shows", FieldType::Boolean)
                .with_default("true")
                .with_description("Auto-add TV shows from your Plex Watchlist."),
            SettingField::new(
                "watchlistintervalmins",
                "Watchlist Poll Interval (Minutes)",
                FieldType::Number,
            )
            .with_default("10")
            .with_placeholder("10")
            .with_description("Minimum minutes between polls of Plex Discover Watchlist."),
        ]
    }

    async fn on_content_service_requested(
        &self,
        ctx: &PluginContext,
    ) -> anyhow::Result<HookResponse> {
        if !ctx.settings.get_bool("watchlist") {
            return Ok(ContentCollection::default().into_hook_response());
        }

        let include_movies = get_bool_or(&ctx.settings, "watchlistmovies", true);
        let include_shows = get_bool_or(&ctx.settings, "watchlistshows", true);
        if !include_movies && !include_shows {
            return Ok(ContentCollection::default().into_hook_response());
        }

        let interval_mins = ctx
            .settings
            .get_parsed_or("watchlistintervalmins", DEFAULT_WATCHLIST_INTERVAL_MINS)
            .max(1);
        let interval = Duration::from_secs(interval_mins.saturating_mul(60));
        let now = Instant::now();
        {
            let last_poll = self.last_watchlist_poll.read().await;
            if !should_poll(*last_poll, now, interval) {
                tracing::debug!(
                    interval_mins,
                    "plex watchlist poll skipped (interval not elapsed)"
                );
                return Ok(ContentCollection::default().into_hook_response());
            }
        }

        let plex_token = ctx.require_setting("plextoken")?;
        let items = fetch_watchlist_items(&ctx.http, plex_token, PLEX_DISCOVER_URL).await?;
        let mut content = ContentCollection::default();

        for item in items {
            let item_type = item.item_type.to_ascii_lowercase();
            let mut guids = parse_guids(&item.guids, item.primary_guid.as_deref());

            if needs_metadata_lookup(&item_type, &guids, include_movies, include_shows) {
                let cached = self
                    .watchlist_guid_cache
                    .read()
                    .await
                    .get(&item.rating_key)
                    .cloned();
                if let Some(cached_guids) = cached {
                    guids = cached_guids;
                } else {
                    match fetch_discover_guids(
                        &ctx.http,
                        plex_token,
                        PLEX_DISCOVER_URL,
                        &item.rating_key,
                    )
                    .await
                    {
                        Ok(fetched) => {
                            cache_guids(
                                &mut *self.watchlist_guid_cache.write().await,
                                item.rating_key.clone(),
                                fetched.clone(),
                            );
                            guids = fetched;
                        }
                        Err(e) => {
                            tracing::warn!(
                                rating_key = item.rating_key,
                                title = item.title,
                                error = %e,
                                "failed to fetch plex discover metadata for watchlist item"
                            );
                            continue;
                        }
                    }
                }
            } else if !guids.is_empty() {
                cache_guids(
                    &mut *self.watchlist_guid_cache.write().await,
                    item.rating_key.clone(),
                    guids.clone(),
                );
            }

            if !insert_watchlist_item(
                &mut content,
                &item_type,
                &guids,
                include_movies,
                include_shows,
            ) && ((item_type == "movie" && include_movies)
                || (item_type == "show" && include_shows))
            {
                tracing::debug!(
                    rating_key = item.rating_key,
                    title = item.title,
                    item_type,
                    "skipping plex watchlist item without usable external IDs"
                );
            }
        }

        // Advance the poll timestamp only after a successful fetch so a transient
        // Discover outage recovers on the next scheduler tick.
        *self.last_watchlist_poll.write().await = Some(Instant::now());

        tracing::info!(
            movies = content.movie_count(),
            shows = content.show_count(),
            "plex watchlist sync completed"
        );

        Ok(content.into_hook_response())
    }

    async fn on_download_success(
        &self,
        info: &DownloadSuccessInfo<'_>,
        ctx: &PluginContext,
    ) -> anyhow::Result<HookResponse> {
        let id = info.id;
        tracing::debug!(id, "plex: handling download success event");
        let plex_token = ctx.require_setting("plextoken")?;
        let plex_url = ctx.require_setting("plexserverurl")?.trim_end_matches('/');

        let entries = repo::get_media_entries_recursive(id).await?;
        if entries.is_empty() {
            anyhow::bail!("no filesystem entries found for media item {id}");
        }
        tracing::debug!(id, count = entries.len(), "plex: found filesystem entries");

        let fs_settings = load_filesystem_settings().await;
        let library_path =
            effective_library_path(&ctx.settings, fs_settings.as_ref(), &ctx.vfs_mount_path);

        let sections = self
            .cached_library_sections(&ctx.http, plex_url, plex_token)
            .await?;
        tracing::debug!(count = sections.len(), "plex: fetched library sections");

        let section_locations: Vec<String> = sections
            .iter()
            .flat_map(|s| s.locations.iter().map(|l| l.path.clone()))
            .collect();

        let mut refresh_tasks: std::collections::HashSet<(String, String)> =
            std::collections::HashSet::new();
        let mut all_vfs_dirs: Vec<String> = Vec::new();
        for entry in &entries {
            let dir_path = entry
                .path
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or(&entry.path);

            let profile_keys = LibraryProfileMembership::from_json(entry.library_profiles.as_ref());
            let vfs_dirs =
                entry_vfs_dirs(dir_path, &library_path, &profile_keys, fs_settings.as_ref());

            for full_path in &vfs_dirs {
                for section in &sections {
                    for location in &section.locations {
                        if full_path.starts_with(&location.path) {
                            refresh_tasks.insert((section.key.clone(), full_path.clone()));
                        }
                    }
                }
                all_vfs_dirs.push(full_path.clone());
            }
        }

        if refresh_tasks.is_empty() {
            tracing::warn!(
                id,
                tried_paths = ?all_vfs_dirs,
                plex_section_locations = ?section_locations,
                "plex: no library sections matched any entry paths — set plexlibrarypath to the path prefix Plex uses to see the VFS mount"
            );
            return Ok(HookResponse::Empty);
        }

        let results =
            futures::future::join_all(refresh_tasks.into_iter().map(|(section_key, path)| {
                let http = ctx.http.clone();
                let token = plex_token.to_string();
                let url = plex_url.to_string();
                async move {
                    let result = refresh_section(&http, &url, &token, &section_key, &path).await;
                    (section_key, path, result)
                }
            }))
            .await;

        for (section_key, path, result) in results {
            match result {
                Ok(()) => tracing::info!(
                    section = section_key,
                    path,
                    "plex library section refreshed"
                ),
                Err(e) => tracing::warn!(
                    section = section_key,
                    path,
                    error = %e,
                    "plex library section refresh failed"
                ),
            }
        }

        Ok(HookResponse::Empty)
    }

    async fn on_active_playback_sessions_requested(
        &self,
        ctx: &PluginContext,
    ) -> anyhow::Result<HookResponse> {
        let plex_token = ctx.require_setting("plextoken")?;
        let plex_url = ctx.require_setting("plexserverurl")?.trim_end_matches('/');
        let sessions = get_active_sessions(&ctx.http, plex_url, plex_token).await?;
        Ok(HookResponse::ActivePlaybackSessions(sessions))
    }

    async fn on_artwork_requested(
        &self,
        server: &str,
        reference: &str,
        ctx: &PluginContext,
    ) -> anyhow::Result<HookResponse> {
        if server != self.name() {
            return Ok(HookResponse::Empty);
        }
        let plex_token = ctx.require_setting("plextoken")?;
        let plex_url = ctx.require_setting("plexserverurl")?.trim_end_matches('/');
        Ok(HookResponse::Artwork(
            get_artwork(&ctx.http, plex_url, plex_token, reference).await?,
        ))
    }

    async fn on_media_server_deep_link_requested(
        &self,
        item_type: riven_core::types::MediaItemType,
        title: &str,
        year: Option<i32>,
        _tmdb_id: Option<&str>,
        _tvdb_id: Option<&str>,
        _imdb_id: Option<&str>,
        ctx: &PluginContext,
    ) -> anyhow::Result<HookResponse> {
        let plex_type = match item_type {
            riven_core::types::MediaItemType::Movie => 1,
            riven_core::types::MediaItemType::Show => 2,
            // Play Now only ever targets a Movie or Show; anything else has
            // no Plex library-item type to search for.
            _ => return Ok(HookResponse::Empty),
        };
        let plex_token = ctx.require_setting("plextoken")?;
        let plex_url = ctx.require_setting("plexserverurl")?.trim_end_matches('/');

        let Some(rating_key) =
            find_rating_key_by_title_year(&ctx.http, plex_url, plex_token, title, year, plex_type)
                .await?
        else {
            return Ok(HookResponse::Empty);
        };
        let machine_identifier = get_machine_identifier(&ctx.http, plex_url, plex_token).await?;

        // The web-app link, not the native `plex://` URI scheme: the app's
        // deep-link format has changed across Plex versions, and this one is
        // documented and stable — it opens in the browser, which then offers
        // to hand off to the desktop/mobile app if installed.
        let key = urlencoding::encode_query_value(&format!("/library/metadata/{rating_key}"));
        Ok(HookResponse::MediaServerDeepLink(format!(
            "https://app.plex.tv/desktop/#!/server/{machine_identifier}/details?key={key}"
        )))
    }
}

impl PlexPlugin {
    async fn cached_library_sections(
        &self,
        http: &riven_core::http::HttpClient,
        plex_url: &str,
        token: &str,
    ) -> anyhow::Result<Vec<PlexSection>> {
        {
            let cache = self.sections_cache.read().await;
            if let Some((fetched_at, ref sections)) = *cache
                && fetched_at.elapsed() < SECTIONS_CACHE_TTL
            {
                tracing::debug!("using cached plex library sections");
                return Ok(sections.clone());
            }
        }

        let sections = get_library_sections(http, plex_url, token).await?;
        *self.sections_cache.write().await = Some((Instant::now(), sections.clone()));
        Ok(sections)
    }
}

#[cfg(test)]
mod tests;
