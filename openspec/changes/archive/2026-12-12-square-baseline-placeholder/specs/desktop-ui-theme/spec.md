# Spec Delta

## MODIFIED Requirements

### Requirement: Transparent dashed placeholders and lightly rounded canvas overlays
Within the Equation Canvas, empty structural placeholder boxes (`□`) SHALL render with a dashed border using the active `CanvasPalette` placeholder stroke color, light `2px` corner rounding, and `0` inner fill opacity (`Color32::TRANSPARENT` over the canvas background) without painting an opaque fill patch or leaving baked synthetic square ink visible when the canvas is translucent, and selection highlights SHALL also use `2px` corner rounding.

#### Scenario: Empty structural placeholder displays an unfilled dashed box with light corner rounding
- **WHEN** an empty structural slot (`□`) is rendered on the Equation Canvas under any Light or Dark mode `CanvasPreset` or any `Canvas opacity` setting (`38%..=100%`)
- **THEN** the slot displays a dashed outline with `2px` corner rounding, no tinted background fill inside the box (`placeholder_bg` alpha is `0`), and no solid `□` glyph or extra `pal.bg` cover rectangle inside the dashed border, revealing the active opaque or translucent canvas background cleanly

#### Scenario: Placeholder box aligns with the baseline as a cap-height 1:1 square
- **WHEN** an empty placeholder slot renders beside uppercase letters or inside an accent, big operator, evaluation bar, integral, fence, or script (`ABC + \widehat{□}`, `□|_{□}^{□}`, `H|_{B}^{B}`, `\sum_{□}^{□} □`, `\int_{□}^{□} □`, `(□)`, `x^{y^{□}}`) across supported Zoom (`150%..=400%`) and display-scale values
- **THEN** the outer dashed outline spans a `1:1` square matching uppercase cap height (`0.66 em × 0.66 em` in Display/Text, `0.71 em × 0.71 em` in Script, `0.74 em × 0.74 em` in ScriptScript) sitting flush on the active row baseline (`descent = 0`) without shrinking below uppercase letters or dropping below the baseline, scales its corner radius (`<= 2px`), stroke width, and corner-symmetric dash cadence proportionally with box size, clears adjacent fence tips via its `0.04 em` horizontal sidebearings, and keeps its centered 76%-height caret strictly inside the square
