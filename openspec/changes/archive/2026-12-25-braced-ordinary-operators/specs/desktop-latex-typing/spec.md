# Spec Delta

## ADDED Requirements

### Requirement: Equation canvas auto-collapse and paste for braced ordinary operators
On the Equation canvas outside text runs, typing `}` after literal `<mo>{</mo>` and a single eligible math `<mo>` (any non-`Ord` operator or `.`) SHALL collapse them into `<mo lspace="0em" rspace="0em">` in one undoable edit—including inside active script brace groups—while keeping literal braces for identifiers, numbers, and sets. Canvas paste outside text runs SHALL parse braced LaTeX even without `\`, and the command popup SHALL accept `\mathord{...}` on `Enter`.

#### Scenario: Typing `3{,}14`, `1{.}000`, `2{:}3`, `a{+}b`, `x^{3{,}14}`, or `a{\times}b` directly on the Equation canvas
- **WHEN** the user types `3{,}14`, `1{.}000`, `2{:}3`, `a{+}b`, `x^{3{,}14}`, `x^{{,}}`, or `a{` followed by `\times` + `Enter` + `}b` on the Equation canvas
- **THEN** typing `}` collapses `{` + operator + `}` into a single `<mo lspace="0em" rspace="0em">` token without prematurely exiting an enclosing superscript group
- **AND** the canvas renders with zero operator spacing and exports the braced ordinary LaTeX cleanly

#### Scenario: Literal set braces on the Equation canvas remain unchanged
- **WHEN** the user types `{y}` or `{1, 2}` on the Equation canvas outside a LaTeX command group
- **THEN** the opening `{` and closing `}` remain literal brace operators rather than collapsing

#### Scenario: Pasting `3{,}14` onto the Equation canvas parses as an ordinary decimal comma
- **WHEN** the user pastes `3{,}14` onto the Equation canvas outside a text run
- **THEN** the canvas parses the pasted text as LaTeX and inserts `<mn>3</mn><mo lspace="0em" rspace="0em">,</mo><mn>14</mn>` rather than literal `{` and `}` characters

#### Scenario: Entering `\mathord{,}` in the Equation canvas command popup
- **WHEN** the user types `\mathord{,}` in the Equation canvas command popup and presses `Enter`
- **THEN** the editor inserts `<mo lspace="0em" rspace="0em">,</mo>` and exports `{,}`
