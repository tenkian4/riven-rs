//! Per-provider connection pool.
//!
//! One pool per configured provider. A semaphore enforces the provider's
//! `max_connections`; connections are created lazily, reused while warm, and
//! reaped once they have been idle long enough that the provider would drop
//! them anyway.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio::time::Instant;

use super::client::{NntpClient, Traffic};
use super::{NntpError, NntpProvider, NntpServerConfig};

/// How often the reaper sweeps the idle queue.
const REAP_INTERVAL: Duration = Duration::from_secs(15);
/// Idle connections older than this are closed. Commercial providers silently
/// drop idle sockets at around this age, so holding them longer only means
/// discovering the drop on the next command instead of here.
const MAX_IDLE: Duration = Duration::from_secs(30);
/// Waits longer than this mean the account limit is the bottleneck, which is
/// worth seeing in logs.
const SLOW_ACQUIRE: Duration = Duration::from_millis(250);
/// Consecutive `430`s before a provider is tried after its healthier peers.
const NOT_FOUND_DEMOTE_THRESHOLD: u32 = 3;
/// Consecutive transport failures — timeout, io, tls — before the same
/// happens. Separate from the `430` count because they mean different things:
/// a `430` says the provider never had the article, a timeout says it is not
/// answering. Both are reasons to try someone else first.
const FAILURE_DEMOTE_THRESHOLD: u32 = 3;
/// Consecutive successes that clear a demotion.
const SUCCESS_PROMOTE_THRESHOLD: u32 = 10;
/// How long a demotion lasts before the provider is back in normal rotation
/// with a clean record. Without it a demotion was effectively permanent: a
/// demoted provider is only asked once its healthier peers have failed, so it
/// almost never saw the `SUCCESS_PROMOTE_THRESHOLD` run that would clear it —
/// a short burst of `430`s once left a fast provider idle for most of a day
/// while playback crawled along on the slow one. A provider that is still
/// unhealthy is simply demoted again after a few more misses.
const DEMOTION_TTL: Duration = Duration::from_secs(5 * 60);
/// Initial cooldown when a provider trips its soft circuit breaker on
/// repeated transport/dial failures, doubling up to [`MAX_COOLDOWN`].
const INITIAL_COOLDOWN: Duration = Duration::from_secs(15);
const MAX_COOLDOWN: Duration = Duration::from_secs(120);
/// How often a `502` / connection-limit-throttled pool regrows its effective
/// connection ceiling by +1 slot until back to configured capacity.
const THROTTLE_REGROW_STEP: Duration = Duration::from_secs(5);

/// Default floor on the time one article gets against one provider, used
/// wherever [`NntpServerConfig::article_timeout`] is not set to something else.
///
/// Sits above the worst article latency healthy providers have been measured
/// at (p99 1.7 s normally, 11.7 s against an oversubscribed pool), so a
/// legitimately slow fetch is never cut short — while still being an order of
/// magnitude below the 175 s single-article stall this bound exists for.
pub const DEFAULT_ARTICLE_TIMEOUT: Duration = Duration::from_secs(15);
/// Multiple of the configured floor that a measured-slow provider may reach.
/// Bounds the budget without pinning it to a wall-clock number that a genuinely
/// slow provider would trip on: a playback read blocked past this has already
/// cost the player its cushion, so waiting longer on one provider can only turn
/// a stutter into a stall.
const MAX_BUDGET_OVER_FLOOR: u32 = 3;
/// Multiple of a provider's own measured article latency allowed before a
/// fetch is treated as stalled rather than merely slow. Scaling off the
/// provider rather than a flat number keeps the bound honest on a slow
/// provider and tight on a fast one.
const STALL_LATENCY_MULTIPLE: u32 = 8;
/// Multiple of a provider's measured article latency after which the same
/// article is also asked of the next provider — a hedge. Well past a normal
/// fetch, so only the slow tail is ever duplicated.
const HEDGE_LATENCY_MULTIPLE: u64 = 4;
/// Floor on the hedge delay, so a provider measured as very fast isn't hedged
/// against on ordinary jitter.
const HEDGE_MIN: Duration = Duration::from_millis(500);
/// Hedge delay before a provider has a latency estimate of its own.
const HEDGE_DEFAULT: Duration = Duration::from_secs(1);
/// Weight of the newest sample in the latency EWMA, as a right shift: the
/// estimate moves an eighth of the way to each new observation.
const LATENCY_EWMA_SHIFT: u32 = 3;

/// Priority lane for borrowing NNTP connections.
///
/// Playback reads preempt normal ingest and background health/backfill work and
/// keep reserved connection headroom while active streams are present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RequestPriority {
    Playback = 0,
    #[default]
    Normal = 1,
    Background = 2,
}

#[derive(Default)]
struct SlotsState {
    in_use: usize,
    playback_active: usize,
    waiters: [usize; 3],
    /// Adaptive ceiling applied after a `502` / connection-limit refusal.
    throttle_cap: Option<usize>,
    last_throttle_step: Option<Instant>,
}

impl SlotsState {
    fn maybe_regrow_throttle(&mut self, capacity: usize) {
        let Some(cap) = self.throttle_cap else {
            return;
        };
        let Some(last) = self.last_throttle_step else {
            return;
        };
        let steps = (last.elapsed().as_secs() / THROTTLE_REGROW_STEP.as_secs()) as usize;
        if steps == 0 {
            return;
        }
        let next = cap.saturating_add(steps);
        if next >= capacity {
            self.throttle_cap = None;
            self.last_throttle_step = None;
        } else {
            self.throttle_cap = Some(next);
            self.last_throttle_step = Some(Instant::now());
        }
    }

    fn effective_limit(&self, capacity: usize) -> usize {
        self.throttle_cap
            .map_or(capacity, |cap| cap.min(capacity).max(1))
    }

    fn effective_cap(
        &self,
        priority: RequestPriority,
        capacity: usize,
        streams_active: bool,
    ) -> usize {
        let limit = self.effective_limit(capacity);
        if !streams_active || limit <= 1 {
            return limit;
        }
        match priority {
            RequestPriority::Playback => limit,
            RequestPriority::Normal => {
                let headroom = (limit / 4).max(1).min(limit - 1);
                limit - headroom
            }
            RequestPriority::Background => {
                let headroom = (limit / 2).max(1).min(limit - 1);
                limit - headroom
            }
        }
    }

    fn can_acquire(
        &self,
        priority: RequestPriority,
        capacity: usize,
        streams_active: bool,
    ) -> bool {
        let higher_waiting = match priority {
            RequestPriority::Playback => false,
            RequestPriority::Normal => self.waiters[RequestPriority::Playback as usize] > 0,
            RequestPriority::Background => {
                self.waiters[RequestPriority::Playback as usize] > 0
                    || self.waiters[RequestPriority::Normal as usize] > 0
            }
        };
        !higher_waiting && self.in_use < self.effective_cap(priority, capacity, streams_active)
    }
}

struct PrioritySlots {
    capacity: usize,
    state: Mutex<SlotsState>,
    notify: Notify,
}

impl PrioritySlots {
    fn new(capacity: usize) -> Arc<Self> {
        Arc::new(Self {
            capacity: capacity.max(1),
            state: Mutex::new(SlotsState::default()),
            notify: Notify::new(),
        })
    }

    fn try_acquire(self: &Arc<Self>, priority: RequestPriority) -> Option<PriorityPermit> {
        let mut guard = self.state.lock();
        guard.maybe_regrow_throttle(self.capacity);
        let streams_active =
            guard.playback_active > 0 || crate::state::global_active_streams().has_active();
        if !guard.can_acquire(priority, self.capacity, streams_active) {
            return None;
        }
        guard.in_use += 1;
        if priority == RequestPriority::Playback {
            guard.playback_active += 1;
        }
        Some(PriorityPermit {
            slots: Arc::clone(self),
            priority,
        })
    }

    fn has_spare_slot(&self, priority: RequestPriority) -> bool {
        let mut guard = self.state.lock();
        guard.maybe_regrow_throttle(self.capacity);
        let streams_active =
            guard.playback_active > 0 || crate::state::global_active_streams().has_active();
        guard.can_acquire(priority, self.capacity, streams_active)
    }

    fn record_connection_limit(&self) -> usize {
        let mut guard = self.state.lock();
        let current = guard.effective_limit(self.capacity);
        let reduced = current.min(guard.in_use.max(1)).saturating_sub(1).max(1);
        guard.throttle_cap = Some(reduced);
        guard.last_throttle_step = Some(Instant::now());
        reduced
    }

    fn effective_capacity(&self) -> usize {
        let mut guard = self.state.lock();
        guard.maybe_regrow_throttle(self.capacity);
        guard.effective_limit(self.capacity)
    }

    async fn acquire(self: &Arc<Self>, priority: RequestPriority) -> PriorityPermit {
        if let Some(permit) = self.try_acquire(priority) {
            return permit;
        }

        struct WaiterGuard {
            slots: Arc<PrioritySlots>,
            priority: RequestPriority,
            registered: bool,
        }

        impl Drop for WaiterGuard {
            fn drop(&mut self) {
                if !self.registered {
                    return;
                }
                let idx = self.priority as usize;
                let wake = {
                    let mut guard = self.slots.state.lock();
                    guard.waiters[idx] = guard.waiters[idx].saturating_sub(1);
                    guard.waiters[idx] == 0
                };
                if wake {
                    self.slots.notify.notify_waiters();
                }
            }
        }

        {
            let mut guard = self.state.lock();
            guard.waiters[priority as usize] += 1;
        }
        let mut waiter_guard = WaiterGuard {
            slots: Arc::clone(self),
            priority,
            registered: true,
        };

        loop {
            let mut notified = std::pin::pin!(self.notify.notified());
            notified.as_mut().enable();
            {
                let mut guard = self.state.lock();
                guard.maybe_regrow_throttle(self.capacity);
                let streams_active =
                    guard.playback_active > 0 || crate::state::global_active_streams().has_active();
                if guard.can_acquire(priority, self.capacity, streams_active) {
                    guard.waiters[priority as usize] =
                        guard.waiters[priority as usize].saturating_sub(1);
                    waiter_guard.registered = false;
                    guard.in_use += 1;
                    if priority == RequestPriority::Playback {
                        guard.playback_active += 1;
                    }
                    drop(guard);
                    self.notify.notify_waiters();
                    return PriorityPermit {
                        slots: Arc::clone(self),
                        priority,
                    };
                }
            }
            notified.await;
        }
    }
}

struct PriorityPermit {
    slots: Arc<PrioritySlots>,
    priority: RequestPriority,
}

impl Drop for PriorityPermit {
    fn drop(&mut self) {
        {
            let mut guard = self.slots.state.lock();
            guard.in_use = guard.in_use.saturating_sub(1);
            if self.priority == RequestPriority::Playback {
                guard.playback_active = guard.playback_active.saturating_sub(1);
            }
        }
        self.slots.notify.notify_waiters();
    }
}

pub struct ClientPool {
    config: Arc<NntpServerConfig>,
    backbone: Option<&'static str>,
    priority: i32,
    is_backup: bool,
    slots: Arc<PrioritySlots>,
    idle: Mutex<Vec<NntpClient>>,
    traffic: Arc<Traffic>,
    open: AtomicUsize,
    leased: AtomicUsize,
    health: Health,
}

/// Rolling view of how well one provider is answering: what an article costs
/// against it, and whether it has been failing often enough to be tried after
/// its peers.
///
/// This is the whole of riven's provider-health policy, and it is deliberately
/// softer than a circuit breaker. A breaker takes a provider out of rotation
/// entirely, which is the right shape when there are dozens of interchangeable
/// backends; an install here typically has two, so removing one is closer to an
/// outage than a mitigation. Demotion reorders instead — a bad provider is
/// still tried, just last.
struct Health {
    /// EWMA of successful `BODY` durations in milliseconds. Zero until the
    /// first article lands, which reads as "no estimate yet".
    latency_ms: AtomicU64,
    consecutive_not_found: AtomicU32,
    consecutive_failure: AtomicU32,
    consecutive_success: AtomicU32,
    /// When the current demotion began, so it can lapse after `DEMOTION_TTL`.
    demoted_since: Mutex<Option<Instant>>,
    /// Soft circuit-breaker cooldown after repeated transport/auth failures.
    cooldown_until: Mutex<Option<Instant>>,
    cooldown_duration: Mutex<Duration>,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            latency_ms: AtomicU64::new(0),
            consecutive_not_found: AtomicU32::new(0),
            consecutive_failure: AtomicU32::new(0),
            consecutive_success: AtomicU32::new(0),
            demoted_since: Mutex::new(None),
            cooldown_until: Mutex::new(None),
            cooldown_duration: Mutex::new(INITIAL_COOLDOWN),
        }
    }
}

impl Health {
    fn in_cooldown(&self) -> bool {
        let mut until = self.cooldown_until.lock();
        match *until {
            Some(deadline) if Instant::now() < deadline => true,
            Some(_) => {
                *until = None;
                false
            }
            None => false,
        }
    }

    fn trip_cooldown(&self) -> Duration {
        let mut dur = self.cooldown_duration.lock();
        let applied = *dur;
        *dur = (*dur * 2).min(MAX_COOLDOWN);
        *self.cooldown_until.lock() = Some(Instant::now() + applied);
        applied
    }

    fn clear_cooldown(&self) {
        *self.cooldown_until.lock() = None;
        *self.cooldown_duration.lock() = INITIAL_COOLDOWN;
    }
    fn is_demoted(&self) -> bool {
        let over_threshold = self.consecutive_not_found.load(Ordering::Relaxed)
            >= NOT_FOUND_DEMOTE_THRESHOLD
            || self.consecutive_failure.load(Ordering::Relaxed) >= FAILURE_DEMOTE_THRESHOLD;
        if !over_threshold {
            return false;
        }
        let mut since = self.demoted_since.lock();
        let started = *since.get_or_insert_with(Instant::now);
        if started.elapsed() < DEMOTION_TTL {
            return true;
        }
        // Served its time. Clearing the counts — not just the timestamp — is
        // what lets a fresh run of misses demote it again: the demotion only
        // re-arms when a count climbs back to its threshold.
        *since = None;
        self.consecutive_not_found.store(0, Ordering::Relaxed);
        self.consecutive_failure.store(0, Ordering::Relaxed);
        false
    }

    /// How long one article may take against this provider before the fetch is
    /// abandoned and the next provider tried, given that provider's configured
    /// floor.
    fn article_budget(&self, floor: Duration) -> Duration {
        let latency = self.latency_ms.load(Ordering::Relaxed);
        if latency == 0 {
            return floor;
        }
        Duration::from_millis(latency.saturating_mul(u64::from(STALL_LATENCY_MULTIPLE)))
            .clamp(floor, floor.saturating_mul(MAX_BUDGET_OVER_FLOOR))
    }

    fn record_latency(&self, sample: Duration) {
        let sample = sample.as_millis().min(u128::from(u64::MAX)) as u64;
        let previous = self.latency_ms.load(Ordering::Relaxed);
        let next = if previous == 0 {
            sample
        } else {
            // previous + (sample - previous) / 2^shift, in integer arithmetic
            // that cannot underflow when the sample is the smaller of the two.
            let step = previous.abs_diff(sample) >> LATENCY_EWMA_SHIFT;
            if sample >= previous {
                previous.saturating_add(step)
            } else {
                previous.saturating_sub(step)
            }
        };
        self.latency_ms.store(next.max(1), Ordering::Relaxed);
    }
}

impl ClientPool {
    pub fn new(provider: NntpProvider) -> Arc<Self> {
        let pool = Self::unreaped(provider);
        spawn_reaper(Arc::downgrade(&pool));
        pool
    }

    /// A pool with no background reaper, so a test can age the idle queue past
    /// [`MAX_IDLE`] and still observe what [`ClientPool::acquire`] does with it.
    /// Advancing a paused clock fires the reaper's timer, which would otherwise
    /// clean up first and hide the checkout path entirely.
    fn unreaped(provider: NntpProvider) -> Arc<Self> {
        let capacity = provider.config.max_connections.max(1) as usize;
        let backbone = crate::pool::backbone_for_host(&provider.config.host);
        Arc::new(Self {
            config: Arc::new(provider.config),
            backbone,
            priority: provider.priority,
            is_backup: provider.is_backup,
            slots: PrioritySlots::new(capacity),
            idle: Mutex::new(Vec::new()),
            traffic: Arc::new(Traffic::default()),
            open: AtomicUsize::new(0),
            leased: AtomicUsize::new(0),
            health: Health::default(),
        })
    }

    pub fn host(&self) -> &str {
        &self.config.host
    }

    pub fn backbone(&self) -> Option<&'static str> {
        self.backbone
    }

    pub fn has_spare_slot(&self, priority: RequestPriority) -> bool {
        self.slots.has_spare_slot(priority)
    }

    pub fn effective_capacity(&self) -> usize {
        self.slots.effective_capacity()
    }

    pub fn record_connection_limit(&self) {
        let reduced = self.slots.record_connection_limit();
        tracing::warn!(
            host = %self.config.host,
            effective_capacity = reduced,
            configured_capacity = self.capacity(),
            "nntp provider hit connection limit; temporarily throttling pool ceiling"
        );
    }

    pub fn in_cooldown(&self) -> bool {
        self.health.in_cooldown()
    }

    pub fn record_fatal_failure(&self) {
        self.health.consecutive_success.store(0, Ordering::Relaxed);
        self.health
            .consecutive_failure
            .store(FAILURE_DEMOTE_THRESHOLD, Ordering::Relaxed);
        let cooldown = self.health.trip_cooldown();
        tracing::warn!(
            host = %self.config.host,
            cooldown_secs = cooldown.as_secs(),
            "nntp provider hit fatal error; entering circuit-breaker cooldown"
        );
    }

    pub fn priority(&self) -> i32 {
        self.priority
    }

    pub fn is_backup(&self) -> bool {
        self.is_backup
    }

    pub fn capacity(&self) -> usize {
        self.config.max_connections.max(1) as usize
    }

    pub fn traffic(&self) -> &Traffic {
        &self.traffic
    }

    /// True while this provider is being skipped past healthier ones — because
    /// it keeps answering `430` for articles others can serve, or because it
    /// keeps failing to answer at all.
    pub fn is_demoted(&self) -> bool {
        self.health.is_demoted()
    }

    pub fn consecutive_not_found(&self) -> u32 {
        self.health.consecutive_not_found.load(Ordering::Relaxed)
    }

    pub fn consecutive_failure(&self) -> u32 {
        self.health.consecutive_failure.load(Ordering::Relaxed)
    }

    /// How long one article may take against this provider before the caller
    /// should give up on it and try the next. Derived from this provider's own
    /// measured latency — see [`Health::article_budget`].
    pub fn article_budget(&self) -> Duration {
        self.health.article_budget(self.config.article_timeout)
    }

    /// How long a fetch may run against this provider before the same article
    /// is also asked of the next one. Scaled off this provider's own measured
    /// latency, floored at [`HEDGE_MIN`] and never past its article budget —
    /// by then the fetch has failed over anyway.
    pub fn hedge_delay(&self) -> Duration {
        let latency_ms = self.health.latency_ms.load(Ordering::Relaxed);
        let delay = if latency_ms == 0 {
            HEDGE_DEFAULT
        } else {
            Duration::from_millis(latency_ms.saturating_mul(HEDGE_LATENCY_MULTIPLE))
        };
        delay.max(HEDGE_MIN).min(self.article_budget())
    }

    pub fn record_not_found(&self) {
        self.health.consecutive_success.store(0, Ordering::Relaxed);
        let count = self
            .health
            .consecutive_not_found
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        if count == NOT_FOUND_DEMOTE_THRESHOLD {
            tracing::info!(
                host = %self.config.host,
                consecutive_not_found = count,
                "nntp provider demoted behind healthier providers"
            );
        }
    }

    /// A fetch that failed for a reason that is about the provider rather than
    /// the article: a timeout, a dropped socket, a TLS fault.
    pub fn record_failure(&self) {
        self.health.consecutive_success.store(0, Ordering::Relaxed);
        let count = self
            .health
            .consecutive_failure
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        if count >= FAILURE_DEMOTE_THRESHOLD && count.is_multiple_of(FAILURE_DEMOTE_THRESHOLD) {
            let cooldown = self.health.trip_cooldown();
            tracing::info!(
                host = %self.config.host,
                consecutive_failure = count,
                latency_ms = self.health.latency_ms.load(Ordering::Relaxed),
                cooldown_secs = cooldown.as_secs(),
                "nntp provider demoted behind healthier providers"
            );
        }
    }

    /// A served article. `latency` folds into the estimate that sizes this
    /// provider's [`ClientPool::article_budget`].
    pub fn record_success(&self, latency: Duration) {
        self.health.record_latency(latency);
        self.health.clear_cooldown();
        let count = self
            .health
            .consecutive_success
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        if count >= SUCCESS_PROMOTE_THRESHOLD {
            self.health.consecutive_success.store(0, Ordering::Relaxed);
            let was_demoted = self.health.is_demoted();
            self.health
                .consecutive_not_found
                .store(0, Ordering::Relaxed);
            self.health.consecutive_failure.store(0, Ordering::Relaxed);
            *self.health.demoted_since.lock() = None;
            if was_demoted {
                tracing::info!(host = %self.config.host, "nntp provider promoted after sustained success");
            }
        }
    }

    /// Borrow a connection at normal priority.
    pub async fn acquire(self: &Arc<Self>) -> Result<Lease, NntpError> {
        self.acquire_with_priority(RequestPriority::Normal).await
    }

    /// Borrow a connection with explicit lane priority and active-stream headroom.
    pub async fn acquire_with_priority(
        self: &Arc<Self>,
        req_priority: RequestPriority,
    ) -> Result<Lease, NntpError> {
        let started = Instant::now();
        let permit = self.slots.acquire(req_priority).await;
        let waited = started.elapsed();
        if waited >= SLOW_ACQUIRE {
            tracing::debug!(
                host = %self.config.host,
                wait_ms = waited.as_millis(),
                capacity = self.capacity(),
                "waited for an nntp connection slot"
            );
        }

        // Age is checked *here*, not only in [`ClientPool::reap`]. The reaper
        // runs on an interval, so trusting it alone hands out connections up to
        // `REAP_INTERVAL` past `MAX_IDLE` — and a socket the provider has
        // already dropped costs a reconnect plus a whole re-fetch at best. At
        // worst the FIN never arrives, the `BODY` write goes into a half-open
        // socket, and the read waits on TCP retransmission for minutes: three
        // articles measured at 182-189 s against a provider whose own p99 for
        // the same articles is 1.7 s. Discarding on the way out costs one
        // comparison. Walk the whole idle stack, because every entry below a
        // stale one is older still.
        let mut stale = 0usize;
        let reused = loop {
            let Some(client) = self.idle.lock().pop() else {
                break None;
            };
            if Instant::now().duration_since(client.last_used()) < MAX_IDLE {
                break Some(client);
            }
            drop(client);
            stale += 1;
        };
        if stale > 0 {
            self.open.fetch_sub(stale, Ordering::Relaxed);
            tracing::debug!(
                host = %self.config.host,
                stale,
                "closed idle nntp connections the provider had likely dropped"
            );
        }
        if let Some(mut client) = reused {
            client.touch();
            self.leased.fetch_add(1, Ordering::Relaxed);
            return Ok(Lease {
                client: Some(client),
                pool: self.clone(),
                permit: Some(permit),
            });
        }

        let client = match NntpClient::connect(self.config.clone(), self.traffic.clone()).await {
            Ok(client) => client,
            Err(NntpError::TooManyConnections(msg)) => {
                self.record_connection_limit();
                return Err(NntpError::TooManyConnections(msg));
            }
            Err(NntpError::AuthRequired(msg)) => {
                self.record_fatal_failure();
                return Err(NntpError::AuthRequired(msg));
            }
            Err(err) => return Err(err),
        };
        self.open.fetch_add(1, Ordering::Relaxed);
        self.leased.fetch_add(1, Ordering::Relaxed);
        Ok(Lease {
            client: Some(client),
            pool: self.clone(),
            permit: Some(permit),
        })
    }

    fn release(&self, client: NntpClient) {
        if client.is_poisoned() {
            self.discard();
            return;
        }
        self.leased.fetch_sub(1, Ordering::Relaxed);
        self.idle.lock().push(client);
    }

    fn discard(&self) {
        self.leased.fetch_sub(1, Ordering::Relaxed);
        self.open.fetch_sub(1, Ordering::Relaxed);
    }

    fn reap(&self) {
        let now = Instant::now();
        let mut idle = self.idle.lock();
        let before = idle.len();
        idle.retain(|client| now.duration_since(client.last_used()) < MAX_IDLE);
        let closed = before - idle.len();
        drop(idle);
        if closed > 0 {
            self.open.fetch_sub(closed, Ordering::Relaxed);
        }
    }

    pub fn health(&self) -> ProviderHealth {
        let idle = self.idle.lock().len();
        ProviderHealth {
            host: self.config.host.clone(),
            port: self.config.port,
            priority: self.priority,
            is_backup: self.is_backup,
            max_connections: self.config.max_connections,
            open_connections: self.open.load(Ordering::Relaxed) as u32,
            idle_connections: idle as u32,
            active_connections: self.leased.load(Ordering::Relaxed) as u32,
            demoted: self.is_demoted(),
            consecutive_not_found: self.consecutive_not_found(),
        }
    }
}

fn spawn_reaper(pool: Weak<ClientPool>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(REAP_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let Some(pool) = pool.upgrade() else {
                return;
            };
            pool.reap();
        }
    });
}

/// A borrowed connection. Dropping it returns the connection to the idle
/// queue, or closes it when its wire state is uncertain.
pub struct Lease {
    client: Option<NntpClient>,
    pool: Arc<ClientPool>,
    permit: Option<PriorityPermit>,
}

impl std::ops::Deref for Lease {
    type Target = NntpClient;

    fn deref(&self) -> &Self::Target {
        self.client.as_ref().expect("lease holds a client")
    }
}

impl std::ops::DerefMut for Lease {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.client.as_mut().expect("lease holds a client")
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(client) = self.client.take() {
            self.pool.release(client);
        }
        drop(self.permit.take());
    }
}

/// Read-only health snapshot of one provider, for the API's provider view.
/// Carries no credentials.
#[derive(Debug, Clone)]
pub struct ProviderHealth {
    pub host: String,
    pub port: u16,
    pub priority: i32,
    pub is_backup: bool,
    pub max_connections: u32,
    pub open_connections: u32,
    pub idle_connections: u32,
    pub active_connections: u32,
    pub demoted: bool,
    pub consecutive_not_found: u32,
}

/// Per-provider session download counters (since process start).
#[derive(Debug, Clone)]
pub struct ProviderTraffic {
    pub host: String,
    pub bytes_downloaded: u64,
    pub articles_downloaded: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nntp::tests::spawn_fake_nntp_server;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    fn test_provider(addr: std::net::SocketAddr, max_connections: u32) -> NntpProvider {
        NntpProvider {
            config: NntpServerConfig {
                host: addr.ip().to_string(),
                port: addr.port(),
                user: None,
                pass: None,
                use_tls: false,
                max_connections,
                article_timeout: Duration::from_millis(200),
            },
            priority: 0,
            is_backup: false,
        }
    }

    #[tokio::test]
    async fn idle_connections_are_reused() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        let pool = ClientPool::new(test_provider(addr, 4));

        {
            let mut lease = pool.acquire().await.unwrap();
            assert!(lease.stat("a@test").await.unwrap());
        }
        assert_eq!(pool.health().open_connections, 1);
        assert_eq!(pool.health().idle_connections, 1);

        {
            let mut lease = pool.acquire().await.unwrap();
            assert!(lease.stat("b@test").await.unwrap());
        }
        assert_eq!(
            pool.health().open_connections,
            1,
            "second acquire must reuse the idle connection, not dial"
        );
    }

    #[tokio::test]
    async fn concurrent_borrowers_never_exceed_capacity() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        let pool = ClientPool::new(test_provider(addr, 3));

        let mut handles = Vec::new();
        for _ in 0..24 {
            let pool = pool.clone();
            handles.push(tokio::spawn(async move {
                let mut lease = pool.acquire().await.unwrap();
                lease.stat("x@test").await.unwrap()
            }));
        }
        for handle in handles {
            assert!(handle.await.unwrap());
        }
        assert!(
            pool.health().open_connections <= 3,
            "opened {} connections for a 3-connection provider",
            pool.health().open_connections
        );
    }

    #[tokio::test]
    async fn cancelled_command_discards_connection_with_unread_reply() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (command_seen_tx, command_seen_rx) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            stream.get_mut().write_all(b"200 ready\r\n").await.unwrap();
            stream.get_mut().flush().await.unwrap();
            let mut command = String::new();
            stream.read_line(&mut command).await.unwrap();
            assert!(command.starts_with("BODY "));
            assert!(command_seen_tx.send(()).is_ok());
            std::future::pending::<()>().await;
        });

        let pool = ClientPool::new(test_provider(addr, 1));
        let task_pool = pool.clone();
        let command = tokio::spawn(async move {
            let mut lease = task_pool.acquire().await.unwrap();
            lease.body("cancel@test", Duration::from_secs(30)).await
        });
        command_seen_rx.await.unwrap();
        command.abort();
        drop(command.await);
        tokio::task::yield_now().await;

        let health = pool.health();
        assert_eq!(health.idle_connections, 0);
        assert_eq!(health.open_connections, 0);
        server.abort();
    }

    #[tokio::test]
    async fn reaper_closes_stale_idle_connections() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        let pool = ClientPool::new(test_provider(addr, 2));
        {
            let mut lease = pool.acquire().await.unwrap();
            assert!(lease.stat("a@test").await.unwrap());
        }
        assert_eq!(pool.health().idle_connections, 1);

        tokio::time::pause();
        tokio::time::advance(MAX_IDLE + Duration::from_secs(1)).await;
        pool.reap();
        assert_eq!(pool.health().idle_connections, 0);
        assert_eq!(pool.health().open_connections, 0);
    }

    /// The reaper is an interval sweep, so it is never the thing that decides
    /// whether *this* connection is safe to use. Between sweeps a socket the
    /// provider dropped would otherwise be handed straight to a `BODY`, and a
    /// half-open one takes the read down for minutes.
    #[tokio::test]
    async fn a_stale_idle_connection_is_never_handed_out() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        // No reaper: this test is about what `acquire` does between sweeps.
        let pool = ClientPool::unreaped(test_provider(addr, 4));

        // Two idle connections, so reuse and replacement are distinguishable:
        // reusing one leaves the other open, replacing closes both.
        {
            let mut first = pool.acquire().await.unwrap();
            let mut second = pool.acquire().await.unwrap();
            assert!(first.stat("a@test").await.unwrap());
            assert!(second.stat("b@test").await.unwrap());
        }
        assert_eq!(pool.health().open_connections, 2);
        assert_eq!(pool.health().idle_connections, 2);

        // Past the idle limit with no sweep in between — exactly the window
        // `REAP_INTERVAL` leaves open, and where the provider has already
        // dropped its side.
        tokio::time::pause();
        tokio::time::advance(MAX_IDLE + Duration::from_secs(1)).await;
        tokio::time::resume();

        let mut lease = pool.acquire().await.unwrap();
        assert!(lease.stat("c@test").await.unwrap());
        let health = pool.health();
        assert_eq!(
            health.open_connections, 1,
            "both stale connections must be closed and one dialled fresh, \
             not popped and reused"
        );
        assert_eq!(health.idle_connections, 0);
    }

    fn unreachable_pool() -> Arc<ClientPool> {
        ClientPool::new(test_provider(
            "127.0.0.1:1".parse::<std::net::SocketAddr>().unwrap(),
            1,
        ))
    }

    #[tokio::test]
    async fn demotion_follows_not_found_history() {
        let pool = unreachable_pool();
        assert!(!pool.is_demoted());
        for _ in 0..NOT_FOUND_DEMOTE_THRESHOLD {
            pool.record_not_found();
        }
        assert!(pool.is_demoted());
        for _ in 0..SUCCESS_PROMOTE_THRESHOLD {
            pool.record_success(Duration::from_millis(200));
        }
        assert!(!pool.is_demoted());
    }

    /// A provider that answers `430` is one kind of unhealthy; one that stops
    /// answering at all is another, and used to be invisible to the ordering —
    /// so a stalling provider stayed first in line indefinitely.
    #[tokio::test]
    async fn demotion_follows_failure_history_too() {
        let pool = unreachable_pool();
        assert!(!pool.is_demoted());
        for _ in 0..FAILURE_DEMOTE_THRESHOLD {
            pool.record_failure();
        }
        assert!(pool.is_demoted());
        assert_eq!(pool.consecutive_not_found(), 0, "not a spool problem");

        for _ in 0..SUCCESS_PROMOTE_THRESHOLD {
            pool.record_success(Duration::from_millis(200));
        }
        assert!(!pool.is_demoted());
    }

    /// A demoted provider is only asked once its peers fail, so it can rarely
    /// earn the success run that clears a demotion — one burst of `430`s left a
    /// fast provider unused for most of a day. The demotion has to lapse.
    #[tokio::test]
    async fn a_demotion_lapses_without_needing_successes() {
        tokio::time::pause();
        let pool = unreachable_pool();
        for _ in 0..NOT_FOUND_DEMOTE_THRESHOLD {
            pool.record_not_found();
        }
        assert!(pool.is_demoted());

        tokio::time::advance(DEMOTION_TTL.saturating_sub(Duration::from_secs(1))).await;
        assert!(pool.is_demoted(), "still inside the demotion window");

        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(
            !pool.is_demoted(),
            "back in rotation once the window passes"
        );
        assert_eq!(pool.consecutive_not_found(), 0, "with a clean record");
    }

    /// Lapsing must not leave a still-bad provider exempt: fresh misses after
    /// the window demote it again, for a fresh window.
    #[tokio::test]
    async fn a_lapsed_demotion_re_arms_on_fresh_misses() {
        tokio::time::pause();
        let pool = unreachable_pool();
        for _ in 0..FAILURE_DEMOTE_THRESHOLD {
            pool.record_failure();
        }
        assert!(pool.is_demoted());
        tokio::time::advance(DEMOTION_TTL + Duration::from_secs(1)).await;
        assert!(!pool.is_demoted());

        for _ in 0..FAILURE_DEMOTE_THRESHOLD {
            pool.record_failure();
        }
        assert!(pool.is_demoted(), "demoted again by a new run of failures");
        tokio::time::advance(DEMOTION_TTL.saturating_sub(Duration::from_secs(1))).await;
        assert!(pool.is_demoted(), "for a window of its own");
    }

    #[tokio::test]
    async fn the_article_budget_tracks_measured_latency_within_bounds() {
        let pool = unreachable_pool();
        let floor = pool.config.article_timeout;
        assert_eq!(
            pool.article_budget(),
            floor,
            "no samples yet means the floor, not zero"
        );

        // A fast provider still gets the floor: 8x a 5 ms article is well under
        // it, and cutting a fetch off at 40 ms would fail over on ordinary
        // variance.
        for _ in 0..64 {
            pool.record_success(Duration::from_millis(5));
        }
        assert_eq!(pool.article_budget(), floor);

        // A genuinely slow provider earns more room, up to the ceiling.
        for _ in 0..256 {
            pool.record_success(Duration::from_secs(20));
        }
        assert_eq!(pool.article_budget(), floor * MAX_BUDGET_OVER_FLOOR);
    }

    /// The default has to leave room for an article that is slow rather than
    /// stalled, and has to sit far below the stall it exists to cut short.
    #[test]
    fn the_default_article_timeout_brackets_observed_latency() {
        assert!(
            DEFAULT_ARTICLE_TIMEOUT > Duration::from_secs(11),
            "p99 11.7s"
        );
        assert!(DEFAULT_ARTICLE_TIMEOUT * MAX_BUDGET_OVER_FLOOR < Duration::from_secs(175));
    }

    #[tokio::test]
    async fn playback_preempts_background_and_enforces_headroom() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        // 4 connections total: while Playback is active, Background may enter
        // only while `in_use < 2` (reserving 2 slots for playback).
        let pool = ClientPool::new(test_provider(addr, 4));

        let p1 = pool
            .acquire_with_priority(RequestPriority::Playback)
            .await
            .unwrap();
        let b1 = pool
            .acquire_with_priority(RequestPriority::Background)
            .await
            .unwrap();

        // Next Background slot must block while `in_use == 2` leaves 2 slots reserved.
        let blocked = tokio::time::timeout(
            Duration::from_millis(60),
            pool.acquire_with_priority(RequestPriority::Background),
        )
        .await;
        assert!(
            blocked.is_err(),
            "background must respect playback headroom"
        );

        // Playback still acquires both remaining reserved slots immediately.
        let p2 = pool
            .acquire_with_priority(RequestPriority::Playback)
            .await
            .unwrap();
        let p3 = pool
            .acquire_with_priority(RequestPriority::Playback)
            .await
            .unwrap();
        assert_eq!(pool.health().active_connections, 4);

        drop((p1, p2, p3, b1));
    }

    #[tokio::test]
    async fn cancelled_playback_waiter_wakes_lower_priority_waiters() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        let pool = ClientPool::new(test_provider(addr, 1));
        let held = pool
            .acquire_with_priority(RequestPriority::Playback)
            .await
            .unwrap();

        let p_wait_pool = pool.clone();
        let p_wait = tokio::spawn(async move {
            p_wait_pool
                .acquire_with_priority(RequestPriority::Playback)
                .await
                .unwrap()
        });
        let bg_wait_pool = pool.clone();
        let bg_wait = tokio::spawn(async move {
            bg_wait_pool
                .acquire_with_priority(RequestPriority::Background)
                .await
                .unwrap()
        });

        tokio::time::sleep(Duration::from_millis(20)).await;
        p_wait.abort();
        drop(p_wait.await);
        drop(held);

        let bg = tokio::time::timeout(Duration::from_secs(1), bg_wait)
            .await
            .expect("background waiter must wake after playback waiter cancellation")
            .unwrap();
        drop(bg);
    }

    #[tokio::test]
    async fn playback_keeps_low_latency_under_background_load() {
        let (addr, _server) = spawn_fake_nntp_server().await;
        // Baseline (unprioritized Normal contending with Normal flood on 4 conns):
        let baseline_pool = ClientPool::new(test_provider(addr, 4));
        let mut flood = Vec::new();
        for _ in 0..16 {
            let p = baseline_pool.clone();
            flood.push(tokio::spawn(async move {
                let mut lease = p.acquire().await.unwrap();
                assert!(lease.stat("bg@test").await.unwrap());
                tokio::time::sleep(Duration::from_millis(40)).await;
            }));
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
        let t_base = Instant::now();
        for _ in 0..4 {
            let mut lease = baseline_pool.acquire().await.unwrap();
            assert!(lease.stat("pb@test").await.unwrap());
        }
        let baseline_elapsed = t_base.elapsed();
        for h in flood {
            h.await.unwrap();
        }

        // Optimized (Playback lane + headroom contending with 16x40ms Background flood):
        let pool = ClientPool::new(test_provider(addr, 4));
        let bg_done = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut bg_handles = Vec::new();
        for _ in 0..16 {
            let p = pool.clone();
            let done = bg_done.clone();
            bg_handles.push(tokio::spawn(async move {
                let mut lease = p
                    .acquire_with_priority(RequestPriority::Background)
                    .await
                    .unwrap();
                assert!(lease.stat("bg@test").await.unwrap());
                tokio::time::sleep(Duration::from_millis(40)).await;
                done.fetch_add(1, Ordering::Relaxed);
            }));
        }

        tokio::time::sleep(Duration::from_millis(5)).await;
        let t0 = Instant::now();
        for _ in 0..4 {
            let mut lease = pool
                .acquire_with_priority(RequestPriority::Playback)
                .await
                .unwrap();
            assert!(lease.stat("pb@test").await.unwrap());
        }
        let playback_elapsed = t0.elapsed();
        let bg_completed_during = bg_done.load(Ordering::Relaxed);
        eprintln!(
            "CONTENTION BENCH (4 conns, 16x40ms flood) -> Unprioritized: {:?}, Playback Priority+Headroom: {:?} (bg done during: {})",
            baseline_elapsed, playback_elapsed, bg_completed_during
        );
        assert!(
            playback_elapsed < baseline_elapsed && playback_elapsed < Duration::from_millis(120),
            "playback ({playback_elapsed:?}) must beat unprioritized contention ({baseline_elapsed:?})"
        );

        for h in bg_handles {
            h.await.unwrap();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn connection_limit_throttles_ceiling_and_regrows_over_time() {
        let addr: std::net::SocketAddr = "127.0.0.1:9".parse().unwrap();
        let pool = ClientPool::unreaped(test_provider(addr, 6));
        assert_eq!(pool.effective_capacity(), 6);

        pool.record_connection_limit();
        assert_eq!(pool.effective_capacity(), 1);

        tokio::time::advance(THROTTLE_REGROW_STEP * 2).await;
        assert_eq!(pool.effective_capacity(), 3);

        tokio::time::advance(THROTTLE_REGROW_STEP * 5).await;
        assert_eq!(pool.effective_capacity(), 6);
    }

    #[tokio::test(start_paused = true)]
    async fn circuit_breaker_cooldown_trips_on_failures_and_clears_on_success() {
        let addr: std::net::SocketAddr = "127.0.0.1:9".parse().unwrap();
        let pool = ClientPool::unreaped(test_provider(addr, 4));
        assert!(!pool.in_cooldown());

        for _ in 0..FAILURE_DEMOTE_THRESHOLD {
            pool.record_failure();
        }
        assert!(pool.in_cooldown());

        tokio::time::advance(INITIAL_COOLDOWN + Duration::from_secs(1)).await;
        assert!(!pool.in_cooldown());

        // Second consecutive trip doubles the cooldown.
        for _ in 0..FAILURE_DEMOTE_THRESHOLD {
            pool.record_failure();
        }
        assert!(pool.in_cooldown());
        tokio::time::advance(INITIAL_COOLDOWN + Duration::from_secs(1)).await;
        assert!(pool.in_cooldown(), "second trip must back off longer");

        pool.record_success(Duration::from_millis(20));
        assert!(
            !pool.in_cooldown(),
            "success clears circuit-breaker cooldown"
        );
    }
}
