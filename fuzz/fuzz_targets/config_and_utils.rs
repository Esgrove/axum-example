#![no_main]

use arbitrary::Arbitrary;
use axum_example::fuzz_support::fuzz_config_and_utils;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input {
    api_env: Option<String>,
    api_key: Option<String>,
    rate_limit_requests: Option<String>,
    rate_limit_window: Option<String>,
    rate_limit_disabled: Option<String>,
    request_timeout: Option<String>,
    otlp_endpoint: Option<String>,
    otlp_metrics_endpoint: Option<String>,
    host: Option<String>,
    port: u16,
    truncate_input: String,
    truncate_limit: usize,
    truncate_marker: String,
    secs: u64,
    nanos: u32,
}

fuzz_target!(|input: Input| {
    fuzz_config_and_utils(
        input.api_env.as_deref(),
        input.api_key.as_deref(),
        input.rate_limit_requests.as_deref(),
        input.rate_limit_window.as_deref(),
        input.rate_limit_disabled.as_deref(),
        input.request_timeout.as_deref(),
        input.otlp_endpoint.as_deref(),
        input.otlp_metrics_endpoint.as_deref(),
        input.host,
        input.port,
        &input.truncate_input,
        input.truncate_limit,
        &input.truncate_marker,
        input.secs,
        input.nanos,
    );
});
