# AGENTS.md

Scoped to the Rust crate at `axum-example/`.
This file is the canonical repository guidance for coding assistants.
`CLAUDE.md` is a symlink to this file so Claude Code and other tools share one entry point.

## Agent guidance and task routing

Reusable rules, commands, and skills have one canonical home under `.agents/`.
Edit those files, not the `.cursor/` or `.opencode/` symlink views.
`.cursor/commands`, `.opencode/commands`, and `.cursor/skills` link to the corresponding `.agents/` directories.
`.agents/skills/<name>/SKILL.md` links to `.agents/commands/<name>.md` for commands also exposed as skills.
Each `.cursor/rules/*.mdc` links to its canonical `.agents/rules/*.md` file.

When Plan Mode is active or when creating or adjusting an implementation plan,
read and follow [`.agents/skills/plan-workflow/SKILL.md`](.agents/skills/plan-workflow/SKILL.md).

Rules are loaded on demand and remain binding whenever their task applies:

- Before writing or reviewing Rust, read [Rust style](.agents/rules/rust-style.md),
  [code organization](.agents/rules/code-organization.md),
  and [named constants](.agents/rules/no-magic-numbers.md).
- For async work, task lifecycle, shared state, or tests, also read [async and state](.agents/rules/async-and-state.md).
- Before adding or rewriting documentation or comments in any language,
  read [comments](.agents/rules/comments.md).
- For HTTP, MCP, CLI, configuration, library, or container contract changes,
  read [breaking changes](.agents/rules/breaking-changes.md).
- Before drafting commits or PRs, addressing review feedback, or publishing requested changes,
  read [pull requests](.agents/rules/pull-requests.md).

Available commands in `.agents/commands/`:

- `/all-checks`: run the full verification suite,
  with optional `check-only`, `coverage`, `fuzz`, `mutants`, and `docker` modes.
- `/code-review`: evidence-based read-only review of current code or selected changes.
- `/guidelines-review`: small behavior-preserving guideline cleanup, with optional `check-only` mode.
- `/plan-workflow`: create or adjust an implementation plan with commit, test, guideline, and verification steps.
- `/update-deps`: update Rust dependencies safely and adapt code to their release notes.
- `/review-branch` and `/review-staged`: scoped change reviews.
- `/commit`: split completed work into separate, logical local commits.
- `/commit-message` and `/pr-description`: draft text without committing or publishing.
- `/address-pr-comments`: validate feedback and make local fixes.
  Publication requires an explicit `publish` argument or user instruction.
- `/clean-merged`: explicitly requested, proof-based local branch/worktree cleanup.

Read the relevant skill procedure when its task applies:

- [Plan implementation work](.agents/skills/plan-workflow/SKILL.md)
  whenever Plan Mode is active or when creating or adjusting plans.
- [Run all checks](.agents/skills/all-checks/SKILL.md)
  for full repository verification across Rust, fuzz, mutants, shell, and CI.
- [Update dependencies](.agents/skills/update-deps/SKILL.md)
  for safe Cargo dependency refreshes and release-note migrations.
- [Create GitHub issues](.agents/skills/create-github-issue/SKILL.md) for requested tickets or sub-tasks.
- [Audit documentation](.agents/skills/audit-docs/SKILL.md) for documentation drift after contract changes.
- [Run and debug](.agents/skills/run-and-debug/SKILL.md) for local startup, listener, HTTP/MCP, and shutdown diagnosis.

Reading or editing a workflow never authorizes executing its mutating operations.

## Project Overview

`axum-example` is a personal learning template for a generic Axum REST API.
It demonstrates production-shaped patterns while staying domain-neutral:
request routing, OpenAPI docs with embedded Markdown descriptions, typed schemas and errors,
API-key protected admin routes, structured logging (`pretty` or `json`), health and status checks,
per-client sliding-window rate limiting, graceful shutdown with drain timeout,
OpenTelemetry metrics with Prometheus `/metrics` scraping, an embedded Model Context Protocol (MCP) server,
property-based testing (`proptest`), coverage-guided fuzzing (`fuzz/`), and mutation testing (`cargo-mutants`).

The service is built on **axum 0.8** + **tokio** with Rust 2024 edition.
Runtime configuration comes from environment variables,
parsed once at startup into `Config` by `Config::from_env()` (delegating to `Config::from_lookup`).
Invalid values fail startup with a redacted `ConfigError` instead of silently falling back to defaults:

- `HOST` and `PORT` control the bind address.
- `API_ENV` controls the runtime environment (`local`, `development`, `test`, `production`).
  `production` hides the OpenAPI docs UIs and `/api-docs/openapi.json`.
- `LOG_FORMAT` (or `--log-format`) selects `pretty` or `json` logs.
  Defaults to `pretty` in `local` and `json` in all other environments.
- `API_KEY` controls admin route authentication.
- `RATE_LIMIT_REQUESTS`, `RATE_LIMIT_WINDOW_SECONDS`, and `RATE_LIMIT_DISABLED` configure rate limiting.
- `REQUEST_TIMEOUT_SECONDS` sets the per-request timeout.
- `OTEL_EXPORTER_OTLP_ENDPOINT` or `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` enables OTLP metric export
  (whitespace-only values are treated as unset).

Local telemetry works without a collector.
The app always exposes Prometheus text metrics at `/metrics`,
while OTLP push export stays disabled unless an OTLP endpoint is configured.

## Build and Test Commands

After making code changes, always run:

```shell
cargo fmt
cargo fmt --manifest-path fuzz/Cargo.toml
cargo check --locked --manifest-path fuzz/Cargo.toml --bins
cargo clippy --locked --all-targets -- -Dwarnings
cargo clippy --locked --all-targets --all-features -- -Dwarnings
cargo test --locked
cargo test --locked --all-features
```

For deeper testing:

```shell
# Deeper proptest sweep
PROPTEST_CASES=1000 cargo test --locked --lib

# Coverage-guided fuzzing (requires nightly toolchain + cargo-fuzz)
./fuzz.sh --require --fuzz-time 30

# Mutation testing against changes since main (requires cargo-mutants + cargo-nextest)
./mutants.sh --require --in-diff main

# Coverage (when cargo-llvm-cov is installed)
cargo llvm-cov --locked --all-targets
```

These checks are also represented in `.pre-commit-config.yaml` for `prek` / `pre-commit`
(`prek run -a`).

### Other useful commands

```shell
# Run the server locally on http://127.0.0.1:3000
cargo run --locked --release

# Override log level and format
cargo run --locked --release -- --log debug --log-format json
RUST_LOG=debug LOG_FORMAT=pretty cargo run --locked --release

# Run one integration test file
cargo test --locked --test mcp
cargo test --locked --test cli

# Smoke-test a running server, including /status, 405 handling, rate limit headers, and /mcp
./test-routes.sh --timing

# Build and run the Docker image locally on 127.0.0.1:8080
./docker-build.sh
./docker-run.sh
```

Do not run `update-crates.sh` casually; it creates branches, modifies dependencies, and opens a pull request.

## Commit Messages

Use meaningful area prefixes:

- `api:` for Rust service runtime, HTTP/MCP/telemetry/rate-limit behavior, and tests.
- `ci:` for GitHub Actions workflows, Dependabot, and `.pre-commit-config.yaml`.
- `build:` for build scripts, Dockerfile, `.dockerignore`, shell scripts, fuzz/mutants tooling, and repo maintenance.
- `docs:` for documentation-only changes.

Never use `feat:`, `fix:`, `chore:`, or scoped `type(scope):` prefixes.
Do not create commits, push, publish images, or open pull requests unless asked.

## Code Organization and Style

See [`.agents/rules/code-organization.md`](.agents/rules/code-organization.md),
[`.agents/rules/rust-style.md`](.agents/rules/rust-style.md),
[`.agents/rules/no-magic-numbers.md`](.agents/rules/no-magic-numbers.md),
[`.agents/rules/async-and-state.md`](.agents/rules/async-and-state.md),
and [`.agents/rules/comments.md`](.agents/rules/comments.md) for the full binding rules.

Key highlights:

- Rust 2024 edition with `unsafe_code = "forbid"` everywhere, including tests and `build.rs`.
- Strict `pedantic`, `nursery`, and panic-avoidance Clippy lints (`unwrap_used`, `expect_used`, `panic`,
  `indexing_slicing`, `arithmetic_side_effects`, `string_slice`, `allow_attributes_without_reason`).
- Prefer `#[expect(..., reason = "...")]` over `#[allow]`.
- Keep `src/lib.rs` narrow: private implementation modules with explicit `pub use` re-exports
  plus `pub mod logging; pub mod utils; pub mod version;` and opt-in `#[cfg(feature = "fuzzing")] #[doc(hidden)] pub mod fuzz_support;`.

## Application Structure

The crate has a library target (`src/lib.rs`) and a thin binary (`src/main.rs`).
`main.rs` owns CLI parsing, logging bootstrap, config loading, eager signal installation, server startup,
bounded graceful shutdown (`SHUTDOWN_DRAIN_TIMEOUT`), and telemetry flush.
Everything else lives in the library so integration tests in `tests/` can import it.

- `src/classification.rs`: bounded route, rate-limit area, and error-kind classification.
- `src/config.rs`: `Config`, `RateLimitConfig`, and injectable `Config::from_lookup`.
- `src/errors.rs`: redacted `ConfigError` and `ApiError` rendered via `ErrorResponse`.
- `src/fuzz_support.rs`: opt-in `fuzzing`-feature entrypoints for the standalone `fuzz/` workspace.
- `src/logging.rs`: structured logging setup (`pretty`/`json`), `log_trace!`..`log_error!` macros, and JSON log capture tests.
- `src/mcp/`: embedded Streamable HTTP MCP server (`mod.rs`, `helpers.rs`, `schemas.rs`) with tool annotations and `ConnectInfo` preservation.
- `src/middleware.rs`: request IDs, completion logs, `InProgressGuard`, and cancellation telemetry.
- `src/openapi.rs` and `docs/openapi/*.md`: `ApiDoc`, embedded Markdown descriptions, and explicit `/api-docs/openapi.json` handler.
- `src/rate_limit/`: sliding-window per-client limiter (`mod.rs`, `config.rs`, `helpers.rs`) with bounded client buckets and poisoned-mutex recovery.
- `src/router.rs`: `build_router`, `build_router_with_mcp`, JSON `404` and `405` fallbacks, and middleware ordering.
- `src/routing/`: public service/item routes (`routes.rs`) and API-key protected admin routes (`admin.rs`).
- `src/schemas.rs`: OpenAPI-visible request and response types.
- `src/state.rs`: `AppState` and `SharedState`.
- `src/status.rs`: `StatusService` using `jiff::Timestamp`, request counters, and env var presence reporting.
- `src/telemetry.rs`: OpenTelemetry instruments, per-route in-flight `ObservableGauge`, bounded method/status labels, Prometheus rendering, and `shutdown()`.
- `src/types.rs`: `Environment`, `LogFormat`, `LogLevel`, `Item`, and `ApiKeyExtractor`.
- `src/utils.rs`: saturating atomic helpers, address parsing, `floor_char_boundary` truncation, and eager fallible `shutdown_signal()`.
- `src/version.rs` and `build.rs`: compile-time build/Git/deployment metadata (env-first so Docker does not copy `.git/`).

Unit tests and inline `proptest!` suites (`failure_persistence: None`) stay next to the code they exercise.
Integration tests live under `tests/`:
`service_routes.rs`, `item_routes.rs`, `admin_routes.rs`, `rate_limit.rs`, `mcp.rs`, and `cli.rs`.
Standalone nightly fuzz targets live in `fuzz/` with their own `Cargo.toml` and `Cargo.lock`.
Mutation testing configuration lives in `.cargo/mutants.toml` and `mutants.sh`.
