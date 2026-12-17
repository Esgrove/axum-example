//! Hidden entrypoints for the standalone `fuzz/` workspace.
//!
//! Enabled only when the opt-in `fuzzing` feature is active so default library
//! builds keep a narrow public surface.

use std::collections::BTreeMap;
use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderValue, Request};

use crate::classification::{ErrorKind, RATE_LIMIT_AREAS, ROUTE_LABELS, classify_rate_limit_area, classify_route};
use crate::config::{
    API_ENV_ENV_VAR, API_KEY_ENV_VAR, Config, RATE_LIMIT_DISABLED_ENV_VAR, RATE_LIMIT_REQUESTS_ENV_VAR,
    RATE_LIMIT_WINDOW_SECONDS_ENV_VAR, REQUEST_TIMEOUT_SECONDS_ENV_VAR,
};
use crate::mcp;
use crate::middleware::{MAX_REQUEST_ID_LEN, ensure_request_id};
use crate::rate_limit;
use crate::schemas::{CreateItem, ItemListQuery, ItemQuery};
use crate::status::env_var_status;
use crate::telemetry::{
    OTEL_EXPORTER_OTLP_ENDPOINT_ENV_VAR, OTEL_EXPORTER_OTLP_METRICS_ENDPOINT_ENV_VAR, normalized_method,
    otlp_metrics_enabled, status_class,
};
use crate::types::{Environment, ITEM_ID_RANGE, Item, LogFormat};
use crate::utils::{duration_millis, get_address, truncate_at_char_boundary};

/// Nanoseconds in one second, used to normalize fuzzer-generated [`Duration`] inputs.
const NANOS_PER_SECOND: u32 = 1_000_000_000;

/// Bounded set of normalized HTTP method labels emitted by [`normalized_method`].
const ALLOWED_METHODS: &[&str] = &[
    "GET", "HEAD", "POST", "PUT", "DELETE", "CONNECT", "OPTIONS", "TRACE", "PATCH", "unknown",
];

/// Bounded set of HTTP status-family labels emitted by [`status_class`].
const ALLOWED_STATUS_CLASSES: &[&str] = &["1xx", "2xx", "3xx", "4xx", "5xx", "unknown"];

/// Unique sentinel prefix injected to verify [`crate::errors::ConfigError`] never echoes raw values.
const REDACTION_SENTINEL: &str = "fuzz-secret-sentinel-9f3a:";

/// Exercise configuration parsing, environment/log-format parsing, address validation,
/// OTLP endpoint detection, UTF-8 truncation, and duration conversion on fuzzer-generated inputs.
#[expect(
    clippy::too_many_arguments,
    reason = "fuzz harness entrypoint unpacks structured fuzzer fields"
)]
pub fn fuzz_config_and_utils(
    api_env: Option<&str>,
    api_key: Option<&str>,
    rate_limit_requests: Option<&str>,
    rate_limit_window: Option<&str>,
    rate_limit_disabled: Option<&str>,
    request_timeout: Option<&str>,
    otlp_endpoint: Option<&str>,
    otlp_metrics_endpoint: Option<&str>,
    host: Option<String>,
    port: u16,
    truncate_input: &str,
    truncate_limit: usize,
    truncate_marker: &str,
    secs: u64,
    nanos: u32,
) {
    if let Some(raw_env) = api_env {
        let _ = raw_env.parse::<Environment>();
        let _ = raw_env.parse::<LogFormat>();
    }

    let _ = Config::from_lookup(|name| match name {
        API_ENV_ENV_VAR => api_env.map(str::to_string),
        API_KEY_ENV_VAR => api_key.map(str::to_string),
        RATE_LIMIT_REQUESTS_ENV_VAR => rate_limit_requests.map(str::to_string),
        RATE_LIMIT_WINDOW_SECONDS_ENV_VAR => rate_limit_window.map(str::to_string),
        RATE_LIMIT_DISABLED_ENV_VAR => rate_limit_disabled.map(str::to_string),
        REQUEST_TIMEOUT_SECONDS_ENV_VAR => request_timeout.map(str::to_string),
        _ => None,
    });

    // Verify invalid configuration values are redacted even when carrying arbitrary payloads.
    if let Some(raw_env) = api_env {
        let poisoned = format!("{REDACTION_SENTINEL}{raw_env}");
        if let Err(error) = Config::from_lookup(|name| (name == API_ENV_ENV_VAR).then(|| poisoned.clone())) {
            let rendered = error.to_string();
            assert!(!rendered.contains(REDACTION_SENTINEL));
            assert!(rendered.contains(API_ENV_ENV_VAR));
        }
    }

    let expected_otlp = otlp_endpoint.is_some_and(|value| !value.trim().is_empty())
        || otlp_metrics_endpoint.is_some_and(|value| !value.trim().is_empty());
    let actual_otlp = otlp_metrics_enabled(|name| match name {
        OTEL_EXPORTER_OTLP_ENDPOINT_ENV_VAR => otlp_endpoint.map(str::to_string),
        OTEL_EXPORTER_OTLP_METRICS_ENDPOINT_ENV_VAR => otlp_metrics_endpoint.map(str::to_string),
        _ => None,
    });
    assert_eq!(actual_otlp, expected_otlp);

    let _ = get_address(host, port);

    let truncated = truncate_at_char_boundary(truncate_input, truncate_limit, truncate_marker);
    assert!(truncated.is_char_boundary(truncated.len()));
    if truncate_input.len() <= truncate_limit {
        assert_eq!(truncated, truncate_input);
    } else {
        assert!(truncated.ends_with(truncate_marker));
        let prefix_len = truncated.len().saturating_sub(truncate_marker.len());
        assert!(prefix_len <= truncate_limit);
        assert!(truncate_input.starts_with(truncated.get(..prefix_len).unwrap_or_default()));
    }

    let duration = Duration::new(secs, nanos % NANOS_PER_SECOND);
    let expected_millis = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
    assert_eq!(duration_millis(duration), expected_millis);

    let env_status = env_var_status(|name| (!name.is_empty() && name.len() % 2 == 0).then(|| "set".to_string()));
    assert!(env_status.total_available <= env_status.total);
}

/// Exercise route/area/method/status classification, request ID sanitization,
/// `X-Forwarded-For` parsing, and a bounded sequence of sliding-window rate-limiter checks.
#[expect(
    clippy::too_many_arguments,
    reason = "fuzz harness entrypoint unpacks structured fuzzer fields"
)]
pub fn fuzz_route_and_rate_limit(
    path: &str,
    method: &str,
    status: u16,
    request_id_header: &str,
    forwarded_for: &str,
    max_requests: u8,
    window_ms: u16,
    max_buckets: u8,
    steps: &[(u8, u16)],
) {
    let route = classify_route(path);
    assert!(ROUTE_LABELS.contains(&route));

    let area = classify_rate_limit_area(path);
    assert!(RATE_LIMIT_AREAS.contains(&area));

    assert!(ALLOWED_METHODS.contains(&normalized_method(method)));
    assert!(ALLOWED_STATUS_CLASSES.contains(&status_class(status)));
    assert_eq!(ErrorKind::from_status(status).is_some(), (400..=599).contains(&status));

    let mut request = Request::builder().uri("/").body(Body::empty()).ok();
    if let Some(ref mut req) = request {
        if let Ok(value) = HeaderValue::from_str(request_id_header) {
            req.headers_mut().insert("x-request-id", value);
        }
        let resolved = ensure_request_id(req);
        assert!(!resolved.is_empty());
        assert!(resolved.len() <= MAX_REQUEST_ID_LEN);

        if let Ok(value) = HeaderValue::from_str(forwarded_for) {
            req.headers_mut().insert("x-forwarded-for", value);
        }
        let key = rate_limit::client_key(req);
        assert_ne!(key, "");
    }

    rate_limit::fuzz_rate_limiter_sequence(max_requests, window_ms, max_buckets, steps);
}

/// Exercise MCP path-component validation and internal request construction with header filtering.
#[expect(
    clippy::too_many_arguments,
    reason = "fuzz harness entrypoint unpacks structured fuzzer fields"
)]
pub fn fuzz_mcp_validation(
    path_component: &str,
    field_name: &str,
    method_selector: u8,
    headers: BTreeMap<String, String>,
    trusted_forwarded_for: Option<&str>,
    peer_ip: Option<[u8; 4]>,
    peer_port: u16,
    raw_json_body: &str,
) {
    mcp::fuzz_mcp_validation(
        path_component,
        field_name,
        method_selector,
        headers,
        trusted_forwarded_for,
        peer_ip,
        peer_port,
        raw_json_body,
    );
}

/// Exercise JSON deserialization of public API and MCP schemas and `Item::new` range checks.
pub fn fuzz_schemas_and_items(raw_json: &str, item_name: &str, item_id: u64) {
    let _ = serde_json::from_str::<CreateItem>(raw_json);
    let _ = serde_json::from_str::<ItemQuery>(raw_json);
    let _ = serde_json::from_str::<ItemListQuery>(raw_json);
    mcp::fuzz_mcp_schemas(raw_json);

    let item = Item::new(item_name.to_string(), item_id);
    assert_eq!(item.is_ok(), ITEM_ID_RANGE.contains(&item_id));
}
