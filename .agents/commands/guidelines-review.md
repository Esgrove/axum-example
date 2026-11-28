---
name: guidelines-review
description: Apply a lightweight, behavior-preserving cleanup against the project's existing organization and style rules.
argument-hint: "[changes|path] [check-only]"
---

# Review and apply project guidelines

Check the selected code against the repository's existing guidelines and make small, justified cleanup edits.
This is lighter than a full correctness review or an all-checks run.
Arguments: $ARGUMENTS
Treat arguments or instructions appended to this command as file selection and mode.
If the arguments line still shows a literal `$ARGUMENTS` placeholder, use the text the user wrote after the command.
Default to the whole repository, applying safe fixes.
`check-only` reports without editing.

## Scope

Default to all first-party code and configuration in the repository.
An explicit file or directory narrows that scope.
`changes` limits cleanup to staged, unstaged, and non-ignored untracked changes relative to `HEAD`,
plus nearby declarations that must move together for a coherent cleanup.
Do not infer `changes` from a dirty working tree.
Without a file selection, inspect the crate as a whole.
A clean `changes` selection is a no-op, not permission for a repository-wide sweep.
Exclude build outputs in `target/`.

## Preparation

Read `AGENTS.md`, `README.md`, `.agents/rules/code-organization.md`, and `.agents/rules/comments.md`.
Record `git status --short` before edits.
State the selected scope and whether fixes or `check-only` mode are selected.
Use written rules and existing module boundaries as authority.
Do not invent new conventions or edit rules to fit code.
Preserve unrelated work.
Do not stage, commit, clean build directories, or run destructive Git commands.

## Lightweight checklist

### Organization and boundaries

- Keep `src/main.rs` limited to CLI parsing, logging bootstrap, config loading, startup, and graceful shutdown.
  Everything else belongs in the library so the integration tests can import it.
- Put code in the module that owns its concern, as listed in `AGENTS.md`:
  OpenAPI-visible types in `schemas.rs`, internal types in `types.rs`, errors in `errors.rs`,
  and shared helpers in `utils.rs`.
- Keep substantial reusable types in cohesive files without mechanically demanding one type per file.
  Around 1000 lines of non-test code is a signal to inspect concerns,
  not permission for arbitrary splits or tiny new files.
  Defer large module moves or API redesigns and report them with a concrete reason.
- Follow the item ordering in `.agents/rules/code-organization.md`.
  Declaration sorting is subordinate to correctness and lifetime or initialization dependencies.
- Keep imports at file or module scope, keep visibility narrow, and keep test modules at the root level, never nested.
- Keep shell scripts in separate files, sourcing `common.sh`, with arguments parsed at the top level (no `main` function),
  both short and long option forms listed in the `USAGE` text, `-d`/`--dryrun` for dry runs,
  and a brief doc comment immediately above every shell function.

### Style, naming, and documentation

- Follow the workspace lints in `Cargo.toml` and `clippy.toml`: no `unwrap`, `expect`, `panic!`, indexing,
  or unchecked arithmetic in production code.
  Give every `#[allow]` or `#[expect]` a `reason = "..."` and prefer `#[expect]`.
- Handlers return `Result<_, ApiError>`, and library code uses the typed `thiserror` errors in `src/errors.rs`.
  `anyhow` stays in `main`.
- Prefer `strum` derives over hand-written `FromStr` and `Display`, `serde` derives for request and response types,
  and `utoipa::ToSchema` for OpenAPI-visible types.
- Use descriptive full names instead of abbreviations or single-character variables, and avoid banner comments.
- Check module docs, public item docstrings and `# Errors` sections,
  consistent struct-field and enum-variant docstrings,
  script header comments, shell function doc comments,
  and comments describing current behavior rather than change history.
- Use semantic line breaks in Markdown, comments, and doc comments, with no trailing code comments.
  Reformat comments only in code touched by the cleanup and directly related documentation.
- Check that every `cargo install` invocation in scripts and documentation passes `--locked`.
- Keep dependency versions in `Cargo.toml`, not duplicated in prose.
- Keep literal user-facing text, CLI flags, env var names, routes, JSON shapes,
  and the OpenAPI spec unchanged in a style-only cleanup.

## Apply safe fixes

Prefer a small coherent batch of mechanical or clearly behavior-preserving edits.
For a broad scope, inventory every module first, then work through bounded batches.
Do not stop after the first file and claim the whole repository was checked.
If the full cleanup cannot reasonably fit one pass, report inspected areas and deferred batches explicitly.

Preserve all observable behavior, response formats, status codes, public APIs,
concurrency and shutdown behavior, and security checks.
Do not widen tolerances or weaken test assertions during a cosmetic cleanup.

Review every formatter or lint autofix carefully.
In `check-only` mode, do not run autofixing commands.
If a correctness bug, security defect, or risky refactor is discovered,
report it separately instead of silently expanding the task.

## Proportionate verification

After edits, required project validation still applies.
A lightweight review is not an exemption from it.

- **Rust edits**: `cargo fmt --check` (or `cargo fmt`), `cargo clippy --all-targets -- -Dwarnings`,
  and `cargo test`.
- **Shell edits**: `shfmt -d <paths>` (or `shfmt -w <paths>`) and `shellcheck -x <paths>`.
- Escalate to the deeper checks in `.agents/commands/all-checks.md` if a change affects public APIs,
  routes, concurrency, or security (such a change is no longer merely cosmetic).

Do not launch the full expensive suite by default for cosmetic changes.
Never modify user data, `.env` files, or personal devices.
Report unavailable tools, tests not run, and platform limits honestly.

## Completion

Review the final diff for accidental behavior changes and unrelated formatting churn.
Summarize the scope actually inspected, guideline categories corrected, checks run,
and concrete remaining violations or risky changes deferred for a full review.
In `check-only` mode, provide concise file-and-line findings tied to the written rule.
Do not claim a full correctness or security audit from this lighter pass.
