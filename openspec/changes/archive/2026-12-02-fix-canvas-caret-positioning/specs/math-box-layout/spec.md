## ADDED Requirements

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
