#![no_main]

use std::collections::BTreeMap;

use arbitrary::Arbitrary;
use axum_example::fuzz_support::fuzz_mcp_validation;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input {
    path_component: String,
    field_name: String,
    method_selector: u8,
    headers: BTreeMap<String, String>,
    trusted_forwarded_for: Option<String>,
    peer_ip: Option<[u8; 4]>,
    peer_port: u16,
    raw_json_body: String,
}

fuzz_target!(|input: Input| {
    fuzz_mcp_validation(
        &input.path_component,
        &input.field_name,
        input.method_selector,
        input.headers,
        input.trusted_forwarded_for.as_deref(),
        input.peer_ip,
        input.peer_port,
        &input.raw_json_body,
    );
});
