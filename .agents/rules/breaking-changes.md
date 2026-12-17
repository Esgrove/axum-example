---
trigger: model_decision
description: Deliberate HTTP, MCP, CLI, config, library, and container contract changes
---

# Breaking changes

- Treat HTTP routes, status codes, JSON schemas, headers (`x-request-id`, `ratelimit-*`, `retry-after`),
  OpenAPI specs, MCP tool/resource names and annotations, CLI flags, environment variables,
  public `src/lib.rs` exports, and container entrypoints as explicit contracts.
- When changing a route, schema, header, or MCP tool, update all coupled surfaces together:
  handler, `src/schemas.rs`, `src/openapi.rs` (and `docs/openapi/*.md`), `src/classification.rs`,
  `src/mcp/`, integration tests, `test-routes.sh`, and `README.md` / `AGENTS.md`.
- Do not add speculative compatibility shims or dead fallback paths unless explicitly requested.
- Keep error responses deliberate and consistent across `400`, `401`, `404`, `405`, `409`, `415`, `422`, `429`, and `500`.
