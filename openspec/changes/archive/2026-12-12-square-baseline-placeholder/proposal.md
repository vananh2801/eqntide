# Proposal

## Why

Empty structural placeholders on the desktop Equation Canvas currently reuse the Unicode geometric square glyph `□` (`U+25A1`) from `STIXTwoMath-Regular.ttf`, which is centered around the math axis (`0.932 em` wide, `0.678 em` ascent, `0.162 em` descent). Because of those symbol metrics, empty slots drop noticeably below the baseline next to letters or digits and stretch templates such as `\widehat{□}`, `\sqrt{□}`, and `x^{□}` wider than needed.

## What Changes

- Render interactive placeholder nodes (marked with `data-eqntide-placeholder="true"`) in the shared box layout engine as an exact baseline-aligned uppercase cap-height box (`asc = 0.66 em` in Display/Text, `0.71 em` in Script `ssty=1`, `0.74 em` in ScriptScript `ssty=2`, `desc = 0.0`, `0.04 em` horizontal sidebearings, without a fallback `U+25A1` glyph outline).
- Preserve existing glyph metrics (`U+25A1` / `WHITE SQUARE`) whenever a user explicitly enters literal `<mi>□</mi>` math content without the placeholder attribute.
- Paint desktop dashed placeholder outlines (`rect` shrunk past sidebearings and by half-stroke thickness on all 4 sides) so the visible outer dashed square matches `cap × cap` strictly flush from cap height down to the baseline, keeping hit-testing and 76%-height caret containment aligned.

## Capabilities

### New Capabilities

### Modified Capabilities
- `math-box-layout`: Lay out `data-eqntide-placeholder="true"` nodes with `ssty`-matched uppercase cap height on baseline (`0.66 / 0.71 / 0.74 em`, `desc = 0.0`), `0.04 em` horizontal sidebearings (`w = cap + 0.08 em`), and empty draw items, while keeping literal `<mi>□</mi>` unchanged.
- `desktop-ui-theme`: Clarify that empty structural placeholder boxes (`□`) render as baseline-aligned `1:1` cap-height squares (`0.66 em × 0.66 em` in Display/Text, `0.71 em × 0.71 em` in Script, `0.74 em × 0.74 em` in ScriptScript) matching uppercase letters at each placement level without dropping below the baseline or inheriting `U+25A1` width/descent.

## Impact

- `crates/eqntide/src/render/layout/row.rs` (placeholder box layout and `PLACEHOLDER_ATTR` detection / shared constant).
- `crates/eqntide/src/render/mod.rs` (optional layout unit tests for placeholder bounds vs literal `□`, `math_box` / interactive hit-region checks).
- `apps/desktop/src/app/events.rs` & canvas tests (`apps/desktop/src/app/tests/canvas_input_tests/`): share or align `PLACEHOLDER_ATTR` / placeholder render verification across zoom, accents, scripts, fractions, and carets.
