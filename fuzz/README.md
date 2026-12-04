# axum-example-fuzz

Coverage-guided fuzz targets for `axum-example`,
run with [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) on the nightly toolchain.
The crate is its own workspace, so default service builds do not compile it.
Stable CI checks its binaries with `cargo check --locked --manifest-path fuzz/Cargo.toml --bins`,
while running the targets with libFuzzer and AddressSanitizer requires the nightly toolchain.
It enables the opt-in `fuzzing` feature on `axum-example` so production builds keep a narrow public surface.

| Target                 | What it checks                                                                                           |
|------------------------|----------------------------------------------------------------------------------------------------------|
| `config_and_utils`     | `Config::from_lookup`, environment/log-format parsing, IP-literal validation, UTF-8 truncation, duration |
| `route_and_rate_limit` | Bounded route/area/method/status labels, request IDs, `X-Forwarded-For`, sliding-window limiter          |
| `mcp_validation`       | MCP path-component validation and internal request construction with sensitive-header stripping          |
| `schemas_and_items`    | API and MCP schema JSON deserialization and `Item::new` ID-range validation                              |

Miri is intentionally not configured here.
`Cargo.toml` enforces `unsafe_code = "forbid"` across the entire crate,
and the service's async tests rely on Tokio and OpenTelemetry SDK plumbing that Miri cannot execute.

```shell
rustup toolchain install nightly
cargo install --locked cargo-fuzz

./fuzz.sh --require --fuzz-time 30

# Or run one target directly from fuzz/
cd fuzz
cargo +nightly fuzz list
cargo +nightly fuzz run route_and_rate_limit -- -max_total_time=120
```

A crash is saved under `artifacts/<target>/`.
Replay it with `cargo +nightly fuzz run <target> artifacts/<target>/<file>`,
then turn the input into a deterministic `#[test]` in the owning module and fix it there.
The `corpus`, `artifacts`, and `coverage` directories are not committed.
