# Spec Delta

## ADDED Requirements

### Requirement: Caret containment in rendered empty placeholders
For an empty editable placeholder, including the empty equation root, the Equation Canvas SHALL draw a vertically centered caret at 76% of the actual box height, with 12% padding at each end and a small left inset. The caret SHALL remain inside the box across Zoom and display-scale changes, including empty placeholders inside accented content. Placement SHALL NOT introduce equation content.

#### Scenario: Empty equation on startup
- **WHEN** the desktop editor opens with an empty equation and the canvas caret is visible
- **THEN** the caret sits inside the dashed placeholder near its left edge, centered vertically at 76% of the box height
- **AND** the equation remains empty

#### Scenario: Returning to an empty equation
- **WHEN** deletion, cut, clearing the LaTeX source, loading an empty equation, undo, or redo leaves the active equation empty
- **THEN** its visible caret uses the same contained placement as the initial empty equation
- **AND** an empty wrapped row behaves the same as an empty root

#### Scenario: Empty structural slots retain local placement
- **WHEN** the caret enters an empty numerator, denominator, radical body, root index, script, fenced body, or matrix cell by keyboard navigation or a click
- **THEN** it sits inside that slot's dashed placeholder using the slot's local position and size
- **AND** typing inserts into that slot

#### Scenario: Containment survives view changes
- **WHEN** Zoom or display scale changes while a placeholder caret is visible
- **THEN** both caret endpoints and its stroke remain within the displayed placeholder
- **AND** changing output Font size alone does not move or resize the caret

### Requirement: Standalone math caret matches a placeholder side
A standalone math caret SHALL have the same vertical endpoints as the side of a hypothetical empty placeholder at that insertion position's baseline and math style, except inside accent-base rows, which use their shared rendered content bounds. The canvas SHALL draw only the caret there. Adjacent tall structures SHALL NOT stretch or vertically shift an exterior caret away from that reference.

#### Scenario: Caret beside a fraction
- **WHEN** the caret sits immediately before or after a fraction such as `\frac{1}{2}` or `\dfrac{1}{2}` on the main row
- **THEN** its top and bottom match a placeholder inserted on that main row at the same position
- **AND** it does not inherit the numerator baseline, denominator baseline, or full fraction height

#### Scenario: Caret beside other tall structures
- **WHEN** the caret sits outside a radical, script structure, matrix, stretchy fence, over-accent, underline, or brace
- **THEN** its vertical endpoints match a placeholder on the active insertion row rather than the neighboring structure's bounds

#### Scenario: Ordinary tokens and nested styles share the reference
- **WHEN** a standalone math caret is inside or beside ordinary tokens, a non-empty fraction slot, a superscript, a subscript, a root index, a limit, or a matrix cell
- **THEN** its vertical endpoints follow a hypothetical placeholder at that position's local baseline and rendered math style
- **AND** the reference scales with Zoom and display scale while remaining independent of output Font size

#### Scenario: Changing caret geometry preserves editing behavior
- **WHEN** the user navigates, clicks, extends a selection, or types at a standalone caret
- **THEN** canonical insertion positions, horizontal selection-edge alignment, and insertion destinations remain consistent with the existing editor behavior
- **AND** no placeholder is added to the equation, LaTeX output, saved document, or export solely to determine caret geometry

### Requirement: Shared content bounds for accent-base carets
Inside an accent-base row, the caret SHALL use 88% of the full rendered content height with symmetric vertical padding. Every insertion position on that row SHALL share the same vertical endpoints, independent of the neighboring character. These endpoints SHALL update when content grows or shrinks. Carets inside nested structural slots SHALL retain their local slot geometry.

#### Scenario: Decorative accents bars and braces share the same sizing rule
- **WHEN** the caret is on the content row of a hat, widehat, tilde, vector accent, dot accent, overline, underline, overbrace, or underbrace
- **THEN** it uses 88% of the full rendered content height, excluding the decoration itself, centered vertically with 6% padding at each end and clearance from the decoration
- **AND** the same rule applies when decorative marks occur above and below the content together

#### Scenario: Empty content inside a decoration uses placeholder sizing
- **WHEN** the content under an accent or inside a bar or brace structure is an empty editable placeholder
- **THEN** its caret follows the centered 76% placeholder rule instead of the non-empty content's 88% rule

#### Scenario: Operator limits and arrow labels keep their local style geometry
- **WHEN** the caret is in a summation or integral limit, or in a label on an extensible arrow
- **THEN** its height follows a placeholder at that local insertion baseline and math style rather than the 88% decorative-content rule

#### Scenario: Separate characters under a hat share one caret height
- **WHEN** the base under a hat contains `a` and `b`, either in one token or separate tokens, and the caret moves after either character
- **THEN** its height and vertical center remain identical and derive from the full base row

#### Scenario: Accent-base content grows and shrinks
- **WHEN** a fraction or other tall structure is added to or removed from the base row under a hat
- **THEN** carets on that base row grow or shrink with its rendered height while staying vertically centered within its content bounds
- **AND** a caret inside the fraction numerator or denominator uses that nested slot's local geometry

## MODIFIED Requirements

### Requirement: Accurate caret baseline, sibling fallback, and font scaling on the Equation Canvas
The Equation Canvas SHALL position caret geometry relative to the active row's true baseline and placeholder reference, resolve row offsets adjacent to zero-hit children from neighboring visible siblings, render dashed placeholders for empty `<msqrt>` slots, and size the caret to match the renderer's active style scaling. Carets inside accent bases SHALL retain clearance from their decorations.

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
- **AND** carets in non-empty decorative base rows use the shared 88% content-height rule, with clearance beneath over-accents and above under-accents, while empty slots use the 76% placeholder rule

#### Scenario: Empty square root displays a placeholder under the vinculum
- **WHEN** the user deletes all content inside `\sqrt{x}` leaving an empty `<msqrt/>`
- **THEN** the Equation Canvas renders a dashed placeholder box beneath the radical vinculum and places the caret inside that placeholder rather than over the radical hook
