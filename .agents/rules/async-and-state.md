---
trigger: glob
description: Async task ownership, shared state, lock discipline, and test isolation for axum-example
globs: "src/**/*.rs, tests/**/*.rs"
---

# Async and state

- Keep process concerns (CLI, logging bootstrap, listener binding, graceful shutdown) in `src/main.rs`.
  Keep reusable service behavior in library modules and HTTP handlers thin.
- Compose shared state in `src/state.rs` (`AppState` / `SharedState`) rather than mutable global statics.
- Never hold a synchronous `MutexGuard` or `DashMap` guard across `.await`.
- Offload blocking work (such as OpenTelemetry provider flush/shutdown) via `tokio::task::spawn_blocking`
  rather than blocking a Tokio worker thread.
- Keep graceful shutdown explicit and bounded (`SHUTDOWN_DRAIN_TIMEOUT`) and flush telemetry before process exit.
- Use drop guards (`InProgressGuard`) when an in-flight gauge or counter must stay accurate if a request future is cancelled.
- Never form `Arc` reference cycles (for example, the MCP dispatch router uses `build_router`, never `build_router_with_mcp`).
- Never mutate process environment variables in concurrent tests.
  Inject environment lookup closures (`Config::from_lookup`, `env_var_status`, `otlp_metrics_enabled`) instead.
- Keep unit and integration tests independent of external networks, collectors, or live TCP sockets.
  Use `tests/helpers` (`TestApp`) for in-process router tests and `tests/cli.rs` with `env_clear()` for subprocess CLI tests.
