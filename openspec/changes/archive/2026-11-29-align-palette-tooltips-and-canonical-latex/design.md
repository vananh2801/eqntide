# Design

## Context

See `proposal.md` for motivation and scope, and the delta specs under `specs/` for observable behavior contracts.

Currently in `src/catalog/mod.rs`, `entry.source` is overloaded across four responsibilities:
1. Input string to `catalog::template(entry.source)` for inserting MathML AST nodes into `eqntide_editor::Editor`.
2. Tooltip string rendered verbatim by `draw_palette_tile` in `desktop/src/app/palette_ribbon.rs` (and displayed in the Settings shortcut table in `desktop/src/app/shortcuts_ui.rs`).
3. Unique lookup key in `PaletteAtlas` (`desktop/src/app/palette_ui.rs`) and `atlas.json` (`scripts/generate_palette_icons.py`).
4. Unique persisted key in `DEFAULT_PALETTE_SHORTCUTS` (`desktop/src/shortcuts.rs`) and user `settings.json` (`recent_palette` and custom shortcut overrides).

Meanwhile, clicking a palette tile calls `mark_canvas_changed()`, which overwrites `self.latex` with `self.editor.math().to_latex()`. Because `latex_extensions.rs` and `mathml_to_latex.rs` canonicalize MathML back to standard TeX/LaTeX forms, raw `entry.source` values containing package sugar or aliases diverged from `to_latex()` output.

## Goals / Non-Goals

**Goals:**
- Unify over-accent serialization to `\widehat`, `\widetilde`, `\overrightarrow`, and `\wideparen`, and remove duplicate `Embellishments-hat` / `Embellishments-tilde` palette tiles.
- Fix `Vmatrix` delimiter attributes, standardize 1-column and multi-column equation systems (`cases`, `system-brace-*`, `system-bracket-*`, and standalone `aligned`) on `\begin{aligned}...\end{aligned}` with `columnalign="left"`, and preserve `\prescript` prime roundtrip fidelity.
- Make palette tooltips (and Settings shortcut labels) accurately match canonical `to_latex()` output (keeping `#?` slot placeholders and retaining `\bot` in `Logic`).
- Preserve existing `PaletteAtlas` lookups, `catalog::template()` MathML structure, `DEFAULT_PALETTE_SHORTCUTS`, and user `settings.json` persistence without migration breakage.

**Non-Goals:**
- Rewriting `to_latex()` to emit `amsmath` matrix/cases sugar (`\begin{pmatrix}`, `\begin{bmatrix}`, `\begin{vmatrix}`, `\begin{Vmatrix}`, `\begin{cases}`) or `\limits`.
- Changing `Scripts` / `Fractions-linear` / `Fences-evaluation` empty-slot `{}` serialization or stripping `#?` markers from tooltips.
- Changing `Logic-symbol-bot` (`\bot`) or removing short aliases (`\hat`, `\tilde`, `\vec`, `\degree`, `\prime`, `\to`, `\bot`) from LaTeX parsing or `COMMANDS` completion.

## Decisions

### 1. Separate tooltip display strings from `entry.source` via a catalog helper (`catalog::tooltip_source`)

- **Choice:** Keep `entry.source` unchanged as the stable template recipe, `PaletteAtlas` key, and shortcut/`recent_palette` identifier. Expose a pure mapping `eqntide::catalog::tooltip_source(source: &str) -> Cow<'static, str>` (re-exported via `desktop/src/palette.rs`) backed by `to_latex()` normalization rules for canonicalized entries (keeping `#?` slots intact and explicitly exempting `\bot` -> `\bot`), and use it in `draw_palette_tile` (`desktop/src/app/palette_ribbon.rs`) and the Settings shortcut row label (`desktop/src/app/shortcuts_ui.rs`).
- **Rationale:** Replacing `entry.source` directly with `to_latex()` forms would break `catalog::template()` on `^\circ` (whose leading `^` triggers `{#?}` base prepending) and `''`/`'''` (which parse into `<msup>` instead of `<mo>″</mo>`/`<mo>‴</mo>`), change Greek uppercase/omicron MathML leaf characters from Greek Unicode to Latin, and invalidate `DEFAULT_PALETTE_SHORTCUTS` and persisted user `settings.json` entries (such as `\overrightarrow{#?}`, `\begin{pmatrix}...`, `\begin{cases}...`, `\left\{ \begin{array}{l}...`, `\lim_{#? \to #?}`, `\sum\limits_{#?}^{#?} #?`).
- **Alternative considered:** Mutating `entry.source` in `src/catalog/mod.rs` for non-colliding entries and migrating shortcuts/atlas. Rejected because it mixes structural parser recipes with presentation strings and still leaves `^\circ`, `''`, `'''`, and `\Alpha`–`\Zeta` needing special handling.

### 2. Canonicalize over-accent `map_accent` outputs in `src/mathml_to_latex.rs`

- **Choice:** Update `map_accent` in `src/mathml_to_latex.rs` so `"^" | "\u{02C6}" => "\\widehat"`, `"~" | "\u{02DC}" => "\\widetilde"`, `"→" => "\\overrightarrow"`, and `"⏜" | "⌒" => "\\wideparen"`. Leave `accent_spec` in `src/service/latex_extensions.rs` unchanged so `\hat`, `\tilde`, `\vec`, `\overparen`, and `\overgroup` parse to the same stretchy `<mover>` nodes.
- **Rationale:** Layout rendering (`src/render/layout/embellish.rs`), OMML (`src/omml/encode/accents.rs`), and MTEF (`tmHAT`, `tmTILDE`, `tmVEC`, `tmARC`) already store one canonical representation per accent; aligning `to_latex` to emit the canonical wide/explicit command completes one-way alias normalization across edit/save/reopen cycles.
- **Note on tests & dependents:** Existing unit assertions checking `\\hat{x}` (`src/mathml_to_latex.rs`) and `\\vec{x}` (`src/catalog/tests.rs`) and test inputs using `r"\hat{#?}"` (`desktop/src/app/tests/canvas_input_tests.rs`) will be updated to match the new canonical output.

### 3. Remove duplicate `hat` and `tilde` tiles from `ENTRIES` and regenerate the palette atlas

- **Choice:** Remove `("hat", "Embellishments", ...)` and `("tilde", "Embellishments", ...)` from `templates: [...]` in `src/catalog/mod.rs`, keep `"hat"` and `"tilde"` in `commands: [...]`, remove `"hat"` and `"tilde"` from the `Embellishments` subgroup spec in `desktop/src/palette.rs`, and re-run `scripts/generate_palette_icons.py` to remove the two obsolete SVGs and update `atlas.png` / `atlas.json` (524 entries).
- **Rationale:** With `\hat` -> `\widehat` and `\tilde` -> `\widetilde`, keeping separate `Embellishments-hat`/`tilde` tiles alongside `Bars-widehat`/`widetilde` would show identical tooltips and identical canvas/OMML/MTEF output—mirroring how `Embellishments-vec` was previously removed in favor of `Bars-overrightarrow`. Removing them shrinks the 2-column `Embellishments` subgroup from 6 items (`[3, 3]`) to 4 items (`[3, 1]`) without affecting `Bars` or any test invariants.

### 4. Fix `Vmatrix` delimiter attributes and unify `cases` / left-aligned systems on `\begin{aligned}`

- **Choice:** Set `form="prefix"` on the opening `‖` `<mo>` and `form="postfix"` on the closing `‖` `<mo>` for `\begin{Vmatrix}` (and `\begin{Bmatrix}` in the same branch at `src/service/latex_extensions.rs`) to match `catalog::matrix(...)`. Handle `\begin{cases}...\end{cases}` and `\begin{aligned}...\end{aligned}` natively in `Scanner::native` (removing the `.replace` workarounds in `src/service/mod.rs`) by setting single-token `columnalign="left"` on the outer `<mtable>` (and wrapping `cases` in stretchy prefix `{` and empty postfix `""` operators). Update `format_matrix` in `src/mathml_to_latex.rs` so `<mtable>` nodes whose `columnalign` tokens are all `"left"` serialize as `\begin{aligned}...\end{aligned}` (1-column and multi-column), while mixed/center/right `columnalign` continues emitting `\begin{array}{...}`. Update `rewrite_environment_tooltip` in `src/catalog/mod.rs` to rewrite both `cases` and `\left\{|\left[ \begin{array}{l...}...\end{array} \right.` to `\left\{|\left[ \begin{aligned}...\end{aligned}\right.`.
- **Rationale:** `format_operator` in `src/mathml_to_latex.rs` emits `\left...` / `\right...` only when both `stretchy="true"` and `form="prefix"|"postfix"` are present. Without `form`, `Vmatrix` emitted un-delimited `\Vert \begin{matrix}...\end{matrix}\Vert`, which lost `stretchy="true"` upon re-parsing. Meanwhile, standardizing left-aligned 1-column and multi-column systems (`cases`, `system-brace-*`, `system-bracket-*`, and standalone `aligned`) on `\begin{aligned}...\end{aligned}` keeps their LaTeX representation uniform and concise while single-token `columnalign="left"` keeps MTEF (`HALIGN_LEFT`), OMML (`<m:mcJc m:val="left"/>`), and layout rendering aligned left across all backends.

### 5. Preserve `\prime` inside `\prescript` arguments in `format_multiscripts`

- **Choice:** When formatting `<mmultiscripts>` prescript slots (`split + 1..`) in `format_multiscripts` (`src/mathml_to_latex.rs`), emit `\prime` when a prescript slot is `<mo>′</mo>` (or `<mrow><mo>′</mo></mrow>`), instead of routing through `map_operator("′") -> "'"`.
- **Rationale:** Standard `'` syntax is shorthand for right-hand superscripts (`f'`); inside `\prescript`'s first argument slot, `\prime` avoids ambiguous nested superscript syntax and ensures `\prescript{\prime}{}{x}` roundtrips cleanly without mutating `<mo>′</mo>` into `<mo>'</mo>`.

## Risks / Trade-offs

- [Downstream tests or specs asserting `\hat{...}`, `\vec{...}`, or `\begin{array}{l}` from `to_latex`] → Update unit tests in `src/mathml_to_latex.rs`, `src/catalog/tests.rs`, `src/service/tests.rs`, and `desktop/src/app/tests/` alongside code changes.
- [Future catalog templates diverging from `to_latex()` without a tooltip rule] → Add a unit test in `src/catalog/tests.rs` (or `desktop/src/palette.rs`) verifying that for every `ENTRIES` item except explicitly allowed structural empty-slot cases (`Scripts-*`, `Fractions-linear`, `Fences-evaluation`, `Embellishments-*prime` braces) and `\bot`, `tooltip_source(entry.source)` stripped of `#?` and whitespace equals `editor.math().to_latex()` stripped of whitespace.
- [Generated SVG/atlas drift] → Run `python3 scripts/generate_palette_icons.py` and verify `python3 scripts/generate_palette_icons.py --check` before finalizing.
