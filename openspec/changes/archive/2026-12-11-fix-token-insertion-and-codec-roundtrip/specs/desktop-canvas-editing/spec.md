## ADDED Requirements

### Requirement: Typed math variables and operators stay separate across token-edge stops
When inserting math text at a caret positioned on an `<mi>` or `<mo>` token (including after `ArrowLeft`/`ArrowRight` navigation to the trailing edge of a big-operator placeholder or row), the editor SHALL splice new token nodes instead of concatenating characters into the existing `<mi>` or `<mo>` node.

#### Scenario: Typing after ArrowRight in a big operator or at row end keeps math variables italic
- **WHEN** the user inserts `\sum\limits_{#?}^{#?} #?`, enters `a` in a slot, presses `ArrowRight` onto the `<mi>a</mi>` edge, and continues typing letters
- **THEN** the editor splices separate `<mi>` tokens rather than merging them into one `<mi>` node that serializes as `\mathrm{...}`

#### Scenario: Typing punctuation or parentheses after an operator does not fuse operators
- **WHEN** the caret rests at the trailing edge of an ordinary operator `<mo>` (such as `+`) and the user types `(` or `-`
- **THEN** the editor inserts a distinct `<mo>` node instead of mutating the preceding operator's text
