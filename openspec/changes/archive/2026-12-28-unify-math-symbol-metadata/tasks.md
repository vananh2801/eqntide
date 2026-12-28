# Tasks

## 1. Canonical Symbol & Operator Metadata in `crates/eqntide`

- [x] 1.1 Unify big-operator and integral membership (including `∱` and `⨃`..`⨆`) in `crates/eqntide/src/symbols/operators.rs` and switch `omml/encode/nary.rs`, `mtef/encode/limits.rs`, `latex/extensions/native.rs`, and `mathml_to_latex/mod.rs` to consume it; verify with unit tests covering `∱`, `\bigsqcup`, and `\biguplus` across LaTeX, OMML, and MTEF.
- [x] 1.2 Define one canonical extensible-arrow classification in `crates/eqntide/src/symbols/arrows.rs` covering all 27 renderer-supported arrows (including `↤`, `⟼`, `⟻`) and remove duplicated arrow lists from `omml/encode/accents.rs`, `omml/decode.rs`, `mtef/encode/limits.rs` (removing duplicate `⇄`/`⇌` entries), and `render/layout/arrow.rs`; verify with OMML/MTEF/render round-trip tests for labeled arrows.
- [x] 1.3 Consolidate named functions and limit functions (including `limsup`/`liminf` and spaced forms) in `crates/eqntide/src/symbols/functions.rs`, accent/bar/brace predicates in `crates/eqntide/src/symbols/embellishments.rs`, and BMP styled-letter mapping in `crates/eqntide/src/symbols/` (shared by `render/layout/row.rs` and `mtef/charmap.rs`); verify with unit tests covering `limsup`/`liminf`, accents, and styled letters.
- [x] 1.4 Consolidate LaTeX command aliases into one canonical table consumed by `latex/mod.rs`, `latex/extensions/markers.rs`, and `catalog/lookup.rs`, and deduplicate overlapping overrides between `catalog/templates.rs::tooltip_source` and `mathml_to_latex/symbols.rs`; verify with `cargo test -p eqntide catalog latex mathml_to_latex`.

## 2. Shared AST Classifier API for `crates/eqntide-editor`

- [x] 2.1 Expose narrow structural classification helpers from `crates/eqntide` (`is_eval_bar_base`, `labeled_arrow_operator_index`, `extensible_arrow_kind`, `is_decorative_under_over_child`, `is_ordinary_operator_attrs`, `is_delimiter_text`, `is_big_op_glyph`) accepting lightweight node/attribute views so `render/layout/*` and `eqntide-editor` share the exact same predicates; verify with `cargo test -p eqntide`.
- [x] 2.2 Remove the duplicated layout predicates from `crates/eqntide-editor/src/node.rs` and `crates/eqntide-editor/src/stops.rs`, replace single-node `.to_math_node()` checks in `crates/eqntide-editor/src/editing.rs` with the lightweight classifier, and verify with `cargo test -p eqntide-editor`.

## 3. Shared Validation Metadata for Desktop Commands

- [x] 3.1 Export fence-delimiter, argument-requiring command-arity, specialized-alphabet (`\mathbb`, `\mathcal`, `\mathscr`, `\mathfrak`), and max-depth metadata from `crates/eqntide` and wire `apps/desktop/src/commands.rs` and `apps/desktop/src/commands/validation.rs` to consume it instead of maintaining parallel hardcoded tables; verify with `cargo test -p eqntide-desktop commands`.

## 4. Workspace Verification

- [x] 4.1 Update `docs/CODING_CONVENTIONS.md` if module boundaries change and pass all four precommit gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`).
