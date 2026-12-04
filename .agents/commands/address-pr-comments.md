---
name: address-pr-comments
description: Validate pull request feedback and make local fixes in axum-example without publishing unless requested.
---

# Address PR comments

Read `.agents/rules/pull-requests.md`.

1. Inspect each review comment against the actual code and tests.
2. Confirm whether the feedback is valid; explain any false positives with evidence.
3. Apply local fixes and add reproducing tests for valid findings.
4. Run `/all-checks` to verify all checks pass.
5. Do not push, reply, or resolve threads unless explicitly instructed (for example via a `publish` argument).
