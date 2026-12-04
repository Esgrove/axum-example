---
description: Canonical item ordering within Rust source files and impl blocks in axum-example
globs:
  - "src/**/*.rs"
  - "tests/**/*.rs"
  - "build.rs"
---

# Code organization

Organize Rust source files in this order:

1. Structs (public before private)
2. Enums (public before private)
3. Trait implementations and inherent `impl` blocks (in the order their types are defined)
4. Public functions
5. Private functions
6. Unit-test module (`#[cfg(test)] mod tests`)

Within inherent `impl` blocks:

1. Constructors and factory associated functions first
   (`new`, `default`, `from_*`, and builder-style `with_*` methods returning `Self`).
2. Public instance methods (`&self`, `&mut self`, `self`).
3. Public associated functions (no `self`).
4. Private instance methods.
5. Private associated functions.

Visibility takes precedence over receiver kind after constructors.
Do not place a private instance method before a public associated function.
Keep `src/lib.rs` narrow: private implementation modules with explicit `pub use` re-exports for the library contract.

## Shell scripts

- Keep non-trivial scripts in separate files so `shfmt` and `shellcheck` cover them.
- Source `common.sh` for shared helpers and `REPO_ROOT`.
- Never define a `main` function in a shell script.
  Encapsulate executable logic in descriptively named functions (such as `parse_args` and action functions)
  and invoke them at the bottom of the script.
- Give every option defined by a shell script both a short and a long form and list both in help text.
- Always pass `--locked` to `cargo install`, including in setup instructions and error messages.
- Place the shebang (`#!/usr/bin/env bash`) and `set -euo pipefail` first,
  followed by one empty line, then a short `#` documentation comment explaining what the script does,
  followed by one empty line before anything else.
  Put a brief `#` doc comment directly above every function.
