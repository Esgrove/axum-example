---
name: plan-workflow
description: Create or adjust implementation plans following axum-example scope, commit, testing, coding guideline, and verification standards. Use whenever Plan Mode is active or when creating, updating, or refining an implementation plan.
argument-hint: "[goal or plan to adjust]"
---

# Plan implementation work

Apply these standards whenever Plan Mode is active, when authoring a new implementation plan,
or when adjusting an existing plan.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as the goal, scope, or plan to adjust.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.

## Creating or adjusting a plan

- When creating a new plan, structure every task, test, commit, and verification step around the rules below.
- When adjusting an existing plan, preserve the requested scope and technical direction
  while adding any missing scope, commit, regression test, coding guideline, or verification steps.
- Keep plans proportional to the task complexity without omitting the required testing, commit, or verification steps.

## Scope

- Plan for the full scope the user asked for.
  Do not infer a narrower scope from the open file, the current directory, or the most recent discussion.
- When adding or changing an HTTP route, plan its `ApiDoc` registration, its integration test in `tests/`,
  and whether a matching MCP tool in `src/mcp/` should follow.
- When adding configuration, plan the `Config::from_env()` parsing, its `ConfigError` cases,
  and the env var documentation in `README.md` and `AGENTS.md`.
- Read `AGENTS.md` before planning changes.

## Task and commit structure

- Structure each subitem or task as one or more logical, self-contained commits.
- Follow `.agents/rules/commit-messages.md` and `.agents/commands/commit.md` for commit splitting and message format.
- Use the area prefix when appropriate, such as `mcp:`, `routes:`, `telemetry:`, `docker:`, `ci:`, or `docs:`,
  and never use `feat:` or `chore:`.
- Include a concise commit body explaining what changed and why.
- Stage with explicit paths, and do not amend existing commits or push changes unless explicitly asked.

## Bugfix and shortcoming tests

- Whenever a task fixes an identified bug, issue, or shortcoming,
  plan test cases that reproduce the issue before implementing the fix.
- Confirm those tests fail against the existing behavior,
  then verify they pass after the fix to demonstrate the resolution and prevent future regressions.
- Follow the testing conventions in `AGENTS.md` and `.agents/rules/code-organization.md`:
  unit tests inline next to the code, and route-level tests in `tests/` through the `tests/helpers` harness.
- Do not plan widened limits or relaxed assertions to make divergent results pass.

## Per-task lightweight verification

- Require lightweight, targeted checks and tests for each task and commit
  rather than deferring all validation to the end.
- Prefer fast scoped checks, such as `cargo test --test <file>`, `cargo test <module>::`,
  and `cargo clippy --all-targets -- -Dwarnings`.
- Require running the repository pre-commit hooks (`prek`, configured in `.pre-commit-config.yaml`) for each commit.

## Coding guidelines

Plan for the repository's organization, style, and documentation conventions from the start
rather than deferring cleanup to the end:

- **Structure and boundaries**: keep `main.rs` to startup and configuration, put everything else in the library,
  use the module that owns each concern, keep visibility narrow, and follow the Rust item order
  (constants, structs, enums, impls in type order with constructors first, then public and private functions).
- **Style and APIs**: strict Clippy lints with no `unwrap`, `expect`, `panic!`, indexing, or unchecked arithmetic,
  typed errors with `thiserror`, handlers returning `Result<_, ApiError>`,
  and `clap` derive options with both short and long forms.
- **Docs, comments, and config**: module docs, public item docstrings with `# Errors` sections,
  current-state comments, semantic line breaks,
  and `README.md` updates when routes, env vars, or CLI options change.
- **Guideline check for larger edits**: when a task adds modules, changes public APIs, or refactors existing code,
  include a lightweight guideline pass over the changed files matching `.agents/commands/guidelines-review.md`,
  using `AGENTS.md`, `.agents/rules/code-organization.md`, and `.agents/rules/comments.md` as authority.

## Final full verification

- Always include a final task after all implementation items are complete to run the full applicable checks,
  tests, builds, and lints, following `.agents/commands/all-checks.md`.
- Require fixing any findings, warnings, formatting issues, or test failures surfaced by the full run before finishing.

## Plan checklist

Before presenting or updating a plan, verify that it covers:

- [ ] The full requested scope, with route, OpenAPI, MCP, and config documentation follow-ups where relevant
- [ ] Each subitem or task maps to one or more logical commits with area prefixes and a concise commit body
- [ ] Every bugfix or shortcoming task writes reproducing tests first, then verifies the fix and prevents regression
- [ ] Each task includes targeted lightweight checks, tests, and pre-commit hooks
- [ ] Implementation tasks explicitly adhere to repository coding and documentation guidelines
- [ ] A final task runs the full applicable checks, tests, builds, and lints and fixes any findings or errors
