# Design

## Context

See `proposal.md` for motivation and scope. P4–P8 (`refine-physics-layout-and-measurements`) is archived and committed; `crates/eqntide/tests/physics/forms.tsv` now holds 121 rows (0–120), with `crates/eqntide/tests/physics/reference.rs` providing automated side-by-side `pdflatex` vs EqnTide PNG comparison.

In `crates/eqntide/src/latex/extensions/native.rs`, pairs such as `\bar`/`\overline`, `\tilde`/`\widetilde`, and `\vec`/`\overrightarrow` share the same `<mover>` representation, so `crates/eqntide/src/render/layout/embellish.rs` determines compact vs wide geometry from the laid-out base box. Early static inspection highlights three areas to scrutinize against real TeX images in P9:
1. Stacked accents (`\dot{\vec{r}}`): when an inner arrow emits a glyph item, `top_accent_attachment_of_box` sees multiple glyphs and falls back to `w / 2.0 + 0.35 * ic` (where `ic` reads the trailing glyph).
2. Wide vs compact detection for `\tilde`/`\widetilde` (`content_w > 0.65 * em` vs `multi_glyph` used by P4 hats) and overbar width/placement for `\bar{x}` vs `\overline{AB}`.
3. Script clearance and kerning on accented bases (`\vec{F}_{12}`, `\hat{x}^2`).

On the desktop canvas (`apps/desktop/src/app/canvas/`), `geometry.rs`, `hit_test.rs`, and `painting.rs` drive selection rects, caret `|`, active-region underlines, and pointer hit-testing. `openspec/specs/desktop-canvas-editing/spec.md` still retains an older `88%` accent-base caret wording alongside the newer `100%` active-region rule implemented in `geometry.rs`.

## Goals / Non-Goals

**Goals:**
- Expand `crates/eqntide/tests/physics/forms.tsv` with the missing P9 accent/vector expressions so they automatically receive `pdflatex` side-by-side comparison, 12-way conversion matrix testing, source-free recovery checks, and inclusion in the Windows 10 VM Word/MathType run.
- Make minimal, evidence-driven layout adjustments in P9 only where TeX comparison images reveal real defects, preserving P4 hat geometry as the reference benchmark.
- Cover single, wide, scripted, fractional, and nested accent interaction geometry in desktop automated tests across zoom (`100%`, `150%`, `200%`, `300%`) and display scale (`1.0x`, `1.25x`, `1.5x`, `2.0x`), backed by real visual inspection on Linux and Windows 10 VM.
- Batch Windows 10 VM verification (P10 Windows DPI desktop checks + P11 Word/MathType roundtrip on rows 95–120 plus newly added P9 rows via `~/Public <-> Z:\`) after P9/P10 code settles, then regenerate and verify palette SVGs once layout is frozen.

**Non-Goals:**
- Changing LaTeX syntax, introducing new accent commands, or altering P4 hat proportions.
- Rewriting unrelated layout modules or palette artwork beyond what `scripts/assets/generate_palette_icons.py` updates from the finalized renderer.
- Starting chemistry support (separate future change).

## Decisions

- **Single unified change for P9–P11 + palette SVGs**: P9 layout metrics directly affect P10 canvas hit regions and P11 Word/MathType EMF/OMML verification, and palette SVGs must only be regenerated once layout is final. Keeping them in one ordered change prevents churn and duplicate Windows VM passes. *Alternative considered*: splitting P9+P10 from P11+SVG into two sequential changes (rejected to avoid redoing VM verification and icon regeneration).
- **Add missing P9 expressions into `forms.tsv` and include them in P11**: Adding `\vec{\omega}`, `\overleftrightarrow{AB}`, `\tilde{x}`, `\widetilde{ABC}`, `\bar{x}`, `\overline{AB}`, `\hat{x}^2`, and `\dot{\vec{r}}` to `forms.tsv` reuses the existing `reference.rs` PDF comparison harness and 12-way conversion matrix with zero custom harness duplication, and lets P11 validate both the 26 P4–P8 school rows (95–120) and the new P9 accent rows in a single Word/MathType pass. *Alternative considered*: ad-hoc comparison script for P9 and strictly 26 rows in P11 (rejected because `\dot{\vec{r}}` and `\overleftrightarrow{AB}` benefit from full 12-way and native MathType roundtrip coverage).
- **Evidence-only layout edits in P9 and P10**: Follow the rule "only adjust when visual evidence shows a defect" to avoid over-tuning layout constants. Any accepted layout or canvas fix must carry a regression unit test.
- **Reconcile `desktop-canvas-editing` spec wording**: Update the stale `88%` mention to match the `100%` active-region band rule unless visual QA at P10 proves a different clearance is needed.

## Risks / Trade-offs

- **Nested accent roundtrip in OMML/MathType (`\dot{\vec{r}}`)** -> MathType embellishment limits or OMML nested `<m:acc>` behavior may surface during 12-way matrix or Windows VM testing. Mitigation: run offline 12-way matrix immediately after adding rows to `forms.tsv` before entering the VM pass, and record any native MathType host limitation honestly in `docs/TESTING.md`.
- **Fractional Windows DPI rounding (`125%`, `150%`)** -> Sub-pixel raster alignment under `desktop-canvas-crisp-zoom` can introduce 1px caret/underline offset relative to painted glyphs. Mitigation: test both logical-point geometry invariants in unit tests and real screenshots on Windows 10 VM at fractional DPI.
- **Palette SVG churn** -> Modifying `embellish.rs` can shift multiple accent/template palette icons. Mitigation: defer `generate_palette_icons.py` until P9–P11 are complete, inspect the full SVG diff, and visually compare palette buttons against canvas output in the desktop app.
