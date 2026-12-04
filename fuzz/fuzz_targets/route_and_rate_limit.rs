#![no_main]

use arbitrary::Arbitrary;
use axum_example::fuzz_support::fuzz_route_and_rate_limit;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input {
    path: String,
    method: String,
    status: u16,
    request_id_header: String,
    forwarded_for: String,
    max_requests: u8,
    window_ms: u16,
    max_buckets: u8,
    steps: Vec<(u8, u16)>,
}

fuzz_target!(|input: Input| {
    fuzz_route_and_rate_limit(
        &input.path,
        &input.method,
        input.status,
        &input.request_id_header,
        &input.forwarded_for,
        input.max_requests,
        input.window_ms,
        input.max_buckets,
        &input.steps,
    );
});
