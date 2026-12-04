---
name: audit-docs
description: Audits axum-example documentation against source, tests, scripts, Dockerfile, and workflows without editing. Use after contract changes or to check for documentation drift.
---

# Audit documentation

Perform a read-only audit of `README.md`, `AGENTS.md`, `fuzz/README.md`, `docs/openapi/*.md`, and `.agents/` against:
- `src/router.rs`, `src/routing/`, `src/openapi.rs`, `src/classification.rs` (routes, methods, status codes, docs UIs)
- `src/config.rs`, `src/types.rs`, `src/status.rs`, `src/main.rs` (CLI flags, env vars, defaults)
- `src/mcp/` (tool names, annotations, resources)
- `Cargo.toml`, `Dockerfile`, `.dockerignore`, `build.rs`, `*.sh`, `.github/workflows/*.yml`, `.pre-commit-config.yaml`

Report any drift (missing flags, stale paths, outdated commands, broken symlinks, or references to removed crates/features)
with exact file paths and concrete fixes.
