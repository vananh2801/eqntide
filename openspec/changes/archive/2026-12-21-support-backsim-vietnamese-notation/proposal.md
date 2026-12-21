# Proposal

## Why

The previous geometry notation change projected `\sim` (`∼`, `U+223C`) into a "Vietnamese" similarity glyph (`∽`, `U+223D`). In reality:
1. The geometric similarity symbol is `\backsim` (`∽`, `U+223D`), while `\sim` (`∼`, `U+223C`) is a distinct standard relation that should stay untouched.
2. Curled lazy-S `\backsim` and slanted `\parallel` (`⫽`) are standard school-textbook conventions across many regions (Vietnam, China, Japan, Korea, Russia/Eastern Europe, and continental Europe), whereas shallow reversed-tilde `\backsim` and vertical `\parallel` (`∥`) follow the AMS / LaTeX convention. Naming the setting `Textbook` (default) vs. `AMS` is geographically accurate and gives textbook users the expected appearance out of the box across Canvas, Pinned previews, Palette icons, Toggle TeX, Batch DOCX, and CLI MathType previews while keeping OMML canonical (`Cambria Math`, `U+223D` / `U+2225`).

## What Changes

- **Full `\backsim` (`∽`, `U+223D`) support across the pipeline:**
  - Add `backsim` (`∽`, `U+223D`, `"Relations"`) to `crates/eqntide/src/catalog/lookup.rs` so it is recognized by the LaTeX parser, `SYMBOLS`, `COMMANDS` (canvas autocomplete), `ENTRIES`, and `PALETTE`.
  - Update `crates/eqntide/src/mathml_to_latex/symbols.rs` to serialize `"∽"` (`U+223D`) as `\backsim` instead of `\sim`, establishing lossless 1-to-1 round-trips for both `\sim` (`U+223C`) and `\backsim` (`U+223D`).
  - Keep `∽` (`U+223D`) registered in `RELATIONS` (`Class::Rel`) for standard `5/18 em` relational spacing and OMML `<mo>` tokenization, and keep OMML encoding/decoding canonical (`Cambria Math`, `U+223D` / `U+223C` / `U+2225`).
  - Add conditional MTEF 5.0 `ENCODING_DEF` (`"WinAllCodePages"`) + `FONT_DEF` + `FONT_STYLE_DEF` + 5-byte `CHAR` (`opts = 0x00`, `MTCode = 0x223D`, matching MathType 7's native `WinAllCodePages` record format) emitted **only** when an equation contains `U+223D` (`∽`), choosing `"Yu Gothic"` (Bold) under `Textbook` notation and `"Malgun Gothic"` (Plain, matching MathType 7's native `\backsim`) under `Ams` notation so opening in Windows MathType matches the active `SymbolNotation` style while round-tripping losslessly back to `\backsim`. Equations without `\backsim`—including `\sim` and `\parallel`—remain free of custom font definitions.
  - Place `\backsim` next to `\sim` in the Desktop Palette **Operators & Relations** (`Relations`) subgroup and generate both `Outline` and `Math` AMS SVG icons (`symbol-backsim.svg`), updating the palette icon manifest and Python icon tests (`524` -> `525` entries).
- **Rename `SymbolNotation` to `Textbook` (new default) vs. `Ams` and retarget from `\sim` to `\backsim`:**
  - Rename `SymbolNotation::Vietnamese` -> `SymbolNotation::Textbook` (`#[default]`, JSON `"textbook"`, legacy alias `"vietnamese"`) and `SymbolNotation::International` -> `SymbolNotation::Ams` (JSON `"ams"`, legacy alias `"international"`).
  - Default Desktop Settings, `eqntide-bridge` / Toggle TeX fallback, Batch DOCX, and `eqntide-cli --symbol-notation` (`textbook` | `ams`, with legacy aliases `vietnamese` | `international`) to `Textbook`.
  - Leave `\sim` (`∼`, `U+223C`) completely untouched under both `Textbook` and `Ams` modes across every surface.
  - Project `<mo>∽</mo>` (`\backsim`, excluding accent slots) under `SymbolNotation::Textbook` with a render-only marker so EqnTide's `STIXTwoMath` renderer draws the vertically flipped `U+223E` curled lazy-S glyph in `Textbook` mode and `STIXTwoMath`'s native `U+223D` reversed tilde in `Ams` mode.
  - Rename `apps/desktop/src/palette/vietnamese_svgs.rs` -> `textbook_svgs.rs` and retarget its override from `\sim` to `\backsim`, keeping `\parallel` (`∥` -> `⫽`) unchanged.

## Capabilities

### New Capabilities

_(None — extends existing geometry notation and desktop settings persistence capabilities.)_

### Modified Capabilities

- `geometry-symbol-notation`: Add first-class `\backsim` (`U+223D`) support (catalog, LaTeX round-trip, Palette, conditional Yu Gothic `WinAllCodePages` 5-byte MTEF encoding), rename notation modes to `Textbook` (default) and `Ams` (with legacy aliases), retarget textbook lazy-S rendering and Palette icon overrides from `\sim` to `\backsim`, preserve native STIX Two Math `U+223D` rendering under `Ams` mode, keep `\sim` (`U+223C`) invariant, and keep OMML canonical (`Cambria Math`, `U+223D` / `U+2225`).
- `desktop-settings-persistence`: Rename the persisted `symbol_notation` choices from `International` / `Vietnamese` to `Textbook` (default, `"textbook"`) and `AMS` (`"ams"`), accepting legacy `"vietnamese"` and `"international"` aliases read-only and on settings load without breaking existing user files.

## Impact

- **`crates/eqntide`**: `config/` (`symbol_notation.rs`, `preferences.rs`, `tests.rs`), `catalog/lookup.rs`, `catalog/tests.rs`, `mathml_to_latex/symbols.rs`, `notation.rs`, `render/layout/row.rs` + `render/font/` (`font.rs`, `metrics.rs`, `drawing.rs`, `notation_tests.rs`), `mtef/` (`typeface.rs`, `charmap.rs`, `records.rs`, `mod.rs`, `encode/tests.rs`), `docx/options.rs`, `docx/pipeline/notation_tests.rs`, `service/` (`contracts.rs`, `tests/notation.rs`), `tests/conversion_matrix.rs`.
- **`crates/eqntide-bridge`**: `compute/tests/notation.rs`, `server/tests.rs`, `session/tests.rs`.
- **`apps/cli`**: `cli/mod.rs`, `cli/tests.rs`.
- **`apps/desktop`**: `settings/` (`mod.rs`, `schema.rs`, `tests.rs`), `app/` (`mod.rs`, `settings_ui.rs`, `pins/tests.rs`, `tests/batch_settings_tests/preferences_cases.rs`), `palette.rs`, `palette/textbook_svgs.rs`, generated `palette/svg_sources/*`, `batch/` (`conversion.rs`, `mod.rs`, `tests.rs`).
- **`scripts/assets` & `assets/icons` & `tests/python`**: `scripts/assets/palette_svg_builders.py`, `scripts/assets/math_svg_builders.py`, generated `symbol-backsim.svg` assets/manifests, and `tests/python/test_icons.py`.
