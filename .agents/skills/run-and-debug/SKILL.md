---
name: run-and-debug
description: Runs and diagnoses axum-example locally using its real binary, HTTP and MCP routes, logs, and graceful shutdown.
---

# Run and debug axum-example

Use this workflow to diagnose local startup, listener binding, HTTP/MCP routing, logging, or shutdown behavior without external dependencies:

1. Build and run locally on loopback:
   ```shell
   cargo run --locked -- --host 127.0.0.1 --port 3000 --log debug --log-format pretty
   ```
   Or test JSON logs:
   ```shell
   LOG_FORMAT=json cargo run --locked -- --host 127.0.0.1 --port 3000
   ```
2. Exercise operational, item, admin, rate-limit, and MCP routes against the running process:
   ```shell
   ./test-routes.sh --url http://127.0.0.1 --port 3000 --timing
   ```
3. Verify Prometheus metrics at `http://127.0.0.1:3000/metrics` and OpenAPI spec at `http://127.0.0.1:3000/api-docs/openapi.json`.
4. Send `SIGINT` or `SIGTERM` and confirm the server drains in-flight requests within `SHUTDOWN_DRAIN_TIMEOUT`, flushes telemetry, and exits cleanly.
5. For container debugging, run `./docker-build.sh` and `./docker-run.sh` (publishes on `127.0.0.1:8080`).
