# Spec Delta

## ADDED Requirements

### Requirement: Fence template completion for `\left` on Equation Canvas
Typing `\left` (or `\left` with an opening delimiter prefix) in the Equation Canvas command popup SHALL suggest all supported paired, interval, bra-ket, and single-sided fence templates ahead of arrow commands. Selecting a fence suggestion with `Enter` SHALL insert the template with the caret inside its inner placeholder slot, while completing a custom `\left...\right` expression SHALL parse verbatim on `Enter`.

#### Scenario: Typing `\left` suggests all fence types and Enter focuses the inner placeholder
- **WHEN** the user opens the Equation Canvas command popup, types `\left`, and presses `Enter` (or navigates with `ArrowDown`/`ArrowUp` to another fence form such as `\left[ \right]` and presses `Enter`)
- **THEN** the popup lists all fence forms with `\left( \right)` first, and pressing `Enter` inserts the selected fence template and places the caret inside its inner placeholder slot between the delimiters

#### Scenario: Typing `\left(` keeps fence suggestions while full custom `\left(x+1\right)` parses verbatim
- **WHEN** the user types `\left(` in the command popup and presses `Enter`, vs. continuing to type `\left(x+1\right)` and pressing `Enter`
- **THEN** `\left(` inserts `\left( #? \right)` with the caret inside the placeholder slot, whereas `\left(x+1\right)` parses as a complete LaTeX expression containing `x+1`

### Requirement: Balanced `\left` and `\right` delimiter validation across desktop inputs
Both the Equation Canvas command popup and the `LaTeX source` box SHALL validate that every `\left`, `\right`, and `\middle` command has a valid delimiter token and that `\left` and `\right` delimiters are balanced within each braced scope. Any unclosed `\left` (without a matching `\right`), unmatched `\right`, or `\middle` outside `\left...\right` SHALL be rejected with the unified `LaTeX error: Invalid LaTeX command...` status-bar presentation.

#### Scenario: Unclosed `\left` in `LaTeX source` or command popup reports an error
- **WHEN** the user enters `\left`, `\left(`, `\left( x`, `\left( \frac{1}{2}`, `\left( x \right`, `x \right)`, or `{\left( x}` in the `LaTeX source` box or presses `Enter` in the Equation Canvas command popup
- **THEN** the input is rejected with an `Invalid LaTeX command...` error (marking `LaTeX source` invalid and blocking session save, or keeping the command buffer open on the canvas)
