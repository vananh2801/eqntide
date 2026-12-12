# Spec Delta

## ADDED Requirements

### Requirement: Baseline-aligned square box layout for interactive placeholder slots
When a MathML leaf carries the `data-eqntide-placeholder="true"` marker attribute, the box layout engine SHALL size it at uppercase cap height for its optical script level on the baseline (`0.66 * em` for Display/Text `ssty=0`, `0.71 * em` for Script `ssty=1`, `0.74 * em` for ScriptScript `ssty=2`, `0.0` descent, and `0.04 * em` horizontal sidebearings giving `(cap + 0.08) * em` advance width) with no drawn ink items, while literal `<mi>□</mi>` or `<mo>□</mo>` tokens without that attribute retain natural font glyph metrics.

#### Scenario: Empty placeholder slots lay out at cap height on the baseline
- **WHEN** the layout engine lays out an empty placeholder node carrying `data-eqntide-placeholder="true"` in `Display`/`Text`, `Script`, or `ScriptScript` context
- **THEN** its laid-out box and interactive `HitRegion` measure `height = cap * em` (`0.66 * em`, `0.71 * em`, or `0.74 * em` respectively), `width = (cap + 0.08) * em` (`cap * em` square plus `0.04 * em` bearings), `baseline = bottom`, and emit no `U+25A1` glyph contours

#### Scenario: Accents, fractions, radicals, and scripts size tightly around the cap-height placeholder
- **WHEN** `\widehat{□}`, `\overline{□}`, `\boxed{□}`, `\sqrt{□}`, `\frac{□}{□}`, `□|_{□}^{□}`, or `x^{□}` encloses a `data-eqntide-placeholder="true"` node
- **THEN** over-accents, fraction bars, radicals, evaluation bars, and script shifts size directly around the `0.74 * em × 0.66 * em` baseline-aligned placeholder without negative-baseline descent or `U+25A1` overhang

#### Scenario: Literal square characters keep their natural font glyph bounds
- **WHEN** an equation contains `<mi>□</mi>` or `<mo>□</mo>` without `data-eqntide-placeholder="true"`
- **THEN** the layout engine lays out the `U+25A1` glyph from the symbol font with its natural font advance, ascent, and descent
