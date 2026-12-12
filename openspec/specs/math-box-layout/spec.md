# math-box-layout Specification

## Purpose

Defines TeX Appendix G and OpenType `MATH` box layout behavior in the shared equation renderer while preserving MathType/OMML parity and visual compatibility with the bundled `STIXTwoText` and `STIXTwoMath` fonts.

## Requirements

### Requirement: Unified math axis height from font constants
All layout modules (`bigop`, `delimiter`, `enclosure`, `fence`, `integral`, `matrix`, `row`, `script`) SHALL obtain the mathematical axis height from `self.font_set.constants().axis_height` rather than a hardcoded constant.

#### Scenario: Axis-aligned elements share the font table axis height
- **WHEN** big operators, stretchy delimiters, evaluation bars, matrices, or horizontal strikes are laid out
- **THEN** vertical centering around the mathematical axis uses `constants.axis_height * em` and produces identical coordinates for `STIXTwoMath-Regular.ttf`

### Requirement: Style-aware inter-atom horizontal spacing
`Layout::row` and `Layout::spacing` SHALL apply *The TeXbook* (Ch. 18 / Appendix G Rule 20) inter-atom spacing conditional on `MathContext`: full `THIN` (`3/18 em`), `MED` (`4/18 em`), and `THICK` (`5/18 em`) spacing in `Display` and `Text` styles, while suppressing `MED` (`Bin`) and `THICK` (`Rel`) spacing (and non-operator `THIN` spacing) in `Script` and `ScriptScript` styles.

#### Scenario: Display and Text rows preserve standard TeX operator spacing
- **WHEN** binary operators, relations, large operators, and punctuation are laid out in `MathContext::DISPLAY` or `MathContext::TEXT`
- **THEN** adjacent atom classes receive the existing `3/18 em`, `4/18 em`, and `5/18 em` spacing

#### Scenario: Script and ScriptScript rows compact binary and relational spacing
- **WHEN** expressions such as `x^{a+b}`, `x_{i=1}`, or `A_{i,j}` are laid out inside `Script` or `ScriptScript` contexts
- **THEN** binary (`Bin`) and relational (`Rel`) operators and punctuation (`Punct`) omit `MED`/`THICK`/`THIN` inter-atom padding while retaining `THIN` spacing adjacent to `Op` atoms where TeX specifies it

### Requirement: Selective preservation of MathType/OMML parity and font-fitted geometry
Layout standardization SHALL preserve MathType/OMML full-size fraction numerators/denominators in `Display`/`Text` styles, continuous delimiter assembly, and existing stretchy arrow and contour integral assembly, and every layout adjustment MUST be visually verified against `STIXTwoText` + `STIXTwoMath` rendered sheets.

#### Scenario: Visual inspection sheets remain clean and round-trip consistent
- **WHEN** `cargo test --test export_verification -- --nocapture` renders `target/test_exports/visual/`
- **THEN** `14_roundtrip_p1.png`, `14_roundtrip_p2.png`, and `15_layout_edge_cases.png` show balanced fences, legible non-colliding sub/superscripts, and consistent `[Orig]`, `[via OMML]`, and `[via OLE/MTEF]` structure

### Requirement: Explicit stretchy fence distinction from plain delimiters
The layout engine SHALL stretch vertical delimiters only when marked as explicit stretchy fences (`stretchy="true"` or `form="prefix" | "postfix"`) or when a lone `{` or `}` sits adjacent to an `<mtable>`. Plain delimiters without those attributes and delimiters with `stretchy="false"` MUST remain at their natural glyph height.

#### Scenario: Plain parentheses around tall operators or fractions stay at natural glyph height
- **WHEN** an equation contains plain `<mo>(</mo>` and `<mo>)</mo>` without `stretchy="true"` or `form="prefix" | "postfix"` (whether paired around `\frac{1}{2}` or left unmatched after `\sum` in the same row)
- **THEN** both `(` and `)` are laid out at their natural unstretched glyph height rather than stretching to the height of `\sum` or `\frac{1}{2}`

#### Scenario: Explicit `stretchy="false"` delimiters never stretch
- **WHEN** an `<mo>` delimiter carries `stretchy="false"` (such as non-fence parentheses imported from MTEF)
- **THEN** the layout engine keeps it at its natural glyph size regardless of neighboring tall atoms

#### Scenario: Explicit `\left` and `\right` fences and table-adjacent braces preserve vertical stretching
- **WHEN** an equation uses `\left(...\right)`, single-sided `\left. ... \right)`, OMML `<m:d>` (`stretchy="true"`), or a lone `{` / `}` adjacent to an `<mtable>`
- **THEN** those delimiters stretch vertically around their enclosed span or table as before

#### Scenario: Asymmetric accents and superscripts inside `\left...\right` stretch only the exceeding side
- **WHEN** an explicit fence wraps tall one-sided content whose ascent or descent exceeds the delimiter's natural glyph reach while the opposite side stays within natural bounds (such as `\left|\overrightarrow{AB}\right|`, `\left|\vec{a}\right|`, or `\left(x^2\right)`)
- **THEN** the delimiter stretches to cover the exceeding ascent or descent while keeping the opposite side anchored to its natural glyph bound without creating empty overhang below the baseline

### Requirement: Complete interactive hit-region emission for unwrapped rows and whitespace tokens
The layout engine SHALL emit an exact `HitRegion` with the row's own baseline for a top-level `<mrow>` unwrapped under `<math>` as well as for evaluation-bar base rows, and SHALL emit non-zero line height (`asc`/`desc`) and `char_count + 1` caret x positions for whitespace-only `<mtext>` tokens.

#### Scenario: Top-level `<math><mrow>` wrapper carries an exact hit region at the main baseline
- **WHEN** the renderer lays out `<math><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac></mrow></math>` (as produced by OMML or MTEF decoding)
- **THEN** the interactive preview contains an exact `HitRegion` at path `[0]` whose baseline matches the main equation baseline (aligned with the fraction bar) rather than the numerator baseline

#### Scenario: Evaluation-bar base row retains accurate bounds without swallowing limit widths
- **WHEN** the renderer lays out a trailing evaluation bar expression such as `x|_{0}^{1}`
- **THEN** the base expression and each limit slot carry distinct `HitRegion` bounds and baselines without the bar operator region swallowing the limit widths

#### Scenario: Whitespace-only `<mtext>` preserves line height and caret boundaries
- **WHEN** the renderer lays out an `<mtext>` containing only ASCII or Unicode spaces (such as `\u{2009}` or `"  "`)
- **THEN** its `HitRegion` has non-zero height spanning the active baseline line-height and `carets.len() == char_count + 1` spanning from `x` to `x + width`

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
