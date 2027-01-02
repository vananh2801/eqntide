# Spec Delta

## MODIFIED Requirements

### Requirement: Accurate caret baseline, sibling fallback, and font scaling on the Equation canvas
The Equation canvas SHALL position caret geometry relative to the active row's true baseline and placeholder reference, resolve row offsets adjacent to zero-hit children from neighboring visible siblings, render dashed placeholders for empty `<msqrt>` slots, and size the caret to match the renderer's active style scaling. Carets inside accent bases SHALL retain clearance from their decorations.

#### Scenario: Caret after a top-level wrapped fraction stays on the main baseline
- **WHEN** an equation such as `\dfrac{1}{2}` is saved and re-opened (producing `<math><mrow><mfrac>...</mfrac></mrow></math>`) and the user navigates with `ArrowRight` past the fraction
- **THEN** the caret sits to the right of the fraction using the vertical endpoints of a placeholder on the main row rather than floating at numerator height

#### Scenario: Caret before an empty fence delimiter or invisible operator does not jump to row start
- **WHEN** the caret sits in a row immediately before a zero-hit child such as the empty postfix delimiter of `\left\{ x \right.` / `\begin{cases}...\end{cases}` or an OMML `\u{2061}` operator
- **THEN** the caret x coordinate resolves from the adjacent visible sibling boundary rather than jumping to the left edge of the enclosing row

#### Scenario: Caret height matches full-size fractions, root indices, and prescripts
- **WHEN** the caret is placed inside a display/text fraction (including inside `\sqrt{\frac{1}{2}}` or a nested fraction), inside an `<mroot>` degree index, or inside `<mmultiscripts>` scripts
- **THEN** the caret uses the placeholder reference at the rendered style size (`1.0x` for display/text fraction parts unless `displaystyle="false"`, `ScriptScript` for `<mroot>` degree, and `Script`/`ScriptScript` for `<mmultiscripts>`)

#### Scenario: Caret height follows shared accent content bounds and stays compact outside
- **WHEN** the caret sits on a normal flat expression (such as `ABC`), inside the base of an accent, bar, or brace (`\hat{x}`, `\widehat{ABC}`, `\vec{x}`, `\overline{AB}`, `\underline{x}`, `\underbrace{AB}_{n}`), or immediately before or after that accent structure
- **THEN** flat-expression and outside carets use the placeholder reference on their active row without expanding to cover adjacent accents
- **AND** carets in non-empty decorative base rows span the shared 100% active-region content vertical band (excluding the decoration itself), with clearance beneath over-accents and above under-accents, while empty slots use the 76% placeholder rule

#### Scenario: Empty square root displays a placeholder under the vinculum
- **WHEN** the user deletes all content inside `\sqrt{x}` leaving an empty `<msqrt/>`
- **THEN** the Equation canvas renders a dashed placeholder box beneath the radical vinculum and places the caret inside that placeholder rather than over the radical hook

## ADDED Requirements

### Requirement: Aligned selection, caret, underline, and pointer hit-testing across zoom levels and display scales
The Equation canvas SHALL keep selection highlights, vertical carets, optional active-region underlines, and pointer click-to-caret placement aligned with rendered symbols across single, wide, scripted, fractional, and nested accents at every supported canvas zoom level and display DPI scale.

#### Scenario: Partial and full selection plus child-parent navigation across accented structures
- **WHEN** the user selects part or all of `\frac{\hat{x}}{\widehat{AB}}`, `\vec{F}_{12}`, `\hat{x}^2`, or `\dot{\vec{r}}`, or moves between child slots and parent rows at `100%`, `150%`, `200%`, or `300%` zoom and `1.0x`, `1.25x`, `1.5x`, or `2.0x` display scale
- **THEN** the selection rectangle, caret bar, and active-region underline align with the active slot's rendered bounds without drifting across fractional DPI scales or swallowing parent decorations
- **AND** clicking on bases, scripts, fraction parts, or accented characters places the caret at the matching visual boundary
