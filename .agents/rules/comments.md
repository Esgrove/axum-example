---
description: Commenting and documentation conventions for axum-example sources, scripts, and docs
trigger: glob
globs: src/**, tests/**, build.rs, *.sh, *.md, Cargo.toml, Dockerfile, .github/**
paths:
  - "src/**"
  - "tests/**"
  - "build.rs"
  - "*.sh"
  - "*.md"
  - "Cargo.toml"
  - "Dockerfile"
  - ".github/**"
alwaysApply: false
---

# Commenting conventions

## Comment formatting

Comments in code and files that a change touches, and the documentation related to them, may be reformatted.
Leave comments in files the change does not touch as they are, unless asked to reformat them.

Use [Semantic Line Breaks](https://sembr.org/) in Markdown, comments, and doc comments.
Start a new line at sentence boundaries or natural clause boundaries.
Target about 120 characters per line, but prefer a clean sentence break over a strict width.
Do not wrap prose by splitting a sentence at an arbitrary point in the middle.

- Avoid dashes and semicolons in prose. Use commas and periods to separate ideas.
- Quote literal user input values, for example "y", "yes", "n", and "no".
- Avoid trailing end-of-line comments. Put a comment on its own line above the code.
- Avoid banner comments. Use a doc comment or a focused module to explain a group of related items.
- `rustfmt` does not wrap comments, so keep comment lines within the 120-column `max_width` by hand.

## Comments describe the current state, not change history

Comments, including doc, block, and line comments and those in YAML, TOML, Dockerfile, and shell scripts,
must document what the code currently does and why.
Do not narrate the change that introduced the code,
the previous state of the PR, or what something "used to" do.

Avoid phrases like:

- "Before this PR / change / refactor..."
- "Previously..." / "Formerly..." / "Earlier..."
- "Used to..." / "No longer..." / "Now both/have/holds..."
- "As of the X split / migration / refactor..."
- "This PR / commit / branch..."

A reader of the merged file should be able to understand the comment
without any knowledge of the diff that produced it.

## Item documentation

- Start every Rust source file with `//!` module-level documentation describing its concern and main contents.
- Document every public item and every struct, including non-obvious behavior, invariants, and side effects.
  `missing_docs` warns on undocumented public items.
  Give functions a docstring unless the name and signature say everything.
- Add an `# Errors` section to every fallible public function, and `# Panics` where a public function can panic.
- Put documentation on the definition, not on a re-export.
- Give OpenAPI-visible types and handlers doc comments that read well in the generated API docs.

## Struct field and enum variant docstrings

- When one or more fields of a struct have a doc comment, give every field one.
  This applies to configuration, schema, and response structs in particular.
- Document either every variant in an enum or none of them, rather than documenting just one value.
  For private enums with self-explanatory variant names, prefer no individual docstrings
  and put shared context in the enum's top-level docstring instead.

## Script headers and shell function doc comments

Start every shell script with a short top-level `#` comment near the top explaining what it does.

Put a brief doc comment immediately above every shell function.
Explain its purpose and any non-obvious inputs or side effects.
