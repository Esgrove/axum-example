# Axum REST API example

Personal example and learning exercise for an [Axum](https://github.com/tokio-rs/axum) REST API.

Features:

- OpenAPI documentation using [utoipa](https://github.com/juhaku/utoipa) with Swagger UI, Redoc, RapiDoc, Scalar,
  embedded Markdown descriptions (`docs/openapi/`), and an explicit `/api-docs/openapi.json` route
- API key authentication for admin routes with a custom extractor
- Typed `ApiError` that renders every failure (including `404` and `405`) as the same JSON error body
- Typed runtime configuration from environment variables with startup validation and redacted errors
- Structured `/health` and detailed `/status` endpoints using `jiff` RFC 3339 timestamps
- Sliding-window per-client rate limiting with bounded client buckets and standard `RateLimit-*` / `Retry-After` headers
- Request ID propagation, configurable `pretty` or `json` logs (`LOG_FORMAT`), and structured completion logs
- OpenTelemetry HTTP metrics with per-route in-flight gauges, cancellation tracking, bounded route/method labels,
  optional OTLP export, and Prometheus `/metrics` scraping
- Embedded [Model Context Protocol](https://modelcontextprotocol.io) server at `/mcp` with tool annotations
- Library and binary split with integration (`tests/`), CLI subprocess (`tests/cli.rs`), property (`proptest`),
  fuzz (`fuzz/`), and mutation (`cargo-mutants`) test suites
- Strict Clippy lints, `unsafe_code = "forbid"`, and `missing_docs = "warn"`

## Running locally

Usage:

```console
Axum API example

Usage: axum-example [OPTIONS]

Options:
  -H, --host <IP>              Optional host IP to listen on (for example "0.0.0.0") [env: HOST=]
  -l, --log <LEVEL>            Log level to use [default: info] [possible values: trace, debug, info, warn, error]
      --log-format <FORMAT>    Log output format ("pretty" or "json") [env: LOG_FORMAT=] [possible values: pretty, json]
  -p, --port <PORT>            TCP port number to listen on [env: PORT=] [default: 3000]
  -v, --version                Print version info and exit
  -h, --help                   Print help (see more with '--help')
```

### Start server

Run locally:

```shell
cargo run --locked --release

# Specify log level and format
cargo run --locked --release -- --log debug --log-format json

# Log level and format from env
RUST_LOG=debug LOG_FORMAT=pretty cargo run --locked --release
```

Build Docker image and run container on host loopback (`http://127.0.0.1:8080`):

```shell
./docker-run.sh
```

### Configuration

Runtime configuration is read from environment variables at startup.
Invalid values stop the server with a descriptive, redacted error instead of falling back silently.

| Variable                              | Default        | Description                                                         |
| ------------------------------------- | -------------- | ------------------------------------------------------------------- |
| `HOST`                                | `127.0.0.1`    | Listen address, same as `--host`.                                   |
| `PORT`                                | `3000`         | Listen port, same as `--port`.                                      |
| `API_ENV`                             | `local`        | Runtime environment. `production` hides doc UIs and OpenAPI JSON.   |
| `LOG_FORMAT`                          | env-dependent  | `pretty` (default in `local`) or `json` (default elsewhere).        |
| `API_KEY`                             | `axum-api-key` | API key required by the `/admin` routes.                            |
| `RATE_LIMIT_REQUESTS`                 | `300`          | Maximum requests per client in one window.                          |
| `RATE_LIMIT_WINDOW_SECONDS`           | `60`           | Sliding window length in seconds.                                   |
| `RATE_LIMIT_DISABLED`                 | `false`        | Set to `true` to turn rate limiting off.                            |
| `REQUEST_TIMEOUT_SECONDS`             | `10`           | Timeout applied to every request.                                   |
| `OTEL_EXPORTER_OTLP_ENDPOINT`         | unset          | Enables OTLP metric export when non-blank.                          |
| `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` | unset          | Enables OTLP metric export with a metrics-specific endpoint.        |

### Endpoints

| Method   | Path                    | Description                                                     |
| -------- | ----------------------- | --------------------------------------------------------------- |
| `GET`    | `/`                     | Service name and current UTC timestamp.                         |
| `GET`    | `/health`               | Overall health, version, and uptime.                            |
| `GET`    | `/status`               | Individual checks, request counters, config, and env var names. |
| `GET`    | `/version`              | Build metadata.                                                 |
| `GET`    | `/metrics`              | Prometheus text metrics.                                        |
| `GET`    | `/api-docs/openapi.json`| Generated OpenAPI 3.1 JSON document (hidden in `production`).   |
| `GET`    | `/item?name=...`        | Look up one item by name.                                       |
| `GET`    | `/items`                | List items with optional `skip` and `limit`.                    |
| `POST`   | `/items`                | Create an item.                                                 |
| `GET`    | `/items/{name}`         | Get one item.                                                   |
| `PUT`    | `/items/{name}`         | Update an item.                                                 |
| `DELETE` | `/admin/remove/{name}`  | Remove an item, requires the `api-key` header.                  |
| `DELETE` | `/admin/clear_items`    | Remove all items, requires the `api-key` header.                |
| `POST`   | `/mcp`                  | Model Context Protocol endpoint.                                |

Errors (including unknown paths `404` and unsupported methods `405`) use one JSON shape across all routes:

```json
{ "error": "Not Found", "message": "Item does not exist: missing" }
```

### Test routes

Start the server first and then in another terminal:

```shell
./test-routes.sh --timing
```

### Rate limiting

Every route except `/health` and `/metrics` is limited per client with a sliding window
and a bounded in-memory bucket table (`MAX_CLIENT_BUCKETS`).
The client is identified by the rightmost non-empty `X-Forwarded-For` address,
falling back to the socket peer address.

Responses include standard rate limit headers:

```text
RateLimit-Limit: 300
RateLimit-Remaining: 299
RateLimit-Reset: 60
```

Rejected requests get `429 Too Many Requests` with a `Retry-After` header rounded up to whole seconds
and still carry `x-request-id` plus completion logs and telemetry.
State is in-memory and per process,
so running several replicas needs a shared store such as Redis.

### MCP server

The service embeds a [Model Context Protocol](https://modelcontextprotocol.io) server at `/mcp`.
It uses the Streamable HTTP transport, runs stateless, and returns plain JSON responses.

Service tools are `health`, `status`, `version`, and `metrics`.
Item tools are `list_items`, `get_item`, `create_item`, `update_item`, and `delete_item`.
Resources are `axum-example://service/metadata` and `axum-example://openapi.json`.

Each tool call builds an internal HTTP request and sends it through the base router (`build_router`),
preserving `ConnectInfo<SocketAddr>` and trusted forwarding headers while stripping caller-supplied credentials.
`delete_item` forwards to the admin route and takes the API key as an `apiKey` argument.

### OpenAPI documentation

Swagger UI is available at `/doc`,
Redoc at `/redoc`,
RapiDoc at `/rapidoc`,
and Scalar at `/docs` with a `/scalar` alias.

The raw JSON is served from `/api-docs/openapi.json`.
Documentation UIs and the JSON spec route are not mounted when `API_ENV=production`.

### Telemetry

The app records generic HTTP metrics with OpenTelemetry instruments.
Prometheus text output is available from `/metrics`.

OTLP export is disabled by default.
Set one of these env vars to a non-blank endpoint to push metrics to an OpenTelemetry collector:

```shell
OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4317 cargo run --locked --release
OTEL_EXPORTER_OTLP_METRICS_ENDPOINT=http://127.0.0.1:4317 cargo run --locked --release
```

Metrics use low-cardinality labels (`method`, `route`, `status_class`, `status_code`, `error_kind`, `area`).
Route labels come from a bounded closed set (`src/classification.rs`) and unknown methods map to `"unknown"`.

Exported metric names:

- `axum_example_http_requests_started_total`
- `axum_example_http_requests_completed_total`
- `axum_example_http_requests_cancelled_total`
- `axum_example_http_request_duration_ms`
- `axum_example_http_in_progress_requests`
- `axum_example_http_errors_total`
- `axum_example_http_rate_limited_total`

The per-route in-progress gauge uses a drop guard (`InProgressGuard`),
so cancelled requests decrement the gauge and increment `axum_example_http_requests_cancelled_total`.
Graceful shutdown drains in-flight requests and flushes the OTLP meter provider before exiting.

## Development

Run the full verification loop before committing:

```shell
cargo fmt
cargo fmt --manifest-path fuzz/Cargo.toml
cargo check --locked --manifest-path fuzz/Cargo.toml --bins
cargo clippy --locked --all-targets -- -Dwarnings
cargo clippy --locked --all-targets --all-features -- -Dwarnings
cargo test --locked
cargo test --locked --all-features
```

### Test suites

Unit tests and inline `proptest!` suites live alongside the code in `src/`.
Run a deeper property sweep with:

```shell
PROPTEST_CASES=1000 cargo test --locked --lib
```

Integration tests live in `tests/`:

| File                      | Covers                                                       |
| ------------------------- | ------------------------------------------------------------ |
| `tests/service_routes.rs` | root, health, status, version, metrics, HEAD, 405, docs      |
| `tests/item_routes.rs`    | item CRUD and validation                                     |
| `tests/admin_routes.rs`   | API key handling and admin routes                            |
| `tests/rate_limit.rs`     | rate limit headers, 429 responses, x-request-id, exemptions  |
| `tests/mcp.rs`            | MCP initialize, tools, annotations, resources, cycle check   |
| `tests/cli.rs`            | binary CLI flags, scrubbed-env startup, invalid config exits |

### Fuzzing

Coverage-guided fuzz targets live in the standalone `fuzz/` workspace
(enabled via the opt-in `fuzzing` feature) with per-target libFuzzer dictionaries under `fuzz/dictionaries/`
and seed corpora under `fuzz/seeds/`.
See [`fuzz/README.md`](fuzz/README.md) for details:

```shell
rustup toolchain install nightly
cargo install --locked cargo-fuzz
./fuzz.sh --require --fuzz-time 30
./fuzz.sh --require --fuzz-time 60 --jobs 4 --minimize
```

A scheduled weekly and manual GitHub Actions workflow (`.github/workflows/fuzz.yml`)
runs every target on `ubuntu-latest` with 4 workers and `--minimize`,
restores the latest `main` `axum-example-fuzz-corpus` artifact before fuzzing,
and uploads the minimized corpus with 30-day retention on clean `main` runs.

### Mutation testing

Mutation testing uses [`cargo-mutants`](https://mutants.rs) with `.cargo/mutants.toml` and `cargo-nextest`:

```shell
cargo install --locked cargo-mutants cargo-nextest
./mutants.sh --list
./mutants.sh --require --in-diff main
```

Shards are zero-based (`0/4` through `3/4`).
A scheduled weekly and manual sharded GitHub Actions workflow (`.github/workflows/mutants.yml`)
runs the full configured suite across four shards with a 120-minute job timeout per shard
and `CARGO_MUTANTS_MINIMUM_TEST_TIMEOUT=120`
(preserving automatic scaling above 120 seconds while keeping the local 30-second floor in `.cargo/mutants.toml`),
and uploads `mutants.out` summary artifacts (`missed.txt`, `timeout.txt`, and `outcomes.json`) for inspection.

### Coverage

For coverage, install [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov):

```shell
cargo install --locked cargo-llvm-cov
cargo llvm-cov --locked --all-targets
cargo llvm-cov --locked --all-targets --html
```

### Pre-Commit Hooks

This repository uses `.pre-commit-config.yaml` with `prek` or `pre-commit`:

```shell
brew install prek
prek install -f
prek run -a
```
