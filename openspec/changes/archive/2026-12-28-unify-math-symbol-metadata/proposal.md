# Proposal

## Why

Symbol inventories, big-operator sets, extensible-arrow sets, accent/embellishment classifications, LaTeX aliases, and AST structural predicates are duplicated across 6 to 10 files spanning `crates/eqntide`, `crates/eqntide-editor`, and `apps/desktop`. These parallel tables have already drifted (for example, `⨆`/`⨄` omitted from MTEF big-op detection, `↤`/`⟼`/`⟻` omitted from OMML arrow detection, `limsup`/`liminf` omitted from `mathml_to_latex` large-operator checks, and `eqntide-editor` re-implementing private renderer layout heuristics), turning every new math symbol or syntax feature into multi-file shotgun surgery.

## What Changes

- Consolidate canonical symbol, big-operator, extensible-arrow, accent/bar/brace, named-function, styled-letter, and LaTeX-alias metadata inside `crates/eqntide` (`symbols/` and `catalog/`) so `latex/`, `omml/`, `mtef/`, `mathml_to_latex/`, and `render/` consume one shared source of truth instead of hand-copied match tables.
- Fix existing cross-backend membership drift for big operators (`∱`, `⨃`..`⨆`, `limsup`/`liminf`) and extensible arrows (`↤`, `⟼`, `⟻`, and duplicate arrow entries in MTEF).
- Expose a narrow, stable AST/symbol classification surface on `eqntide` so `eqntide-editor` deletes its copy-pasted layout predicates (`is_eval_bar_base`, `labeled_arrow_op_index`, `mo_arrow_kind`, `is_decorative_under_over_child`, `is_big_op_glyph`, `is_delimiter_text`) and avoids unnecessary `.to_math_node()` subtree clones for single-node checks.
- Share LaTeX delimiter, command-arity, and specialized-alphabet metadata from `eqntide` with `apps/desktop/src/commands/validation.rs` and `apps/desktop/src/commands.rs` so desktop validation no longer maintains an independent LaTeX grammar copy.

## Capabilities

### New Capabilities
<!-- None; this change tightens parity within existing language and rendering capabilities. -->

### Modified Capabilities
- `latex-command-standardization`: Enforce unified big-operator, limit-function, LaTeX-alias, and specialized-alphabet metadata parity across parsing, serialization, OMML, MTEF, and desktop authoring validation.
- `mathml-render-and-arrow-parity`: Enforce one canonical extensible-arrow and big-operator classification across OMML, MTEF, layout rendering, and editor caret-stop navigation so supported arrows and operators do not drift between backends.

## Impact

- Affects `crates/eqntide/src/{symbols,catalog,latex,omml,mtef,mathml_to_latex,render,notation}*`, `crates/eqntide-editor/src/{node,stops,editing,deletion}.rs`, and `apps/desktop/src/commands{,/validation}.rs`.
- Foundation for Wave 2 refactors and upcoming syntax features (`\text{...}` round-trip fixes and `{,}` ordinary punctuation).
- Preserves `#![forbid(unsafe_code)]`, existing workspace dependency graph, and zero new external dependencies.
