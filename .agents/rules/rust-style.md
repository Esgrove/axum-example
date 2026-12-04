---
description: Rust style, error handling, strict Clippy lints, and safety rules for axum-example
globs:
  - "src/**/*.rs"
  - "tests/**/*.rs"
  - "fuzz/**/*.rs"
  - "build.rs"
  - "Cargo.toml"
---

# Rust style

- Target Rust 2024 edition and keep `Cargo.toml` `rust-version` aligned with `Dockerfile`.
- Follow the strict `pedantic`, `nursery`, and panic-avoidance lints in `Cargo.toml`.
  Do not weaken lint settings to push a patch through.
- `unsafe_code = "forbid"` applies everywhere, including tests, fuzz harnesses, and `build.rs`.
- Do not use `unwrap()`, `expect()`, `panic!`, `todo!`, `unimplemented!`, or `unreachable!` in production code.
  Propagate errors with context.
  Tests may use the narrow `clippy.toml` allowances with clear expectation messages.
- Use `anyhow` for binary startup/process error propagation in `src/main.rs` and `src/utils.rs`.
  Use typed `thiserror` errors (`ConfigError`, `ApiError`, `ItemError`) in library code.
- Route handlers return `Result<_, ApiError>` so every error renders through `ErrorResponse`.
- Use checked or saturating arithmetic (`saturating_add`, `saturating_sub`, `checked_add`).
  Use `utils::increment_saturating` and `utils::decrement_saturating` for atomic counters.
- Prefer `#[expect(..., reason = "...")]` over `#[allow(..., reason = "...")]` so stale suppressions fail compilation.
- Keep all `use` imports at the top of each file. Never import inside functions.
- Use `clap` derives for CLI arguments, `strum` derives for enum parsing/display, `serde` derives for JSON contracts,
  and `utoipa::ToSchema` for OpenAPI-visible types.
- Use descriptive full names rather than cryptic abbreviations.
- Do not expose secrets or raw untrusted configuration values in errors, responses, logs, or metrics.
