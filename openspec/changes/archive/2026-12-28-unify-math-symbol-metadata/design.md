# Design

## Context

See `proposal.md` for motivation. Across `crates/eqntide`, `crates/eqntide-editor`, and `apps/desktop/src/commands/`, symbol inventories, big-operator checks, extensible-arrow sets, accent/bar/brace predicates, LaTeX aliases, styled Unicode math-letter tables, and layout-mirroring AST predicates are duplicated across 6–10 modules. Because `eqntide::render::layout` is `pub(crate)`, `eqntide-editor` re-implements layout classification rules locally, and `apps/desktop/src/commands/validation.rs` maintains its own 477-line LaTeX grammar scanner.

## Goals / Non-Goals

**Goals:**
- Make `crates/eqntide/src/symbols/` and `crates/eqntide/src/catalog/` the single authoritative data tables consumed by `latex/`, `omml/`, `mtef/`, `mathml_to_latex/`, and `render/`.
- Expose a small, stable classification module on `eqntide` so `eqntide-editor` and `apps/desktop` query engine rules instead of duplicating them.
- Eliminate the existing membership drift in big operators, extensible arrows, limit functions, and LaTeX aliases.
- Eliminate unnecessary full-subtree `.to_math_node()` clones in `eqntide-editor` for single-node classification checks.

**Non-Goals:**
- Changing the visual layout algorithm, MathML AST schema, or file formats (OMML/MTEF/DOCX).
- Splitting oversized engine files (`omml/decode.rs`, `ole.rs`, `docx/package.rs`, `latex/extensions/` scanners) — deferred to Wave 2 (`align-service-cli-and-bridge`).
- Refactoring desktop `App` state or completion UI — covered by `unify-desktop-completion` and `refactor-desktop-app-state-and-shell`.

## Decisions

### 1. Canonical symbol classification in `eqntide::symbols`
Expand `crates/eqntide/src/symbols/` with explicit, non-overlapping canonical helpers and tables:
- `operators`: unify `BIG_OPERATORS` and `INTEGRALS` (adding `∱`, `⨃`..`⨆`) behind `is_nary_operator(char)` / `is_big_op_or_integral(str)` so `omml/encode/nary.rs`, `mtef/encode/limits.rs`, `mathml_to_latex/mod.rs`, `latex/extensions/native.rs`, and `eqntide-editor` all call the same predicate.
- `arrows`: define one canonical extensible-arrow table (`ExtensibleArrowKind` / `extensible_arrow_info(str)`) covering all 27 arrows used by layout, replacing separate lists in `omml/encode/accents.rs`, `omml/decode.rs`, `mtef/encode/limits.rs`, `render/layout/arrow.rs`, and `eqntide-editor/src/stops.rs`.
- `embellishments`: centralize over/under bar, brace, and accent predicates (`is_over_bar`, `is_under_bar`, `is_over_brace`, `is_under_brace`, `is_accent_mark`) consumed by `omml`, `mtef`, `render/layout/embellish.rs`, and `eqntide-editor`.
- `functions`: separate standard TeX functions, limit functions (including `limsup`/`liminf` and spaced forms), and `\operatorname` names in one table consumed by `mathml_to_latex`, `mtef/encode/limits.rs`, `latex/extensions/`, and `catalog`.
- `styled_letters`: move BMP Letterlike math-style mapping (`double-struck`, `fraktur`, `script`) into one helper shared by `render/layout/row.rs` and `mtef/charmap.rs`.

*Alternative considered:* Generating code via `build.rs` from a JSON/TOML table. Rejected to avoid build-script complexity; structured Rust `const` tables in `symbols/` and `catalog/` compile instantaneously, remain searchable, and preserve `#![forbid(unsafe_code)]`.

### 2. Single alias and command-metadata source in `eqntide::catalog` and `eqntide::latex`
- Consolidate LaTeX command aliases (`\le` -> `\leq`, `\to` -> `\rightarrow`, etc.) into one canonical table in `catalog::lookup` (or `latex::aliases`) consumed by `latex/mod.rs`, `latex/extensions/markers.rs`, and `catalog::COMMANDS`.
- Export read-only validation metadata from `eqntide::latex` (or `eqntide::catalog`): fence delimiter set, argument-requiring command arity table, and specialized alphabet validators (`\mathbb`, `\mathcal`, `\mathscr`, `\mathfrak`), plus shared max-depth constant. `apps/desktop/src/commands/validation.rs` and `commands.rs` query these tables instead of hardcoding duplicate copies.
- Deduplicate `catalog/templates.rs::tooltip_source` overrides against `mathml_to_latex/symbols.rs` where they represent the same canonical overrides.

### 3. Narrow structural classifier API for `eqntide-editor`
Expose a small `pub` structural classification surface (e.g. `eqntide::mathml::classify` or methods on `eqntide::symbols` + lightweight tag/text/attribute slices) for:
- `is_eval_bar_base` (shared with `render/layout/delimiter.rs`)
- `labeled_arrow_operator_index` and `extensible_arrow_kind` (shared with `render/layout/arrow.rs`)
- `is_decorative_under_over_child` (shared with `render/layout/{bigop,embellish}.rs`)
- `is_ordinary_operator_attrs` / `is_delimiter_text` / `is_big_op_glyph`

Because `eqntide-editor::Node` mirrors `MathNode` tag/text/attrs without needing full subtree conversion for local checks, accepting tag/text/attr views (or a lightweight trait/slice) eliminates cloning subtrees via `.to_math_node()` in hot editor paths like `editing.rs`.

*Alternative considered:* Making `eqntide::render::layout` public. Rejected because `CODING_CONVENTIONS.md` intentionally keeps layout internals `pub(crate)`; exposing only semantic classification keeps the public API narrow.

## Risks / Trade-offs

- [Widening OMML/MTEF arrow or big-op sets changes output for edge-case equations] -> Add focused round-trip regression tests for `∱`, `⨃`..`⨆`, `↤`, `⟼`, `⟻`, `limsup`, and `liminf`, and verify all existing `conversion_matrix`, `cross_conversion`, `export_verification`, and `source_fidelity_matrix` suites pass unchanged.
- [Refactoring `catalog/lookup.rs` tables can subtly change completion ordering] -> Preserve exact `PALETTE` and `COMMANDS` ordering and verify with existing `catalog::tests` and desktop `commands::tests` / `palette_tests`.
- [Removing duplicate MTEF arrow entries or aligning `mtef/encode/limits.rs`] -> Keep MTEF binary encoding byte-identical for previously supported arrows while only improving previously unstretched/omitted ones.
