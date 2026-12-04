#![no_main]

use arbitrary::Arbitrary;
use axum_example::fuzz_support::fuzz_config_and_utils;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input {
    api_env: String,
    api_key: String,
    rate_limit_requests: String,
    rate_limit_window: String,
    rate_limit_disabled: String,
    request_timeout: String,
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
        &input.api_env,
        &input.api_key,
        &input.rate_limit_requests,
        &input.rate_limit_window,
        &input.rate_limit_disabled,
        &input.request_timeout,
        input.host,
        input.port,
        &input.truncate_input,
        input.truncate_limit,
        &input.truncate_marker,
        input.secs,
        input.nanos,
    );
});
