//! Read-only view of the apalis job queues, for the frontend's Queues page.
//!
//! Reads the apalis-redis keys directly rather than going through the board's
//! `/api/v1`: the board assumes the done set is a sorted set (it is a plain
//! set), so its `/queues` and `/stats` endpoints fail with `WRONGTYPE` against
//! this storage, and it has no history ordering. Key names come from
//! [`apalis_redis::Config`], so they follow the library, not a copy of its
//! format strings.
//!
//! Everything is admin-only: a job's payload carries provider identifiers and
//! download URLs.

use std::collections::HashMap;
use std::sync::Arc;

use apalis_redis::Config;
use async_graphql::{Context, Enum, Error, Object, Result, SimpleObject};
use riven_queue::JobQueue;

use crate::schema::auth::require_settings_access;

const MAX_PAGE_SIZE: i32 = 100;
const DEFAULT_PAGE_SIZE: i32 = 25;

/// Where a job is in its life, derived from which apalis structure holds it.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum QueueJobState {
    /// Ready to run; waiting for a free worker.
    Pending,
    /// Waiting for a later time: a retry's backoff, or a deliberate delay.
    Scheduled,
    /// Claimed by a worker.
    Running,
    /// Finished successfully (kept for a few hours).
    Done,
    /// Failed for good (kept for a day).
    Dead,
}

/// Job counts for one queue.
#[derive(SimpleObject)]
pub struct QueueSummary {
    /// The apalis queue name, e.g. `riven:scrape`.
    pub name: String,
    pub pending: i64,
    pub scheduled: i64,
    pub running: i64,
    pub done: i64,
    pub dead: i64,
    /// Workers currently registered on the queue.
    pub workers: i64,
}

/// One job in a queue.
#[derive(SimpleObject)]
pub struct QueueJob {
    pub id: String,
    pub queue: String,
    pub state: QueueJobState,
    /// How many times the job has run.
    pub attempts: Option<i32>,
    pub max_attempts: Option<i32>,
    /// Unix seconds a scheduled job becomes runnable.
    pub run_at: Option<i64>,
    pub locked_by: Option<String>,
    /// Unix seconds a worker claimed it.
    pub locked_at: Option<i64>,
    /// Unix seconds it last finished (successfully or not).
    pub done_at: Option<i64>,
    /// The handler's result as apalis stored it (`{"Ok":null}` or an error).
    pub result: Option<String>,
    /// The job's arguments.
    pub payload: Option<serde_json::Value>,
}

#[derive(SimpleObject)]
pub struct QueueJobPage {
    /// Jobs in this state across all pages.
    pub total: i64,
    pub jobs: Vec<QueueJob>,
}

/// How far back a throughput chart looks.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ThroughputWindow {
    Hour,
    Day,
    Week,
    Fortnight,
    Month,
}

impl ThroughputWindow {
    const fn seconds(self) -> i64 {
        match self {
            Self::Hour => 3_600,
            Self::Day => 86_400,
            Self::Week => 7 * 86_400,
            Self::Fortnight => 14 * 86_400,
            Self::Month => 30 * 86_400,
        }
    }

    /// Bucket width, chosen so every window draws 48–180 points.
    const fn bucket_seconds(self) -> i64 {
        match self {
            Self::Hour => 300,
            Self::Day => 1_800,
            Self::Week => 3_600,
            Self::Fortnight => 7_200,
            Self::Month => 14_400,
        }
    }
}

#[derive(SimpleObject)]
pub struct ThroughputPoint {
    /// Unix seconds the bucket starts.
    pub at: i64,
    pub completed: i64,
    pub failed: i64,
}

/// Jobs that finished across every queue over a window.
#[derive(SimpleObject)]
pub struct QueueThroughput {
    pub points: Vec<ThroughputPoint>,
    pub completed: i64,
    /// Jobs that ran out of attempts.
    pub failed: i64,
    pub bucket_seconds: i64,
    /// Unix seconds recording began. Earlier history does not exist, so a
    /// window reaching back past this is partly empty.
    pub recording_since: Option<i64>,
}

/// Folds five-minute slot counts into `bucket`-wide buckets covering
/// `[now - window, now]`, oldest first, with empty buckets included so the
/// chart's x axis is continuous.
fn rebucket(
    slots: &HashMap<i64, (u64, u64)>,
    now: i64,
    window: i64,
    bucket: i64,
) -> Vec<ThroughputPoint> {
    let first = (now - window).div_euclid(bucket) * bucket;
    let last = now.div_euclid(bucket) * bucket;
    let mut points: Vec<ThroughputPoint> = (0..=((last - first) / bucket))
        .map(|i| ThroughputPoint {
            at: first + i * bucket,
            completed: 0,
            failed: 0,
        })
        .collect();
    for (&slot, &(completed, failed)) in slots {
        let Ok(index) = usize::try_from((slot.div_euclid(bucket) * bucket - first) / bucket) else {
            continue;
        };
        if let Some(point) = points.get_mut(index) {
            point.completed += i64::try_from(completed).unwrap_or(i64::MAX);
            point.failed += i64::try_from(failed).unwrap_or(i64::MAX);
        }
    }
    points
}

#[derive(Default)]
pub struct QueuesQuery;

fn redis_err(e: redis::RedisError) -> Error {
    Error::new(format!("redis: {e}"))
}

/// The queue's config, only for a queue this process owns — a caller-supplied
/// name never becomes an arbitrary Redis key prefix.
fn known_queue(queue: &JobQueue, name: &str) -> Result<Config> {
    if queue.queue_names().iter().any(|n| n == name) {
        Ok(Config::default().queue(name))
    } else {
        Err(Error::new(format!("unknown queue `{name}`")))
    }
}

async fn workers_of(
    redis: &mut redis::aio::ConnectionManager,
    config: &Config,
) -> Result<Vec<String>> {
    redis::cmd("ZRANGE")
        .arg(config.workers_set())
        .arg(0i64)
        .arg(-1i64)
        .query_async(redis)
        .await
        .map_err(redis_err)
}

async fn running_ids(
    redis: &mut redis::aio::ConnectionManager,
    config: &Config,
) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for worker in workers_of(redis, config).await? {
        let members: Vec<String> = redis::cmd("SMEMBERS")
            .arg(format!("{}:{worker}", config.inflight_jobs_set()))
            .query_async(redis)
            .await
            .map_err(redis_err)?;
        ids.extend(members);
    }
    Ok(ids)
}

async fn summarize(redis: &mut redis::aio::ConnectionManager, name: &str) -> Result<QueueSummary> {
    let config = Config::default().queue(name);
    let (pending, scheduled, done, dead, workers): (i64, i64, i64, i64, i64) = redis::pipe()
        .cmd("LLEN")
        .arg(config.active_jobs_list())
        .cmd("ZCARD")
        .arg(config.scheduled_jobs_set())
        .cmd("SCARD")
        .arg(config.done_jobs_set())
        .cmd("SCARD")
        .arg(config.dead_jobs_set())
        .cmd("ZCARD")
        .arg(config.workers_set())
        .query_async(redis)
        .await
        .map_err(redis_err)?;
    let running = running_ids(redis, &config).await?.len() as i64;
    Ok(QueueSummary {
        name: name.to_string(),
        pending,
        scheduled,
        running,
        done,
        dead,
        workers,
    })
}

fn field<T: std::str::FromStr>(meta: &HashMap<String, String>, key: &str) -> Option<T> {
    meta.get(key).filter(|v| !v.is_empty())?.parse().ok()
}

/// Builds one job from its metadata hash and raw payload.
fn build_job(
    queue: &str,
    id: String,
    state: QueueJobState,
    run_at: Option<i64>,
    meta: &HashMap<String, String>,
    payload: Option<String>,
) -> QueueJob {
    QueueJob {
        id,
        queue: queue.to_string(),
        state,
        attempts: field(meta, "attempts"),
        max_attempts: field(meta, "max_attempts"),
        run_at,
        locked_by: meta.get("locked_by").filter(|v| !v.is_empty()).cloned(),
        locked_at: field(meta, "locked_at"),
        done_at: field(meta, "done_at"),
        result: meta.get("result").filter(|v| !v.is_empty()).cloned(),
        payload: payload.and_then(|raw| serde_json::from_str(&raw).ok()),
    }
}

/// Fetches metadata and payload for `ids`, in order.
async fn hydrate(
    redis: &mut redis::aio::ConnectionManager,
    config: &Config,
    queue: &str,
    state: QueueJobState,
    ids: Vec<(String, Option<i64>)>,
) -> Result<Vec<QueueJob>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut pipe = redis::pipe();
    for (id, _) in &ids {
        pipe.cmd("HGETALL")
            .arg(format!("{}:{id}", config.job_meta_hash()));
        pipe.cmd("HGET").arg(config.job_data_hash()).arg(id);
    }
    let rows: Vec<redis::Value> = pipe.query_async(redis).await.map_err(redis_err)?;
    let mut jobs = Vec::with_capacity(ids.len());
    let mut rows = rows.into_iter();
    for (id, run_at) in ids {
        let (Some(meta), Some(data)) = (rows.next(), rows.next()) else {
            break;
        };
        let meta: HashMap<String, String> = redis::from_redis_value(meta).unwrap_or_default();
        let payload: Option<String> = redis::from_redis_value(data).unwrap_or_default();
        jobs.push(build_job(queue, id, state, run_at, &meta, payload));
    }
    Ok(jobs)
}

/// The finished/dead sets are unordered, so order them newest-first by the
/// `done_at` apalis stamps on each job. History is capped (a few hundred done,
/// a few thousand dead), so reading every stamp stays cheap.
async fn newest_first(
    redis: &mut redis::aio::ConnectionManager,
    config: &Config,
    set_key: String,
) -> Result<Vec<(String, Option<i64>)>> {
    let ids: Vec<String> = redis::cmd("SMEMBERS")
        .arg(set_key)
        .query_async(redis)
        .await
        .map_err(redis_err)?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut pipe = redis::pipe();
    for id in &ids {
        pipe.cmd("HGET")
            .arg(format!("{}:{id}", config.job_meta_hash()))
            .arg("done_at");
    }
    let stamps: Vec<Option<i64>> = pipe.query_async(redis).await.map_err(redis_err)?;
    let mut rows: Vec<(String, Option<i64>)> = ids.into_iter().zip(stamps).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(rows)
}

#[Object]
impl QueuesQuery {
    /// Every queue with its job counts.
    async fn queues(&self, ctx: &Context<'_>) -> Result<Vec<QueueSummary>> {
        require_settings_access(ctx)?;
        let queue = ctx.data::<Arc<JobQueue>>()?;
        let mut redis = queue.redis.clone();
        let mut names = queue.queue_names();
        names.sort();
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            out.push(summarize(&mut redis, &name).await?);
        }
        Ok(out)
    }

    /// Jobs that completed or failed across every queue, bucketed over a
    /// window. Counted from when this version started recording.
    async fn queue_throughput(
        &self,
        ctx: &Context<'_>,
        window: ThroughputWindow,
    ) -> Result<QueueThroughput> {
        require_settings_access(ctx)?;
        let queue = ctx.data::<Arc<JobQueue>>()?;
        let mut redis = queue.redis.clone();
        let now = chrono::Utc::now().timestamp();
        let slots = riven_queue::throughput::read_slots(&mut redis, now - window.seconds(), now)
            .await
            .map_err(redis_err)?;
        let points = rebucket(&slots, now, window.seconds(), window.bucket_seconds());
        let completed = points.iter().map(|p| p.completed).sum();
        let failed = points.iter().map(|p| p.failed).sum();
        let recording_since = riven_queue::throughput::recording_since(&mut redis)
            .await
            .map_err(redis_err)?;
        Ok(QueueThroughput {
            points,
            completed,
            failed,
            bucket_seconds: window.bucket_seconds(),
            recording_since,
        })
    }

    /// One page of a queue's jobs in a given state: newest first for done and
    /// dead, next-to-run first for scheduled, queue order for the rest.
    async fn queue_jobs(
        &self,
        ctx: &Context<'_>,
        queue: String,
        state: QueueJobState,
        #[graphql(default = 1)] page: i32,
        page_size: Option<i32>,
    ) -> Result<QueueJobPage> {
        require_settings_access(ctx)?;
        let job_queue = ctx.data::<Arc<JobQueue>>()?;
        let config = known_queue(job_queue, &queue)?;
        let mut redis = job_queue.redis.clone();

        let page_size = usize::try_from(
            page_size
                .unwrap_or(DEFAULT_PAGE_SIZE)
                .clamp(1, MAX_PAGE_SIZE),
        )
        .unwrap_or(1);
        let start = usize::try_from(page.max(1) - 1).unwrap_or(0) * page_size;

        let (total, ids): (i64, Vec<(String, Option<i64>)>) = match state {
            QueueJobState::Pending => {
                let key = config.active_jobs_list();
                let total: i64 = redis::cmd("LLEN")
                    .arg(&key)
                    .query_async(&mut redis)
                    .await
                    .map_err(redis_err)?;
                let ids: Vec<String> = redis::cmd("LRANGE")
                    .arg(&key)
                    .arg(start as i64)
                    .arg((start + page_size - 1) as i64)
                    .query_async(&mut redis)
                    .await
                    .map_err(redis_err)?;
                (total, ids.into_iter().map(|id| (id, None)).collect())
            }
            QueueJobState::Scheduled => {
                let key = config.scheduled_jobs_set();
                let total: i64 = redis::cmd("ZCARD")
                    .arg(&key)
                    .query_async(&mut redis)
                    .await
                    .map_err(redis_err)?;
                let rows: Vec<(String, f64)> = redis::cmd("ZRANGE")
                    .arg(&key)
                    .arg(start as i64)
                    .arg((start + page_size - 1) as i64)
                    .arg("WITHSCORES")
                    .query_async(&mut redis)
                    .await
                    .map_err(redis_err)?;
                (
                    total,
                    rows.into_iter()
                        .map(|(id, at)| (id, Some(at as i64)))
                        .collect(),
                )
            }
            QueueJobState::Running => {
                let mut ids = running_ids(&mut redis, &config).await?;
                ids.sort();
                let total = ids.len() as i64;
                (
                    total,
                    ids.into_iter()
                        .skip(start)
                        .take(page_size)
                        .map(|id| (id, None))
                        .collect(),
                )
            }
            QueueJobState::Done | QueueJobState::Dead => {
                let key = if state == QueueJobState::Done {
                    config.done_jobs_set()
                } else {
                    config.dead_jobs_set()
                };
                let all = newest_first(&mut redis, &config, key).await?;
                let total = all.len() as i64;
                (
                    total,
                    all.into_iter()
                        .skip(start)
                        .take(page_size)
                        .map(|(id, _)| (id, None))
                        .collect(),
                )
            }
        };

        let jobs = hydrate(&mut redis, &config, &queue, state, ids).await?;
        Ok(QueueJobPage { total, jobs })
    }

    /// A single job by id, wherever it currently sits.
    async fn queue_job(
        &self,
        ctx: &Context<'_>,
        queue: String,
        id: String,
    ) -> Result<Option<QueueJob>> {
        require_settings_access(ctx)?;
        let job_queue = ctx.data::<Arc<JobQueue>>()?;
        let config = known_queue(job_queue, &queue)?;
        let mut redis = job_queue.redis.clone();

        let mut run_at = None;
        let state = if redis::cmd("SISMEMBER")
            .arg(config.done_jobs_set())
            .arg(&id)
            .query_async::<bool>(&mut redis)
            .await
            .map_err(redis_err)?
        {
            QueueJobState::Done
        } else if redis::cmd("SISMEMBER")
            .arg(config.dead_jobs_set())
            .arg(&id)
            .query_async::<bool>(&mut redis)
            .await
            .map_err(redis_err)?
        {
            QueueJobState::Dead
        } else if let Some(score) = redis::cmd("ZSCORE")
            .arg(config.scheduled_jobs_set())
            .arg(&id)
            .query_async::<Option<f64>>(&mut redis)
            .await
            .map_err(redis_err)?
        {
            run_at = Some(score as i64);
            QueueJobState::Scheduled
        } else if running_ids(&mut redis, &config).await?.contains(&id) {
            QueueJobState::Running
        } else {
            QueueJobState::Pending
        };

        let mut jobs = hydrate(&mut redis, &config, &queue, state, vec![(id, run_at)]).await?;
        // A pending guess for an id nothing knows about has neither metadata
        // nor payload; report it as absent rather than as an empty job.
        Ok(jobs
            .pop()
            .filter(|job| job.payload.is_some() || job.state != QueueJobState::Pending))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn job_reads_apalis_metadata_fields() {
        let m = meta(&[
            ("attempts", "2"),
            ("max_attempts", "25"),
            ("locked_by", "riven-scrape"),
            ("locked_at", "1796724493"),
            ("done_at", "1796724503"),
            ("result", r#"{"Ok":null}"#),
        ]);
        let job = build_job(
            "riven:scrape",
            "abc".into(),
            QueueJobState::Done,
            None,
            &m,
            Some(r#"{"id":7,"title":"Show"}"#.into()),
        );
        assert_eq!(job.attempts, Some(2));
        assert_eq!(job.max_attempts, Some(25));
        assert_eq!(job.locked_by.as_deref(), Some("riven-scrape"));
        assert_eq!(job.done_at, Some(1796724503));
        assert_eq!(job.payload.unwrap()["id"], 7);
    }

    #[test]
    fn empty_metadata_fields_are_absent_not_zero() {
        // apalis writes `locked_at`/`idempotency_key` as empty strings on a
        // job nobody has claimed; those must not surface as 0 or "".
        let m = meta(&[("locked_at", ""), ("locked_by", ""), ("result", "")]);
        let job = build_job("q", "id".into(), QueueJobState::Pending, None, &m, None);
        assert_eq!(job.locked_at, None);
        assert_eq!(job.locked_by, None);
        assert_eq!(job.result, None);
        assert!(job.payload.is_none());
    }

    #[test]
    fn rebucket_sums_slots_and_keeps_empty_buckets() {
        // Two hours of 30-minute buckets ending at 10:07; slots at 08:05,
        // 08:20 (same bucket) and 09:35.
        let now = 1_796_724_450; // 2026-12-08T10:07:30Z
        let t = |h: i64, m: i64| now - (now % 3600) - 2 * 3600 + h * 3600 + m * 60;
        let slots = HashMap::from([(t(0, 5), (2, 0)), (t(0, 20), (3, 1)), (t(1, 35), (4, 2))]);
        let points = rebucket(&slots, now, 2 * 3600, 1800);
        assert!(points.windows(2).all(|w| w[1].at - w[0].at == 1800));
        assert_eq!(points.last().map(|p| p.at), Some(now - now % 1800));
        let at = |h, m| {
            points
                .iter()
                .find(|p| p.at == t(h, m) - t(h, m) % 1800)
                .unwrap()
        };
        assert_eq!((at(0, 5).completed, at(0, 5).failed), (5, 1));
        assert_eq!((at(1, 35).completed, at(1, 35).failed), (4, 2));
        assert_eq!(at(1, 5).completed, 0);
    }

    #[test]
    fn rebucket_ignores_slots_outside_the_window() {
        let now = 1_796_724_450;
        let slots = HashMap::from([(now - 10 * 86_400, (9, 9))]);
        let points = rebucket(&slots, now, 3600, 300);
        assert_eq!(
            points.iter().map(|p| p.completed + p.failed).sum::<i64>(),
            0
        );
    }

    #[test]
    fn unparseable_payload_is_dropped_not_fatal() {
        let job = build_job(
            "q",
            "id".into(),
            QueueJobState::Pending,
            None,
            &HashMap::new(),
            Some("not json".into()),
        );
        assert!(job.payload.is_none());
    }
}
