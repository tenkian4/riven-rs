use std::sync::Arc;
use std::time::Duration;

use riven_queue::JobQueue;
use riven_queue::worker::Scheduler;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

pub(crate) struct RuntimeTasks {
    monitor: JoinHandle<()>,
    scheduler: JoinHandle<()>,
    indexer_stats: JoinHandle<()>,
}

pub(crate) fn start(
    queue: Arc<JobQueue>,
    cancel: CancellationToken,
    usenet_download_workers: Option<usize>,
) -> RuntimeTasks {
    let monitor = tokio::spawn(run_worker_monitor(
        queue.clone(),
        cancel.clone(),
        usenet_download_workers,
    ));
    let indexer_stats = spawn_indexer_stats_flusher(cancel.clone());
    let scheduler = tokio::spawn(run_scheduler(queue, cancel));
    RuntimeTasks {
        monitor,
        scheduler,
        indexer_stats,
    }
}

impl RuntimeTasks {
    pub(crate) async fn drain(self, api: JoinHandle<()>) {
        let drain = async {
            let (api, monitor, scheduler, indexer_stats) =
                tokio::join!(api, self.monitor, self.scheduler, self.indexer_stats);
            for (name, result) in [
                ("api", api),
                ("worker monitor", monitor),
                ("scheduler", scheduler),
                ("indexer stats flusher", indexer_stats),
            ] {
                if let Err(error) = result {
                    tracing::error!(?error, task = name, "runtime task failed during drain");
                }
            }
        };

        if tokio::time::timeout(Duration::from_secs(30), drain)
            .await
            .is_err()
        {
            tracing::warn!("drain timed out after 30s; proceeding to unmount");
        }
    }
}

/// Persist the per-indexer query/grab counters the scrape and download paths
/// keep in memory. Batched on a tick because a scrape is one request per page
/// per indexer, and none of those should wait on a database write.
pub(crate) fn spawn_indexer_stats_flusher(cancel: CancellationToken) -> JoinHandle<()> {
    const INTERVAL: Duration = Duration::from_secs(60);

    tokio::spawn(async move {
        let mut tick = tokio::time::interval(INTERVAL);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = cancel.cancelled() => break,
            }
            flush_indexer_stats().await;
        }
        // Whatever accumulated since the last tick is still worth keeping.
        flush_indexer_stats().await;
    })
}

async fn flush_indexer_stats() {
    for (indexer, delta) in riven_core::indexer_stats::drain() {
        if let Err(error) = riven_db::repo::add_indexer_stats(&indexer, delta).await {
            tracing::debug!(%error, %indexer, "indexer stats flush failed; keeping the delta");
            riven_core::indexer_stats::restore(&indexer, delta);
        }
    }
}

async fn run_worker_monitor(
    queue: Arc<JobQueue>,
    cancel: CancellationToken,
    usenet_download_workers: Option<usize>,
) {
    let mut redis = queue.redis.clone();
    let queues = queue.queue_names();
    const MAINTENANCE_TIMEOUT: Duration = Duration::from_secs(60);
    const RESTART_BACKOFF: Duration = Duration::from_secs(5);

    while !cancel.is_cancelled() {
        let maintenance = async {
            riven_queue::purge_orphaned_worker_sets(&mut redis, &queues).await;
            riven_queue::purge_stale_dedup_keys(&mut redis).await;
            riven_queue::purge_orphaned_tasks(&mut redis, &queues).await;
        };
        if tokio::time::timeout(MAINTENANCE_TIMEOUT, maintenance)
            .await
            .is_err()
        {
            tracing::warn!("pre-start Redis maintenance timed out; starting workers anyway");
        }

        let handle = tokio::spawn({
            let queue = queue.clone();
            async move {
                riven_queue::start_workers(queue, usenet_download_workers)
                    .run()
                    .await
                    .map_err(|e| e.to_string())
            }
        });
        let mut watchdog_redis = queue.redis.clone();
        let watchdog_queues = queues.clone();
        let watchdog = async move {
            const GRACE: Duration = Duration::from_secs(120);
            const POLL: Duration = Duration::from_secs(30);
            const STALE_SECS: i64 = 180;

            tokio::time::sleep(GRACE).await;
            let mut tick = tokio::time::interval(POLL);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let stale = riven_queue::find_stale_worker_queues(
                    &mut watchdog_redis,
                    &watchdog_queues,
                    STALE_SECS,
                )
                .await;
                if !stale.is_empty() {
                    return stale;
                }
            }
        };

        tokio::pin!(handle);
        tokio::pin!(watchdog);
        // Individual worker failures never reach this select: the monitor's
        // `should_restart` policy (see `start_workers`) rebuilds a failed
        // worker in place, and apalis requeues its stranded claims. The monitor
        // future resolving means the monitor itself exited; the watchdog
        // resolving means at least one worker stopped heartbeating without
        // erroring — either way we rebuild cleanly in-process without needing
        // an external container restart.
        enum MonitorExit {
            Monitor(Result<Result<(), String>, tokio::task::JoinError>),
            Stale(Vec<(String, i64)>),
            Cancelled,
        }

        let exit = tokio::select! {
            result = &mut handle => MonitorExit::Monitor(result),
            stale = &mut watchdog => {
                handle.abort();
                MonitorExit::Stale(stale)
            }
            _ = cancel.cancelled() => {
                handle.abort();
                MonitorExit::Cancelled
            }
        };
        match exit {
            MonitorExit::Cancelled => break,
            MonitorExit::Stale(stale) => {
                tracing::error!(
                    stale_queues = ?stale,
                    "worker heartbeat(s) went stale; restarting worker monitor in-process"
                );
            }
            MonitorExit::Monitor(Ok(Ok(()))) => {
                tracing::warn!("apalis monitor exited, restarting")
            }
            MonitorExit::Monitor(Ok(Err(error))) => {
                tracing::error!(%error, "apalis monitor error, restarting")
            }
            MonitorExit::Monitor(Err(error)) if error.is_panic() => {
                tracing::error!("apalis monitor panicked, restarting")
            }
            MonitorExit::Monitor(Err(error)) => {
                tracing::error!(?error, "apalis monitor task failed, restarting")
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(RESTART_BACKOFF) => {}
            _ = cancel.cancelled() => break,
        }
    }
}

async fn run_scheduler(queue: Arc<JobQueue>, cancel: CancellationToken) {
    while !cancel.is_cancelled() {
        let result = tokio::spawn(Scheduler::new(queue.clone(), cancel.clone()).run()).await;
        if cancel.is_cancelled() {
            break;
        }
        match result {
            Ok(_) => tracing::warn!("scheduler exited unexpectedly, restarting"),
            Err(error) if error.is_panic() => {
                tracing::error!("scheduler panicked, restarting in 5s")
            }
            Err(error) => tracing::error!(?error, "scheduler task failed, restarting in 5s"),
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(5)) => {}
            _ = cancel.cancelled() => break,
        }
    }
}

#[cfg(unix)]
pub(crate) async fn wait_for_shutdown() -> std::io::Result<()> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut sigterm = signal(SignalKind::terminate())?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result,
        _ = sigterm.recv() => Ok(()),
    }
}

#[cfg(not(unix))]
pub(crate) async fn wait_for_shutdown() -> std::io::Result<()> {
    tokio::signal::ctrl_c().await
}
