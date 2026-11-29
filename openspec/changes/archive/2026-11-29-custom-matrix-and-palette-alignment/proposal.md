# Proposal

## Why

The `Custom matrix` modal still exposes an `Alignment` selector that defaults to `"center"` and sets `columnalign="center"` on `<mtable>`, causing `mathml_to_latex` to emit `\begin{array}{...}` instead of canonical `\begin{matrix}` (while systems of equations use `\begin{aligned}`). Additionally, in the `Matrices & Boxes` palette ribbon, the trailing matrix tool block uses mismatched row heights (`40px` for `Custom` and `28px` for `+ row`/`− row` and `+ col`/`− col`) that misalign against the uniform `32px` palette tile rows beside it.

## What Changes

- Remove the `Alignment` selector (`matrix-alignment` `ComboBox` and `MatrixDialog.alignment` state) from the **Custom matrix** dialog so users configure only `Rows`, `Columns`, and `Delimiters`.
- **BREAKING**: Remove the `alignment` parameter from `eqntide::catalog::matrix(rows, columns, fence)` and infer table alignment directly from the chosen delimiter:
  - One-sided system delimiters (`left-brace`, `left-bracket`) set `columnalign="left"` on `<mtable>` regardless of column count, exporting as `\left\{ \begin{aligned} ... \end{aligned}\right.` / `\left[ \begin{aligned} ... \end{aligned}\right.` with `&`-separated columns synchronized with `+ col` / `− col`.
  - All matrix delimiters (`none`, `parentheses`, `brackets`, `braces`, `bars`, `double-bars`) omit `columnalign` on `<mtable>`, exporting as `\begin{matrix} ... \end{matrix}` instead of `\begin{array}{...}`.
- Equalize all three rows of the trailing matrix tool block in the `Matrices & Boxes` palette (`Custom`, `+ row`/`− row`, and `+ col`/`− col`) to `PALETTE_BUTTON_SIZE.y` (`32px`) so every row matches and aligns horizontally with the three-row palette tile grid, and render `Custom` as a plain text button without the `dots` (`...`) icon.

## Capabilities

### New Capabilities

<!-- None -->

### Modified Capabilities

- `desktop-modal-dialogs`: Remove the `Alignment` control and `alignment` tab stop from the **Custom matrix** modal layout and keyboard navigation.
- `desktop-system-equations`: Derive `aligned` (left-aligned) vs `matrix` (unattributed `<mtable>`) directly from **Delimiters** (`Left brace {` / `Left bracket [` vs matrix fences) in **Custom matrix** without an **Alignment** selector, supporting multi-column `aligned` systems.
- `desktop-ui-theme`: Remove `matrix-alignment` from the `ComboBox` dropdown styling scenario.
- `desktop-palette-navigation`: Standardize the `Custom` button and `+ row`/`− row`/`+ col`/`− col` controls in the `MatricesAndBoxes` trailing matrix tool block to the shared `32px` palette row height (`104x32` for `Custom` and `50x32` for each action button) and omit the `dots` icon from `Custom`.

## Impact

- `src/catalog/mod.rs` and `src/catalog/tests.rs` (`eqntide::catalog::matrix` signature and unit tests)
- `desktop/src/app/mod.rs`, `desktop/src/app/dialogs.rs` (`MatrixDialog` struct, `draw_matrix_dialog`, `insert_custom_matrix`)
- `desktop/src/app/palette_ribbon.rs` (`MATRIX_CUSTOM_BUTTON_HEIGHT` / `MATRIX_ACTION_BUTTON_HEIGHT` constants and layout)
- Desktop tests in `desktop/src/app/tests/palette_tests.rs`, `desktop/src/app/tests/layout_theme_tests.rs`, and `desktop/src/app/tests/canvas_input_tests.rs`
