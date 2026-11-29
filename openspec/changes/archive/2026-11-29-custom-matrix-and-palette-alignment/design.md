# Design

## Context

See `proposal.md` for motivation. In `src/mathml_to_latex.rs` (`format_matrix`), `<mtable>` serialization already distinguishes three forms by `columnalign`:
- `columnalign` omitted -> `\begin{matrix} ... \end{matrix}`
- all-`"left"` `columnalign` -> `\begin{aligned} ... \end{aligned}`
- any other explicit `columnalign` (e.g. `"center"`, `"right"`, `"left center right"`) -> `\begin{array}{...} ... \end{array}`

Because `eqntide::catalog::matrix` previously took `alignment` and always emitted `columnalign`, default matrices from **Custom matrix** emitted `\begin{array}{cc...}` instead of `\begin{matrix}`. Meanwhile, in `desktop/src/app/palette_ribbon.rs`, `MATRIX_CUSTOM_BUTTON_HEIGHT` (`40.0`) and `MATRIX_ACTION_BUTTON_HEIGHT` (`28.0`) summed to the same `104.0` px height as three `32.0` px palette rows with two `4.0` px gaps, but misaligned every row against neighboring tiles.

## Goals / Non-Goals

**Goals:**
- Simplify `eqntide::catalog::matrix` and the **Custom matrix** modal by removing `alignment` and deriving `columnalign` solely from the selected fence.
- Ensure matrices created via **Custom matrix** serialize as `\begin{matrix}` and left-fenced systems (`left-brace`, `left-bracket`) serialize as `\begin{aligned}` for any column count (compatible with `+ col` / `− col`).
- Align all three rows of the trailing matrix tool block (`Custom`, `+ row`/`− row`, `+ col`/`− col`) with the `32px` palette tile grid.

**Non-Goals:**
- Removing `\begin{array}{...}` parsing/serialization for explicitly mixed-alignment external MathML/LaTeX inputs (those remain unchanged in `src/mathml_to_latex.rs` and `src/service/latex_extensions.rs`).
- Changing the overall `PALETTE_HEIGHT` or `MATRIX_TOOL_BLOCK_WIDTH` (`104px`).

## Decisions

1. **Drop `alignment` from `eqntide::catalog::matrix(rows, columns, fence)`**
   - *Choice*: Remove the `alignment` parameter completely from `eqntide::catalog::matrix`, `MatrixDialog`, and `draw_matrix_dialog`. Inside `catalog::matrix`, set `table.set_attr("columnalign", "left")` only when `matches!(fence, "left-brace" | "left-bracket")`; omit `columnalign` for all other fences.
   - *Rationale*: `eqntide::catalog::matrix` is only called by the desktop dialog and catalog unit tests, and removing `alignment` prevents stale `"center"` defaults from ever producing `\begin{array}` while matching `format_matrix` (`columnalign="left"` -> `\begin{aligned}`, no `columnalign` -> `\begin{matrix}`). For `left-brace` / `left-bracket` with `columns >= 2`, `is_all_left_aligned("left")` already treats single-token `"left"` as left-aligned across all `&`-separated columns, keeping behavior consistent when users add/remove columns via `+ col` / `− col`.
   - *Alternative considered*: Keeping `alignment: &str` in `catalog::matrix` and ignoring `"center"`. Rejected to keep the catalog API minimal and avoid an unused concept in `Custom matrix`.

2. **Use `PALETTE_BUTTON_SIZE.y` (`32.0`) for all three matrix tool rows**
   - *Choice*: Set both `MATRIX_CUSTOM_BUTTON_HEIGHT` and `MATRIX_ACTION_BUTTON_HEIGHT` (or a shared `MATRIX_TOOL_BUTTON_HEIGHT`) in `desktop/src/app/palette_ribbon.rs` to `PALETTE_BUTTON_SIZE.y` (`32.0`).
   - *Rationale*: `3 * 32.0 + 2 * 4.0 = 104.0` preserves the exact ribbon height while aligning row 0 (`Custom`), row 1 (`+ row`/`− row`), and row 2 (`+ col`/`− col`) to the exact top/bottom coordinates of neighboring palette tiles. Rendering `Custom` as a plain text button (removing the `dots` icon) keeps its styling consistent with the `+ row`/`− row`/`+ col`/`− col` text buttons below it.

## Risks / Trade-offs

- **Public crate API break in `eqntide::catalog::matrix`** → Checked workspace-wide callers; only `desktop/src/app/dialogs.rs` and `src/catalog/tests.rs` invoke `catalog::matrix`, so updating them together keeps the workspace consistent.
- **Tighter vertical space inside `Custom` button (`40px` -> `32px`)** → `13pt` text + `2px` vertical padding fits comfortably inside `32px`, matching the text-only action buttons below.
