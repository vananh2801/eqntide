# Proposal

## Why

Hovering over palette buttons on the desktop app displays raw template strings from `src/catalog/mod.rs` (such as `\begin{pmatrix}`, `\begin{Vmatrix}`, `\begin{cases}`, `\left\{ \begin{array}{l}...\end{array} \right.`, `\widehat{#?}`, `\overrightarrow{#?}`, `\overbrace{#?}^{#?}`, `\degree`, `\prime`, `\sum\limits_{#?}`), which frequently differ from the canonical LaTeX exported to the `LaTeX source` box when the user clicks the button. In addition, the `Accents & Bars` palette still exposes duplicate hat/tilde tiles (`\hat{#?}` alongside `\widehat{#?}`, `\tilde{#?}` alongside `\widetilde{#?}`), `\begin{Vmatrix}` loses stretchy delimiters on LaTeX roundtrip (`\Vert ... \Vert`), `\begin{cases}` and 1-column/multi-column left-aligned equation systems should standardize on `\begin{aligned}` (`\left\{ \begin{aligned}...\end{aligned}\right.` / `\left[ \begin{aligned}...\end{aligned}\right.`), and `\prescript{\prime}{}{#?}` degrades `′` to `'`.

## What Changes

- Standardize canonical over-accent serialization in `mathml_to_latex` to emit `\widehat{...}`, `\widetilde{...}`, `\overrightarrow{...}`, and `\wideparen{...}` (replacing `\hat`, `\tilde`, `\vec`, and `\overparen`), while keeping `\hat`, `\tilde`, `\vec`, and `\overparen` accepted on LaTeX input and command completion.
- Remove duplicate `Embellishments-hat` (`\hat{#?}`) and `Embellishments-tilde` (`\tilde{#?}`) palette entries so only the canonical `Bars` entries (`\widehat{#?}` and `\widetilde{#?}`) remain on the toolbar, and regenerate the palette SVG/atlas bundle.
- Fix `\begin{Vmatrix}` delimiter attributes (`form="prefix"` / `form="postfix"`) in the LaTeX parser so `to_latex` emits `\left\Vert \begin{matrix}...\end{matrix} \right\Vert` consistently with `\left( \begin{matrix}...\end{matrix} \right)`, `\left[ ... \right]`, and `\left| ... \right|`.
- Parse `\begin{cases}...\end{cases}` and `\begin{aligned}...\end{aligned}` natively with `columnalign="left"` (and prefix `{` / empty postfix stretchy delimiters for `cases`), and serialize all-left-aligned `<mtable>` constructs (1-column and multi-column systems of equations and `cases`) via `\begin{aligned}...\end{aligned}` while preserving `\begin{array}{...}` for mixed/right/center column specifications and preserving left alignment across MathML, OMML, MTEF, and rendering.
- Preserve `\prime` inside `\prescript{...}` argument slots during `to_latex` serialization while keeping right-hand prime normalization (`'`, `''`, `'''`) unchanged.
- Align desktop palette hover tooltips (and Settings shortcut display text) with the canonical LaTeX exported by `to_latex` (preserving `#?` slot placeholders and keeping `\bot` on its Logic palette tile), without breaking stable `entry.source` keys used for `template()`, `PaletteAtlas`, `recent_palette`, and saved keyboard shortcuts.

## Capabilities

### New Capabilities

<!-- None -->

### Modified Capabilities

- `latex-command-standardization`: Canonicalize over-accent serialization to `\widehat`, `\widetilde`, `\overrightarrow`, and `\wideparen`; fix `Vmatrix` prefix/postfix fence serialization (`\left\Vert ... \right\Vert`); parse `cases` and `aligned` with `columnalign="left"` and serialize all-left-aligned systems (1-column and multi-column) as `\begin{aligned}...\end{aligned}`; preserve `\prime` inside `\prescript` arguments.
- `desktop-palette-navigation`: Remove duplicate `hat`/`tilde` palette entries, regenerate the synchronized SVG/atlas asset set, and display canonical exported LaTeX snippets in palette tooltips.

## Impact

- Core catalog & serialization: `src/catalog/mod.rs`, `src/mathml_to_latex.rs`, `src/service/latex_extensions.rs`, `src/service/mod.rs`, `src/catalog/tests.rs`, `src/service/tests.rs`.
- Desktop UI & shortcuts display: `desktop/src/palette.rs`, `desktop/src/app/palette_ribbon.rs`, `desktop/src/app/shortcuts_ui.rs`, `desktop/src/app/tests/palette_tests.rs`, `desktop/src/app/tests/canvas_input_tests.rs`.
- Generated assets: `assets/icons/sources/palette/` and `assets/icons/generated/palette-atlas/` via `scripts/generate_palette_icons.py`.
