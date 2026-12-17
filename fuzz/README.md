# axum-example-fuzz

Coverage-guided fuzz targets for `axum-example`,
run with [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) on the nightly toolchain.
The crate is its own workspace, so default service builds do not compile it.
Stable CI checks its binaries with `cargo check --locked --manifest-path fuzz/Cargo.toml --bins`,
while running the targets with libFuzzer and AddressSanitizer requires the nightly toolchain.
It enables the opt-in `fuzzing` feature on `axum-example` so production builds keep a narrow public surface.

| Target                 | What it checks                                                                                                          |
|------------------------|-------------------------------------------------------------------------------------------------------------------------|
| `config_and_utils`     | `Config::from_lookup` (missing/blank/set + redaction), env/log parsing, OTLP detection, IP validation, UTF-8 truncation |
| `route_and_rate_limit` | Bounded route/area/method/status labels, request IDs, `X-Forwarded-For`, sliding-window limiter vs reference model      |
| `mcp_validation`       | MCP path-component validation, sensitive-header stripping, safe-header and `ConnectInfo`/trusted-XFF preservation       |
| `schemas_and_items`    | API and MCP schema JSON deserialization and `Item::new` ID-range validation                                             |

Miri is intentionally not configured here.
`Cargo.toml` enforces `unsafe_code = "forbid"` across the entire crate,
and the service's async tests rely on Tokio and OpenTelemetry SDK plumbing that Miri cannot execute.

```shell
rustup toolchain install nightly
cargo install --locked cargo-fuzz

# Run every target for 30 seconds each with 4 concurrent workers (the local default)
./fuzz.sh --require --fuzz-time 30

# Run with custom worker count and minimize each passing corpus afterwards
./fuzz.sh --require --fuzz-time 60 --jobs 8 --minimize

# Or run one target directly from fuzz/
cd fuzz
cargo +nightly fuzz list
cargo +nightly fuzz run route_and_rate_limit -- -max_total_time=120 -dict=dictionaries/route_and_rate_limit.dict
cargo +nightly fuzz run schemas_and_items corpus/schemas_and_items seeds/schemas_and_items -- -max_total_time=120 -dict=dictionaries/schemas_and_items.dict
```

`./fuzz.sh` automatically passes any matching dictionary under `dictionaries/<target>.dict`
and any seed directory under `seeds/<target>/`.
It also passes `-ignore_crashes=0`, `-ignore_timeouts=0`, and `-ignore_ooms=0`
so libFuzzer fork mode (`--jobs`) fails the target on timeout and OOM regressions.
When a target crashes, `./fuzz.sh` prints the crash summary from worker logs,
continues through the remaining targets,
and exits non-zero at the end listing every failing target.
The weekly GitHub Actions workflow (`.github/workflows/fuzz.yml`) runs each target for 5 minutes
across 4 workers on `ubuntu-latest` with `--minimize`,
restores the latest `main` `axum-example-fuzz-corpus` artifact before fuzzing,
and uploads the minimized corpus with 30-day retention after clean `main` runs.

A crash is saved under `artifacts/<target>/`.
Replay it with `cargo +nightly fuzz run <target> artifacts/<target>/<file>`,
then turn the input into a deterministic `#[test]` in the owning module and fix it there.
The `corpus`, `artifacts`, `coverage`, and `fuzz-*.log` outputs are not committed.
