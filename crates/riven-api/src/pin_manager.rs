//! Background worker and storage manager for pinning media files to local disk.
//!
//! Pinned files live in a flat, ID-keyed layout (`{pin_dir}/{entry_id}.{ext}`)
//! while remaining transparently served through the existing FUSE VFS mount.

use std::collections::HashSet;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use dashmap::DashMap;
use futures::stream::{self, StreamExt};
use riven_core::settings::{DEFAULT_PIN_DIR, FilesystemSettings};
use riven_core::stream_link::LinkRequest;
use riven_db::entities::FileSystemEntry;
use riven_db::repo;
use riven_queue::JobQueue;
use riven_usenet::UsenetStreamer;
use riven_vfs::source::{ByteSource, HttpSource, LinkRefresher, UsenetSource};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio_util::sync::CancellationToken;

const GIB: u64 = 1024 * 1024 * 1024;
const MIN_CONCURRENT_PINS: usize = 1;
const MAX_CONCURRENT_PINS_LIMIT: usize = 8;
const CHUNK_SIZE: u64 = 4 * 1024 * 1024;
const PROGRESS_BYTES_STEP: u64 = 32 * 1024 * 1024;
const PROGRESS_TIME_STEP: Duration = Duration::from_secs(2);
const FREE_CHECK_BYTES_STEP: u64 = 64 * 1024 * 1024;
const AUTO_DEBRID_PARALLEL_CHUNKS: usize = 6;
const MIN_MANUAL_PARALLEL_CHUNKS: usize = 1;
const MAX_MANUAL_PARALLEL_CHUNKS: usize = 16;
const MIN_AUTO_USENET_CHUNKS: usize = 2;
const MAX_AUTO_USENET_CHUNKS: usize = 12;

/// Determine how many `4 MiB` chunks to fetch in parallel for a pin job.
///
/// - `configured > 0`: manual override clamped to `1..=16`.
/// - `configured == 0` (`Auto`): `6` for Debrid (`None`), or
///   `clamp(primary_conns / 8, 2, 12)` for Usenet (`Some(primary_conns)`).
pub fn resolve_parallel_chunks(configured: u32, usenet_primary_conns: Option<usize>) -> usize {
    if configured > 0 {
        return usize::try_from(configured)
            .unwrap_or(AUTO_DEBRID_PARALLEL_CHUNKS)
            .clamp(MIN_MANUAL_PARALLEL_CHUNKS, MAX_MANUAL_PARALLEL_CHUNKS);
    }
    match usenet_primary_conns {
        Some(0) | None => AUTO_DEBRID_PARALLEL_CHUNKS,
        Some(conns) => (conns / 8).clamp(MIN_AUTO_USENET_CHUNKS, MAX_AUTO_USENET_CHUNKS),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinDirMigrationAction {
    Move,
    DeleteAndUnpin,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DiskSpace {
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct PinnedStorageSummaryData {
    pub pin_dir: String,
    pub pinned_bytes: i64,
    pub file_count: i64,
    pub max_pin_bytes: i64,
    pub min_free_bytes: i64,
    pub disk_total_bytes: i64,
    pub disk_free_bytes: i64,
    pub max_concurrent_items: i32,
    pub parallel_chunks: i32,
}

#[derive(Debug, Clone)]
pub struct PinDirMigrationResultData {
    pub new_dir: String,
    pub moved_count: i32,
    pub removed_count: i32,
}

/// Validate a configured pin directory path.
///
/// Rejects relative paths, path traversal (`..`), and root (`/`).
pub fn validate_pin_dir(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("Pin directory cannot be empty");
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        bail!("Pin directory must be an absolute path");
    }
    if path == Path::new("/") {
        bail!("Pin directory cannot be filesystem root '/'");
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            bail!("Pin directory cannot contain '..' traversal segments");
        }
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

/// Extract a safe, allow-listed lowercase extension from a virtual path.
fn safe_extension(virtual_path: &str) -> String {
    let candidate = Path::new(virtual_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match candidate.as_deref() {
        Some(ext)
            if !ext.is_empty()
                && ext.len() <= 8
                && ext.bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            ext.to_string()
        }
        _ => "bin".to_string(),
    }
}

/// Build the flat, ID-keyed local path `{pin_dir}/{entry_id}.{ext}`.
pub fn pin_file_path(pin_dir: &str, entry_id: i64, virtual_path: &str) -> PathBuf {
    let ext = safe_extension(virtual_path);
    Path::new(pin_dir).join(format!("{entry_id}.{ext}"))
}

/// Query filesystem capacity and available space for `path` via `statvfs`.
/// Walks up to the nearest existing ancestor if `path` has not been created yet.
pub fn disk_space_for_path(path: &str) -> DiskSpace {
    let mut probe = Path::new(path);
    while !probe.exists() {
        match probe.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => probe = parent,
            _ => {
                probe = Path::new("/");
                break;
            }
        }
    }
    let Ok(c_path) = CString::new(probe.as_os_str().as_bytes()) else {
        return DiskSpace::default();
    };
    // SAFETY: `libc::statvfs` is a plain C struct where all-zero bytes is a valid
    // initial state before the kernel populates it via `libc::statvfs(...)`.
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a valid NUL-terminated C string and `&mut stat` is a
    // valid writable pointer to a `libc::statvfs` struct.
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return DiskSpace::default();
    }
    let block_size = stat.f_frsize.max(stat.f_bsize);
    let total_bytes = stat.f_blocks.saturating_mul(block_size);
    let free_bytes = stat.f_bavail.saturating_mul(block_size);
    DiskSpace {
        total_bytes,
        free_bytes,
    }
}

fn parse_usenet_url(url: &str) -> Option<(String, usize)> {
    let rest = url.strip_prefix("usenet://")?;
    let (hash, idx_str) = rest.split_once('/')?;
    let idx = idx_str.parse::<usize>().ok()?;
    if hash.is_empty() {
        return None;
    }
    Some((hash.to_string(), idx))
}

#[derive(Clone)]
struct ActivePinHandle {
    cancel: CancellationToken,
    /// `true` when cancelled via Unpin/Delete (remove `.part`); `false` when
    /// preempted by queue reordering or lowering concurrency (keep `.part` to resume).
    delete_part: Arc<AtomicBool>,
}

pub struct PinManager {
    job_queue: Arc<JobQueue>,
    stream_client: reqwest::Client,
    link_request_tx: mpsc::Sender<LinkRequest>,
    notify: Arc<Notify>,
    active_tokens: Arc<DashMap<i64, ActivePinHandle>>,
}

impl PinManager {
    pub fn new(
        job_queue: Arc<JobQueue>,
        stream_client: reqwest::Client,
        link_request_tx: mpsc::Sender<LinkRequest>,
    ) -> Arc<Self> {
        Arc::new(Self {
            job_queue,
            stream_client,
            link_request_tx,
            notify: Arc::new(Notify::new()),
            active_tokens: Arc::new(DashMap::new()),
        })
    }

    pub async fn settings(&self) -> FilesystemSettings {
        self.job_queue.filesystem_settings.read().await.clone()
    }

    pub async fn effective_pin_dir(&self) -> String {
        let fs = self.settings().await;
        validate_pin_dir(&fs.pin_dir).unwrap_or_else(|_| DEFAULT_PIN_DIR.to_string())
    }

    /// Wake the background pin worker immediately after queueing new entries.
    pub fn wake(&self) {
        self.notify.notify_one();
    }

    /// Cancel any in-flight downloads for the given `filesystem_entries` IDs
    /// and remove their `.part` files (used on Unpin/Delete).
    pub fn cancel_entries(&self, entry_ids: &[i64]) {
        for id in entry_ids {
            if let Some((_, handle)) = self.active_tokens.remove(id) {
                handle.delete_part.store(true, Ordering::SeqCst);
                handle.cancel.cancel();
            }
        }
    }

    /// Preempt in-flight downloads while preserving their `.part` progress so
    /// they cleanly move back to `queued` and resume later.
    async fn preempt_entries(&self, entry_ids: &[i64]) {
        for &id in entry_ids {
            if let Some((_, handle)) = self.active_tokens.remove(&id) {
                handle.delete_part.store(false, Ordering::SeqCst);
                handle.cancel.cancel();
            }
            drop(repo::requeue_entry_preserving_progress(id).await);
        }
    }

    /// Cancel every in-flight pin download.
    pub fn cancel_all(&self) {
        let keys: Vec<i64> = self.active_tokens.iter().map(|e| *e.key()).collect();
        self.cancel_entries(&keys);
    }

    /// Ensure active downloads match the top `pin_max_concurrent_items` entries
    /// in the unified priority queue: preempts any active entry that fell below
    /// the cutoff and wakes the worker so promoted entries start immediately.
    pub async fn reconcile_active_slots(&self) -> Result<()> {
        let fs = self.settings().await;
        let max_concurrent = usize::try_from(fs.pin_max_concurrent_items)
            .unwrap_or(2)
            .clamp(MIN_CONCURRENT_PINS, MAX_CONCURRENT_PINS_LIMIT);
        let queue = repo::list_pin_queue(200).await?;
        let top_ids: HashSet<i64> = queue
            .iter()
            .filter(|r| r.pin_state == "pinning" || r.pin_state == "queued")
            .take(max_concurrent)
            .map(|r| r.entry_id)
            .collect();
        let to_preempt: Vec<i64> = self
            .active_tokens
            .iter()
            .map(|e| *e.key())
            .filter(|id| !top_ids.contains(id))
            .collect();
        if !to_preempt.is_empty() {
            self.preempt_entries(&to_preempt).await;
        }
        self.wake();
        Ok(())
    }

    /// Update `filesystem.pin_max_concurrent_items` live and reconcile active slots.
    pub async fn set_pin_concurrency(&self, raw_max_concurrent: u32) -> Result<i32> {
        let clamped =
            raw_max_concurrent.clamp(MIN_CONCURRENT_PINS as u32, MAX_CONCURRENT_PINS_LIMIT as u32);
        let mut stored = repo::get_setting("general")
            .await?
            .unwrap_or_else(|| serde_json::json!({}));
        if !stored.is_object() {
            stored = serde_json::json!({});
        }
        let fs_val = stored
            .as_object_mut()
            .expect("object")
            .entry("filesystem")
            .or_insert_with(|| serde_json::json!({}));
        if !fs_val.is_object() {
            *fs_val = serde_json::json!({});
        }
        fs_val.as_object_mut().expect("object").insert(
            "pin_max_concurrent_items".to_string(),
            serde_json::json!(clamped),
        );
        repo::set_setting("general", stored).await?;

        {
            let mut live = self.job_queue.filesystem_settings.write().await;
            live.pin_max_concurrent_items = clamped;
        }
        self.job_queue
            .filesystem_settings_revision
            .fetch_add(1, Ordering::Relaxed);
        self.reconcile_active_slots().await?;
        Ok(clamped as i32)
    }

    /// Re-order active and queued pin items, preempting any active item pushed
    /// below the concurrent limit and starting promoted items immediately.
    pub async fn reorder_queue(&self, entry_ids: &[i64]) -> Result<Vec<i64>> {
        let updated = repo::reorder_pin_queue(entry_ids).await?;
        self.reconcile_active_slots().await?;
        Ok(updated)
    }

    pub async fn storage_summary(&self) -> Result<PinnedStorageSummaryData> {
        let fs = self.settings().await;
        let pin_dir = validate_pin_dir(&fs.pin_dir).unwrap_or_else(|_| DEFAULT_PIN_DIR.to_string());
        let totals = repo::get_pinned_storage_totals().await?;
        let disk = disk_space_for_path(&pin_dir);
        let max_pin_bytes = fs.pin_max_gb.saturating_mul(GIB);
        let min_free_bytes = fs.pin_min_free_gb.saturating_mul(GIB);
        let max_concurrent = fs
            .pin_max_concurrent_items
            .clamp(MIN_CONCURRENT_PINS as u32, MAX_CONCURRENT_PINS_LIMIT as u32);
        Ok(PinnedStorageSummaryData {
            pin_dir,
            pinned_bytes: totals.pinned_bytes,
            file_count: totals.file_count,
            max_pin_bytes: i64::try_from(max_pin_bytes).unwrap_or(i64::MAX),
            min_free_bytes: i64::try_from(min_free_bytes).unwrap_or(i64::MAX),
            disk_total_bytes: i64::try_from(disk.total_bytes).unwrap_or(i64::MAX),
            disk_free_bytes: i64::try_from(disk.free_bytes).unwrap_or(i64::MAX),
            max_concurrent_items: max_concurrent as i32,
            parallel_chunks: fs.pin_parallel_chunks as i32,
        })
    }

    /// Queue specific media entries for pinning and wake the worker.
    pub async fn queue_entries(&self, entry_ids: &[i64]) -> Result<Vec<i64>> {
        let queued = repo::queue_entries_for_pin(entry_ids).await?;
        if !queued.is_empty() {
            self.wake();
        }
        Ok(queued)
    }

    /// Cancel in-flight downloads, delete local files, and reset DB pin state.
    pub async fn unpin_entries(&self, entry_ids: &[i64]) -> Result<usize> {
        self.cancel_entries(entry_ids);
        let pin_dir = self.effective_pin_dir().await;
        let paths = repo::unpin_entries(entry_ids).await?;
        repo::remove_pinned_files_best_effort(&paths);
        // Also remove any lingering `.part` files in `pin_dir` for cancelled entries.
        self.remove_part_files_for_ids(&pin_dir, entry_ids).await;
        Ok(entry_ids.len())
    }

    async fn remove_part_files_for_ids(&self, pin_dir: &str, entry_ids: &[i64]) {
        let id_set: HashSet<i64> = entry_ids.iter().copied().collect();
        let Ok(mut dir) = tokio::fs::read_dir(pin_dir).await else {
            return;
        };
        while let Ok(Some(ent)) = dir.next_entry().await {
            let name = ent.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if let Some(stem) = name_str.strip_suffix(".part")
                && let Some((id_str, _)) = stem.split_once('.')
                && let Ok(id) = id_str.parse::<i64>()
                && id_set.contains(&id)
            {
                drop(tokio::fs::remove_file(ent.path()).await);
            }
        }
    }

    /// Change `filesystem.pin_dir` while handling existing pinned files.
    pub async fn migrate_pin_dir(
        &self,
        raw_new_dir: &str,
        action: PinDirMigrationAction,
    ) -> Result<PinDirMigrationResultData> {
        let new_dir = validate_pin_dir(raw_new_dir)?;
        let old_dir = self.effective_pin_dir().await;
        if new_dir == old_dir {
            return Ok(PinDirMigrationResultData {
                new_dir,
                moved_count: 0,
                removed_count: 0,
            });
        }

        // Stop any in-flight downloads first so files are quiescent.
        self.cancel_all();
        tokio::fs::create_dir_all(&new_dir)
            .await
            .with_context(|| format!("Failed to create pin directory '{new_dir}'"))?;

        // Verify the new directory is writable before moving anything.
        let probe_path = Path::new(&new_dir).join(".riven-pin-write-test");
        tokio::fs::write(&probe_path, b"ok")
            .await
            .with_context(|| format!("Pin directory '{new_dir}' is not writable"))?;
        drop(tokio::fs::remove_file(&probe_path).await);

        let mut moved_count = 0i32;
        let mut removed_count = 0i32;

        match action {
            PinDirMigrationAction::Move => {
                let fs = self.settings().await;
                let entries = repo::list_pinned_entries().await?;
                let total_needed: u64 = entries
                    .iter()
                    .map(|e| u64::try_from(e.file_size).unwrap_or(0))
                    .sum();
                let disk = disk_space_for_path(&new_dir);
                let min_free = fs.pin_min_free_gb.saturating_mul(GIB);
                if disk.free_bytes < total_needed.saturating_add(min_free) {
                    bail!(
                        "Destination '{new_dir}' does not have enough free space (need {:.1} GB + {} GB reserve, only {:.1} GB free)",
                        total_needed as f64 / GIB as f64,
                        fs.pin_min_free_gb,
                        disk.free_bytes as f64 / GIB as f64,
                    );
                }

                for entry in entries {
                    let Some(old_path_str) = entry.pinned_path.as_deref() else {
                        continue;
                    };
                    let old_path = Path::new(old_path_str);
                    if !old_path.exists() {
                        drop(repo::reset_missing_pinned_entry(entry.id).await);
                        continue;
                    }
                    let new_path = pin_file_path(&new_dir, entry.id, &entry.path);
                    let new_path_str = new_path.to_string_lossy().to_string();

                    // Try atomic rename first (instant on same filesystem),
                    // falling back to copy + verify + rename across physical disks.
                    if tokio::fs::rename(old_path, &new_path).await.is_err() {
                        let part_path = PathBuf::from(format!("{new_path_str}.part"));
                        let copied =
                            tokio::fs::copy(old_path, &part_path)
                                .await
                                .with_context(|| {
                                    format!(
                                        "Failed copying pinned file {} to '{new_dir}'",
                                        entry.id
                                    )
                                })?;
                        let expected = u64::try_from(entry.file_size).unwrap_or(0);
                        if expected > 0 && copied != expected {
                            drop(tokio::fs::remove_file(&part_path).await);
                            bail!(
                                "Copied size mismatch for entry {} ({copied} != {expected})",
                                entry.id
                            );
                        }
                        tokio::fs::rename(&part_path, &new_path).await?;
                        repo::update_entry_pinned_path(entry.id, &new_path_str).await?;
                        drop(tokio::fs::remove_file(old_path).await);
                    } else {
                        repo::update_entry_pinned_path(entry.id, &new_path_str).await?;
                    }
                    moved_count += 1;
                }
            }
            PinDirMigrationAction::DeleteAndUnpin => {
                let paths = repo::unpin_all_entries().await?;
                removed_count = i32::try_from(paths.len()).unwrap_or(i32::MAX);
                repo::remove_pinned_files_best_effort(&paths);
            }
        }

        // Persist updated `filesystem.pin_dir` into the `general` settings JSON.
        self.persist_pin_dir(&new_dir).await?;
        drop(repo::requeue_interrupted_pins().await);
        self.wake();

        Ok(PinDirMigrationResultData {
            new_dir,
            moved_count,
            removed_count,
        })
    }

    async fn persist_pin_dir(&self, new_dir: &str) -> Result<()> {
        let mut stored = repo::get_setting("general")
            .await?
            .unwrap_or_else(|| serde_json::json!({}));
        if !stored.is_object() {
            stored = serde_json::json!({});
        }
        let fs_val = stored
            .as_object_mut()
            .expect("object")
            .entry("filesystem")
            .or_insert_with(|| serde_json::json!({}));
        if !fs_val.is_object() {
            *fs_val = serde_json::json!({});
        }
        fs_val
            .as_object_mut()
            .expect("object")
            .insert("pin_dir".to_string(), serde_json::json!(new_dir));
        repo::set_setting("general", stored).await?;

        {
            let mut live = self.job_queue.filesystem_settings.write().await;
            live.pin_dir = new_dir.to_string();
        }
        self.job_queue
            .filesystem_settings_revision
            .fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Spawn the background pin worker loop.
    pub fn spawn(self: &Arc<Self>, cancel: CancellationToken) {
        let manager = Arc::clone(self);
        tokio::spawn(async move {
            if let Ok(requeued) = repo::requeue_interrupted_pins().await
                && requeued > 0
            {
                tracing::info!(requeued, "re-queued interrupted pin downloads on startup");
            }
            manager.gc_orphans().await;

            let mut poll = tokio::time::interval(Duration::from_secs(10));
            poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

            loop {
                manager.dispatch_queued(&cancel).await;
                tokio::select! {
                    () = cancel.cancelled() => {
                        tracing::info!("pin worker shutting down");
                        break;
                    }
                    () = manager.notify.notified() => {}
                    _ = poll.tick() => {}
                }
            }
        });
    }

    async fn gc_orphans(&self) {
        let pin_dir = self.effective_pin_dir().await;
        let Ok(mut dir) = tokio::fs::read_dir(&pin_dir).await else {
            return;
        };
        let pinned_ids: HashSet<i64> = repo::list_pinned_entries()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.id)
            .collect();
        let queued_ids: HashSet<i64> = repo::list_queued_pin_entries(10_000)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.id)
            .collect();

        let mut removed = 0usize;
        while let Ok(Some(ent)) = dir.next_entry().await {
            let name = ent.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            if let Some(stem) = name_str.strip_suffix(".part") {
                if let Some((id_str, _)) = stem.split_once('.')
                    && let Ok(id) = id_str.parse::<i64>()
                    && !queued_ids.contains(&id)
                {
                    drop(tokio::fs::remove_file(ent.path()).await);
                    removed += 1;
                }
            } else if let Some((id_str, _)) = name_str.split_once('.')
                && let Ok(id) = id_str.parse::<i64>()
                && !pinned_ids.contains(&id)
            {
                drop(tokio::fs::remove_file(ent.path()).await);
                removed += 1;
            }
        }
        if removed > 0 {
            tracing::info!(removed, pin_dir = %pin_dir, "cleaned up orphaned pinned files");
        }
    }

    async fn dispatch_queued(self: &Arc<Self>, app_cancel: &CancellationToken) {
        let fs = self.settings().await;
        let max_concurrent = usize::try_from(fs.pin_max_concurrent_items)
            .unwrap_or(2)
            .clamp(MIN_CONCURRENT_PINS, MAX_CONCURRENT_PINS_LIMIT);
        let available_slots = max_concurrent.saturating_sub(self.active_tokens.len());
        if available_slots == 0 {
            return;
        }

        let entries = match repo::list_queued_pin_entries(available_slots as u64 * 2).await {
            Ok(list) => list,
            Err(e) => {
                tracing::warn!(error = %e, "failed to poll queued pin entries");
                return;
            }
        };

        for entry in entries {
            if app_cancel.is_cancelled() || self.active_tokens.len() >= max_concurrent {
                break;
            }
            if self.active_tokens.contains_key(&entry.id) {
                continue;
            }
            let entry_cancel = CancellationToken::new();
            let delete_part = Arc::new(AtomicBool::new(false));
            self.active_tokens.insert(
                entry.id,
                ActivePinHandle {
                    cancel: entry_cancel.clone(),
                    delete_part: Arc::clone(&delete_part),
                },
            );
            let manager = Arc::clone(self);
            let app_cancel = app_cancel.clone();
            tokio::spawn(async move {
                let entry_id = entry.id;
                let res = manager
                    .run_pin_job(
                        entry,
                        entry_cancel.clone(),
                        Arc::clone(&delete_part),
                        app_cancel.clone(),
                    )
                    .await;
                manager.active_tokens.remove(&entry_id);
                if let Err(err) = res
                    && !entry_cancel.is_cancelled()
                    && !app_cancel.is_cancelled()
                {
                    let detail = format!("{err:#}");
                    tracing::warn!(entry_id, error = %detail, "pin download failed");
                    drop(repo::mark_entry_pin_failed(entry_id, &detail).await);
                }
                manager.wake();
            });
        }
    }

    async fn resolve_source(
        &self,
        entry: &FileSystemEntry,
    ) -> Result<(Arc<dyn ByteSource>, Option<usize>)> {
        let file_size = u64::try_from(entry.file_size).unwrap_or(0);
        let usenet_id = match (&entry.usenet_info_hash, entry.usenet_file_index) {
            (Some(ih), Some(idx)) => usize::try_from(idx).ok().map(|i| (ih.clone(), i)),
            _ => entry
                .stream_url
                .as_deref()
                .or(entry.download_url.as_deref())
                .and_then(parse_usenet_url),
        };
        if let Some((info_hash, file_index)) = usenet_id {
            let streamer =
                UsenetStreamer::existing_shared().context("Usenet streamer is not initialized")?;
            let primary_conns = streamer
                .pool()
                .providers()
                .iter()
                .filter(|p| !p.is_backup())
                .map(|p| p.capacity())
                .max()
                .unwrap_or(0);
            let filename: Arc<str> =
                Arc::from(entry.path.rsplit('/').next().unwrap_or(&entry.path));
            return Ok((
                Arc::new(UsenetSource::new(
                    streamer,
                    Arc::from(info_hash.as_str()),
                    file_index,
                    file_size,
                    &filename,
                )),
                Some(primary_conns),
            ));
        }

        let stream_url = match entry.stream_url.as_deref().filter(|s| !s.is_empty()) {
            Some(url) => url.to_string(),
            None => self.request_stream_url(entry).await?,
        };

        let refresher: Option<LinkRefresher> = entry.download_url.clone().map(|dl| {
            let tx = self.link_request_tx.clone();
            let provider = entry.provider.clone();
            let entry_id = entry.id;
            Arc::new(move || {
                let (resp_tx, resp_rx) = oneshot::channel();
                let req = LinkRequest {
                    entry_id: Some(entry_id),
                    download_url: dl.clone(),
                    provider: provider.clone(),
                    current_url: None,
                    response_tx: resp_tx,
                };
                if tx.try_send(req).is_err() {
                    return None;
                }
                let url = resp_rx.blocking_recv().ok().flatten()?;
                if let Ok(handle) = tokio::runtime::Handle::try_current() {
                    let url_clone = url.clone();
                    handle.spawn(async move {
                        drop(repo::update_stream_url(entry_id, &url_clone).await);
                    });
                }
                Some(Arc::from(url.as_str()))
            }) as LinkRefresher
        });

        Ok((
            Arc::new(HttpSource::new(
                self.stream_client.clone(),
                Arc::from(stream_url),
                file_size,
                refresher,
            )),
            None,
        ))
    }

    async fn request_stream_url(&self, entry: &FileSystemEntry) -> Result<String> {
        let dl = entry
            .download_url
            .as_deref()
            .filter(|s| !s.is_empty())
            .context("Entry has no download URL or stream URL")?;
        let (resp_tx, resp_rx) = oneshot::channel();
        self.link_request_tx
            .send(LinkRequest {
                entry_id: Some(entry.id),
                download_url: dl.to_string(),
                provider: entry.provider.clone(),
                current_url: entry.stream_url.clone(),
                response_tx: resp_tx,
            })
            .await
            .context("Stream link channel closed")?;
        let url = resp_rx
            .await
            .context("Stream link responder dropped")?
            .context("Provider returned no stream URL")?;
        drop(repo::update_stream_url(entry.id, &url).await);
        Ok(url)
    }

    async fn run_pin_job(
        &self,
        entry: FileSystemEntry,
        entry_cancel: CancellationToken,
        delete_part: Arc<AtomicBool>,
        app_cancel: CancellationToken,
    ) -> Result<()> {
        let fs = self.settings().await;
        let pin_dir = validate_pin_dir(&fs.pin_dir)?;
        tokio::fs::create_dir_all(&pin_dir)
            .await
            .with_context(|| format!("Failed to create pin directory '{pin_dir}'"))?;

        let final_path = pin_file_path(&pin_dir, entry.id, &entry.path);
        let final_path_str = final_path.to_string_lossy().to_string();
        let part_path = PathBuf::from(format!("{final_path_str}.part"));

        let file_size = u64::try_from(entry.file_size).unwrap_or(0);
        if file_size == 0 {
            bail!("Cannot pin entry with unknown file size (0 bytes)");
        }

        // Resume from existing `.part` if valid and smaller than target.
        let mut offset = match tokio::fs::metadata(&part_path).await {
            Ok(meta) if meta.len() < file_size => meta.len(),
            _ => 0,
        };
        let remaining = file_size.saturating_sub(offset);

        // Pre-flight budget & free-space safety check.
        let totals = repo::get_pinned_storage_totals().await?;
        let current_used = u64::try_from(totals.pinned_bytes).unwrap_or(0);
        let max_pin_bytes = fs.pin_max_gb.saturating_mul(GIB);
        if max_pin_bytes > 0 && current_used.saturating_add(remaining) > max_pin_bytes {
            bail!(
                "Pin storage budget exceeded ({:.1} / {} GB used; file needs {:.1} GB)",
                current_used as f64 / GIB as f64,
                fs.pin_max_gb,
                remaining as f64 / GIB as f64
            );
        }
        let disk = disk_space_for_path(&pin_dir);
        let min_free_bytes = fs.pin_min_free_gb.saturating_mul(GIB);
        if disk.free_bytes < remaining.saturating_add(min_free_bytes) {
            bail!(
                "Insufficient free disk space on '{pin_dir}' ({:.1} GB free; need {:.1} GB + {} GB reserve)",
                disk.free_bytes as f64 / GIB as f64,
                remaining as f64 / GIB as f64,
                fs.pin_min_free_gb
            );
        }

        repo::mark_entry_pinning(entry.id, offset as i64).await?;
        let (source, usenet_primary_conns) = self.resolve_source(&entry).await?;
        let parallel_chunks = resolve_parallel_chunks(fs.pin_parallel_chunks, usenet_primary_conns);
        tracing::info!(
            entry_id = entry.id,
            parallel_chunks,
            resume_offset = offset,
            file_size,
            "starting parallel pin download"
        );

        let mut file = if offset > 0 {
            let mut f = tokio::fs::OpenOptions::new()
                .write(true)
                .open(&part_path)
                .await?;
            f.seek(std::io::SeekFrom::Start(offset)).await?;
            f
        } else {
            tokio::fs::File::create(&part_path).await?
        };

        let mut last_progress_bytes = offset;
        let mut last_progress_at = Instant::now();
        let mut last_free_check_bytes = offset;

        let mut ranges = Vec::new();
        let mut cursor = offset;
        while cursor < file_size {
            let end = (cursor + CHUNK_SIZE).min(file_size) - 1;
            ranges.push((cursor, end));
            cursor = end + 1;
        }

        // Fetch up to `parallel_chunks` 4 MiB ranges concurrently while
        // writing them in order to `.part` so interrupted downloads always
        // resume cleanly from a contiguous prefix.
        let mut chunk_stream = stream::iter(ranges)
            .map(|(start, end)| {
                let src = Arc::clone(&source);
                async move {
                    let data = src.read_range(start, end).await?;
                    Ok::<_, std::io::Error>((start, data))
                }
            })
            .buffered(parallel_chunks);

        while offset < file_size {
            if entry_cancel.is_cancelled() {
                if delete_part.load(Ordering::SeqCst) {
                    drop(file);
                    drop(tokio::fs::remove_file(&part_path).await);
                } else {
                    drop(file.flush().await);
                    drop(repo::update_entry_pin_progress(entry.id, offset as i64).await);
                }
                return Ok(());
            }
            if app_cancel.is_cancelled() {
                drop(file.flush().await);
                return Ok(());
            }

            if offset.saturating_sub(last_free_check_bytes) >= FREE_CHECK_BYTES_STEP {
                let live_disk = disk_space_for_path(&pin_dir);
                if live_disk.free_bytes < min_free_bytes {
                    drop(file);
                    drop(tokio::fs::remove_file(&part_path).await);
                    bail!(
                        "Aborted pin: free space on '{pin_dir}' dropped below {} GB safety floor",
                        fs.pin_min_free_gb
                    );
                }
                last_free_check_bytes = offset;
            }

            let next_item = tokio::select! {
                () = entry_cancel.cancelled() => {
                    if delete_part.load(Ordering::SeqCst) {
                        drop(file);
                        drop(tokio::fs::remove_file(&part_path).await);
                    } else {
                        drop(file.flush().await);
                        drop(repo::update_entry_pin_progress(entry.id, offset as i64).await);
                    }
                    return Ok(());
                }
                () = app_cancel.cancelled() => {
                    drop(file.flush().await);
                    return Ok(());
                }
                item = chunk_stream.next() => item,
            };
            let Some(res) = next_item else {
                break;
            };
            let (start, chunk) = res.context("Failed reading media bytes")?;
            if chunk.is_empty() {
                bail!("Unexpected EOF at offset {start} of {file_size}");
            }

            file.write_all(&chunk).await?;
            offset += chunk.len() as u64;

            if offset.saturating_sub(last_progress_bytes) >= PROGRESS_BYTES_STEP
                || last_progress_at.elapsed() >= PROGRESS_TIME_STEP
            {
                drop(repo::update_entry_pin_progress(entry.id, offset as i64).await);
                last_progress_bytes = offset;
                last_progress_at = Instant::now();
            }
        }

        file.flush().await?;
        file.sync_all().await?;
        drop(file);

        let final_len = tokio::fs::metadata(&part_path).await?.len();
        if final_len != file_size {
            drop(tokio::fs::remove_file(&part_path).await);
            bail!("Final pinned size mismatch ({final_len} != {file_size})");
        }

        tokio::fs::rename(&part_path, &final_path).await?;
        repo::mark_entry_pinned(entry.id, &final_path_str, final_len as i64).await?;
        tracing::info!(
            entry_id = entry.id,
            path = %final_path_str,
            size_bytes = final_len,
            "pinned media entry to local disk"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_pin_dir_rejects_traversal_and_relative_paths() {
        assert!(validate_pin_dir("").is_err());
        assert!(validate_pin_dir("/").is_err());
        assert!(validate_pin_dir("relative/path").is_err());
        assert!(validate_pin_dir("/riven-pinned/../etc").is_err());
        assert_eq!(validate_pin_dir("/riven-pinned/").unwrap(), "/riven-pinned");
        assert_eq!(
            validate_pin_dir("/mnt/disk2/riven-pinned").unwrap(),
            "/mnt/disk2/riven-pinned"
        );
    }

    #[test]
    fn pin_file_path_uses_flat_id_and_sanitized_extension() {
        assert_eq!(
            pin_file_path("/riven-pinned", 42, "/movies/Matrix (1999)/Matrix.MKV"),
            PathBuf::from("/riven-pinned/42.mkv")
        );
        assert_eq!(
            pin_file_path("/riven-pinned", 99, "/movies/weird/file.tar.gz"),
            PathBuf::from("/riven-pinned/99.gz")
        );
        assert_eq!(
            pin_file_path("/riven-pinned", 7, "/movies/noext/movie"),
            PathBuf::from("/riven-pinned/7.bin")
        );
    }

    #[test]
    fn disk_space_for_path_reports_nonzero_on_root() {
        let disk = disk_space_for_path("/nonexistent-riven-pin-probe-dir");
        assert!(disk.total_bytes > 0);
    }

    #[test]
    fn resolve_parallel_chunks_handles_auto_and_manual_overrides() {
        // Auto mode (0): Debrid defaults to 6; Usenet scales with primary connections (clamped 2..=12)
        assert_eq!(resolve_parallel_chunks(0, None), 6);
        assert_eq!(resolve_parallel_chunks(0, Some(0)), 6);
        assert_eq!(resolve_parallel_chunks(0, Some(10)), 2);
        assert_eq!(resolve_parallel_chunks(0, Some(50)), 6);
        assert_eq!(resolve_parallel_chunks(0, Some(120)), 12);

        // Manual override: clamped to 1..=16 regardless of source type
        assert_eq!(resolve_parallel_chunks(1, Some(50)), 1);
        assert_eq!(resolve_parallel_chunks(10, None), 10);
        assert_eq!(resolve_parallel_chunks(99, Some(50)), 16);
    }
}
