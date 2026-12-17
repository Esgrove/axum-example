---
trigger: model_decision
description: Commit prefixes, pull request scope, and publication boundaries for axum-example
---

# Pull requests and commits

- Use area prefixes on commit subjects:
  - `api:` for Rust service runtime, HTTP/MCP/telemetry/rate-limit behavior, and test changes.
  - `ci:` for GitHub Actions workflows, Dependabot, and `.pre-commit-config.yaml`.
  - `build:` for build scripts, Dockerfiles, `.dockerignore`, shell scripts, fuzz/mutants tooling, and repo maintenance.
  - `docs:` for documentation-only changes.
- Never use `feat:`, `fix:`, `chore:`, or scoped `type(scope):` prefixes.
- Documentation accompanying a code, CI, or build change keeps that change's primary prefix.
- Keep commits small, focused, and independently verifiable.
- Never commit, push, open pull requests, publish images, or run `update-crates.sh` unless explicitly requested.
