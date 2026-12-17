use super::*;

/// Derived, display-only key in the general section. Never persisted — see
/// `general_settings_values` and `apply_general_settings`.
pub(crate) const STREMIO_MANIFEST_URL_KEY: &str = "stremio_manifest_url";
/// User-editable public origin the Stremio manifest URL is built from.
pub(crate) const STREMIO_BASE_URL_KEY: &str = "stremio_base_url";

/// The SettingField schema describing the general (non-plugin) settings.
/// Single source of truth, shared by `settingsSections` and the writer.
fn general_settings_schema_fields(
    options: riven_db::repo::FilesystemLibraryFilterOptions,
) -> Vec<SettingField> {
    let riven_db::repo::FilesystemLibraryFilterOptions {
        genres,
        networks,
        languages,
        countries,
        content_ratings,
    } = options;
    vec![
            SettingField::new("dubbed_anime_only", "Dubbed anime only", FieldType::Boolean)
                .with_section("Content")
                .with_description("Only fetch dubbed versions of anime titles.")
                .lock_if_env_set("RIVEN_SETTING__DUBBED_ANIME_ONLY"),
            SettingField::new("attempt_unknown_downloads", "Attempt unknown downloads", FieldType::Boolean)
                .with_section("Content")
                .with_description("Try to download torrents even when cache status can't be confirmed. May help in some cases but slows things down.")
                .lock_if_env_set("RIVEN_SETTING__ATTEMPT_UNKNOWN_DOWNLOADS"),
            SettingField::new("retry_interval_secs", "Retry interval (seconds)", FieldType::Number)
                .with_section("Scheduling")
                .with_default("600")
                .with_description("How often (in seconds) to retry items that are stuck. 0 disables retries.")
                .lock_if_env_set("RIVEN_SETTING__RETRY_INTERVAL_SECS"),
            SettingField::new("maximum_scrape_attempts", "Max scrape attempts", FieldType::Number)
                .with_section("Scheduling")
                .with_default("0")
                .with_description("Mark an item as failed after this many scrape attempts in a row. 0 = keep retrying forever.")
                .lock_if_env_set("RIVEN_SETTING__MAXIMUM_SCRAPE_ATTEMPTS"),
            SettingField::new("schedule_offset_minutes", "Re-index offset (minutes)", FieldType::Number)
                .with_section("Scheduling")
                .with_default("30")
                .with_description("How long to wait after a release or air date before checking for it (in minutes).")
                .lock_if_env_set("RIVEN_SETTING__SCHEDULE_OFFSET_MINUTES"),
            SettingField::new("unknown_air_date_offset_days", "Fallback re-index delay (days)", FieldType::Number)
                .with_section("Scheduling")
                .with_default("7")
                .with_description("How many days to wait before rechecking an item with no known release date.")
                .lock_if_env_set("RIVEN_SETTING__UNKNOWN_AIR_DATE_OFFSET_DAYS"),
            SettingField::new("reconcile_scheduled_reindexes", "Reconcile scheduled re-indexes", FieldType::Boolean)
                .with_section("Scheduling")
                .with_default("true")
                .with_description("On startup and every retry tick, verify that ongoing shows and unreleased items still have a scheduled re-index job in Redis and recreate any that were lost after a restart or eviction.")
                .lock_if_env_set("RIVEN_SETTING__RECONCILE_SCHEDULED_REINDEXES"),
            SettingField::new("movie_wait_for_streaming_date", "Wait for a movie's streaming date", FieldType::Boolean)
                .with_section("Scheduling")
                .with_default("true")
                .with_description("Once TMDB lists a streaming (digital or physical) release date for a movie, don't search for it before that date. Movies are usually not available to download until then. Use Manual Scrape to search a held movie anyway.")
                .lock_if_env_set("RIVEN_SETTING__MOVIE_WAIT_FOR_STREAMING_DATE"),
            SettingField::new("movie_unknown_streaming_check_days", "Movie check interval before a streaming date (days)", FieldType::Number)
                .with_section("Scheduling")
                .with_default("7")
                .with_description("While TMDB lists no streaming date for a movie, search for it at most this often after its theatrical release, instead of at the normal retry rate. 0 = the normal retry rate.")
                .lock_if_env_set("RIVEN_SETTING__MOVIE_UNKNOWN_STREAMING_CHECK_DAYS"),
            SettingField::new("movie_streaming_window_days", "Slow movie checks end after (days)", FieldType::Number)
                .with_section("Scheduling")
                .with_default("120")
                .with_description("The slower checks above stop this many days after a movie's theatrical release, so a film that never gets a streaming date isn't searched weekly forever.")
                .lock_if_env_set("RIVEN_SETTING__MOVIE_STREAMING_WINDOW_DAYS"),
            SettingField::new("logging_enabled", "Application logging", FieldType::Boolean)
                .with_section("Logging")
                .with_description("Turn application logging on or off.")
                .lock_if_env_set("RIVEN_SETTING__LOGGING_ENABLED"),
            SettingField::new("log_level", "Logging verbosity", FieldType::Select)
                .with_section("Logging")
                .with_default("info")
                .with_options(&["error", "warn", "info", "debug", "trace"])
                .with_description("Choose how verbose the application logs should be.")
                .lock_if_env_set("RIVEN_SETTING__LOG_LEVEL"),
            SettingField::new("log_rotation", "Log rotation", FieldType::Select)
                .with_section("Logging")
                .with_default("hourly")
                .with_options(&["hourly", "daily"])
                .with_description("Rotate log files on this schedule. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__LOG_ROTATION"),
            SettingField::new("log_max_files", "Retained log files", FieldType::Number)
                .with_section("Logging")
                .with_default("5")
                .with_description("Maximum number of rotated log files to keep on disk. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__LOG_MAX_FILES"),
            SettingField::new("log_directory", "Log directory", FieldType::Text)
                .with_section("Logging")
                .with_default("./logs")
                .with_placeholder("/logs")
                .with_description("Directory inside the container where rotating log files are written. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__LOG_DIRECTORY"),
            SettingField::new("vfs_debug_logging", "VFS debug logging", FieldType::Boolean)
                .with_section("Logging")
                .with_description("Log detailed virtual filesystem activity. Enable when troubleshooting file access issues.")
                .lock_if_env_set("RIVEN_SETTING__VFS_DEBUG_LOGGING"),
            SettingField::new("public_url", "Public URL", FieldType::Url)
                .with_section("Network & Security")
                .with_placeholder("https://riven.example.com")
                .with_description("External origin browsers use to reach Riven. Drives secure cookie flags, OIDC redirect URIs, and passkey relying-party ID. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__PUBLIC_URL"),
            SettingField::new("cors_allowed_origins", "Allowed CORS origins", FieldType::Text)
                .with_section("Network & Security")
                .with_placeholder("https://riven.example.com,https://app.example.com")
                .with_description("Comma-separated list of browser origins allowed to call the API cross-origin. Leave empty for permissive cookie-less CORS. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__CORS_ALLOWED_ORIGINS"),
            SettingField::new("password_login_mode", "Password sign-in", FieldType::Select)
                .with_section("Network & Security")
                .with_default("auto")
                .with_options(&["auto", "enabled", "disabled"])
                .with_description("Controls username/password sign-in for all users. 'auto' (recommended) automatically disables password login once an admin has a passkey or external auth (OIDC/Plex) linked. 'enabled' forces password login on for recovery. 'disabled' keeps password login off whenever an admin has passwordless auth.")
                .lock_if_env_set("RIVEN_SETTING__PASSWORD_LOGIN_MODE"),
            SettingField::new("gql_host", "API bind host", FieldType::Text)
                .with_section("Network & Security")
                .with_default("0.0.0.0")
                .with_placeholder("0.0.0.0")
                .with_description("Network interface the web UI and GraphQL API listen on (0.0.0.0 for all interfaces, 127.0.0.1 for loopback only). Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__GQL_HOST"),
            SettingField::new("gql_port", "API bind port", FieldType::Number)
                .with_section("Network & Security")
                .with_default("8080")
                .with_description("TCP port the web UI and GraphQL API listen on inside the container. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__GQL_PORT"),
            SettingField::new("media_port", "Dedicated media port", FieldType::Number)
                .with_section("Network & Security")
                .with_default("0")
                .with_description("Optional second listener port serving only /media/{id} without auth for local .strm players (publish on loopback only). 0 disables it. Takes effect after restart.")
                .lock_if_env_set("RIVEN_SETTING__MEDIA_PORT"),
            SettingField::new("memory_limit_mb", "Total cache memory limit (MB)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_placeholder("Auto (defaults)")
                .with_description("Soft total memory budget in MiB shared across all in-memory streaming and Usenet caches. Pools scale down proportionally when this cap is lower than their combined defaults. Leave blank for defaults. Takes effect after restart.")
                .lock_if_env_set("RIVEN_MEMORY_LIMIT_MB"),
            SettingField::new("read_ahead_cache_bytes", "VFS read-ahead cache (bytes)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_default("134217728")
                .with_description("In-memory read-ahead buffer size in bytes for VFS playback streams (default: 128 MiB = 134217728). Larger values smooth seeking on high-bitrate files. Takes effect after restart.")
                .lock_if_env_set("RIVEN_READ_AHEAD_CACHE_BYTES"),
            SettingField::new("usenet_cache_bytes", "Usenet segment cache (bytes)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_default("268435456")
                .with_description("In-memory cache size in bytes for decoded Usenet articles during streaming (default: 256 MiB = 268435456). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_CACHE_BYTES"),
            SettingField::new("usenet_meta_cache_bytes", "Usenet NZB metadata cache (bytes)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_default("8388608")
                .with_description("In-memory cache size in bytes for parsed NZB release metadata (default: 8 MiB = 8388608). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_META_CACHE_BYTES"),
            SettingField::new("usenet_nzb_cache_bytes", "Usenet NZB body cache (bytes)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_default("8388608")
                .with_description("In-memory cache size in bytes for raw NZB documents recently fetched from indexers (default: 8 MiB = 8388608). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_NZB_CACHE_BYTES"),
            SettingField::new("usenet_segment_size_cache_bytes", "Usenet segment size cache (bytes)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_default("16777216")
                .with_description("In-memory cache size in bytes storing known Usenet segment byte lengths to speed up seeking (default: 16 MiB = 16777216). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_SEGMENT_SIZE_CACHE_BYTES"),
            SettingField::new("usenet_nzb_cache_dir", "Usenet disk NZB cache directory", FieldType::Text)
                .with_section("Cache & Memory")
                .with_placeholder("/tmp/riven-nzb-cache")
                .with_description("Directory on disk where fetched NZB files are cached across restarts to avoid duplicate indexer downloads.")
                .lock_if_env_set("RIVEN_USENET_NZB_CACHE_DIR"),
            SettingField::new("usenet_nzb_cache_ttl_secs", "Usenet disk NZB cache TTL (seconds)", FieldType::Number)
                .with_section("Cache & Memory")
                .with_default("86400")
                .with_description("How long (in seconds) cached NZB files remain valid on disk before being pruned (default: 86400 = 24 hours).")
                .lock_if_env_set("RIVEN_USENET_NZB_CACHE_TTL_SECS"),
            SettingField::new("usenet_health_scan_interval_secs", "Usenet health scan interval (seconds)", FieldType::Number)
                .with_section("Usenet Maintenance")
                .with_default("1800")
                .with_description("How often (in seconds) the background scanner probes Usenet articles for missing/DMCA'd segments (default: 1800 = 30 minutes). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_HEALTH_SCAN_INTERVAL_SECS"),
            SettingField::new("usenet_health_scan_batch", "Usenet health scan batch size", FieldType::Number)
                .with_section("Usenet Maintenance")
                .with_default("5")
                .with_description("Maximum number of Usenet releases checked during each health-scan tick (default: 5). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_HEALTH_SCAN_BATCH"),
            SettingField::new("usenet_auto_repair", "Force Usenet auto-repair", FieldType::Boolean)
                .with_section("Usenet Maintenance")
                .with_default("false")
                .with_description("Automatically re-scrape and replace Usenet releases that fail health checks even if auto-repair is off in the Usenet plugin. Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_AUTO_REPAIR"),
            SettingField::new("usenet_repair_base_interval_secs", "Usenet repair base backoff (seconds)", FieldType::Number)
                .with_section("Usenet Maintenance")
                .with_default("3600")
                .with_description("Initial wait time in seconds before retrying repair of an unhealthy Usenet release (default: 3600 = 1 hour). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_REPAIR_BASE_INTERVAL_SECS"),
            SettingField::new("usenet_repair_max_cooldown_secs", "Usenet repair max cooldown (seconds)", FieldType::Number)
                .with_section("Usenet Maintenance")
                .with_default("604800")
                .with_description("Maximum exponential backoff cap in seconds between repair attempts for the same release (default: 604800 = 7 days). Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_REPAIR_MAX_COOLDOWN_SECS"),
            SettingField::new("usenet_disable_meta_compaction", "Disable Usenet metadata compaction", FieldType::Boolean)
                .with_section("Usenet Maintenance")
                .with_default("false")
                .with_description("Disable the background job that compacts legacy multi-file RAR segment metadata in the database. Takes effect after restart.")
                .lock_if_env_set("RIVEN_USENET_DISABLE_META_COMPACTION"),
            SettingField::new(STREMIO_BASE_URL_KEY, "Public URL", FieldType::Url)
                .with_section("Stremio")
                .with_placeholder("https://riven.example.com")
                .with_description("The public URL Riven is reachable at. Stremio needs an absolute address, so the manifest URL below can only be built once this is set."),
            SettingField::new(STREMIO_MANIFEST_URL_KEY, "Manifest URL", FieldType::Url)
                .with_section("Stremio")
                .read_only()
                .with_description("Paste this into Stremio's Addons page to make your library appear in the stream picker. Rotating the API key invalidates it."),
            SettingField::new("filesystem", "Filesystem", FieldType::Object)
                .with_section("Filesystem")
                .with_description("Where to mount Riven's virtual filesystem and any custom library views.")
                .with_fields(vec![
                    SettingField::new("mount_path", "Mount path", FieldType::Text)
                        .with_placeholder("/mount")
                        .with_description("Where the virtual filesystem should be mounted.")
                        .lock_if_env_set("RIVEN_SETTING__FILESYSTEM__MOUNT_PATH"),
                    SettingField::new("pin_dir", "Pinned storage directory", FieldType::Text)
                        .with_placeholder("/riven-pinned")
                        .with_description("Local folder (or separate disk mount) where pinned media files are saved while remaining mounted in the VFS.")
                        .lock_if_env_set("RIVEN_SETTING__FILESYSTEM__PIN_DIR"),
                    SettingField::new("pin_max_gb", "Max pinned storage (GB)", FieldType::Number)
                        .with_description("Maximum GiB budget allocated to pinned media files.")
                        .lock_if_env_set("RIVEN_SETTING__FILESYSTEM__PIN_MAX_GB"),
                    SettingField::new("pin_min_free_gb", "Minimum free disk reserve (GB)", FieldType::Number)
                        .with_description("Hard safety floor: pinning refuses to start or aborts if free space on the pinned storage disk drops below this reserve.")
                        .lock_if_env_set("RIVEN_SETTING__FILESYSTEM__PIN_MIN_FREE_GB"),
                    SettingField::new("pin_parallel_chunks", "Simultaneous pin chunks (0 = Auto)", FieldType::Number)
                        .with_description("How many 4 MiB chunks to download in parallel per pinned file. 0 = Auto (6 for Debrid; scales with Usenet primary connections, clamped 2–12). Set 1–16 to override manually.")
                        .lock_if_env_set("RIVEN_SETTING__FILESYSTEM__PIN_PARALLEL_CHUNKS"),
                    SettingField::new("pin_max_concurrent_items", "Max simultaneous pin items", FieldType::Number)
                        .with_description("Maximum number of media files to pin to local disk at the same time (1–8). Takes effect immediately.")
                        .lock_if_env_set("RIVEN_SETTING__FILESYSTEM__PIN_MAX_CONCURRENT_ITEMS"),
                    SettingField::new("library_profiles", "Library profiles", FieldType::Dictionary)
                        .with_description("Custom library folders that show a filtered subset of your content.")
                        .with_key_placeholder("profile_key")
                        .with_add_label("Add profile")
                        .with_item_fields(vec![
                            SettingField::new("name", "Name", FieldType::Text)
                                .required()
                                .with_description("Display name for this profile."),
                            SettingField::new("library_path", "Library path", FieldType::Text)
                                .required()
                                .with_placeholder("/anime")
                                .with_description("Virtual path prefix to expose for this profile."),
                            SettingField::new("enabled", "Enabled", FieldType::Boolean)
                                .with_description("Disable a profile without deleting its rules."),
                            SettingField::new("exclusive", "Exclusive", FieldType::Boolean)
                                .with_description("Hide these items from the main library — only show them under this profile."),
                            SettingField::new("filter_rules", "Filter rules", FieldType::Object)
                                .with_description("Only items matching these filters will appear in this profile.")
                                .with_fields(vec![
                                    SettingField::new("content_types", "Content types", FieldType::StringArray)
                                        .with_options(&["movie", "show"])
                                        .with_description("Restrict the profile to movies, shows, or both."),
                                    SettingField::new("genres", "Genres", FieldType::FilterArray)
                                        .with_dynamic_options(genres)
                                        .allow_custom_options()
                                        .with_description("Choose genres to include or exclude."),
                                    SettingField::new("networks", "Networks", FieldType::FilterArray)
                                        .with_dynamic_options(networks)
                                        .allow_custom_options()
                                        .with_description("Choose networks to include or exclude."),
                                    SettingField::new("languages", "Languages", FieldType::FilterArray)
                                        .with_dynamic_options(languages)
                                        .allow_custom_options()
                                        .with_description("Choose languages to include or exclude."),
                                    SettingField::new("countries", "Countries", FieldType::FilterArray)
                                        .with_dynamic_options(countries)
                                        .allow_custom_options()
                                        .with_description("Choose countries to include or exclude."),
                                    SettingField::new("content_ratings", "Content ratings", FieldType::FilterArray)
                                        .with_dynamic_options(content_ratings)
                                        .allow_custom_options()
                                        .with_description("Choose content ratings to include or exclude."),
                                    SettingField::new("min_year", "Min year", FieldType::Number)
                                        .with_description("Minimum release year for matching items."),
                                    SettingField::new("max_year", "Max year", FieldType::Number)
                                        .with_description("Maximum release year for matching items."),
                                    SettingField::new("min_rating", "Min rating", FieldType::Number)
                                        .with_description("Minimum numeric rating for matching items."),
                                    SettingField::new("max_rating", "Max rating", FieldType::Number)
                                        .with_description("Maximum numeric rating for matching items."),
                                    SettingField::new("is_anime", "Anime filter", FieldType::NullableBoolean)
                                        .with_bool_labels("Anime only", "Non-anime only")
                                        .with_description("Only anime, only non-anime, or leave unset for any item."),
                                ]),
                        ]),
                ]),
    ]
}

/// Effective general settings: defaults → stored DB overrides → container env
/// vars (env wins), then backend-derived values layered on top.
/// Single source of truth, shared by `settingsSections` and the writer.
async fn general_settings_values(addon_token: Option<&str>) -> Result<serde_json::Value> {
    let stored = repo::get_setting("general").await?;
    let effective = RivenSettings::load_with_db_override(stored.as_ref())
        .unwrap_or_else(|_| RivenSettings::default());

    let mut result = serde_json::json!({
        "dubbed_anime_only": effective.dubbed_anime_only,
        "attempt_unknown_downloads": effective.attempt_unknown_downloads,
        "retry_interval_secs": effective.retry_interval_secs,
        "maximum_scrape_attempts": effective.maximum_scrape_attempts,
        "schedule_offset_minutes": effective.schedule_offset_minutes,
        "unknown_air_date_offset_days": effective.unknown_air_date_offset_days,
        "reconcile_scheduled_reindexes": effective.reconcile_scheduled_reindexes,
        "movie_wait_for_streaming_date": effective.movie_wait_for_streaming_date,
        "movie_unknown_streaming_check_days": effective.movie_unknown_streaming_check_days,
        "movie_streaming_window_days": effective.movie_streaming_window_days,
        "logging_enabled": effective.logging_enabled,
        "log_level": effective.log_level,
        "log_rotation": effective.log_rotation,
        "log_max_files": effective.log_max_files,
        "log_directory": effective.log_directory,
        "vfs_debug_logging": effective.vfs_debug_logging,
        "public_url": effective.public_url,
        "cors_allowed_origins": effective.cors_allowed_origins,
        "password_login_mode": effective.password_login_mode,
        "gql_host": effective.gql_host,
        "gql_port": effective.gql_port,
        "media_port": effective.media_port,
        "memory_limit_mb": serde_json::Value::Null,
        "read_ahead_cache_bytes": 134_217_728_u64,
        "usenet_cache_bytes": 268_435_456_u64,
        "usenet_meta_cache_bytes": 8_388_608_u64,
        "usenet_nzb_cache_bytes": 8_388_608_u64,
        "usenet_segment_size_cache_bytes": 16_777_216_u64,
        "usenet_nzb_cache_dir": "",
        "usenet_nzb_cache_ttl_secs": 86_400_u64,
        "usenet_health_scan_interval_secs": 1_800_u64,
        "usenet_health_scan_batch": 5_i64,
        "usenet_auto_repair": false,
        "usenet_repair_base_interval_secs": 3_600_u64,
        "usenet_repair_max_cooldown_secs": 604_800_u64,
        "usenet_disable_meta_compaction": false,
        "filesystem": effective.filesystem,
        STREMIO_BASE_URL_KEY: "",
    });

    if let (Some(obj), Some(stored_obj)) = (
        result.as_object_mut(),
        stored.as_ref().and_then(serde_json::Value::as_object),
    ) {
        if let Some(stremio_base) = stored_obj.get(STREMIO_BASE_URL_KEY) {
            obj.insert(STREMIO_BASE_URL_KEY.to_string(), stremio_base.clone());
        }
        for &(json_key, _) in riven_core::settings::GENERAL_ENV_FALLBACK_KEYS {
            if let Some(v) = stored_obj.get(json_key) {
                obj.insert(json_key.to_string(), v.clone());
            }
        }
    }

    // Layer standalone container env vars on top so env vars always win.
    if let Some(obj) = result.as_object_mut() {
        for &(json_key, env_var) in riven_core::settings::GENERAL_ENV_FALLBACK_KEYS {
            if let Ok(raw) = std::env::var(env_var) {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let typed = match json_key {
                    "usenet_auto_repair" | "usenet_disable_meta_compaction" => {
                        serde_json::Value::Bool(matches!(
                            trimmed.to_ascii_lowercase().as_str(),
                            "1" | "true" | "yes" | "on"
                        ))
                    }
                    "usenet_nzb_cache_dir" => serde_json::Value::String(trimmed.to_string()),
                    _ => trimmed
                        .parse::<u64>()
                        .map(Into::into)
                        .unwrap_or_else(|_| serde_json::Value::String(trimmed.to_string())),
                };
                obj.insert(json_key.to_string(), typed);
            }
        }
    }

    // Derived last, so a value a client previously round-tripped into the
    // stored blob can never shadow the real one.
    if let Some(obj) = result.as_object_mut() {
        let base_url = obj
            .get(STREMIO_BASE_URL_KEY)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let manifest_url =
            riven_core::stremio::manifest_url(base_url, addon_token).unwrap_or_default();
        obj.insert(
            STREMIO_MANIFEST_URL_KEY.to_string(),
            serde_json::Value::String(manifest_url),
        );
    }
    Ok(result)
}

/// Build the instance-wide "general" settings section. `addon_token` is the
/// Stremio addon token for this instance (`None` when the API is unauthenticated).
pub(crate) async fn build_general_section(addon_token: Option<&str>) -> Result<SettingsSection> {
    let options = match repo::list_filesystem_library_filter_options().await {
        Ok(options) => options,
        Err(error) => {
            tracing::warn!(%error, "could not load filesystem library filter options");
            Default::default()
        }
    };
    let schema = general_settings_schema_fields(options);
    Ok(SettingsSection {
        id: "general".to_string(),
        title: "General".to_string(),
        kind: "general".to_string(),
        schema: serde_json::to_value(&schema).unwrap_or(serde_json::Value::Array(vec![])),
        values: general_settings_values(addon_token).await?,
        category: None,
        enabled: None,
        valid: None,
        configured: None,
        missing_required_fields: Vec::new(),
        version: None,
    })
}
