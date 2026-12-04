//! Client identity, sliding-window arithmetic, and HTTP rate-limit header helpers.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request};
use axum::http::{HeaderMap, HeaderValue, header};

use super::RateLimitDecision;
use super::config::UNKNOWN_CLIENT;

/// Return the limiter key for a request.
///
/// Uses the rightmost non-empty `X-Forwarded-For` entry,
/// which is the address appended by the nearest trusted proxy.
/// Clients can prepend arbitrary values, so the leftmost entry is not trustworthy.
/// Falls back to the TCP peer address and then to a shared `unknown` bucket.
/// Adjust this when running behind more than one proxy hop or without a trusted proxy.
#[must_use]
pub fn client_key(request: &Request) -> String {
    forwarded_client(request.headers())
        .or_else(|| {
            request
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|info| info.0.ip().to_string())
        })
        .unwrap_or_else(|| UNKNOWN_CLIENT.to_string())
}

/// Drop timestamps at or beyond the window boundary without unchecked timestamp subtraction.
pub(super) fn prune_old_entries(entries: &mut VecDeque<Instant>, now: Instant, window: Duration) {
    while let Some(oldest) = entries.front() {
        if now.saturating_duration_since(*oldest) < window {
            break;
        }
        entries.pop_front();
    }
}

/// Calculate the time until the oldest accepted request leaves its sliding window.
pub(super) fn retry_after(entries: &VecDeque<Instant>, now: Instant, window: Duration) -> Duration {
    entries.front().map_or(Duration::ZERO, |oldest| {
        window.saturating_sub(now.saturating_duration_since(*oldest))
    })
}

/// Round a duration up to whole seconds while saturating on overflow.
#[must_use]
pub(super) const fn ceiling_seconds(duration: Duration) -> u64 {
    duration
        .as_secs()
        .saturating_add(if duration.subsec_nanos() != 0 { 1 } else { 0 })
}

/// Insert standard rate-limit headers for the given decision.
///
/// Fractional seconds round up so a client following `Retry-After` does not retry too early.
/// `RateLimit-Reset` reflects the oldest active request's expiry rather than always a full window.
pub(super) fn insert_rate_limit_headers(headers: &mut HeaderMap, decision: RateLimitDecision) {
    insert_header(headers, "ratelimit-limit", &decision.limit.to_string());
    insert_header(headers, "ratelimit-remaining", &decision.remaining.to_string());
    insert_header(
        headers,
        "ratelimit-reset",
        &ceiling_seconds(decision.reset_after).to_string(),
    );
    if !decision.allowed {
        insert_header(
            headers,
            header::RETRY_AFTER.as_str(),
            &ceiling_seconds(decision.reset_after).max(1).to_string(),
        );
    }
}

/// Return the rightmost non-empty trimmed `X-Forwarded-For` entry.
pub(super) fn forwarded_client(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get("x-forwarded-for")?.to_str().ok()?;
    raw.split(',')
        .rev()
        .map(str::trim)
        .find(|entry| !entry.is_empty())
        .map(ToOwned::to_owned)
}

/// Insert a header when the value is valid header text.
fn insert_header(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::body::Body;

    #[test]
    fn client_key_prefers_rightmost_non_empty_forwarded_entry() {
        let request = Request::builder()
            .header("x-forwarded-for", "203.0.113.9, 198.51.100.7")
            .body(Body::empty())
            .expect("request");
        assert_eq!(client_key(&request), "198.51.100.7");

        let request = Request::builder()
            .header("x-forwarded-for", "203.0.113.1, , ")
            .body(Body::empty())
            .expect("request");
        assert_eq!(client_key(&request), "203.0.113.1");

        let request = Request::builder()
            .header("x-forwarded-for", " , ")
            .body(Body::empty())
            .expect("request");
        assert_eq!(client_key(&request), UNKNOWN_CLIENT);

        let mut request = Request::builder().body(Body::empty()).expect("request");
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([10, 0, 0, 1], 1234))));
        assert_eq!(client_key(&request), "10.0.0.1");
    }

    #[test]
    fn ceiling_seconds_rounds_up_subsecond_remainders() {
        assert_eq!(ceiling_seconds(Duration::ZERO), 0);
        assert_eq!(ceiling_seconds(Duration::from_millis(1)), 1);
        assert_eq!(ceiling_seconds(Duration::from_secs(1)), 1);
        assert_eq!(ceiling_seconds(Duration::from_millis(1800)), 2);
        assert_eq!(ceiling_seconds(Duration::MAX), u64::MAX);
    }

    #[test]
    fn headers_round_retry_after_up_and_report_actual_reset() {
        let mut headers = HeaderMap::new();
        insert_rate_limit_headers(&mut headers, RateLimitDecision::allowed(5, 4, Duration::from_secs(60)));
        assert_eq!(headers["ratelimit-limit"], "5");
        assert_eq!(headers["ratelimit-remaining"], "4");
        assert_eq!(headers["ratelimit-reset"], "60");
        assert!(headers.get(header::RETRY_AFTER).is_none());

        insert_rate_limit_headers(
            &mut headers,
            RateLimitDecision::rejected(5, Duration::from_millis(1800)),
        );
        assert_eq!(headers["ratelimit-remaining"], "0");
        assert_eq!(headers["ratelimit-reset"], "2");
        assert_eq!(headers[header::RETRY_AFTER], "2");

        insert_rate_limit_headers(&mut headers, RateLimitDecision::rejected(5, Duration::ZERO));
        assert_eq!(headers[header::RETRY_AFTER], "1");
    }
}
