# Proposal

## Why

When a user runs **Toggle LaTeX** across text containing a `\begin{tikzpicture}...\end{tikzpicture}` block (via `Ctrl+A`, highlighting, or placing the cursor inside a TikZ block), math formulas inside the TikZ code such as `\node at (0,0) {$x^2$};` are mistakenly converted into MathType equations across Word, PowerPoint, WPS Writer, and WPS Presentation. This corrupts the TikZ source and causes subsequent **Toggle TikZ** operations to fail.

## What Changes

- Exclude complete `\begin{tikzpicture}...\end{tikzpicture}` blocks from delimited LaTeX scanning (`$...$`, `$$...$$`, `\(...\)`, `\[...\]`) in the Rust scanner (`crates/eqntide/src/latex/scan.rs`), treating each complete `tikzpicture` block as both an excluded region and a delimiter barrier so outer stray delimiters cannot pair across a TikZ block.
- Keep regular content outside `tikzpicture` blocks eligible for **Toggle LaTeX**, including when a user pastes a full `.tex` document (`\documentclass...\begin{document}...\end{document}`) containing both prose/math and `tikzpicture` blocks, and do not disable scanning after an unclosed `\begin{tikzpicture}`.
- Update `is_bare_latex` to return `false` when the candidate text overlaps or contains a `tikzpicture` block or raw `\begin{tikzpicture}` / `\end{tikzpicture}` markers so selecting a TikZ block never falls back to bare-formula conversion.
- Extend `AnalyzeLatexRequest` and `POST /analyze/latex` with backward-compatible optional `selection_start_utf16` and `selection_end_utf16` bounds so add-ins can pass full story/textbox context when `\begin{tikzpicture}` is present while receiving matches (and `is_bare_latex` evaluation) scoped to the active selection or caret range with selection-relative UTF-16 offsets.
- Update all four add-ins (Word, PowerPoint, WPS Writer, and WPS Presentation) to use a zero-overhead fast path when the story/textbox has no `\begin{tikzpicture}`, and pass full story/textbox context with selection/caret bounds when `\begin{tikzpicture}` is present so `Ctrl+A`, full or partial highlights (including selections crossing TikZ boundaries), collapsed carets inside TikZ blocks, and floating `EqnTideTikZSource` boxes are all protected without altering **Toggle TikZ** or normal caret behavior outside TikZ.

## Capabilities

### New Capabilities

### Modified Capabilities
- `bridge-addin-compute`: Exclude complete `tikzpicture` regions from delimited LaTeX scanning and bare-formula classification, treat `tikzpicture` regions as delimiter barriers, and support optional backward-compatible `selection_start_utf16` / `selection_end_utf16` windowing on `POST /analyze/latex`.
- `office-tikz-integration`: Protect math expressions inside complete `tikzpicture` blocks from **Toggle LaTeX** across Word, PowerPoint, WPS Writer, and WPS Presentation for full-document (`Ctrl+A`), full-block, partial-selection, collapsed-caret, and floating TikZ source-box workflows while keeping formulas outside `tikzpicture` and **Toggle TikZ** unchanged.

## Impact

- Engine: `crates/eqntide/src/tikz/analyze.rs`, `crates/eqntide/src/latex/contracts.rs`, `crates/eqntide/src/latex/scan.rs`, `crates/eqntide/src/latex/tests.rs`
- Bridge: `crates/eqntide-bridge/src/protocol.rs`, `crates/eqntide-bridge/src/compute.rs`, `crates/eqntide-bridge/src/server/tests.rs`
- Shared & host add-ins: `addins/shared/vba/core.bas`, `addins/shared/wps/scripts/latex.js` (synced via `scripts/sync_addin_shared.py`), `addins/word/EqnTide.bas`, `addins/powerpoint/EqnTide.bas`, `addins/wps-docs/scripts/toggle.js`, `addins/wps-docs/scripts/document.js`, `addins/wps-slides/scripts/toggle.js`
- Tests: Rust unit/integration tests, WPS Node tests (`tests/wps/`), and Python add-in sync/ribbon tests (`tests/python/`)
