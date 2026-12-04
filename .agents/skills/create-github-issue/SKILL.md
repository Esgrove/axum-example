---
name: create-github-issue
description: Creates concise GitHub issues for axum-example with concrete outcomes and accurate repository metadata. Use when asked to file an issue, ticket, or sub-task.
---

# Create GitHub issue

When asked to create a GitHub issue for `axum-example`:

1. Inspect the relevant source files, tests, or workflows so the issue cites real paths, symbols, and behavior.
2. Draft a concise title (using `api:`, `ci:`, `build:`, or `docs:` where helpful) and body covering:
   - Problem or goal
   - Scope and affected files/contracts
   - Concrete acceptance criteria and verification commands
3. Only run `gh issue create` when explicitly asked to publish the issue.
