# Tasks

## 1. Core Notation Model, Preferences, and Round-Trip Semantics (`crates/eqntide`)

- [x] 1.1 Define `SymbolNotation` (`International` default, `Vietnamese`, `snake_case` serde) in `crates/eqntide/src/config/` with read-only preference loaders (`load_symbol_notation_from_settings`, `load_symbol_notation_in_dir`, `load_active_symbol_notation`) and unit tests covering valid, missing, unknown, and wrong-type JSON values (`cargo test -p eqntide config::`).
- [x] 1.2 Implement `apply_symbol_notation(math: &MathNode, notation: SymbolNotation) -> Cow<'_, MathNode>` projecting relational `<mo>∼</mo>` -> `∽` (`U+223D`) and `<mo>∥</mo>` -> `⫽` (`U+2AFD`) while excluding tilde accents (`<mover>`/`<munder>`/`<munderover>` accents) and double-bar fences (`\left\Vert ... \right\Vert`, `Vmatrix`), and verify with unit tests covering relations, accents, norm fences, and zero-copy `International` borrow (`cargo test -p eqntide notation`).
- [x] 1.3 Register `∽` (`U+223D`) and `⫽` (`U+2AFD`) in `RELATIONS` in `crates/eqntide/src/symbols/relations.rs` as `Class::Rel`, with `5/18 em` TeX relational spacing on both sides identical to `∼` and `∥` in Display/Text and zero in Script/ScriptScript. Use `relations::contains` for OMML `<mo>` tokenization (`A∽B`, `AB⫽CD`) and remove redundant `OMML_OPERATOR_ALIASES` entries. Preserve mappings `"∽"` -> `" \\sim "` and `"⫽"` -> `" \\parallel "` in `crates/eqntide/src/mathml_to_latex/symbols.rs`; verify relation membership, non-binary classification, character/node `Class::Rel` classification, both-side spacing, OMML tokenization, and lossless LaTeX round-trip (`cargo test -p eqntide --all-targets --locked`). Keep notation projection render-only and canonical OMML/MTEF unchanged with zero custom MTEF fonts.

## 2. STIX Two Math Custom Glyph Rendering (`U+223D` Lazy-S & `U+25B3` Cap-Height Triangle)

- [x] 2.1 Implement vertically flipped `U+223E` rendering for `U+223D` (`∽`) inside `crates/eqntide/src/render/font/` (`metrics.rs`, `drawing.rs`, `geometry.rs`) with matching advance width, ink bounds, and consistent contour winding; verify non-empty alpha coverage, EMF paths, PNG, SVG, and interactive hit regions via unit tests (`cargo test -p eqntide render::`).
- [x] 2.2 Implement cap-height, baseline-aligned equilateral triangle synthesis for `U+25B3` (`△`, `y = [0, 662]`, stroke `68/1000 em`) inside `crates/eqntide/src/render/font/` for both `International` and `Vietnamese` modes while leaving OMML/MTEF `U+25B3` encoding unchanged; verify `descent == 0`, ascent matching capital `A`, and EMF/PNG/SVG/Canvas parity in unit tests (`cargo test -p eqntide render::`).

## 3. Canonical MTEF/OMML Preservation and Render-Only Service/DOCX Integration (`crates/eqntide`)

- [x] 3.1 Keep `crates/eqntide/src/mtef/` strictly canonical with zero custom font definitions (`∼` `U+223C` -> `TF_SYMBOL`, `∥` `U+2225` -> `TF_MTEXTRA`) and revert `TF_CAMBRIA_MATH`; assert canonical encoding and absence of `Cambria Math` preambles in `crates/eqntide/src/mtef/encode/tests.rs` (`cargo test -p eqntide mtef::`).
- [x] 3.2 Remove `symbol_notation` from `docx::ToOmmlOptions` and revert `docx/to_omml/` so OMML always stays canonical (`U+223C` / `U+2225`). Keep `symbol_notation` on `docx::Options`, `service::ConvertSnippetRequest`, and `service::ConvertDocumentRequest` solely for visual rendering: add `mathml_to_flat_opc_with_notation`, encode OMML and MTEF from canonical `&math`, and render EMF/PNG previews from `apply_symbol_notation(&math, symbol_notation)` (`render_emf_with_mtef(&display_math, font_pt, Some(&canonical_mtef))`). Update `service/tests/notation.rs`, `docx/pipeline/notation_tests.rs`, and `tests/conversion_matrix.rs` (`cargo test -p eqntide service:: docx:: --test conversion_matrix`).

## 4. Office Bridge Integration (`crates/eqntide-bridge`)

- [x] 4.1 Read active `symbol_notation` read-only via `eqntide::config::load_active_symbol_notation()` in `crates/eqntide-bridge` snippet, batch-snippet, and session update conversion flows so EMF/PNG previews (including MathType OLE/FlatOPC previews) reflect `symbol_notation` while OMML and MTEF remain canonical; update `compute/tests/notation.rs` and `server/tests.rs` (`cargo test -p eqntide-bridge`).

## 5. Desktop Settings, Live Rendering, Palette Icons, and Batch DOCX (`apps/desktop`)

- [x] 5.1 Add `symbol_notation: SymbolNotation` to `apps/desktop/src/settings/` (`mod.rs`, `schema.rs`) with per-field validation, versioned migration, and same-version drift reconciliation, and add the `Symbol notation` (`International` / `Vietnamese`) card in `apps/desktop/src/app/settings_ui.rs`; verify persistence and migration tests pass (`cargo test -p eqntide-desktop settings::`).
- [x] 5.2 Propagate `symbol_notation` in Desktop `App` to Equation Canvas rendering, Pinned formula previews, Copy/Export/Insert session flows, and live cache invalidation on toggle; add Vietnamese SVG icon variants for `\sim` and `\parallel` (both `Math` and `Outline` icon styles) in `apps/desktop/src/palette/` so Palette tiles and shortcut previews update immediately when toggling (`cargo test -p eqntide-desktop palette app::`).
- [x] 5.3 Forward `symbol_notation` through Desktop Batch DOCX worker protocol (`apps/desktop/src/batch/protocol.rs`, `worker_client.rs`, `worker_loop.rs`, `processing.rs`) into `ConvertDocumentRequest` so **To Modern MathType** renders distinct Vietnamese EMF previews alongside canonical MTEF while **To OMML** stays canonical; update `apps/desktop/src/batch/tests.rs` (`cargo test -p eqntide-desktop batch::`).

## 6. CLI Flag Support (`apps/cli`)

- [x] 6.1 Add `--symbol-notation <international|vietnamese>` (`default = international`) in `apps/cli/src/cli/mod.rs` clarifying it controls rendered MathType EMF/PNG previews, forward it to `docx::Options` (not `ToOmmlOptions`) in `apps/cli/src/cli/conversion.rs`, and update `apps/cli/src/cli/tests.rs` (`cargo test -p eqntide-cli`).

## 7. Workspace Verification

- [x] 7.1 Run full EqnTide pre-commit checks with zero warnings (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and verify every check passes cleanly.
