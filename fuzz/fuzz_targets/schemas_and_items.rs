#![no_main]

use arbitrary::Arbitrary;
use axum_example::fuzz_support::fuzz_schemas_and_items;
use libfuzzer_sys::fuzz_target;

#[derive(Arbitrary, Debug)]
struct Input {
    raw_json: String,
    item_name: String,
    item_id: u64,
}

fuzz_target!(|input: Input| {
    fuzz_schemas_and_items(&input.raw_json, &input.item_name, input.item_id);
});
