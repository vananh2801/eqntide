# Tasks

## 1. Core Catalog, LaTeX Round-Trip, Notation Projection, and Renderer

- [x] 1.1 Add `backsim` (`∽`, `U+223D`) to `crates/eqntide/src/catalog/lookup.rs` (`Relations`) and update `crates/eqntide/src/mathml_to_latex/symbols.rs` to serialize `"∽"` as `\backsim`; verify catalog, LaTeX parsing, and OMML/MathML round-trip tests pass (`cargo test -p eqntide catalog latex mathml_to_latex`).
- [x] 1.2 Rename `SymbolNotation` variants in `crates/eqntide/src/config/` to `Textbook` (default, alias `"vietnamese"`) and `Ams` (alias `"international"`), and retarget `apply_symbol_notation` in `crates/eqntide/src/notation.rs` from `\sim` (`U+223C`) to `<mo>∽</mo>` (`\backsim`) using `data-eqntide-textbook-backsim="true"` while keeping `\sim` invariant and `\parallel` (`∥` -> `⫽`) unchanged; verify with `cargo test -p eqntide config notation`.
- [x] 1.3 Update `crates/eqntide/src/render/layout/row.rs` and `crates/eqntide/src/render/font/` (`font.rs`, `metrics.rs`, `drawing.rs`, `notation_tests.rs`) to use `TEXTBOOK_BACKSIM_GLYPH` so `Ams` renders STIX Two Math's native `U+223D` while `Textbook` renders vertically flipped `U+223E`, preserving `Class::Rel` spacing (`5/18 em`); verify with `cargo test -p eqntide render::font::notation_tests render::layout::row`.

## 2. Conditional Yu Gothic (WinAllCodePages) 5-Byte MTEF Encoding and Core Integration Tests

- [x] 2.1 Emit `TF_BACKSIM` (`250`, biased `0x7A`) with conditional `ENCODING_DEF` `"WinAllCodePages"` + `"Yu Gothic"` (Bold, `Textbook`) / `"Malgun Gothic"` (Plain, `Ams`) via `build_mtef_with_notation` / `make_equation_native_with_notation` and a native 5-byte `CHAR` record (`opts = 0x00`, `[0x02, 0x00, 0x7A, 0x3D, 0x22]`) for `U+223D` in `crates/eqntide/src/mtef/`, add a decoder regression test for MathType 7's inline `Malgun Gothic` Plain `WinAllCodePages` `\backsim` stream, and keep `\sim` and `\parallel` free of custom font definitions; verify with `cargo test -p eqntide mtef`.
- [x] 2.2 Update core DOCX (`docx/options.rs`, `docx/pipeline/notation_tests.rs`), snippet/document service (`service/contracts.rs`, `service/tests/notation.rs`), and conversion matrix (`tests/conversion_matrix.rs`) for `Textbook` default / `Ams` opt-in, `\backsim` + `\parallel` previews, canonical OMML/MTEF, and invariant `\sim`; verify with `cargo test -p eqntide`.

## 3. Palette Icon Assets, Desktop, Bridge, and CLI

- [x] 3.1 Add `"backsim"` outline geometry in `scripts/assets/palette_svg_builders.py`, regenerate `assets/icons/sources/palette/symbol-backsim.svg`, `assets/icons/sources/palette-math/symbol-backsim.svg`, manifests, and `apps/desktop/src/palette/svg_sources/*` via `scripts/assets/generate_palette_icons.py`, and update `tests/python/test_icons.py` (`524` -> `525`); verify with `python3 -m py_compile scripts/assets/palette_svg_builders.py tests/python/test_icons.py && python3 -m unittest tests/python/test_icons.py`.
- [x] 3.2 Update Desktop Settings UI (`Textbook` default / `AMS`), `palette.rs`, `palette/textbook_svgs.rs` (replacing `vietnamese_svgs.rs` and overriding `\backsim` + `\parallel`), batch defaults, and Desktop tests (`settings/tests.rs`, `palette.rs`, `app/pins/tests.rs`, `app/tests/batch_settings_tests/preferences_cases.rs`, `batch/tests.rs`); verify with `cargo test -p eqntide-desktop`.
- [x] 3.3 Update Office bridge (including Toggle TeX default `Textbook` and MathType-authored Plain `\backsim` decoding) and CLI (`--symbol-notation <textbook|ams>` default `textbook`, legacy aliases `vietnamese`/`international`) plus tests (`crates/eqntide-bridge/src/compute/tests/notation.rs`, `crates/eqntide-bridge/src/server/tests.rs`, `crates/eqntide-bridge/src/session/tests.rs`, `apps/cli/src/cli/mod.rs`, `apps/cli/src/cli/tests.rs`); verify with `cargo test -p eqntide-bridge -p eqntide-cli`.

## 4. Full Pre-Commit Verification Gate

- [x] 4.1 Run all workspace pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, and `python3 -m unittest discover -s tests/python -p "test_*.py"`) and confirm zero warnings or failures.

## Workflow follow-up

- On Windows, generate a sample `.docx` containing `\triangle ABC \backsim \triangle A'B'C'` with `eqntide-cli --to mathtype`, double-click the equation in Word/MathType, and verify `Yu Gothic` (`WinAllCodePages`, 5-byte `CHAR`) renders `U+223D` cleanly without missing-glyph boxes.
- Archive the change once verified and approved.
