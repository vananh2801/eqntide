## REMOVED Requirements

### Requirement: Standalone math caret matches a placeholder side
**Reason**: Standalone carets using a fixed single-line placeholder height look disproportionately short beside tall structures such as `\dfrac{1}{2}` or `x+\dfrac{1}{2x}` and diverge from the vertical height of the region being edited.
**Migration**: Replaced by active-region vertical sizing in `Non-placeholder carets match active-region vertical bounds`.

## MODIFIED Requirements

### Requirement: Contiguous span-based selection highlight on the Equation Canvas
When an active selection exists on the Equation Canvas, the desktop application SHALL paint a single contiguous selection highlight with light `2px` corner rounding from the normalized selection span, fitted vertically to the rendered ink bounds (`[y.min(baseline - 0.45 * em_pt), (y + height).max(baseline)]`), and SHALL exclude adjacent non-empty characters whose leading edge has not been crossed.

#### Scenario: Selecting multiple sibling elements renders a single continuous highlight
- **WHEN** the user selects across multiple adjacent nodes in a row or container (such as `\frac{1}{2}x^2 + 2x - 1 = 0`) via drag, `Shift+Arrow`, or `Ctrl+A`
- **THEN** the Equation Canvas paints one continuous lightly rounded (`2px`) selection rectangle spanning from the left edge of the first selected element to the right edge of the last selected element without inter-symbol gaps or stepped per-node tops and bottoms

#### Scenario: Selecting a thin operator or partial token preserves baseline alignment and character bounds
- **WHEN** the user selects a thin operator alone (such as `-` or `=`) or a character slice inside a multi-character token (such as `ab` inside `<mi>abc</mi>` or `<mtext>`)
- **THEN** a thin operator selection spans the x-height band above the baseline (`[baseline - 0.45 * em_pt, baseline]`) rather than hanging downward from the glyph stroke or adding empty descender overhang, flat digits such as `2` fit snugly to their ink bounds, and a partial token selection spans horizontally from the start character edge to the end character edge

#### Scenario: Drag selection before a character's horizontal midpoint does not include that character
- **WHEN** the user press-drags across adjacent terms and stops within the left half of a character so the caret sits at its leading edge in front of the character
- **THEN** the untouched character is excluded from the selected range and the selection highlight ends before that character until the pointer crosses its horizontal midpoint

### Requirement: Shared content bounds for accent-base carets
Inside an accent-base row, the caret SHALL span 100% of the rendered base content's vertical band (`[y.min(baseline - 0.45 * em_pt), (y + height).max(baseline)]`), excluding the decoration itself. Every insertion position on that row SHALL share the same vertical endpoints, independent of the neighboring character, and update when content grows or shrinks. Carets inside nested structural slots SHALL retain their local slot geometry.

#### Scenario: Decorative accents bars and braces share the same sizing rule
- **WHEN** the caret is on the content row of a hat, widehat, tilde, vector accent, dot accent, overline, underline, overbrace, or underbrace
- **THEN** it spans 100% of the rendered content vertical band, excluding the decoration itself, matching a selection of that base content
- **AND** the same rule applies when decorative marks occur above and below the content together

#### Scenario: Empty content inside a decoration uses placeholder sizing
- **WHEN** the content under an accent or inside a bar or brace structure is an empty editable placeholder
- **THEN** its caret follows the centered 76% placeholder rule instead of the non-empty content rule

#### Scenario: Operator limits and arrow labels keep their local style geometry
- **WHEN** the caret is in a summation or integral limit, or in a label on an extensible arrow
- **THEN** its height follows its local insertion region band at that limit or label's baseline and math style

#### Scenario: Separate characters under a hat share one caret height
- **WHEN** the base under a hat contains `a` and `b`, either in one token or separate tokens, and the caret moves after either character
- **THEN** its height and vertical center remain identical and derive from the full base row

#### Scenario: Accent-base content grows and shrinks
- **WHEN** a fraction or other tall structure is added to or removed from the base row under a hat
- **THEN** carets on that base row grow or shrink with its rendered vertical band
- **AND** a caret inside the fraction numerator or denominator uses that nested slot's local geometry

## ADDED Requirements

### Requirement: Non-placeholder carets match active-region vertical bounds
A non-placeholder Equation Canvas caret SHALL match the vertical span of the active insertion region (`[y.min(baseline - 0.45 * em_pt), (y + height).max(baseline)]`), equal to selecting that region. A token caret inside a row container SHALL adopt the enclosing row's vertical span (excluding transparent style wrappers), while a caret inside a non-empty `<msqrt>` SHALL span only the radicand children's content bounds.

#### Scenario: Caret beside or inside a fraction
- **WHEN** the equation is `\dfrac{1}{2}` or `x+\dfrac{1}{2x}`
- **THEN** a caret after `x`, after `+`, or after the fraction spans the full vertical band of the enclosing main row (matching the fraction selection height)
- **AND** a caret inside the numerator or denominator spans only that numerator or denominator slot's vertical band

#### Scenario: Caret inside text adjacent to a tall structure
- **WHEN** the caret is inside a non-empty `<mtext>` token on a row that also contains `\dfrac{1}{2}`
- **THEN** the caret keeps the active text-mode caret color while spanning the vertical band of the enclosing row

#### Scenario: Caret inside a non-empty radical excludes the radical sign
- **WHEN** the caret is inside a non-empty `\sqrt{1x}` or `\sqrt{\frac{1}{2}}`
- **THEN** its vertical endpoints match the union of the radicand children's selection bands without extending onto the radical overbar or hook
- **AND** a caret outside the radical on an enclosing row includes the full radical height

#### Scenario: Active-region caret scales with view and preserves editing behavior
- **WHEN** Zoom or display scale changes, or the user navigates, clicks, selects, or types at a non-placeholder caret
- **THEN** the caret vertical span scales with Zoom and display scale independently of output Font size
- **AND** canonical insertion positions, horizontal selection-edge alignment, and insertion destinations remain unchanged without adding placeholder nodes
