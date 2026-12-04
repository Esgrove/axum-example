---
name: plan-workflow
description: Create or adjust implementation plans following axum-example scope, commit, testing, guideline, and verification standards.
---

# Plan workflow

When Plan Mode is active or when creating or adjusting an implementation plan for `axum-example`:

1. Read `AGENTS.md` and the relevant `.agents/rules/*.md` files for the planned changes.
2. Inspect the current codebase before proposing edits; cite real files, symbols, and contracts.
3. Structure the plan into logical, independently verifiable tasks with:
   - Clear commit boundaries using `api:`, `ci:`, `build:`, or `docs:` prefixes.
   - Test-first reproduction steps for bugfixes and behavioral changes.
   - Property-based (`proptest`), fuzz (`fuzz/`), or mutation (`mutants.sh`) coverage where parsers, state machines, or bounds change.
   - Coupled contract updates (OpenAPI, `docs/openapi/*.md`, `src/classification.rs`, MCP tools, `test-routes.sh`, `README.md`, `AGENTS.md`).
   - Per-task lightweight verification (`cargo fmt`, `cargo clippy --locked --all-targets`, `cargo test --locked`, `prek run`).
   - A final guideline review, documentation audit, and `/all-checks` verification step.
4. Never include mutating Git/publish actions (pushing, opening PRs, deploying) unless explicitly requested by the user.
