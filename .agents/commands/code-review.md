---
name: code-review
description: Evidence-based read-only review of current code or selected changes in axum-example.
---

# Code review

Perform a read-only, evidence-based review of the requested scope (working tree, staged diff, branch diff, or named files).
Do not edit files during this command.

Check against:
- Correctness, error handling, edge cases, and concurrency/async safety (`.agents/rules/async-and-state.md`).
- Strict Rust style and panic/unsafe avoidance (`.agents/rules/rust-style.md`).
- File and `impl` block organization (`.agents/rules/code-organization.md`).
- Named constants and clear documentation (`.agents/rules/no-magic-numbers.md`, `.agents/rules/comments.md`).
- Contract consistency across HTTP routes, OpenAPI, MCP tools/resources, metrics/classification, CLI, and docs (`.agents/rules/breaking-changes.md`).

Report findings grouped by severity (`blocker`, `major`, `minor`, `nit`) with exact file paths, line ranges, and concrete remediation steps.
