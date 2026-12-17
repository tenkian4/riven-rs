mod app;
mod filesystem;
mod oidc;
mod plugin;

pub use app::{
    GENERAL_ENV_FALLBACK_KEYS, RivenSettings, env_or_db, sync_env_fallbacks_from_general,
};
pub use filesystem::{
    DEFAULT_PIN_DIR, DEFAULT_PIN_MAX_CONCURRENT_ITEMS, DEFAULT_PIN_MAX_GB, DEFAULT_PIN_MIN_FREE_GB,
    DEFAULT_PIN_PARALLEL_CHUNKS, FilesystemContentType, FilesystemFilterRules,
    FilesystemFilterSelection, FilesystemItemMetadata, FilesystemLibraryProfile,
    FilesystemSettings, LibraryEntries, LibraryProfileMembership,
};
pub use oidc::OidcProviderSettings;
pub use plugin::PluginSettings;

#[cfg(test)]
mod tests;
