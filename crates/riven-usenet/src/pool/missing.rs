//! Message-ids every provider has reported as `430`.

use std::num::NonZeroUsize;
use std::time::Duration;

use lru::LruCache;
use parking_lot::Mutex;
use tokio::time::Instant;

/// Entries retained before the oldest is forgotten.
const DEFAULT_CAPACITY: usize = 50_000;

/// How long a message-id stays believed-missing before it is probed again.
///
/// An article that every provider has genuinely dropped does not come back, so
/// the entry exists to spare the playback path a round trip per read. But
/// "every provider said 430" is also what a provider-side spool glitch, a
/// mid-rotation backend, or an account problem misreported as `430` looks like
/// — and those *do* come back. Without an expiry a minute of provider trouble
/// marked an article dead for the lifetime of the process, and the only way
/// back was a restart.
///
/// Thirty minutes keeps repeated seeks/pauses across a stream from re-querying
/// dead segments while still recovering after transient backend issues.
const MISSING_TTL: Duration = Duration::from_secs(30 * 60);

pub struct MissingCache {
    inner: Mutex<LruCache<String, Instant>>,
    ttl: Duration,
}

impl Default for MissingCache {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }
}

impl MissingCache {
    fn with_capacity(capacity: usize) -> Self {
        let capacity = NonZeroUsize::new(capacity).unwrap_or(NonZeroUsize::MIN);
        Self {
            inner: Mutex::new(LruCache::new(capacity)),
            ttl: MISSING_TTL,
        }
    }

    /// True while this id is still believed missing. An entry past its TTL is
    /// dropped here rather than swept, so a stale belief costs one probe and
    /// then corrects itself.
    pub fn contains(&self, message_id: &str) -> bool {
        let mut inner = self.inner.lock();
        let Some(recorded) = inner.peek(message_id) else {
            return false;
        };
        if recorded.elapsed() < self.ttl {
            return true;
        }
        inner.pop(message_id);
        false
    }

    pub fn insert(&self, message_id: &str) {
        self.inner
            .lock()
            .put(message_id.to_string(), Instant::now());
    }

    /// Entries still within their TTL. Walks the map rather than reporting its
    /// raw size, because this feeds the `dead_segments` figure the health view
    /// shows and expired entries are not dead segments.
    pub fn len(&self) -> usize {
        let inner = self.inner.lock();
        inner
            .iter()
            .filter(|(_, recorded)| recorded.elapsed() < self.ttl)
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Entries retained per backbone before the oldest is forgotten.
const BACKBONE_MISSING_CAPACITY: usize = 10_000;

/// How long a per-backbone `430` answer stays cached before that backbone is
/// probed again. Shorter than [`MISSING_TTL`] because a single backbone can
/// lag propagation slightly behind another.
const BACKBONE_MISSING_TTL: Duration = Duration::from_secs(5 * 60);

/// Resolve a provider hostname to its canonical Usenet backbone identifier so
/// multiple providers sharing the same upstream spool don't repeat `430`
/// round-trips for the same article. Returns `None` for unknown hosts or local
/// addresses so unrelated providers are never falsely conflated.
pub fn backbone_for_host(host: &str) -> Option<&'static str> {
    let normalized = host.trim().trim_end_matches('.').to_ascii_lowercase();
    const BACKBONE_SUFFIXES: &[(&str, &str)] = &[
        // Omicron / Highwinds
        ("newsgroup.ninja", "omicron"),
        ("newshosting.com", "omicron"),
        ("eweka.nl", "omicron"),
        ("easynews.com", "omicron"),
        ("usenetserver.com", "omicron"),
        ("astraweb.com", "omicron"),
        ("pureusenet.nl", "omicron"),
        ("sunnyusenet.com", "omicron"),
        ("xlned.com", "omicron"),
        ("usenetbucket.com", "omicron"),
        ("fastusenet.org", "omicron"),
        ("bintube.com", "omicron"),
        ("newsleecher.com", "omicron"),
        ("extremeusenet.nl", "omicron"),
        // UsenetExpress
        ("newsdemon.com", "usenetexpress"),
        ("usenetexpress.com", "usenetexpress"),
        ("newsgroupdirect.com", "usenetexpress"),
        ("thundernews.com", "usenetexpress"),
        ("thecubenet.com", "usenetexpress"),
        ("usenetprime.com", "usenetexpress"),
        ("maximumusenet.com", "usenetexpress"),
        ("usenetnews.net", "usenetexpress"),
        // Abavia
        ("xsnews.nl", "abavia"),
        ("cheapnews.eu", "abavia"),
        ("bulknews.eu", "abavia"),
        ("easyusenet.nl", "abavia"),
        // Independent backbones
        ("usenet.farm", "usenetfarm"),
        ("vipernews.com", "vipernews"),
    ];
    for &(suffix, backbone) in BACKBONE_SUFFIXES {
        if normalized == suffix || normalized.ends_with(&format!(".{suffix}")) {
            return Some(backbone);
        }
    }
    None
}

/// Per-backbone negative cache for `430` responses so sibling providers on the
/// same backbone skip redundant network probes.
pub struct BackboneMissingCache {
    inner: Mutex<LruCache<String, Instant>>,
    ttl: Duration,
}

impl Default for BackboneMissingCache {
    fn default() -> Self {
        Self::with_capacity(BACKBONE_MISSING_CAPACITY)
    }
}

impl BackboneMissingCache {
    fn with_capacity(capacity: usize) -> Self {
        let capacity = NonZeroUsize::new(capacity).unwrap_or(NonZeroUsize::MIN);
        Self {
            inner: Mutex::new(LruCache::new(capacity)),
            ttl: BACKBONE_MISSING_TTL,
        }
    }

    fn key(backbone: &str, message_id: &str) -> String {
        format!("{backbone}\n{message_id}")
    }

    pub fn contains(&self, backbone: &str, message_id: &str) -> bool {
        let k = Self::key(backbone, message_id);
        let mut inner = self.inner.lock();
        let Some(recorded) = inner.peek(&k) else {
            return false;
        };
        if recorded.elapsed() < self.ttl {
            return true;
        }
        inner.pop(&k);
        false
    }

    pub fn insert(&self, backbone: &str, message_id: &str) {
        self.inner
            .lock()
            .put(Self::key(backbone, message_id), Instant::now());
    }

    pub fn remove(&self, backbone: &str, message_id: &str) {
        self.inner.lock().pop(&Self::key(backbone, message_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_oldest_beyond_capacity() {
        let cache = MissingCache::with_capacity(2);
        cache.insert("a");
        cache.insert("b");
        assert!(cache.contains("a"));
        cache.insert("c");
        assert!(!cache.contains("a"));
        assert!(cache.contains("b"));
        assert!(cache.contains("c"));
    }

    /// The regression this TTL exists for: a provider blip that answers `430`
    /// for a live article must not mark it dead until the process restarts.
    #[tokio::test(start_paused = true)]
    async fn a_missing_id_is_probed_again_once_its_ttl_expires() {
        let cache = MissingCache::with_capacity(8);
        assert_eq!(MISSING_TTL, Duration::from_secs(1800));
        cache.insert("blip@test");
        assert!(cache.contains("blip@test"));
        assert_eq!(cache.len(), 1);

        tokio::time::advance(Duration::from_secs(1799)).await;
        assert!(cache.contains("blip@test"), "still inside the TTL");

        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(!cache.contains("blip@test"));
        assert_eq!(cache.len(), 0, "an expired entry is not a dead segment");
    }

    #[test]
    fn backbone_mapping_groups_same_backbone_hosts_and_separates_independent_ones() {
        assert_eq!(backbone_for_host("news.newsgroup.ninja"), Some("omicron"));
        assert_eq!(backbone_for_host("news.newshosting.com"), Some("omicron"));
        assert_eq!(
            backbone_for_host("news.newsdemon.com"),
            Some("usenetexpress")
        );
        assert_eq!(backbone_for_host("eu.newsdemon.com"), Some("usenetexpress"));
        assert_ne!(
            backbone_for_host("news.newsgroup.ninja"),
            backbone_for_host("news.newsdemon.com")
        );
        assert_eq!(backbone_for_host("127.0.0.1"), None);
    }

    #[tokio::test(start_paused = true)]
    async fn backbone_missing_cache_isolates_backbones_and_expires() {
        let cache = BackboneMissingCache::with_capacity(8);
        cache.insert("omicron", "seg-1@test");
        assert!(cache.contains("omicron", "seg-1@test"));
        assert!(!cache.contains("usenetexpress", "seg-1@test"));

        tokio::time::advance(BACKBONE_MISSING_TTL + Duration::from_secs(1)).await;
        assert!(!cache.contains("omicron", "seg-1@test"));
    }
}
