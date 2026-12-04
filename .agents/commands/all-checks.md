---
name: all-checks
description: Run the complete axum-example verification suite across Rust, fuzz, mutants, shell, and CI.
---

# Run all checks

Run the full verification suite for `axum-example`.
Optional arguments: `check-only`, `coverage`, `fuzz`, `mutants`, `docker`.

## Required checks

1. Rust formatting (main crate and standalone fuzz workspace):
   - In `check-only` mode:
     - `cargo fmt --check`
     - `cargo fmt --manifest-path fuzz/Cargo.toml --check`
   - Otherwise:
     - `cargo fmt`
     - `cargo fmt --manifest-path fuzz/Cargo.toml`
2. Standalone fuzz workspace compilation under stable Rust:
   - `cargo check --locked --manifest-path fuzz/Cargo.toml --bins`
3. Strict Clippy across default and all features:
   - `cargo clippy --locked --all-targets -- -Dwarnings`
   - `cargo clippy --locked --all-targets --all-features -- -Dwarnings`
4. Full unit, integration, and doc tests across default and all features:
   - `cargo test --locked`
   - `cargo test --locked --all-features`
   - `PROPTEST_CASES=1000 cargo test --locked --lib`
5. Shell formatting and linting:
   - `shfmt -d -i 4 -ci -sr common.sh docker-build.sh docker-run.sh fuzz.sh mutants.sh test-routes.sh update-crates.sh`
   - `shellcheck -x common.sh docker-build.sh docker-run.sh fuzz.sh mutants.sh test-routes.sh update-crates.sh`
6. GitHub Actions workflow validation:
   - `actionlint` (if installed; report if unavailable)
7. Pre-commit hooks (non-autofixing in `check-only` mode):
   - `prek run -a` (when not `check-only`)

## Optional modes

- `coverage`: run `cargo llvm-cov --locked --all-targets` (report if `cargo-llvm-cov` is unavailable).
- `fuzz`: run `./fuzz.sh --fuzz-time 15` (or `--require` if explicitly requested).
- `mutants`: run `./mutants.sh --list` and `./mutants.sh --in-diff main` (report if `cargo-mutants` / `cargo-nextest` are unavailable).
- `docker`: build with `./docker-build.sh` and smoke-test the container with `./test-routes.sh --silent`.

Fix any issues found when not in `check-only` mode, then re-run affected checks until green.
Report any unavailable optional tools explicitly rather than silently skipping or installing them.
