# Proposal

## Why

On the desktop Equation Canvas, standalone carets currently use a fixed single-line placeholder height centered on the baseline rather than matching the height of the active insertion region. When editing next to tall structures such as `\dfrac{1}{2}` or `x + \dfrac{1}{2x}`, or inside accented bases such as `\widehat{Abc}`, the caret looks disproportionately short compared to the selection highlight of the region being typed into.

## What Changes

- Unify both selection highlights (`selection_rect`) and non-placeholder carets (`caret_rect`) on the Equation Canvas around one shared ink-fitted vertical band (`[region.y.min(baseline - 0.45 * em_pt), (region.y + region.height).max(baseline)]`), hugging the rendered ink bounds without forced descender overhang on flat tokens (e.g., `2` in `\dfrac{1}{2}`, `1x` in `\sqrt{1x}`, `Abc` in `\widehat{Abc}`) while preserving x-height visibility for thin operators like `-` and matching full bounds on tall structures (`\dfrac{1}{2}`, `x+\dfrac{1}{2x}`).
- Resolve the active insertion region consistently across token and row carets:
  - A caret on a token inside a row container (`math`, `mrow`, `mtd`, `msqrt`, skipping transparent wrappers such as `mstyle`, `mpadded`, `mphantom`) adopts the enclosing row's vertical span (so in `x + \dfrac{1}{2x}`, carets after `x`, inside `\text{...}`, or after the fraction all span the full fraction height).
  - A caret inside a fixed-arity slot whose immediate non-wrapper parent is not a row (e.g., `<mn>2</mn>` directly inside `\dfrac{1}{2}`, or the base `<mi>x</mi>` of `\hat{x}`) uses that local slot's vertical span.
  - Inside a non-empty `<msqrt>`, the active region spans only the radicand children's content bounds, excluding the radical sign and overbar.
  - Inside decorative accent/bar/brace bases (`\hat`, `\widehat`, `\overline`, `\underbrace`, etc.), the caret spans 100% of the base content's vertical band (matching selection highlight), excluding the decoration itself.
- Preserve the existing 76% centered caret containment rule inside empty editable placeholders (`□`), as well as `text_caret` coloring when inside `<mtext>`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-canvas-editing`: Replace placeholder-sized standalone math/text carets and 88% accent-base carets with active-region ink-fitted vertical sizing matching selection bounds, and tighten selection highlights to fit rendered ink bounds without descender overhang on flat content (while preserving 76% empty-placeholder containment).

## Impact

- Desktop Equation Canvas caret geometry in `apps/desktop/src/app/canvas/geometry.rs` (and helper cleanup in `apps/desktop/src/app/canvas/` if `placeholder_metrics.rs` / `active_embellishment_base` become unused or simplified).
- Existing caret geometry tests in `apps/desktop/src/app/tests/canvas_input_tests/caret_cases.rs`, `accent_caret_cases.rs`, and `placeholder_caret_cases.rs`.
- `desktop-canvas-editing` specification delta.
