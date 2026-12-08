use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::JobQueue;
use crate::main_orchestrator::MainOrchestrator;

/// How long a Manual Scrape NZB-upload temp file is allowed to sit unclaimed
/// before the hourly sweep removes it. Generous relative to how fast the
/// normal path actually clears one (ingest happens within seconds to minutes
/// of the upload) — this is a backstop for the abnormal case, not the
/// primary cleanup mechanism.
const NZB_UPLOAD_STALE_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Periodic scheduler.
pub struct Scheduler {
    job_queue: Arc<JobQueue>,
    orchestrator: MainOrchestrator,
    cancel: CancellationToken,
}

impl Scheduler {
    pub fn new(job_queue: Arc<JobQueue>, cancel: CancellationToken) -> Self {
        Self {
            orchestrator: MainOrchestrator::new(Arc::clone(&job_queue)),
            job_queue,
            cancel,
        }
    }

    pub async fn run(self) {
        let mut content_tick = tokio::time::interval(Duration::from_secs(120));
        let mut cleanup_tick = tokio::time::interval(Duration::from_secs(60 * 60));
        // Looks for better releases for recently downloaded items (see
        // `application::upgrade`). The first pass waits a while so a restart's
        // own catch-up work isn't competing with it.
        let mut upgrade_tick = tokio::time::interval_at(
            tokio::time::Instant::now() + Duration::from_secs(10 * 60),
            Duration::from_secs(60 * 60),
        );
        let retry_wait =
            Self::retry_wait_duration(self.job_queue.retry_interval_secs.load(Ordering::SeqCst));
        let mut retry_sleep = std::pin::pin!(tokio::time::sleep(retry_wait));

        self.orchestrator.retry_library().await;

        loop {
            tokio::select! {
                _ = self.cancel.cancelled() => {
                    tracing::info!("scheduler shutting down");
                    return;
                }
                _ = content_tick.tick() => {
                    // Awaits the whole fan-in (bounded by the hook-collect
                    // timeout); a slow content sync just delays the next tick.
                    crate::application::request_content::run(&self.job_queue).await;
                    self.orchestrator.transition_newly_aired().await;
                }
                _ = &mut retry_sleep           => {
                    self.orchestrator.retry_library().await;
                    let next_wait = Self::retry_wait_duration(
                        self.job_queue.retry_interval_secs.load(Ordering::SeqCst),
                    );
                    retry_sleep
                        .as_mut()
                        .reset(tokio::time::Instant::now() + next_wait);
                }
                _ = cleanup_tick.tick()        => self.cleanup_runtime_state().await,
                _ = upgrade_tick.tick()        => {
                    crate::application::upgrade::run_pass(&self.job_queue).await;
                }
            }
        }
    }

    fn retry_wait_duration(retry_interval_secs: u64) -> Duration {
        match retry_interval_secs {
            0 => Duration::from_secs(60 * 10),
            secs => Duration::from_secs(secs),
        }
    }

    async fn cleanup_runtime_state(&self) {
        let mut redis = self.job_queue.redis.clone();
        let queues = self.job_queue.queue_names();
        crate::prune_queue_history(&mut redis, &queues).await;

        match riven_db::repo::delete_orphan_streams().await {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "pruned orphan streams"),
            Err(error) => tracing::error!(%error, "failed to prune orphan streams"),
        }

        // Backstop for Manual Scrape's NZB-upload temp files: the normal path
        // deletes one the moment plugin-usenet ingests it, but a bad upload,
        // a crash mid-flow, or a manual scrape the user never followed
        // through on would otherwise leak a file forever.
        let removed = riven_core::nzb::sweep_stale_nzb_uploads(NZB_UPLOAD_STALE_AGE).await;
        if removed > 0 {
            tracing::info!(removed, "pruned stale NZB upload temp files");
        }
    }
}
