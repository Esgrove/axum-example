---
name: guidelines-review
description: Small behavior-preserving guideline cleanup pass for axum-example, with optional check-only mode.
---

# Guidelines review

Review recently modified or targeted files against `.agents/rules/`:
- `rust-style.md`
- `code-organization.md`
- `no-magic-numbers.md`
- `async-and-state.md`
- `comments.md`

In `check-only` mode, report guideline violations without modifying files.
Otherwise, apply small, behavior-preserving cleanups (doc comments, item ordering, named constants, semantic line breaks, lint expectations with reasons)
and re-verify with `cargo fmt`, `cargo clippy --locked --all-targets --all-features -- -Dwarnings`, and `cargo test --locked`.
