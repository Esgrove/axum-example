---
name: commit
description: Split completed local work in axum-example into clean, logical local commits.
---

# Commit

Read `.agents/rules/pull-requests.md` first.

1. Inspect `git status` and `git diff` to group changes into logical, independently verifiable commits.
2. Use area prefixes (`api:`, `ci:`, `build:`, `docs:`). Never use `feat:`, `fix:`, `chore:`, or scoped prefixes.
3. Verify formatting, lints, and tests pass before committing.
4. Create local commits only. Never push or open a PR unless explicitly instructed.
