---
name: update-deps
description: Update axum-example Rust dependencies safely and adapt code to release notes.
---

# Update dependencies

Safely refresh Rust dependencies in `Cargo.toml` / `Cargo.lock` and `fuzz/Cargo.toml` / `fuzz/Cargo.lock`:

1. Do not run `update-crates.sh` unless the user explicitly asks for its branch/commit/PR side effects.
2. Inspect outdated crates and review release notes for breaking changes, MSRV bumps, or new lints.
3. Keep `Cargo.toml` `rust-version` and `Dockerfile` Rust builder version aligned if MSRV changes.
4. Update `Cargo.lock` and `fuzz/Cargo.lock` and adapt any affected code or tests.
5. Run `/all-checks` (including `--locked`, `--all-features`, and `fuzz/` bin checks) before finishing.
