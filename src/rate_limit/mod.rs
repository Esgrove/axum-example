//! In-memory per-client rate limiting.
//!
//! A sliding-window limiter keyed by client address.
//! State is process-local and resets on restart,
//! so put a shared store such as Redis behind it when running multiple replicas.

mod config;
mod helpers;

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::config::RateLimitConfig;
use crate::errors::ApiError;
use crate::logging::log_warn;
use crate::state::SharedState;
use crate::utils::increment_saturating;

pub use config::EXEMPT_PATHS;
use config::{MAX_CLIENT_BUCKETS, SWEEP_INTERVAL};
pub use helpers::client_key;
use helpers::{insert_rate_limit_headers, prune_old_entries, retry_after};

/// Sliding-window per-client request limiter.
#[derive(Debug)]
pub struct RateLimiter {
    settings: RateLimitConfig,
    max_client_buckets: usize,
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
    /// `check` calls since the last sweep, used to amortize bucket cleanup.
    ops_since_sweep: AtomicU64,
}

/// Outcome of checking one request against the limiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitDecision {
    /// Whether the request may proceed.
    pub allowed: bool,
    /// Maximum requests per window.
    pub limit: usize,
    /// Requests left in the current window.
    pub remaining: usize,
    /// Time until the oldest active request leaves the window (or full window if bucket-capped).
    pub reset_after: Duration,
}

impl RateLimitDecision {
    /// Construct an allowed decision with remaining budget and reset duration.
    #[must_use]
    pub const fn allowed(limit: usize, remaining: usize, reset_after: Duration) -> Self {
        Self {
            allowed: true,
            limit,
            remaining,
            reset_after,
        }
    }

    /// Construct a rejected decision with zero remaining budget and backoff duration.
    #[must_use]
    pub const fn rejected(limit: usize, reset_after: Duration) -> Self {
        Self {
            allowed: false,
            limit,
            remaining: 0,
            reset_after,
        }
    }
}

impl RateLimiter {
    /// Build a limiter from runtime settings with the default client bucket cap.
    #[must_use]
    pub fn new(settings: RateLimitConfig) -> Self {
        Self::with_max_client_buckets(settings, MAX_CLIENT_BUCKETS)
    }

    /// Build a limiter with an explicit maximum number of tracked client buckets.
    #[must_use]
    pub fn with_max_client_buckets(settings: RateLimitConfig, max_client_buckets: usize) -> Self {
        Self {
            settings,
            max_client_buckets: max_client_buckets.max(1),
            buckets: Mutex::new(HashMap::new()),
            ops_since_sweep: AtomicU64::new(0),
        }
    }

    /// Whether the limiter is enabled.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.settings.enabled
    }

    /// Check and record one request for `client_key` at time `now`.
    #[expect(
        clippy::significant_drop_tightening,
        reason = "an explicit lock scope keeps the bucket update easy to follow"
    )]
    pub fn check(&self, client_key: &str, now: Instant) -> RateLimitDecision {
        let limit = self.settings.max_requests;
        let window = self.settings.window;

        let mut buckets = self.buckets.lock().unwrap_or_else(|poisoned| {
            log_warn!("rate limit mutex was poisoned, recovering in-memory buckets");
            self.buckets.clear_poison();
            poisoned.into_inner()
        });

        self.maybe_sweep(&mut buckets, now);

        if !buckets.contains_key(client_key) && buckets.len() >= self.max_client_buckets {
            self.sweep_expired(&mut buckets, now);
            if buckets.len() >= self.max_client_buckets {
                return RateLimitDecision::rejected(limit, window);
            }
        }

        let entries = buckets.entry(client_key.to_string()).or_default();
        prune_old_entries(entries, now, window);

        if entries.len() >= limit {
            RateLimitDecision::rejected(limit, retry_after(entries, now, window))
        } else {
            entries.push_back(now);
            RateLimitDecision::allowed(
                limit,
                limit.saturating_sub(entries.len()),
                retry_after(entries, now, window),
            )
        }
    }

    /// Number of client buckets currently tracked.
    #[must_use]
    pub fn tracked_clients(&self) -> usize {
        self.buckets
            .lock()
            .map_or_else(|poisoned| poisoned.into_inner().len(), |buckets| buckets.len())
    }

    /// Every [`SWEEP_INTERVAL`] calls, drop client buckets whose window has fully drained.
    /// Must run under the caller's `buckets` lock.
    fn maybe_sweep(&self, buckets: &mut HashMap<String, VecDeque<Instant>>, now: Instant) {
        if increment_saturating(&self.ops_since_sweep) < SWEEP_INTERVAL {
            return;
        }
        self.ops_since_sweep.store(0, Ordering::Relaxed);
        self.sweep_expired(buckets, now);
    }

    /// Drop every client bucket whose entries have all expired at `now`.
    fn sweep_expired(&self, buckets: &mut HashMap<String, VecDeque<Instant>>, now: Instant) {
        let window = self.settings.window;
        buckets.retain(|_, entries| {
            prune_old_entries(entries, now, window);
            !entries.is_empty()
        });
    }
}

/// Axum middleware applying the per-client limiter.
///
/// Exempt paths and a disabled limiter pass straight through.
/// Allowed responses get `RateLimit-*` headers,
/// and rejected requests get a JSON 429 with `Retry-After`.
pub async fn rate_limit_middleware(State(state): State<SharedState>, request: Request, next: Next) -> Response {
    let limiter = &state.rate_limiter;
    if !limiter.enabled() || EXEMPT_PATHS.contains(&request.uri().path()) {
        return next.run(request).await;
    }

    let client_key = client_key(&request);
    let decision = limiter.check(&client_key, Instant::now());
    if decision.allowed {
        let mut response = next.run(request).await;
        insert_rate_limit_headers(response.headers_mut(), decision);
        return response;
    }

    log_warn!(
        client = %client_key,
        path = %request.uri().path(),
        "rate limit exceeded"
    );
    state.status.record_rate_limited();
    state.telemetry.metrics().record_rate_limited(request.uri().path());
    let mut response =
        ApiError::TooManyRequests("Too many requests, please try again later.".to_string()).into_response();
    insert_rate_limit_headers(response.headers_mut(), decision);
    response
}

/// Drive a bounded sequence of sliding-window rate-limiter checks and header formatting for fuzzing.
#[cfg(feature = "fuzzing")]
pub fn fuzz_rate_limiter_sequence(max_requests: u8, window_ms: u16, max_buckets: u8, steps: &[(u8, u16)]) {
    let limit = usize::from(max_requests).max(1);
    let window = Duration::from_millis(u64::from(window_ms).max(1));
    let bucket_cap = usize::from(max_buckets).max(1);
    let limiter = RateLimiter::with_max_client_buckets(
        RateLimitConfig {
            enabled: true,
            max_requests: limit,
            window,
        },
        bucket_cap,
    );

    let origin = Instant::now();
    let mut elapsed_ms = 0_u64;
    let mut headers = axum::http::HeaderMap::new();
    for &(client_id, delta_ms) in steps.iter().take(64) {
        elapsed_ms = elapsed_ms.saturating_add(u64::from(delta_ms));
        let Some(now) = origin.checked_add(Duration::from_millis(elapsed_ms)) else {
            break;
        };
        let key = format!("c-{}", client_id % 16);
        let decision = limiter.check(&key, now);
        assert!(decision.remaining <= limit);
        assert!(limiter.tracked_clients() <= bucket_cap);
        let _ = helpers::ceiling_seconds(decision.reset_after);
        insert_rate_limit_headers(&mut headers, decision);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use crate::telemetry::test_support::{first_u64_attributes, metric_named, string_attribute, test_telemetry};

    fn limiter(max_requests: usize, window: Duration) -> RateLimiter {
        RateLimiter::new(RateLimitConfig {
            enabled: true,
            max_requests,
            window,
        })
    }

    #[test]
    fn allows_up_to_limit_then_rejects() {
        let limiter = limiter(2, Duration::from_secs(60));
        let now = Instant::now();

        let first = limiter.check("client", now);
        assert!(first.allowed);
        assert_eq!(first.remaining, 1);
        assert_eq!(first.reset_after, Duration::from_secs(60));
        let second = limiter.check("client", now);
        assert!(second.allowed);
        assert_eq!(second.remaining, 0);
        let third = limiter.check("client", now);
        assert!(!third.allowed);
        assert_eq!(third.reset_after, Duration::from_secs(60));

        assert!(limiter.check("other", now).allowed, "buckets are per client");
    }

    #[test]
    fn window_slides_and_frees_capacity() {
        let limiter = limiter(1, Duration::from_secs(10));
        let start = Instant::now();
        assert!(limiter.check("client", start).allowed);
        let rejected = limiter.check("client", start + Duration::from_secs(4));
        assert!(!rejected.allowed);
        assert_eq!(rejected.reset_after, Duration::from_secs(6));
        assert!(limiter.check("client", start + Duration::from_secs(10)).allowed);
    }

    #[test]
    fn periodic_sweep_drops_drained_buckets() {
        let limiter = limiter(10, Duration::from_secs(1));
        let start = Instant::now();
        for index in 0..10 {
            limiter.check(&format!("one-shot-{index}"), start);
        }
        assert_eq!(limiter.tracked_clients(), 10);

        let later = start + Duration::from_secs(5);
        for _ in 0..SWEEP_INTERVAL {
            limiter.check("steady", later);
        }
        assert_eq!(limiter.tracked_clients(), 1);
    }

    #[test]
    fn client_bucket_cap_sweeps_expired_and_protects_active_clients() {
        let limiter = RateLimiter::with_max_client_buckets(
            RateLimitConfig {
                enabled: true,
                max_requests: 2,
                window: Duration::from_secs(10),
            },
            2,
        );
        let start = Instant::now();

        assert!(limiter.check("client-a", start).allowed);
        assert!(limiter.check("client-b", start).allowed);
        assert_eq!(limiter.tracked_clients(), 2);

        // At capacity with live clients: newcomer is rejected, live clients keep their buckets.
        let capped = limiter.check("client-c", start + Duration::from_secs(1));
        assert!(!capped.allowed);
        assert_eq!(limiter.tracked_clients(), 2);
        assert!(limiter.check("client-a", start + Duration::from_secs(1)).allowed);

        // Once old buckets expire, a newcomer triggers an immediate sweep and is admitted.
        let after_expiry = start + Duration::from_secs(20);
        assert!(limiter.check("client-c", after_expiry).allowed);
        assert_eq!(limiter.tracked_clients(), 1);
    }

    #[test]
    fn limiter_recovers_from_poisoned_mutex() {
        let limiter = limiter(2, Duration::from_secs(60));
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = limiter.buckets.lock().expect("lock");
            panic!("poison mutex intentionally");
        }));
        assert!(limiter.buckets.is_poisoned());
        assert!(limiter.check("client", Instant::now()).allowed);
        assert!(!limiter.buckets.is_poisoned());
    }

    #[test]
    fn concurrent_checks_cannot_exceed_budget() {
        let limiter = Arc::new(limiter(10, Duration::from_secs(60)));
        let now = Instant::now();
        let allowed_count = AtomicUsize::new(0);

        std::thread::scope(|scope| {
            for _ in 0..8 {
                let limiter = Arc::clone(&limiter);
                let allowed_count = &allowed_count;
                scope.spawn(move || {
                    for _ in 0..5 {
                        if limiter.check("shared-client", now).allowed {
                            allowed_count.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
        });

        assert_eq!(allowed_count.load(Ordering::Relaxed), 10);
    }

    #[tokio::test]
    async fn rate_limit_rejection_emits_bounded_area_metric() {
        let (telemetry, exporter) = test_telemetry();
        telemetry.metrics().record_rate_limited("/admin/clear_items");
        telemetry.shutdown().await.expect("flush telemetry");

        let resource_metrics = exporter.get_finished_metrics().expect("exported metrics");
        let metric = metric_named(&resource_metrics, "axum_example_http_rate_limited_total");
        let attrs = first_u64_attributes(metric);
        assert_eq!(string_attribute(&attrs, "area"), "admin");
    }

    mod proptests {
        use super::*;
        use proptest::prelude::*;
        use std::collections::{HashMap, VecDeque};

        proptest! {
            #![proptest_config(ProptestConfig {
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            #[test]
            fn sliding_window_matches_reference_model(
                max_requests in 1_usize..=6,
                window_ms in 100_u64..=2_000,
                max_buckets in 1_usize..=4,
                steps in prop::collection::vec((0_u8..6, 0_u64..600), 1..40),
            ) {
                let window = Duration::from_millis(window_ms);
                let limiter = RateLimiter::with_max_client_buckets(
                    RateLimitConfig {
                        enabled: true,
                        max_requests,
                        window,
                    },
                    max_buckets,
                );
                let origin = Instant::now();
                let mut elapsed_ms = 0_u64;
                let mut model: HashMap<String, VecDeque<u64>> = HashMap::new();

                for (client_id, delta_ms) in steps {
                    elapsed_ms = elapsed_ms.saturating_add(delta_ms);
                    let now = origin
                        .checked_add(Duration::from_millis(elapsed_ms))
                        .expect("monotonic test timestamp");
                    let key = format!("client-{client_id}");

                    let decision = limiter.check(&key, now);

                    // Mirror bucket eviction and cap enforcement in the reference model.
                    let cutoff_ms = elapsed_ms.saturating_sub(window_ms);
                    if !model.contains_key(&key) && model.len() >= max_buckets {
                        model.retain(|_, entries| {
                            while entries.front().is_some_and(|&ts| ts <= cutoff_ms && elapsed_ms >= window_ms) {
                                entries.pop_front();
                            }
                            !entries.is_empty()
                        });
                    }

                    let capped = !model.contains_key(&key) && model.len() >= max_buckets;
                    if capped {
                        prop_assert!(!decision.allowed);
                        prop_assert_eq!(decision.remaining, 0);
                        prop_assert!(limiter.tracked_clients() <= max_buckets);
                        continue;
                    }

                    let entries = model.entry(key).or_default();
                    while entries.front().is_some_and(|&ts| ts <= cutoff_ms && elapsed_ms >= window_ms) {
                        entries.pop_front();
                    }
                    let used = entries.len();
                    if used < max_requests {
                        entries.push_back(elapsed_ms);
                        prop_assert!(decision.allowed);
                        prop_assert_eq!(decision.remaining, max_requests.saturating_sub(used.saturating_add(1)));
                    } else {
                        prop_assert!(!decision.allowed);
                        prop_assert_eq!(decision.remaining, 0);
                        prop_assert!(decision.reset_after <= window);
                    }
                    prop_assert!(limiter.tracked_clients() <= max_buckets);
                }
            }
        }
    }
}
