use std::collections::HashSet;

use apalis_redis::Config;
use chrono::Utc;
use riven_core::settings::{FilesystemSettings, LibraryProfileMembership};
use riven_db::repo;

/// Recompute each media filesystem entry's stored library-profile membership
/// against `settings` and persist the rows whose membership changed. Returns the
/// number of rows updated.
///
/// This is the single source of truth for "which custom library profiles claim
/// this entry": it runs when filesystem settings change (a profile added,
/// removed, or its filter rules edited) and once at startup so an install whose
/// membership drifted from the current rules self-heals. Only diffs are written,
/// so a steady-state call updates nothing.
pub async fn reconcile_library_profiles(settings: &FilesystemSettings) -> anyhow::Result<u64> {
    let candidates = repo::list_filesystem_profile_entry_candidates().await?;
    let updates = candidates
        .into_iter()
        .filter_map(|candidate| {
            let next = settings.matching_profile_keys(
                &candidate.filesystem_metadata(),
                candidate.filesystem_content_type(),
            );
            let current = LibraryProfileMembership::from_json(candidate.library_profiles.as_ref());
            (next != current).then(|| (candidate.id, next.into_json()))
        })
        .collect::<Vec<_>>();

    repo::update_library_profiles_batch(&updates).await
}

/// Move a Redis that apalis-redis 1.0.0-rc.8 wrote to 1.0's layout, once.
/// rc.8 registered workers under their inflight set's name and kept history in
/// sorted sets under the keys 1.0 writes plain sets to: left as they are, the
/// claims are never reaped and every acknowledgement fails with `WRONGTYPE`.
/// Must run before any worker starts.
pub async fn migrate_from_apalis_rc(
    redis: &mut redis::aio::ConnectionManager,
) -> redis::RedisResult<()> {
    let (queues, kept, requeued, dropped): (u64, u64, u64, u64) =
        redis::Script::new(include_str!("apalis_rc_migration.lua"))
            .invoke_async(redis)
            .await?;
    if queues > 0 {
        tracing::info!(
            queues,
            kept,
            requeued,
            dropped,
            "migrated job queues to apalis 1.0"
        );
    }
    Ok(())
}

const QUEUE_REGISTRY_KEY: &str = "core:apalis:queues:list";

/// Drop the worker registrations of queues this process no longer runs (a
/// plugin disabled, a queue renamed). apalis only ever reaps a dead worker from
/// a live worker on the same queue, so a queue with no live workers left would
/// keep its stale workers on the dashboard forever.
pub async fn purge_orphaned_worker_sets(
    redis: &mut redis::aio::ConnectionManager,
    live_queues: &[String],
) {
    let live: HashSet<String> = live_queues
        .iter()
        .map(|q| Config::default().queue(q).workers_set())
        .collect();

    let registered: Vec<String> = match redis::cmd("ZRANGE")
        .arg(QUEUE_REGISTRY_KEY)
        .arg(0i64)
        .arg(-1i64)
        .query_async(redis)
        .await
    {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error = %e, "purge_orphaned_worker_sets: ZRANGE failed");
            return;
        }
    };

    let mut removed_queues: Vec<String> = Vec::new();
    for workers_set in registered {
        if live.contains(&workers_set) {
            continue;
        }
        let Some(queue) = workers_set.strip_suffix(":workers") else {
            continue;
        };
        let config = Config::default().queue(queue);
        let workers: Vec<String> = redis::cmd("ZRANGE")
            .arg(&workers_set)
            .arg(0i64)
            .arg(-1i64)
            .query_async(redis)
            .await
            .unwrap_or_default();
        let mut pipe = redis::pipe();
        for worker in &workers {
            pipe.del(format!("{queue}:workers:metadata:{worker}"));
            pipe.del(format!("{}:{worker}", config.inflight_jobs_set()));
        }
        pipe.del(&workers_set);
        pipe.zrem(QUEUE_REGISTRY_KEY, &workers_set);
        let _result: Result<(), _> = pipe.query_async(redis).await;
        removed_queues.push(workers_set);
    }

    if !removed_queues.is_empty() {
        tracing::info!(
            count = removed_queues.len(),
            queues = ?removed_queues,
            "purged worker registrations for removed queues"
        );
    }
}

/// Remove queue entries whose job data is gone: ids still in a queue's
/// scheduled set, active list or a worker's in-flight set, with no payload in
/// the data hash. apalis-redis hands such an id to the worker as a nil payload
/// ("Invalid job data format"), which ends the worker on every poll, so one
/// stale entry wedges its whole queue until someone deletes it by hand. Runs
/// before any worker starts, so nothing here is legitimately mid-flight.
pub async fn purge_orphaned_tasks(redis: &mut redis::aio::ConnectionManager, queues: &[String]) {
    for queue in queues {
        let config = Config::default().queue(queue);
        let data = config.job_data_hash();
        let mut ids: Vec<(String, String, Kind)> = Vec::new();

        let scheduled: Vec<String> = redis::cmd("ZRANGE")
            .arg(config.scheduled_jobs_set())
            .arg(0i64)
            .arg(-1i64)
            .query_async(redis)
            .await
            .unwrap_or_default();
        ids.extend(
            scheduled
                .into_iter()
                .map(|id| (config.scheduled_jobs_set(), id, Kind::Zset)),
        );
        let active: Vec<String> = redis::cmd("LRANGE")
            .arg(config.active_jobs_list())
            .arg(0i64)
            .arg(-1i64)
            .query_async(redis)
            .await
            .unwrap_or_default();
        ids.extend(
            active
                .into_iter()
                .map(|id| (config.active_jobs_list(), id, Kind::List)),
        );
        let workers: Vec<String> = redis::cmd("ZRANGE")
            .arg(config.workers_set())
            .arg(0i64)
            .arg(-1i64)
            .query_async(redis)
            .await
            .unwrap_or_default();
        for worker in workers {
            let key = format!("{}:{worker}", config.inflight_jobs_set());
            let members: Vec<String> = redis::cmd("SMEMBERS")
                .arg(&key)
                .query_async(redis)
                .await
                .unwrap_or_default();
            ids.extend(members.into_iter().map(|id| (key.clone(), id, Kind::Set)));
        }

        let mut removed = 0usize;
        for (key, id, kind) in ids {
            let has_data: bool = redis::cmd("HEXISTS")
                .arg(&data)
                .arg(&id)
                .query_async(redis)
                .await
                .unwrap_or(true);
            if has_data {
                continue;
            }
            let mut cmd = match kind {
                Kind::Zset => redis::cmd("ZREM"),
                Kind::Set => redis::cmd("SREM"),
                Kind::List => {
                    let mut c = redis::cmd("LREM");
                    c.arg(&key).arg(0).arg(&id);
                    let _result: Result<(), _> = c.query_async(redis).await;
                    removed += 1;
                    continue;
                }
            };
            let _result: Result<(), _> = cmd.arg(&key).arg(&id).query_async(redis).await;
            removed += 1;
        }
        if removed > 0 {
            tracing::warn!(
                queue,
                removed,
                "removed queue entries that had no job data (they would crash-loop the worker)"
            );
        }
    }
}

enum Kind {
    Zset,
    Set,
    List,
}

const COMPLETED_JOB_MAX_AGE_SECS: u64 = 60 * 60 * 6;
const DEAD_JOB_MAX_AGE_SECS: u64 = 60 * 60 * 24;
const COMPLETED_JOB_MAX_COUNT: usize = 500;
const DEAD_JOB_MAX_COUNT: usize = 5_000;

const DEDUP_KEY_PATTERN: &str = "riven:dedup:*";

/// Delete all `riven:dedup:*` keys left over by `DedupGuard::drop`, which only
/// *attempts* an async cleanup and can lose the race against process exit on
/// a hard restart. Runs before any worker starts, so anything holding a dedup
/// key at this point belongs to a dead process.
pub async fn purge_stale_dedup_keys(redis: &mut redis::aio::ConnectionManager) {
    let mut cursor: u64 = 0;
    let mut purged = 0usize;
    loop {
        let (next_cursor, keys): (u64, Vec<String>) = match redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(DEDUP_KEY_PATTERN)
            .arg("COUNT")
            .arg(500)
            .query_async(redis)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::error!(error = %e, "purge_stale_dedup_keys: SCAN failed");
                return;
            }
        };

        if !keys.is_empty() {
            let _result: Result<(), _> = redis::cmd("DEL").arg(&keys).query_async(redis).await;
            purged += keys.len();
        }

        cursor = next_cursor;
        if cursor == 0 {
            break;
        }
    }

    if purged > 0 {
        tracing::info!(count = purged, "purged stale dedup keys");
    }
}

/// Hand-rolled history retention, kept deliberately: apalis-redis's
/// `vacuum_before` has no count cap, walks the entire data hash with
/// `HGETALL` (blocking Redis for the duration on a large one), and leaves every
/// id it deletes in the done and dead sets, so those grow forever.
pub async fn prune_queue_history(redis: &mut redis::aio::ConnectionManager, queues: &[String]) {
    for queue in queues {
        let config = Config::default().queue(queue);
        let done = prune_set(
            redis,
            &config,
            &config.done_jobs_set(),
            COMPLETED_JOB_MAX_AGE_SECS,
            COMPLETED_JOB_MAX_COUNT,
        )
        .await;
        let dead = prune_set(
            redis,
            &config,
            &config.dead_jobs_set(),
            DEAD_JOB_MAX_AGE_SECS,
            DEAD_JOB_MAX_COUNT,
        )
        .await;
        if done + dead > 0 {
            tracing::info!(queue, done, dead, "pruned redis job history");
        }
    }
}

/// Remove the tasks in `set_key` older than `max_age_secs`, then the oldest of
/// what is left beyond `max_count`. A task's age is the `done_at` apalis
/// stamps on its metadata when it finishes.
async fn prune_set(
    redis: &mut redis::aio::ConnectionManager,
    config: &Config,
    set_key: &str,
    max_age_secs: u64,
    max_count: usize,
) -> usize {
    let ids: Vec<String> = redis::cmd("SMEMBERS")
        .arg(set_key)
        .query_async(redis)
        .await
        .unwrap_or_default();
    if ids.is_empty() {
        return 0;
    }
    let meta_key = |id: &str| format!("{}:{id}", config.job_meta_hash());
    let mut pipe = redis::pipe();
    for id in &ids {
        pipe.hget(meta_key(id), "done_at");
    }
    let done_at: Vec<Option<u64>> = match pipe.query_async(redis).await {
        Ok(done_at) => done_at,
        Err(_) => return 0,
    };

    let mut finished: Vec<(u64, String)> = done_at
        .into_iter()
        .zip(ids)
        .map(|(done_at, id)| (done_at.unwrap_or(0), id))
        .collect();
    finished.sort_unstable();
    let cutoff = Utc::now()
        .timestamp()
        .cast_unsigned()
        .saturating_sub(max_age_secs);
    let done_at: Vec<u64> = finished.iter().map(|(done_at, _)| *done_at).collect();
    let prune = prune_count(&done_at, cutoff, max_count);
    if prune == 0 {
        return 0;
    }

    let ids: Vec<&str> = finished[..prune]
        .iter()
        .map(|(_, id)| id.as_str())
        .collect();
    let meta_keys: Vec<String> = ids.iter().map(|id| meta_key(id)).collect();
    let _result: Result<(), _> = redis::pipe()
        .atomic()
        .srem(set_key, &ids)
        .hdel(config.job_data_hash(), &ids)
        .del(meta_keys)
        .query_async(redis)
        .await;
    prune
}

/// Return `(queue_name, age_secs)` for any queue whose newest worker heartbeat
/// in Redis is older than `max_age_secs`.
///
/// A worker that silently hangs without returning an `Err` stops updating its
/// heartbeat ZSET score in Redis without triggering `apalis`'s `should_restart`
/// callback. Polling this in-process lets `riven` restart the worker monitor
/// cleanly without needing an external container restart (`autoheal`).
pub async fn find_stale_worker_queues(
    redis: &mut redis::aio::ConnectionManager,
    queues: &[String],
    max_age_secs: i64,
) -> Vec<(String, i64)> {
    let mut pipe = redis::pipe();
    for queue in queues {
        let workers_set = Config::default().queue(queue).workers_set();
        pipe.cmd("ZREVRANGE")
            .arg(workers_set)
            .arg(0i64)
            .arg(0i64)
            .arg("WITHSCORES");
    }

    let Ok(replies) = pipe.query_async::<Vec<Vec<String>>>(redis).await else {
        return Vec::new();
    };

    let now = Utc::now().timestamp();
    let newest_beats: Vec<Option<i64>> = replies
        .into_iter()
        .map(|entry| {
            // `ZREVRANGE ... WITHSCORES` returns `[member, score]` as strings.
            entry
                .get(1)
                .and_then(|score| score.trim().parse::<f64>().ok())
                .map(|ts| ts.floor() as i64)
        })
        .collect();

    stale_workers_from_scores(queues, &newest_beats, now, max_age_secs)
}

fn stale_workers_from_scores(
    queues: &[String],
    newest_beats: &[Option<i64>],
    now: i64,
    max_age_secs: i64,
) -> Vec<(String, i64)> {
    queues
        .iter()
        .zip(newest_beats.iter())
        .filter_map(|(queue, beat)| {
            let beat = (*beat)?;
            let age = now - beat;
            (age > max_age_secs).then(|| (queue.clone(), age))
        })
        .collect()
}

/// How many of `done_at` (oldest first) to prune: everything finished at or
/// before `cutoff`, and then the oldest of the rest beyond `max_count`.
fn prune_count(done_at: &[u64], cutoff: u64, max_count: usize) -> usize {
    let expired = done_at.partition_point(|done_at| *done_at <= cutoff);
    expired.max(done_at.len().saturating_sub(max_count))
}

#[cfg(test)]
mod tests {
    use super::{prune_count, stale_workers_from_scores};

    #[test]
    fn history_past_its_age_is_pruned() {
        assert_eq!(prune_count(&[10, 20, 30, 40], 25, 100), 2);
        assert_eq!(prune_count(&[10, 20], 5, 100), 0);
    }

    #[test]
    fn a_burst_beyond_the_cap_loses_its_oldest() {
        assert_eq!(prune_count(&[10, 20, 30, 40, 50], 0, 3), 2);
        assert_eq!(prune_count(&[10, 20, 30, 40, 50], 35, 3), 3);
    }

    #[test]
    fn stale_workers_from_scores_flags_only_queues_past_threshold() {
        let queues = vec![
            "riven:index".to_string(),
            "riven:scrape".to_string(),
            "riven:download".to_string(),
        ];
        let beats = [Some(1_000), Some(700), None];
        let stale = stale_workers_from_scores(&queues, &beats, 1_050, 180);
        assert_eq!(stale, vec![("riven:scrape".to_string(), 350)]);
    }
}
