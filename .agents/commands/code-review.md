---
name: code-review
description: Review axum-example correctness, safety, architecture, and tests.
argument-hint: "[changes|base=<ref>] [path] [focus]"
---

# Review the project

Perform an evidence-based code review.
Do not modify code unless the user explicitly requests fixes.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as review target and focus.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.

## Select target

Default to reviewing the current first-party code across the whole crate, not just the latest diff.
Do not infer a narrower scope from an open file, current directory, or recent conversation about one area.
Read callers, consumers, and tests as needed to establish behavior.
Exclude build outputs in `target/` from routine review.
Review `Cargo.toml`, `build.rs`, the `Dockerfile`, and the CI workflow when relevant.

An explicit file or directory narrows the review.
`changes` selects staged, unstaged, and non-ignored untracked changes relative to `HEAD`.
`base=<ref>` selects branch changes from the merge base of that ref and `HEAD`, plus local changes.
Resolve the named ref without changing branches or fetching unless permitted.
If an explicitly requested ref is missing, ask rather than guessing a different comparison.
For either diff mode, read the full affected functions and callers and report issues introduced by the selected changes.
A clean diff is an empty change review, not permission to silently switch to a whole-project audit.
Do not interpolate arbitrary command arguments into shell commands.

## Load project guidance

1. Read `AGENTS.md` and `README.md`, and record `git status --short`.
2. Read the applicable `.agents/rules/` files (`code-organization.md`, `comments.md`).
3. When a skill exists for a framework or domain in the selected code, load it before judging that code.

Use repository instructions as the authority, not personal style preferences.
A focused style-and-organization cleanup belongs in `.agents/commands/guidelines-review.md`.
Do not invoke specialized Bugbot or security-review agents unless the user explicitly requests that kind of review.

## Review workflow

1. State the interpreted target and any requested focus before investigating.
   Map the modules and their tests so a default whole-project review does not become a diff-only review.
2. Inspect implementation, call sites, ownership, invariants, error paths, and the tests that establish the contract.
   Prioritize risky boundaries over mechanically reading repetitive code.
3. Where useful, split independent modules among read-only reviewers with explicit scope and shared contracts.
   Reconcile findings centrally.
   Do not duplicate reports or let reviewers edit the working tree.
4. Validate each candidate finding against the actual API, runtime behavior, and existing tests.
   Look for a concrete triggering request or sequence, then trace it to an observable failure.
   Run a focused existing test or a safe scratch reproduction where practical.
   Distinguish confirmed defects from hypotheses.
   Drop speculative findings instead of padding the report.
5. Run only checks needed to substantiate findings, using non-autofixing modes and the in-process test harness.
   Read `.agents/commands/all-checks.md` for verification commands, but do not run the complete suite by default.
   Missing tools must be reported as limits, not converted into code defects.

### Project-specific checklist

- **Routing and HTTP contracts**: status codes, `ApiError` rendering into the shared `ErrorResponse` body,
  extractor rejections, fallback behavior, request timeouts, and OpenAPI registration in `ApiDoc`.
- **Authentication and secrets**: API-key checks on every admin route, consistent rejection of missing or wrong keys,
  and `/status` reporting env var names but never values.
  Docs UIs stay hidden in `production`.
- **Configuration**: `Config::from_env()` rejecting invalid values with `ConfigError` instead of silently defaulting,
  and env var names matching `README.md` and `AGENTS.md`.
- **Rate limiting and concurrency**: sliding-window math, per-client keying, exempt paths, header values,
  `DashMap` contention, shared state in `AppState`, and graceful shutdown.
- **Telemetry**: request IDs, the `InProgressGuard` drop guard on cancelled requests, counter and gauge correctness,
  Prometheus output, and OTLP export staying disabled without an endpoint.
- **MCP server**: tools dispatching through `build_router` with `oneshot`
  so they share validation, rate limits, and metrics with HTTP traffic, path validation in `mcp/helpers.rs`,
  and parity between HTTP routes and MCP tools.
- **Errors and panics**: no `unwrap`, `expect`, indexing, unchecked arithmetic, or `panic!` in production code,
  and no ignored `Result` values.
- **Tests**: integration coverage for every route through `tests/helpers`, test isolation,
  and env var handling in tests.
- **Architecture and guideline violations**:
  report violations when they create a concrete maintenance, safety, or dependency problem.
  Keep cosmetic preferences and broad speculative refactors out of the defect list.

## Report

Put actionable findings first, ordered by severity.
For each finding, give a concise title, repository-relative file and precise line range,
the triggering conditions, the observable consequence, and the evidence or reproduction.
Use priorities consistently: P0 for a release-blocking critical failure, P1 for a high-impact defect,
P2 for a normal defect, and P3 for a low-impact actionable issue.
Do not assign a high priority without explaining the impact and reach.

Then summarize the areas inspected, checks actually run, and remaining coverage gaps or open questions.
If there are no confirmed findings, say so explicitly and still state the review limits.
Do not imply the crate is bug-free, every platform was tested, or the whole crate was reviewed
when only a subset was inspected.
Verify that the review left existing work unchanged.
