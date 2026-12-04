---
description: Named constants instead of unexplained magic numbers across Rust and shell code
globs:
  - "src/**/*.rs"
  - "tests/**/*.rs"
  - "*.sh"
---

# Named constants

- Give domain limits, timeouts, durations, HTTP status boundaries, buffer sizes, and conversion factors descriptive named constants
  (for example `MAX_CLIENT_BUCKETS`, `MAX_REQUEST_ID_LEN`, `SHUTDOWN_DRAIN_TIMEOUT`, `MILLISECONDS_PER_SECOND`).
- Document the unit and intent of each constant in a short doc comment.
- Do not repeat raw literals across multiple call sites when they represent the same operational limit or default.
- Trivial values (`0`, `1`, empty slices, obvious test fixtures) do not need artificial constants.
