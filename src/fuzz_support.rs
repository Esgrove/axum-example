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
use crate::middleware::ensure_request_id;
use crate::rate_limit;
use crate::schemas::{CreateItem, ItemListQuery, ItemQuery};
use crate::status::env_var_status;
use crate::telemetry::{normalized_method, status_class};
use crate::types::{Environment, ITEM_ID_RANGE, Item, LogFormat};
use crate::utils::{duration_millis, get_address, truncate_at_char_boundary};

/// Exercise configuration parsing, environment/log-format parsing, address validation,
/// UTF-8 truncation, and duration conversion on fuzzer-generated inputs.
#[expect(
    clippy::too_many_arguments,
    reason = "fuzz harness entrypoint unpacks structured fuzzer fields"
)]
pub fn fuzz_config_and_utils(
    api_env: &str,
    api_key: &str,
    rate_limit_requests: &str,
    rate_limit_window: &str,
    rate_limit_disabled: &str,
    request_timeout: &str,
    host: Option<String>,
    port: u16,
    truncate_input: &str,
    truncate_limit: usize,
    truncate_marker: &str,
    secs: u64,
    nanos: u32,
) {
    let _ = api_env.parse::<Environment>();
    let _ = api_env.parse::<LogFormat>();

    let _ = Config::from_lookup(|name| match name {
        API_ENV_ENV_VAR => Some(api_env.to_string()),
        API_KEY_ENV_VAR => Some(api_key.to_string()),
        RATE_LIMIT_REQUESTS_ENV_VAR => Some(rate_limit_requests.to_string()),
        RATE_LIMIT_WINDOW_SECONDS_ENV_VAR => Some(rate_limit_window.to_string()),
        RATE_LIMIT_DISABLED_ENV_VAR => Some(rate_limit_disabled.to_string()),
        REQUEST_TIMEOUT_SECONDS_ENV_VAR => Some(request_timeout.to_string()),
        _ => None,
    });

    let _ = get_address(host, port);

    let truncated = truncate_at_char_boundary(truncate_input, truncate_limit, truncate_marker);
    assert!(truncated.is_char_boundary(truncated.len()));

    let duration = Duration::new(secs, nanos % 1_000_000_000);
    let _ = duration_millis(duration);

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

    let _ = normalized_method(method);
    let _ = status_class(status);
    let _ = ErrorKind::from_status(status);

    let mut request = Request::builder().uri("/").body(Body::empty()).ok();
    if let Some(ref mut req) = request {
        if let Ok(value) = HeaderValue::from_str(request_id_header) {
            req.headers_mut().insert("x-request-id", value);
        }
        let resolved = ensure_request_id(req);
        assert!(!resolved.is_empty());

        if let Ok(value) = HeaderValue::from_str(forwarded_for) {
            req.headers_mut().insert("x-forwarded-for", value);
        }
        let key = rate_limit::client_key(req);
        assert_ne!(key, "");
    }

    rate_limit::fuzz_rate_limiter_sequence(max_requests, window_ms, max_buckets, steps);
}

/// Exercise MCP path-component validation and internal request construction with header filtering.
pub fn fuzz_mcp_validation(
    path_component: &str,
    field_name: &str,
    method_selector: u8,
    headers: BTreeMap<String, String>,
    raw_json_body: &str,
) {
    mcp::fuzz_mcp_validation(path_component, field_name, method_selector, headers, raw_json_body);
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
