use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use serde::{Deserialize, Serialize};

use super::{FilesystemSettings, OidcProviderSettings};

/// Mapping from general-settings JSON keys to their standalone container
/// environment variable names (settings read outside `RivenSettings`).
pub const GENERAL_ENV_FALLBACK_KEYS: &[(&str, &str)] = &[
    ("memory_limit_mb", "RIVEN_MEMORY_LIMIT_MB"),
    ("read_ahead_cache_bytes", "RIVEN_READ_AHEAD_CACHE_BYTES"),
    ("usenet_cache_bytes", "RIVEN_USENET_CACHE_BYTES"),
    ("usenet_meta_cache_bytes", "RIVEN_USENET_META_CACHE_BYTES"),
    ("usenet_nzb_cache_bytes", "RIVEN_USENET_NZB_CACHE_BYTES"),
    (
        "usenet_segment_size_cache_bytes",
        "RIVEN_USENET_SEGMENT_SIZE_CACHE_BYTES",
    ),
    ("usenet_nzb_cache_dir", "RIVEN_USENET_NZB_CACHE_DIR"),
    (
        "usenet_nzb_cache_ttl_secs",
        "RIVEN_USENET_NZB_CACHE_TTL_SECS",
    ),
    (
        "usenet_health_scan_interval_secs",
        "RIVEN_USENET_HEALTH_SCAN_INTERVAL_SECS",
    ),
    ("usenet_health_scan_batch", "RIVEN_USENET_HEALTH_SCAN_BATCH"),
    ("usenet_auto_repair", "RIVEN_USENET_AUTO_REPAIR"),
    (
        "usenet_repair_base_interval_secs",
        "RIVEN_USENET_REPAIR_BASE_INTERVAL_SECS",
    ),
    (
        "usenet_repair_max_cooldown_secs",
        "RIVEN_USENET_REPAIR_MAX_COOLDOWN_SECS",
    ),
    (
        "usenet_disable_meta_compaction",
        "RIVEN_USENET_DISABLE_META_COMPACTION",
    ),
];

static RUNTIME_DB_FALLBACKS: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();

/// Refresh the process-wide DB fallback map from the stored `general` settings
/// JSON. Environment variables ALWAYS take precedence when read via [`env_or_db`].
pub fn sync_env_fallbacks_from_general(general: &serde_json::Value) {
    let mut map = HashMap::new();
    if let Some(obj) = general.as_object() {
        for &(json_key, env_var) in GENERAL_ENV_FALLBACK_KEYS {
            if let Some(val) = obj.get(json_key) {
                let as_str = match val {
                    serde_json::Value::String(s) => Some(s.trim().to_string()),
                    serde_json::Value::Number(n) => Some(n.to_string()),
                    serde_json::Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                };
                if let Some(s) = as_str
                    && !s.is_empty()
                {
                    map.insert(env_var.to_string(), s);
                }
            }
        }
    }
    let lock = RUNTIME_DB_FALLBACKS.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut guard) = lock.write() {
        *guard = map;
    }
}

/// Read a standalone env-backed setting with strict precedence:
/// container environment variable first, then DB-configured UI fallback.
pub fn env_or_db(env_var: &str) -> Option<String> {
    if let Ok(val) = std::env::var(env_var) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    RUNTIME_DB_FALLBACKS
        .get()
        .and_then(|lock| lock.read().ok())
        .and_then(|map| map.get(env_var).cloned())
        .filter(|v| !v.trim().is_empty())
}

/// Core application settings, loaded from environment variables.
/// Prefix: RIVEN_SETTING__
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RivenSettings {
    pub database_url: String,
    pub redis_url: String,
    /// Enable debug logging for the virtual file system.
    pub vfs_debug_logging: bool,
    pub filesystem: FilesystemSettings,
    /// **UNSAFE.** If true, all Redis data is removed on application startup.
    pub unsafe_wipe_redis_on_startup: bool,
    /// **UNSAFE.** If true, the database is wiped on application startup.
    pub unsafe_wipe_database_on_startup: bool,
    /// Master switch for application logging.
    pub logging_enabled: bool,
    /// Logging level (off, error, warn, info, debug, trace).
    pub log_level: String,
    /// Rolling-file rotation cadence ("hourly" or "daily").
    pub log_rotation: String,
    /// Maximum number of rotated log files to retain on disk.
    pub log_max_files: usize,
    pub log_directory: String,
    /// Host/interface the GraphQL server binds to. Default `0.0.0.0` (all
    /// interfaces) preserves prior behavior. Set to `127.0.0.1` for
    /// loopback-only.
    pub gql_host: String,
    pub gql_port: u16,
    /// Port of a second listener, on `gql_host`, that serves `/media/{id}` and
    /// nothing else, with no credential asked for: whoever reaches it is
    /// trusted by where it is, so publish it on loopback only. `0`, the
    /// default, leaves it off. A `.strm` library names its addresses here.
    pub media_port: u16,
    pub dubbed_anime_only: bool,
    /// When true, torrents with unknown cache status are included as download candidates.
    /// Defaults to false because attempting unknown torrents degrades performance.
    pub attempt_unknown_downloads: bool,

    /// Retry items that have been stuck (failed_attempts > 0) for longer than
    /// this many seconds. 0 = disabled. Default: 600 (10 m). Controls the
    /// global retry-library scan cadence.
    pub retry_interval_secs: u64,
    /// Hard ceiling on consecutive scrape/index failures before an item is
    /// transitioned to `Failed` and excluded from further retry cycles. `0`
    /// disables the cap (retry forever, subject only to the cooldown
    /// back-off).
    pub maximum_scrape_attempts: u32,
    /// Minutes to wait after a known release/air date before re-indexing.
    pub schedule_offset_minutes: u64,
    /// Fallback delay when an unreleased/ongoing item has no known future air date.
    pub unknown_air_date_offset_days: u64,
    /// When true (default), reconcile the index queue's scheduled-reindex
    /// entries against the database on startup and on every retry-library
    /// tick: a continuing show or unreleased item that should have a pending
    /// reindex scheduled but doesn't (its Redis entry was lost — a restart
    /// without persistence, an eviction, a bug) gets a fresh one scheduled
    /// rather than silently never being rechecked again. Set to false to
    /// disable if this sweep ever needs to be ruled out as a cause of
    /// unexpected load.
    pub reconcile_scheduled_reindexes: bool,
    /// Movies: once TMDB lists a streaming (Digital/Physical) release date,
    /// do not search for the movie before it.
    pub movie_wait_for_streaming_date: bool,
    /// Movies with no streaming date listed yet: search at most this often
    /// (days) after the theatrical release. `0` = the normal retry rate.
    pub movie_unknown_streaming_check_days: u64,
    /// The slow checks end this many days after the theatrical release.
    pub movie_streaming_window_days: u64,

    /// Bearer token / API key required on the GraphQL endpoint.
    /// Empty string means no authentication is enforced.
    pub api_key: String,
    /// Public origin browsers reach riven at, e.g. `https://riven.example.com`.
    ///
    /// Auth derives cookie security, trusted redirect targets and the
    /// passkey relying-party ID from it, so it must be a hostname a browser can
    /// resolve. When unset, `resolve_public_url` in `riven-app` falls back to
    /// `ORIGIN` and then to the bind address — substituting loopback when that
    /// bind host is a wildcard, since `0.0.0.0` is not an origin. A wildcard set
    /// here explicitly is refused at startup rather than silently rewritten.
    pub public_url: String,

    /// Comma-separated list of allowed CORS origins for the API.
    /// Empty = fall back to permissive CORS (logs a warning on startup).
    pub cors_allowed_origins: String,

    /// Controls username/password sign-in: "auto" (disable for all users once
    /// an admin has a passkey or linked external auth), "enabled" (force on),
    /// or "disabled" (keep off whenever an admin has passwordless auth).
    pub password_login_mode: String,

    /// Explicit allow-list of plugin names that are enabled by default. When
    /// `None`, every discovered plugin defaults to enabled if it has effective
    /// settings (legacy behaviour). When `Some(list)`, only plugins in the list
    /// (plus `tmdb` and `tvdb`, which are permanently enabled) default to
    /// enabled. Per-plugin DB overrides still win in either mode.
    pub enabled_plugins: Option<Vec<String>>,

    /// Sign-in providers for any OIDC-compliant identity provider (PocketID,
    /// Authelia, Keycloak, Authentik, Zitadel, ...). A JSON array, e.g.
    /// `[{"id":"pocketid","name":"PocketID","issuer":"https://pocketid.example.com","client_id":"...","client_secret":"..."}]`.
    /// Each entry's endpoints are resolved via OIDC discovery at startup — a
    /// provider that fails discovery (unreachable, not actually OIDC) is
    /// logged and skipped rather than failing the whole instance, since these
    /// are all optional sign-in methods layered on top of the built-in
    /// password/passkey/Plex ones.
    #[serde(deserialize_with = "super::oidc::deserialize_providers")]
    pub oidc_providers: Vec<OidcProviderSettings>,
}

impl Default for RivenSettings {
    fn default() -> Self {
        Self {
            database_url: "postgresql://localhost/riven".into(),
            redis_url: "redis://localhost:6379".into(),
            vfs_debug_logging: false,
            filesystem: FilesystemSettings::default(),
            unsafe_wipe_redis_on_startup: false,
            unsafe_wipe_database_on_startup: false,
            logging_enabled: true,
            log_level: "info".into(),
            log_rotation: "hourly".into(),
            log_max_files: 5,
            log_directory: "./logs".into(),
            gql_host: "0.0.0.0".into(),
            gql_port: 8080,
            media_port: 0,
            dubbed_anime_only: false,
            attempt_unknown_downloads: false,
            retry_interval_secs: 60 * 10, // 10 minutes
            maximum_scrape_attempts: 0,
            schedule_offset_minutes: 30,
            unknown_air_date_offset_days: 7,
            reconcile_scheduled_reindexes: true,
            movie_wait_for_streaming_date: true,
            movie_unknown_streaming_check_days: 7,
            movie_streaming_window_days: 120,
            api_key: String::new(),
            public_url: String::new(),
            cors_allowed_origins: String::new(),
            password_login_mode: "auto".into(),
            enabled_plugins: None,
            oidc_providers: Vec::new(),
        }
    }
}

/// Plugins that are always enabled by default; required for core indexing flows.
pub const PERMANENTLY_ENABLED_PLUGINS: &[&str] = &["tmdb", "tvdb"];

impl RivenSettings {
    /// Returns the default `enabled` flag for a plugin given the current
    /// `enabled_plugins` allow-list. Permanently-enabled plugins are always
    /// enabled. When no allow-list is configured, falls back to
    /// `fallback_default`.
    pub fn plugin_enabled_default(&self, plugin_name: &str, fallback_default: bool) -> bool {
        if PERMANENTLY_ENABLED_PLUGINS.contains(&plugin_name) {
            return true;
        }
        match &self.enabled_plugins {
            Some(list) => list.iter().any(|n| n == plugin_name),
            None => fallback_default,
        }
    }

    pub fn load() -> anyhow::Result<Self> {
        let settings: Self = Figment::new()
            .merge(Serialized::defaults(Self::default()))
            .merge(Env::prefixed("RIVEN_SETTING__").split("__"))
            .extract()?;
        Ok(settings)
    }

    /// Load settings with strict precedence: Defaults → DB (`general`) → Environment (`RIVEN_SETTING__*`).
    /// Environment variables always win over DB/UI overrides.
    pub fn load_with_db_override(db_override: Option<&serde_json::Value>) -> anyhow::Result<Self> {
        let mut base = Self::default();
        if let Some(db) = db_override {
            base.apply_general_db_override(db);
        }
        let settings: Self = Figment::new()
            .merge(Serialized::defaults(base))
            .merge(Env::prefixed("RIVEN_SETTING__").split("__"))
            .extract()?;
        Ok(settings)
    }

    pub fn apply_general_db_override(&mut self, value: &serde_json::Value) {
        let Some(settings) = value.as_object() else {
            return;
        };

        if let Some(filesystem) = settings
            .get("filesystem")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
        {
            self.filesystem = filesystem;
        }

        set_if_some(
            &mut self.dubbed_anime_only,
            setting_bool(settings, "dubbed_anime_only"),
        );
        set_if_some(
            &mut self.attempt_unknown_downloads,
            setting_bool(settings, "attempt_unknown_downloads"),
        );
        set_if_some(
            &mut self.retry_interval_secs,
            setting_u64(settings, "retry_interval_secs"),
        );
        set_if_some(
            &mut self.maximum_scrape_attempts,
            setting_u32(settings, "maximum_scrape_attempts"),
        );
        set_if_some(
            &mut self.schedule_offset_minutes,
            setting_u64(settings, "schedule_offset_minutes"),
        );
        set_if_some(
            &mut self.unknown_air_date_offset_days,
            setting_u64(settings, "unknown_air_date_offset_days"),
        );
        set_if_some(
            &mut self.movie_wait_for_streaming_date,
            setting_bool(settings, "movie_wait_for_streaming_date"),
        );
        set_if_some(
            &mut self.movie_unknown_streaming_check_days,
            setting_u64(settings, "movie_unknown_streaming_check_days"),
        );
        set_if_some(
            &mut self.movie_streaming_window_days,
            setting_u64(settings, "movie_streaming_window_days"),
        );
        set_if_some(
            &mut self.logging_enabled,
            setting_bool(settings, "logging_enabled"),
        );
        set_if_some(&mut self.log_level, setting_string(settings, "log_level"));
        set_if_some(
            &mut self.log_rotation,
            setting_string(settings, "log_rotation"),
        );
        set_if_some(
            &mut self.log_max_files,
            setting_u64(settings, "log_max_files").and_then(|value| value.try_into().ok()),
        );
        set_if_some(
            &mut self.vfs_debug_logging,
            setting_bool(settings, "vfs_debug_logging"),
        );
        set_if_some(
            &mut self.log_directory,
            setting_non_empty_string(settings, "log_directory"),
        );
        set_if_some(
            &mut self.reconcile_scheduled_reindexes,
            setting_bool(settings, "reconcile_scheduled_reindexes"),
        );
        set_if_some(&mut self.public_url, setting_string(settings, "public_url"));
        set_if_some(
            &mut self.cors_allowed_origins,
            setting_string(settings, "cors_allowed_origins"),
        );
        set_if_some(
            &mut self.password_login_mode,
            setting_non_empty_string(settings, "password_login_mode")
                .map(|v| v.trim().to_ascii_lowercase())
                .filter(|v| matches!(v.as_str(), "auto" | "enabled" | "disabled")),
        );
        set_if_some(
            &mut self.gql_host,
            setting_non_empty_string(settings, "gql_host"),
        );
        set_if_some(
            &mut self.gql_port,
            setting_u64(settings, "gql_port")
                .filter(|&v| v > 0)
                .and_then(|value| value.try_into().ok()),
        );
        set_if_some(
            &mut self.media_port,
            setting_u64(settings, "media_port").and_then(|value| value.try_into().ok()),
        );
    }
}

fn setting_bool(settings: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<bool> {
    let value = settings.get(key)?;
    value
        .as_bool()
        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
}

fn setting_u64(settings: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<u64> {
    let value = settings.get(key)?;
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
}

fn setting_u32(settings: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<u32> {
    setting_u64(settings, key).and_then(|value| value.try_into().ok())
}

fn setting_string(
    settings: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<String> {
    settings.get(key)?.as_str().map(str::to_string)
}

fn setting_non_empty_string(
    settings: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<String> {
    setting_string(settings, key).filter(|s| !s.trim().is_empty())
}

fn set_if_some<T>(slot: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *slot = value;
    }
}
