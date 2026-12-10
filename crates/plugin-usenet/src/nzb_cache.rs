//! Keeps fetched NZB documents across restarts and across concurrent callers.
//!
//! The in-memory body cache is small next to a large release's NZB and empties
//! on every restart, so a release that is offered again after a restart, or
//! twice at once, used to be downloaded from the indexer each time. Indexers
//! flag an account that downloads the same NZB repeatedly, so the document is
//! kept on disk for a day and concurrent callers for one release share a single
//! fetch.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DIR_ENV: &str = "RIVEN_USENET_NZB_CACHE_DIR";
const TTL_ENV: &str = "RIVEN_USENET_NZB_CACHE_TTL_SECS";
const DEFAULT_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// How often a write also sweeps expired documents out of the directory.
const PRUNE_INTERVAL_SECS: u64 = 10 * 60;

pub(crate) fn cache_dir() -> PathBuf {
    riven_core::settings::env_or_db(DIR_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("riven-nzb-cache"))
}

pub(crate) fn ttl() -> Duration {
    riven_core::settings::env_or_db(TTL_ENV)
        .and_then(|v| v.parse::<u64>().ok())
        .map_or(DEFAULT_TTL, Duration::from_secs)
}

/// The file for `info_hash`, or `None` if the hash is not a plain token — it
/// becomes a file name, so anything that could escape the directory is refused.
fn path_for(dir: &Path, info_hash: &str) -> Option<PathBuf> {
    let plain = !info_hash.is_empty()
        && info_hash
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    plain.then(|| dir.join(format!("{info_hash}.nzb")))
}

fn is_fresh(modified: SystemTime, ttl: Duration) -> bool {
    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age < ttl)
}

/// The cached document for `info_hash`, if one was stored within `ttl`.
pub(crate) async fn read(dir: &Path, info_hash: &str, ttl: Duration) -> Option<String> {
    let path = path_for(dir, info_hash)?;
    let modified = tokio::fs::metadata(&path).await.ok()?.modified().ok()?;
    if !is_fresh(modified, ttl) {
        return None;
    }
    tokio::fs::read_to_string(&path).await.ok()
}

/// Stores `body` for `info_hash`. Best effort: a cache that cannot be written
/// only costs a refetch, so failures are logged and otherwise ignored.
pub(crate) async fn write(dir: &Path, info_hash: &str, body: &str, ttl: Duration) {
    let Some(path) = path_for(dir, info_hash) else {
        return;
    };
    if let Err(error) = tokio::fs::create_dir_all(dir).await {
        tracing::debug!(%error, "nzb disk cache: cannot create directory");
        return;
    }
    // Rename into place so a reader never sees a half-written document.
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    if let Err(error) = tokio::fs::write(&tmp, body).await {
        tracing::debug!(%error, "nzb disk cache: write failed");
        drop(tokio::fs::remove_file(&tmp).await);
        return;
    }
    if let Err(error) = tokio::fs::rename(&tmp, &path).await {
        tracing::debug!(%error, "nzb disk cache: rename failed");
        drop(tokio::fs::remove_file(&tmp).await);
        return;
    }
    prune_if_due(dir, ttl).await;
}

async fn prune_if_due(dir: &Path, ttl: Duration) {
    static LAST_PRUNE: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let last = LAST_PRUNE.load(Ordering::Relaxed);
    if now.saturating_sub(last) < PRUNE_INTERVAL_SECS
        || LAST_PRUNE
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return;
    }
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let expired = entry
            .metadata()
            .await
            .ok()
            .and_then(|m| m.modified().ok())
            .is_some_and(|modified| !is_fresh(modified, ttl));
        if expired {
            drop(tokio::fs::remove_file(entry.path()).await);
        }
    }
}

/// One fetch per key at a time: later callers wait for the first, then find
/// its result in the cache instead of fetching it again.
#[derive(Default)]
pub(crate) struct SingleFlight {
    keys: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

pub(crate) struct FlightGuard<'a> {
    // Declared first so the lock is released before the entry is reconsidered.
    _held: tokio::sync::OwnedMutexGuard<()>,
    flight: &'a SingleFlight,
    key: String,
}

impl SingleFlight {
    pub(crate) async fn lock(&self, key: &str) -> FlightGuard<'_> {
        let slot = {
            let mut keys = self.keys.lock().unwrap_or_else(|p| p.into_inner());
            keys.entry(key.to_string()).or_default().clone()
        };
        FlightGuard {
            _held: slot.lock_owned().await,
            flight: self,
            key: key.to_string(),
        }
    }
}

impl Drop for FlightGuard<'_> {
    fn drop(&mut self) {
        let mut keys = self.flight.keys.lock().unwrap_or_else(|p| p.into_inner());
        // The map's own handle and the one inside this guard: nobody is waiting.
        if keys
            .get(&self.key)
            .is_some_and(|s| Arc::strong_count(s) <= 2)
        {
            keys.remove(&self.key);
        }
    }
}

pub(crate) fn flight() -> &'static SingleFlight {
    static F: OnceLock<SingleFlight> = OnceLock::new();
    F.get_or_init(SingleFlight::default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "riven-nzb-cache-test-{name}-{}",
            std::process::id()
        ));
        drop(std::fs::remove_dir_all(&dir));
        dir
    }

    #[tokio::test]
    async fn a_written_document_is_read_back() {
        let dir = scratch("roundtrip");
        write(&dir, "nzb-abc123", "<nzb/>", DEFAULT_TTL).await;
        assert_eq!(
            read(&dir, "nzb-abc123", DEFAULT_TTL).await.as_deref(),
            Some("<nzb/>")
        );
        drop(std::fs::remove_dir_all(&dir));
    }

    #[tokio::test]
    async fn an_expired_document_is_not_served() {
        let dir = scratch("expired");
        write(&dir, "nzb-abc123", "<nzb/>", DEFAULT_TTL).await;
        assert_eq!(read(&dir, "nzb-abc123", Duration::ZERO).await, None);
        drop(std::fs::remove_dir_all(&dir));
    }

    #[tokio::test]
    async fn a_hash_that_could_escape_the_directory_is_refused() {
        let dir = scratch("traversal");
        write(&dir, "../escape", "<nzb/>", DEFAULT_TTL).await;
        assert_eq!(read(&dir, "../escape", DEFAULT_TTL).await, None);
        assert!(!dir.parent().unwrap().join("escape.nzb").exists());
        drop(std::fs::remove_dir_all(&dir));
    }

    #[tokio::test]
    async fn concurrent_callers_for_one_key_fetch_once() {
        let dir = scratch("single-flight");
        let flight = Arc::new(SingleFlight::default());
        let fetches = Arc::new(AtomicUsize::new(0));
        let mut tasks = Vec::new();
        for _ in 0..8 {
            let (flight, fetches, dir) = (flight.clone(), fetches.clone(), dir.clone());
            tasks.push(tokio::spawn(async move {
                let _guard = flight.lock("nzb-shared").await;
                if read(&dir, "nzb-shared", DEFAULT_TTL).await.is_some() {
                    return;
                }
                fetches.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
                write(&dir, "nzb-shared", "<nzb/>", DEFAULT_TTL).await;
            }));
        }
        for task in tasks {
            task.await.unwrap();
        }
        assert_eq!(fetches.load(Ordering::SeqCst), 1);
        assert!(flight.keys.lock().unwrap().is_empty());
        drop(std::fs::remove_dir_all(&dir));
    }
}
