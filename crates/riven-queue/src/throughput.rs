//! Job throughput history for the Queues page's chart.
//!
//! apalis keeps finished jobs for hours and nothing about how many there were,
//! so the counts are recorded here. apalis-redis publishes an event as each job
//! lands in its done set (`tasks:<queue>:done`) or dead set (`tasks:<queue>:dead`),
//! so one subscriber sees every queue — including each plugin-hook queue as it
//! appears — without a hook in any worker.
//!
//! Counts go into one Redis hash per hour (`riven:metrics:throughput:<hour>`),
//! one field per outcome and five-minute slot, and each hash expires after
//! [`RETENTION_SECS`]. Events are only seen while this process is running, which
//! is also the only time jobs run.

use std::collections::HashMap;
use std::time::Duration;

use futures::StreamExt;

const KEY_PREFIX: &str = "riven:metrics:throughput:";
const SINCE_KEY: &str = "riven:metrics:throughput:since";
/// Finest resolution stored; every chart window is a whole multiple of it.
pub const SLOT_SECS: i64 = 300;
const HOUR_SECS: i64 = 3600;
const RETENTION_SECS: i64 = 31 * 24 * HOUR_SECS;
/// Matches every apalis event channel for this app's queues.
const CHANNEL_PATTERN: &str = "tasks:riven:*";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The job landed in the done set.
    Completed,
    /// The job ran out of attempts and landed in the dead set.
    Failed,
}

impl Outcome {
    fn tag(self) -> &'static str {
        match self {
            Self::Completed => "c",
            Self::Failed => "f",
        }
    }
}

/// Which outcome an apalis event channel reports, if any. Retries
/// (`…:scheduled:retry`), leases and heartbeats are not outcomes.
pub fn classify_channel(channel: &str) -> Option<Outcome> {
    if !channel.starts_with("tasks:riven:") {
        return None;
    }
    if channel.ends_with(":done") {
        Some(Outcome::Completed)
    } else if channel.ends_with(":dead") {
        Some(Outcome::Failed)
    } else {
        None
    }
}

fn hour_start(ts: i64) -> i64 {
    ts - ts.rem_euclid(HOUR_SECS)
}

fn hour_key(hour: i64) -> String {
    format!("{KEY_PREFIX}{hour}")
}

fn slot_field(outcome: Outcome, ts: i64) -> String {
    format!("{}:{}", outcome.tag(), ts.rem_euclid(HOUR_SECS) / SLOT_SECS)
}

/// Counts one finished job at `ts` (unix seconds).
pub async fn record(
    redis: &mut redis::aio::ConnectionManager,
    outcome: Outcome,
    ts: i64,
) -> redis::RedisResult<()> {
    let key = hour_key(hour_start(ts));
    redis::pipe()
        .cmd("HINCRBY")
        .arg(&key)
        .arg(slot_field(outcome, ts))
        .arg(1)
        .ignore()
        .cmd("EXPIRE")
        .arg(&key)
        .arg(RETENTION_SECS)
        .ignore()
        .query_async(redis)
        .await
}

/// Completed and failed counts per slot start (unix seconds) from `from` up to
/// and including the slot containing `to`.
pub async fn read_slots(
    redis: &mut redis::aio::ConnectionManager,
    from: i64,
    to: i64,
) -> redis::RedisResult<HashMap<i64, (u64, u64)>> {
    let first = hour_start(from);
    let hours: Vec<i64> = (0..)
        .map(|i| first + i * HOUR_SECS)
        .take_while(|h| *h <= to)
        .collect();
    let mut pipe = redis::pipe();
    for hour in &hours {
        pipe.cmd("HGETALL").arg(hour_key(*hour));
    }
    let rows: Vec<HashMap<String, u64>> = pipe.query_async(redis).await?;
    let mut slots: HashMap<i64, (u64, u64)> = HashMap::new();
    for (hour, row) in hours.into_iter().zip(rows) {
        for (field, count) in row {
            let Some((tag, slot)) = field.split_once(':') else {
                continue;
            };
            let Ok(slot) = slot.parse::<i64>() else {
                continue;
            };
            let entry = slots.entry(hour + slot * SLOT_SECS).or_default();
            match tag {
                "c" => entry.0 += count,
                "f" => entry.1 += count,
                _ => {}
            }
        }
    }
    Ok(slots)
}

/// When recording began (unix seconds), so a chart can say its history is short
/// rather than show a flat line as if nothing had run.
pub async fn recording_since(
    redis: &mut redis::aio::ConnectionManager,
) -> redis::RedisResult<Option<i64>> {
    redis::cmd("GET").arg(SINCE_KEY).query_async(redis).await
}

/// Starts the recorder. It resubscribes after a dropped connection.
pub fn spawn_recorder(redis_url: String, mut redis: redis::aio::ConnectionManager) {
    drop(tokio::spawn(async move {
        let _ignored: redis::RedisResult<bool> = redis::cmd("SET")
            .arg(SINCE_KEY)
            .arg(chrono::Utc::now().timestamp())
            .arg("NX")
            .query_async(&mut redis)
            .await;
        loop {
            if let Err(error) = subscribe_and_record(&redis_url, &mut redis).await {
                tracing::warn!(%error, "throughput recorder lost its subscription; retrying");
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }));
}

async fn subscribe_and_record(
    redis_url: &str,
    redis: &mut redis::aio::ConnectionManager,
) -> redis::RedisResult<()> {
    let client = redis::Client::open(redis_url)?;
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.psubscribe(CHANNEL_PATTERN).await?;
    let mut messages = pubsub.on_message();
    while let Some(message) = messages.next().await {
        let Some(outcome) = classify_channel(message.get_channel_name()) else {
            continue;
        };
        if let Err(error) = record(redis, outcome, chrono::Utc::now().timestamp()).await {
            tracing::debug!(%error, "could not record a job outcome");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn done_and_dead_channels_are_outcomes() {
        assert_eq!(
            classify_channel("tasks:riven:scrape:done"),
            Some(Outcome::Completed)
        );
        assert_eq!(
            classify_channel("tasks:riven:plugin-hook:riven.core.started:calendar:dead"),
            Some(Outcome::Failed)
        );
    }

    #[test]
    fn retries_leases_and_foreign_channels_are_not_outcomes() {
        assert_eq!(classify_channel("tasks:riven:scrape:scheduled:retry"), None);
        assert_eq!(classify_channel("tasks:riven:scrape:lock"), None);
        assert_eq!(classify_channel("tasks:riven:scrape:heartbeat"), None);
        assert_eq!(classify_channel("tasks:other:scrape:done"), None);
    }

    #[test]
    fn slots_fall_on_five_minute_boundaries_within_the_hour() {
        // 2026-12-08T10:07:30Z is 7m30s into its hour: slot 1 (05:00–09:59).
        let ts = 1_796_724_450;
        assert_eq!(hour_start(ts) % HOUR_SECS, 0);
        assert_eq!(slot_field(Outcome::Completed, ts), "c:1");
        assert_eq!(slot_field(Outcome::Failed, hour_start(ts) + 3599), "f:11");
        assert_eq!(slot_field(Outcome::Failed, hour_start(ts)), "f:0");
    }
}
