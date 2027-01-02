# Proposal

## Why

P4–P8 established pointed hat geometry and extended school-physics measurements, but broader vector, arrow, dot, tilde, bar, scripted, and nested accent forms still need side-by-side verification against real LaTeX, desktop canvas interaction checks across zoom levels and Windows DPI scales, and native Word/MathType validation before freezing layout and regenerating palette icons.

## What Changes

- Add the missing P9 accent and vector forms (`\vec{\omega}`, `\overleftrightarrow{AB}`, `\tilde{x}`, `\widetilde{ABC}`, `\bar{x}`, `\overline{AB}`, `\hat{x}^2`, `\dot{\vec{r}}`) to `crates/eqntide/tests/physics/forms.tsv` and compare all 15 P9 expressions side-by-side against real `pdflatex`, keeping P4 hat proportions as the visual benchmark.
- Adjust accent, arrow, bar, tilde, script, or nested-accent layout only where TeX comparison images reveal real alignment, clearance, or sizing defects, and verify 12-way conversion and source-free recovery for every added form.
- Verify desktop Equation canvas selection highlights, caret `|`, active-region underline, child/parent slot navigation, and pointer hit-testing across multiple Linux zoom levels and Windows DPI scales; fix any verified geometry or interaction defects and reconcile the legacy `88%` accent-base caret wording in `desktop-canvas-editing` with the `100%` active-region rule.
- Validate rows 95–120 (26 samples) plus the newly added P9 rows in native Microsoft Word and MathType on the Windows 10 VM (`~/Public <-> Z:\`), editing, saving, reopening, exporting to OMML, and recording results in `docs/TESTING.md`.
- Once P9–P11 layout is finalized, regenerate desktop palette SVGs with `scripts/assets/generate_palette_icons.py`, pass `--check`, review SVG diffs, and compare rendered palette icons against canvas formulas.

## Capabilities

### New Capabilities

### Modified Capabilities
- `physics-notation`: require legible, non-colliding placement for single, wide, scripted, and nested vector/arrow/dot/tilde/bar accents and extend verified conversion coverage to the full P9 accent set.
- `desktop-canvas-editing`: align accent-base caret height rules consistently on the `100%` active-region vertical band and require aligned selection, caret, active-region underline, and pointer hit-testing across single, wide, scripted, fractional, and nested accents at multiple zoom levels and display DPI scales.

## Impact

- Shared renderer layout (`crates/eqntide/src/render/layout/`), physics fixture inventory and tests (`crates/eqntide/tests/physics/`), desktop canvas geometry/hit-testing/painting tests and fixes (`apps/desktop/src/app/canvas/`), palette SVG assets (`assets/icons/sources/`, `apps/desktop/src/palette/svg_sources/`), and documentation (`docs/TESTING.md`).
- No new runtime dependencies or external syntax changes.
