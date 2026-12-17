---
trigger: model_decision
description: Documentation and comment conventions for Rust, shell scripts, workflows, and Markdown
---

# Comments and documentation

- Every public Rust item (`struct`, `enum`, `fn`, `const`, `mod`) must have a doc comment (`missing_docs = "warn"`).
- Document every added or modified private helper, test helper, build-script function, and shell function
  with its purpose, non-trivial parameters, error conditions, and non-obvious side effects.
- In executable shell scripts, put the shebang (`#!/usr/bin/env bash`) and shell options (`set -euo pipefail`) first,
  followed by one empty line, then the top-level `#` documentation comment explaining what the script does,
  followed by one empty line before anything else.
  Put a brief `#` doc comment directly above every shell function.
- Document `# Errors` on fallible public functions (`missing_errors_doc = "warn"`).
- Prefer [Semantic Line Breaks](https://sembr.org/) in Markdown prose, doc comments, and explanatory comments:
  start new sentences on a new line unless everything fits comfortably on one line,
  and break at natural clause boundaries.
- Avoid decorative section banners or divider comments.
  Use a normal doc comment on the relevant item or split cohesive code into its own module.
- Keep comments focused on invariants and "why", not restating obvious syntax.
