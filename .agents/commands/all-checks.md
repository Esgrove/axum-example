---
name: all-checks
description: Run the complete applicable axum-example verification suite, fix issues, and report remaining coverage gaps.
argument-hint: "[check-only] [coverage] [docker] [routes] [additional instructions]"
---

# Run all checks

Run the project's checks, not just a plan or a list of commands.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as the requested mode, tiers, and constraints.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.
Default to the whole crate, fixing issues found by the checks and rerunning affected validation.
`check-only` runs non-autofixing checks and reports issues
without editing tracked source, configuration, lockfiles, or test expectations.
Do not use autofixing commands in check-only mode.
State the selected opt-in tiers and mode before starting.

## Preparation

Optional tier flags:

- `coverage`: line coverage with `cargo llvm-cov`.
- `docker`: build the runtime image with `./docker-build.sh`.
- `routes`: smoke-test a locally running server with `./test-routes.sh`.

Read `AGENTS.md`, `README.md`, `.github/workflows/rust.yml`, the shell scripts,
and `.pre-commit-config.yaml` before running commands.
The current scripts and workflow are authoritative if this checklist becomes stale.

1. Record `git status --short`, the host OS and architecture, and the available toolchain versions
   (`rustc`, `cargo`, `cargo-llvm-cov`, `docker`, `prek`).
   Preserve existing work.
   Do not stage, commit, or run destructive Git commands.
   Do not clean build directories unless a check requires it.
   Do not silently install global tools, modify a local `.env` or shell configuration, or alter toolchain defaults.
2. Make a checklist of every applicable step below.
   Run independent checks separately so one failure does not hide later checks.
   Do not run competing Cargo builds in the same workspace concurrently.
   Preserve exit codes when capturing logs (use `set -o pipefail` when piping).
3. Use the in-process test harness in `tests/helpers` and dedicated test targets only.
   Never point a check at a deployed service or reuse a real `API_KEY` or OTLP endpoint.
4. `update-crates.sh` upgrades dependencies, applies Clippy fixes, commits, pushes, and opens a pull request,
   so never run it as a check.
   Do not run `git-tag-version.sh` either.

## Formatting and shared tooling

Run from the repository root:

- **Rust formatting**: `cargo fmt --check` (or `cargo fmt` when fixing).
- **Shell scripts**: `shfmt -d *.sh` (check-only) or `shfmt -w *.sh` (fix), and `shellcheck -x *.sh`,
  using the `.editorconfig` settings.
  Report missing tools as blocked.
- Keep semantic line breaks in touched Markdown, and check `.agents/commands/` and `.agents/rules/` as well.
- Do not use autofixing pre-commit hooks in `check-only` mode.
  In fix mode, run `prek run --all-files` as a final check and review any hook edits before finishing.

## Rust

1. `cargo fmt --check`.
2. `cargo clippy --all-targets --locked -- -Dwarnings`.
3. `cargo build --all-targets --locked`.
4. `cargo test --locked --no-fail-fast`.
5. `cargo doc --no-deps --document-private-items` to catch broken intra-doc links.

New routes need an integration test in `tests/` and registration in `ApiDoc`, so the OpenAPI spec test covers them.
Report any route or MCP tool without test coverage as a gap.

## Docker (when requested)

Run `./docker-build.sh` to build the `axum-runtime` target, matching the CI `docker` job.
Report a missing or stopped Docker daemon as blocked.
Do not push images or start long-running containers unless asked.

## Route smoke test (when requested)

Start the server in the background with `cargo run --release` and wait for `/health` to respond.
Run `./test-routes.sh` from the repository root, where the `response.json` it writes is gitignored.
Stop the server afterwards and confirm that no process is left listening on the port.

## Coverage (when requested)

Run `cargo llvm-cov --all-targets` and, for a browsable report, `cargo llvm-cov --all-targets --html`.
Report the HTML path under `target/llvm-cov/html/` without opening a browser.
Report a missing `cargo-llvm-cov` as blocked.

## Completion and reporting

Wait for every started check and record its exit status.
Keep passing, failing, blocked, skipped, and diagnostic-only outcomes distinct,
including exact commands and working directories.
Report a check that could not run because of a missing tool, service, or platform as blocked, not passed.
Do not claim validation for another OS or architecture than the one actually checked.

Unless `check-only` was requested, diagnose and fix issues found by the checks with minimal scoped changes.
Use applicable formatters where appropriate, and inspect every autofix carefully.
Rerun failed checks and validation affected by the changes until they pass or a concrete blocker remains.
In `check-only` mode, report findings and suggested fixes without applying them.
Never weaken tests, lints, tolerances, expectations, or security checks to obtain a pass.

Finish with a concise summary of failures first, diagnostic and coverage artifact paths,
validation gaps, the host OS and architecture actually checked,
any generated artifacts that were regenerated or replaced,
and a final `git status --short` comparison identifying any unexpected modifications.
