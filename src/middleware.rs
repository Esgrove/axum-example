//! Request telemetry middleware.
//!
//! Wraps each routed request and:
//!
//! 1. Propagates an `x-request-id` header, generating one when the client did not send it.
//! 2. Acquires an [`InProgressGuard`], which records the request start, tracks cancellation,
//!    and releases the per-route in-flight slot when dropped.
//! 3. Records completion metrics and writes one structured completion log line.
//!
//! Route labels are classified into a finite set from Axum's matched route pattern
//! so metrics never use high-cardinality raw URLs.

use std::time::Instant;

use axum::extract::{MatchedPath, Request, State};
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use rand::RngExt;

use crate::classification::{ErrorKind, classify_route};
use crate::logging::{log_info, log_warn};
use crate::state::SharedState;
use crate::telemetry::CompletedRequestMetric;
use crate::utils::duration_millis;

/// Header used to correlate a request across services and log lines.
pub static REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// Longest accepted client-supplied request id, in bytes.
pub const MAX_REQUEST_ID_LEN: usize = 128;

/// Owns one in-flight request slot.
///
/// [`InProgressGuard::acquire`] records the request start and returns the guard,
/// so an increment can never be separated from the release that balances it.
/// Axum drops the middleware future without completing it when the client disconnects,
/// which would leak the in-flight gauge if the decrement lived on the normal completion path.
/// The drop guard records cancellation if [`InProgressGuard::mark_completed`] was never called
/// and releases the slot exactly once.
struct InProgressGuard {
    state: SharedState,
    route: &'static str,
    method: String,
    completed: bool,
}

impl InProgressGuard {
    /// Record a request starting and acquire its in-flight slot.
    fn acquire(state: SharedState, route: &'static str, method: String) -> Self {
        let _in_progress = state.status.record_request_started();
        state.telemetry.metrics().record_request_started(route, &method);
        Self {
            state,
            route,
            method,
            completed: false,
        }
    }

    /// Mark the request as having produced an HTTP response so drop does not count it as cancelled.
    const fn mark_completed(&mut self) {
        self.completed = true;
    }
}

impl Drop for InProgressGuard {
    /// Record cancellation if unfinished and release the per-route in-flight slot.
    fn drop(&mut self) {
        let metrics = self.state.telemetry.metrics();
        if !self.completed {
            metrics.record_request_cancelled(self.route, &self.method);
        }
        let _in_progress = self.state.status.record_request_settled();
        metrics.record_request_settled(self.route);
    }
}

/// Record metrics and a structured completion log around every HTTP request.
pub async fn request_telemetry_middleware(
    State(state): State<SharedState>,
    mut request: Request,
    next: Next,
) -> Response {
    let route = request.extensions().get::<MatchedPath>().map_or_else(
        || classify_route(request.uri().path()),
        |matched| classify_route(matched.as_str()),
    );
    let method = request.method().as_str().to_string();
    let request_id = ensure_request_id(&mut request);

    let mut guard = InProgressGuard::acquire(state.clone(), route, method);
    let start = Instant::now();

    let mut response = next.run(request).await;
    guard.mark_completed();

    let latency = start.elapsed();
    let status = response.status();
    let error = ErrorKind::from_status(status.as_u16());
    if error.is_some() {
        state.status.record_error();
    }
    state
        .telemetry
        .metrics()
        .record_request_completed(CompletedRequestMetric {
            route: guard.route,
            method: &guard.method,
            status: status.as_u16(),
            latency,
            error,
        });

    let latency_ms = duration_millis(latency);
    if status.is_server_error() {
        log_warn!(
            request_id = %request_id.to_str().unwrap_or_default(),
            method = %guard.method,
            route = guard.route,
            status = status.as_u16(),
            latency_ms,
            "request failed"
        );
    } else {
        log_info!(
            request_id = %request_id.to_str().unwrap_or_default(),
            method = %guard.method,
            route = guard.route,
            status = status.as_u16(),
            latency_ms,
            "request completed"
        );
    }

    response.headers_mut().insert(REQUEST_ID_HEADER.clone(), request_id);
    response
}

/// Return the request id, generating and inserting one when missing or invalid.
///
/// Client-supplied ids are kept when they are short, printable header values,
/// so callers can correlate their own logs with this service.
pub fn ensure_request_id(request: &mut Request) -> HeaderValue {
    if let Some(existing) = request.headers().get(&REQUEST_ID_HEADER)
        && let Ok(text) = existing.to_str()
        && !text.is_empty()
        && text.len() <= MAX_REQUEST_ID_LEN
    {
        return existing.clone();
    }

    let generated = generate_request_id();
    request
        .headers_mut()
        .insert(REQUEST_ID_HEADER.clone(), generated.clone());
    generated
}

/// Generate a random 128-bit request id as 32 lowercase hex characters.
fn generate_request_id() -> HeaderValue {
    let value: u128 = rand::rng().random();
    HeaderValue::from_str(&format!("{value:032x}")).unwrap_or_else(|_| HeaderValue::from_static("unknown"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeMap;
    use std::sync::Arc;
    use std::time::Duration;

    use axum::Router;
    use axum::body::Body;
    use axum::middleware::from_fn_with_state;
    use axum::routing::get;
    use tower::ServiceExt;

    use crate::state::AppState;
    use crate::telemetry::test_support::{metric_named, metrics_named, route_gauge_values, test_telemetry};

    #[test]
    fn generated_request_ids_are_hex_and_unique() {
        let first = generate_request_id();
        let second = generate_request_id();
        assert_eq!(first.len(), 32);
        assert!(first.to_str().unwrap().chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn ensure_request_id_keeps_valid_ids_and_replaces_oversized_or_empty_ones() {
        let mut request = Request::builder()
            .header("x-request-id", "client-id")
            .body(Body::empty())
            .unwrap();
        assert_eq!(ensure_request_id(&mut request), "client-id");

        let exact_limit = "x".repeat(MAX_REQUEST_ID_LEN);
        let mut request = Request::builder()
            .header("x-request-id", &exact_limit)
            .body(Body::empty())
            .unwrap();
        assert_eq!(ensure_request_id(&mut request), exact_limit.as_str());

        let mut request = Request::builder()
            .header("x-request-id", "")
            .body(Body::empty())
            .unwrap();
        let empty_replacement = ensure_request_id(&mut request);
        assert_eq!(empty_replacement.len(), 32);
        assert_eq!(request.headers()["x-request-id"], empty_replacement);

        let mut request = Request::builder()
            .header("x-request-id", "x".repeat(MAX_REQUEST_ID_LEN + 1))
            .body(Body::empty())
            .unwrap();
        let id = ensure_request_id(&mut request);
        assert_eq!(id.len(), 32);
        assert_eq!(request.headers()["x-request-id"], id);
    }

    #[tokio::test]
    async fn completed_request_releases_in_flight_gauge_without_recording_cancellation() {
        let (telemetry, exporter) = test_telemetry();
        let state = Arc::new(AppState::new_with_telemetry(
            crate::config::Config::default(),
            telemetry,
        ));
        let app = Router::new()
            .route("/health", get(|| async { "ok" }))
            .layer(from_fn_with_state(state.clone(), request_telemetry_middleware));

        let request = Request::builder().uri("/health").body(Body::empty()).unwrap();
        let response = app.oneshot(request).await.expect("response");
        assert!(response.headers().contains_key(&REQUEST_ID_HEADER));

        let counters = state.status.counters();
        assert_eq!(counters.total, 1);
        assert_eq!(counters.in_progress, 0);

        state.telemetry.shutdown().await.expect("flush telemetry");
        let resource_metrics = exporter.get_finished_metrics().expect("exported metrics");
        assert!(
            metrics_named(&resource_metrics, "axum_example_http_requests_cancelled_total").is_empty(),
            "completed request must not record cancellation"
        );
    }

    #[tokio::test]
    async fn cancelled_request_records_cancellation_and_releases_in_flight_gauge() {
        let (telemetry, exporter) = test_telemetry();
        let state = Arc::new(AppState::new_with_telemetry(
            crate::config::Config::default(),
            telemetry,
        ));
        let app = Router::new()
            .route(
                "/health",
                get(|| async {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    "done"
                }),
            )
            .layer(from_fn_with_state(state.clone(), request_telemetry_middleware));

        let request = Request::builder().uri("/health").body(Body::empty()).unwrap();
        let result = tokio::time::timeout(Duration::from_millis(20), app.oneshot(request)).await;
        assert!(result.is_err(), "request should still be running when cancelled");

        let counters = state.status.counters();
        assert_eq!(counters.total, 1);
        assert_eq!(counters.in_progress, 0, "drop guard must release the slot");

        state.telemetry.shutdown().await.expect("flush telemetry");
        let resource_metrics = exporter.get_finished_metrics().expect("exported metrics");
        assert!(
            !metrics_named(&resource_metrics, "axum_example_http_requests_cancelled_total").is_empty(),
            "cancelled request must increment cancellation counter"
        );
        let gauge = metric_named(&resource_metrics, "axum_example_http_in_progress_requests");
        assert_eq!(route_gauge_values(gauge), BTreeMap::from([("/health".to_string(), 0)]));
    }

    mod proptests {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            #![proptest_config(ProptestConfig {
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            #[test]
            fn ensure_request_id_keeps_valid_header_and_replaces_oversized_or_empty(
                candidate in "[!-~]{0,160}",
            ) {
                let mut request = Request::builder()
                    .header("x-request-id", &candidate)
                    .body(Body::empty())
                    .expect("printable ASCII header should build");
                let resolved = ensure_request_id(&mut request);
                let resolved_str = resolved.to_str().expect("resolved id should be valid ASCII");
                if !candidate.is_empty() && candidate.len() <= MAX_REQUEST_ID_LEN {
                    prop_assert_eq!(resolved_str, candidate.as_str());
                } else {
                    prop_assert_eq!(resolved_str.len(), 32);
                    prop_assert!(resolved_str.chars().all(|ch| ch.is_ascii_hexdigit()));
                }
            }
        }
    }
}
