---
description: Code organization, module boundaries, and file structure for axum-example
trigger: glob
globs: src/**, tests/**, build.rs, *.sh
paths:
  - "src/**"
  - "tests/**"
  - "build.rs"
  - "*.sh"
alwaysApply: false
---

# Code organization

These rules apply to the first-party Rust sources and shell scripts in axum-example.

## Project and module boundaries

- The crate has a library target (`src/lib.rs`) and a thin binary (`src/main.rs`).
  `main.rs` owns CLI parsing, logging bootstrap, config loading, process startup, and graceful shutdown.
  Everything else lives in the library so the integration tests in `tests/` can import it.
- Each module owns one concern, as listed in the application structure section of `AGENTS.md`.
  Put OpenAPI-visible request and response types in `schemas.rs`,
  internal domain and runtime types in `types.rs`, error types in `errors.rs`, and shared helpers in `utils.rs`.
- `router.rs` wires routes, middleware, docs, MCP, and fallback behavior.
  Route handlers live in `src/routing/`, public routes in `routes.rs` and API-key protected routes in `admin.rs`.
- MCP tools in `src/mcp/` dispatch internal requests through `build_router`
  instead of calling handler logic directly, so they share validation, rate limits, and metrics.
- `build.rs` exports build metadata as `env!` constants that `version.rs` reads.

## Rust declaration order and modules

Keep `use` imports at the top of each file or module, never inside functions.
Place platform- or config-gated imports at file scope behind the same `#[cfg]` gate as the code that uses them.
Order items within a Rust file or module as follows:

1. Module-level constants and statics.
2. Structs (public before private).
3. Enums (public before private).
4. Trait implementations and inherent `impl` blocks, in the order their types are defined.
5. Public functions.
6. Private functions.
7. The `#[cfg(test)]` module.

Within an `impl` block, put constructors and factories first
(`new`, `default`, `from_*`, and builder-style `with_*` methods that return `Self`).
Order the remaining methods by visibility first, then by receiver:

1. Public instance methods.
2. Public associated functions (no `self` receiver).
3. Private instance methods.
4. Private associated functions.

Declaration sorting is subordinate to correctness and lifetime or initialization dependencies.

- Keep visibility as narrow as possible.
  A helper that only crosses into a sibling module of the same parent is `pub(super)`, not `pub`.
- Prefer small structs with descriptive named fields over tuples in struct fields, return types,
  parameters, and collections, unless the tuple is genuinely trivial or immediately obvious
  (such as a `(start, end)` range or a standard `(key, value)` pair).
- Use named constants instead of repeated or unexplained magic literals.
- Avoid shadowing variables in a way that hides meaning. Rename instead of suppressing the warning.

## Errors and lints

- Use `anyhow` only in `main`. Library code uses the typed `thiserror` errors in `src/errors.rs`.
- Route handlers return `Result<_, ApiError>`, which renders every failure as the shared `ErrorResponse` JSON body.
  Do not build ad hoc error tuples in handlers.
- Respect the lints in `Cargo.toml`: Clippy `pedantic` and `nursery` are denied,
  along with restriction lints such as `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`,
  `arithmetic_side_effects`, and `string_slice`.
  Use checked or saturating arithmetic, such as `utils::increment_saturating` for atomic counters.
- `clippy.toml` relaxes `unwrap`, `expect`, `panic`, and indexing in `#[cfg(test)]` code.
  Integration test files in `tests/` opt out with a file-level `#![allow(..., reason = "...")]`.
- Give every `#[allow]` or `#[expect]` a `reason = "..."` and prefer `#[expect]` for intentional exceptions.
- Use `clap` derive macros, and give every CLI argument both a short and a long option.

## Tests

- Keep unit tests next to the code they exercise,
  and route-level integration tests in `tests/` through the shared `tests/helpers` harness,
  which drives the router in-process without a TCP listener.
- Give every new route an integration test and register it in `ApiDoc` so the OpenAPI spec test covers it.
- Never nest modules inside test modules.
  Every test module is a separate root-level `#[cfg(test)]` module, and none is wrapped in a parent `mod tests`.

## File size and cohesion

- Keep substantial reusable types in cohesive files within their owning module.
  Small related helper types and enums may remain together without mechanically demanding one type per file.
- Around 1000 lines of non-test code is a signal to inspect whether a file mixes separate concerns,
  not a hard limit or permission for arbitrary splits or tiny single-helper files.
  When splitting, split along the concerns the file has grown into, and give each new file its own module docs.
- Avoid very small files. Fold tiny helpers into the closest topic file in the same module.

## Shell scripts

- Keep scripts in separate files rather than embedding them in configuration files,
  so they can be syntax-highlighted, formatted with `shfmt`, and linted with `shellcheck -x`.
- Source `common.sh` for logging helpers, `print_usage_and_exit`, and `REPO_ROOT`.
  Use `BASH_PLATFORM` (`mac`, `windows`, or `linux`) from `common.sh` for platform checks
  unless there is a clear reason for something else.
- Never define a `main` function in a shell script.
  Parse command-line arguments at the top level, preferably in a dedicated `parse_args` function,
  before running the script's work.
- Give every option defined by a shell script both a short and a long form, and list both in its `USAGE` text.
  Use `-h` / `--help` for help and `-d` / `--dryrun` for dry runs.
- Always pass `--locked` to `cargo install`, including in setup instructions and error messages.
