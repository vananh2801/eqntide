# Spec Delta

## ADDED Requirements

### Requirement: Anchored max-height placement for Equation canvas command popup
When the Equation canvas `\` command popup opens, the desktop SHALL clip the caret to the visible Equation canvas viewport, anchor below/above at `visible_caret.left()` when `visible_caret.height() <= 44.0` DIP or beside `visible_caret.right() + 6.0` DIP centered on `visible_caret.center().y` when taller, use `400.0` DIP width (clamped to narrow viewports) and a 5-row max viewport with standard theme row height and spacing, and lock `LEFT_TOP` with single-line `…` truncation.

#### Scenario: Normal and placeholder canvas carets open below or above without overlapping the caret
- **WHEN** the canvas caret height is at or below `44.0` DIP (such as an inline caret or empty `[ ]` placeholder) and the user types `\` to open the command popup
- **THEN** the popup opens below `visible_caret` at `visible_caret.left()` (`top = visible_caret.bottom() + 6.0` DIP clamped to viewport) when space below fits max height or exceeds space above, or above `visible_caret` at `top = visible_caret.top() - 6.0 - max_height` otherwise, without overlapping the caret or `[ ]` placeholder
- **AND** narrowing to `\frac`, hiding with `Esc`, and pressing Backspace back to `\f` keeps the command textbox at the same top-left position while only the bottom edge of the popup expands and contracts

#### Scenario: Tall caret (including clipped integral or matrix carets) aligns textbox vertically with visible caret midpoint
- **WHEN** a tall equation (`visible_caret.height() > 44.0` DIP, including when cropped by the top or bottom border of `formula-scroll`) is active and the user types `\`
- **THEN** the desktop clips the caret to the visible Equation canvas viewport before computing placement, opens the popup to the right (`popup.left() >= visible_caret.right() + 6.0` DIP within rounding) with the command textbox vertical center aligned to `visible_caret.center().y` (clamped so maximum height remains inside the window viewport), and keeps the textbox stationary across list edits and `Esc`

#### Scenario: Near-bottom canvas caret clamps maximum popup height inside the viewport without moving the textbox
- **WHEN** the canvas caret is near the bottom of the window so opening below or aligning the textbox center would extend the maximum-height popup past the bottom viewport margin, and the user types `\`, narrows to `\fr`, hides the list with `Esc`, and hits zero matches
- **THEN** the popup opens above a normal caret (or to the right of a tall caret with its top clamped so the maximum-height popup fits inside the viewport)
- **AND** the command textbox retains the same vertical and horizontal screen position across all transitions

#### Scenario: Wide command labels and list transitions keep fixed width without shifting the textbox
- **WHEN** the canvas caret is near the right edge of the window and typing, arrow scrolling, `Esc`, or zero-match edits transition between `\`, `\int` (with long labels such as `\int\nolimits_{}^{}`), `\varoint`, `\fr`, hidden lists, and zero matches
- **THEN** the popup and its command textbox keep a constant horizontal width matching `400.0` DIP plus popup frame margins, retain their locked left edge within the viewport bounds, and render every suggestion row on a single line truncated with an ellipsis (`…`) when overflowing rather than wrapping, overlapping the scrollbar, or shifting the textbox horizontally

#### Scenario: Canvas command popup caps visible rows at 5 with standard row spacing and scrolls without wrapping
- **WHEN** more than 5 candidates match in the Equation canvas `\` command popup (such as `\` or `\f`)
- **THEN** at most 5 suggestion rows are visible in the scroll viewport sized for 5 rows using standard theme row height and spacing (zero row-5 clipping or row-6 peeking) and overflowing rows truncate on a single line with `…`
- **AND** when 5 or fewer candidates match (such as `\fr`), all matching rows render without scrolling while keeping the locked textbox anchor

### Requirement: Direction-locked max-height placement for LaTeX source completion popup
When the `LaTeX source` completion popup opens, the desktop SHALL anchor strictly above or below the active row's full visual bounds (clipped to `latex-scroll`) at `400.0` DIP width (clamped to narrow viewports), use a 5-row max viewport with standard theme row height and spacing (scrolling above `5`), choose side from max height, and lock direction and left anchor per `\token` with single-line `…` truncation and side-preserving re-clamping.

#### Scenario: Source popup strictly clears the active text row across all LaTeX source font sizes and DPI scales
- **WHEN** the user types `\` in the `LaTeX source` box at any `latex_font_pt` in `LATEX_FONT_PT_RANGE` (min, default, max) and at standard or fractional DPI scales, including multiline scrolled text and glyphs with ascenders or descenders
- **THEN** the suggestion popup opens strictly above or below the full visual bounds of the active text row without overlapping any glyph in the typed line
- **AND** continues to clear the active row with its locked direction and horizontal origin as the token is narrowed (`\f` -> `\fr` -> `\fra`)

#### Scenario: Narrowing a source suggestion list never flips the popup below the LaTeX source box
- **WHEN** the user types `\` in the bottom `LaTeX source` box so the full suggestion list opens above the caret, and then continues typing `fr` so only `\frac` remains
- **THEN** the suggestion popup stays above the `LaTeX source` line rather than flipping below it over the footer controls
- **AND** pressing Backspace back to `\f` keeps the popup above the same anchor

#### Scenario: Opening a short suggestion list directly in LaTeX source uses max-height direction
- **WHEN** the user moves the caret onto `\frac` in the bottom `LaTeX source` box and presses `Ctrl+Space` when only a few candidates match
- **THEN** the desktop still evaluates placement against the maximum popup height and opens the popup above the caret rather than below it

#### Scenario: Typing within an active LaTeX source token keeps the popup horizontally anchored
- **WHEN** the user opens suggestions by typing `\` in the `LaTeX source` box and continues typing `f`, `r`, `a`
- **THEN** the popup retains its opening horizontal left edge instead of drifting rightward on each keystroke

#### Scenario: LaTeX source completion popup maintains the shared fixed width across list transitions
- **WHEN** the user opens suggestions in the `LaTeX source` box and transitions between `\`, `\int`, `\fr`, and `\f`
- **THEN** the popup maintains the same fixed `400.0` DIP inner width plus frame margins (clamped to fit narrow viewports) across all transitions

#### Scenario: LaTeX source completion popup caps visible rows at 5 and truncates overflowing rows on one line
- **WHEN** the user types `\varoint` or `\f` in the `LaTeX source` box (including narrow viewports)
- **THEN** at most 5 suggestion rows are visible at once inside a 5-row scroll viewport and every overflowing row renders on a single line ending with `…` without wrapping or overlapping the scrollbar
- **AND** narrowing to 5 or fewer candidates (such as `\fr`) renders all matching rows without scrolling while preserving the locked anchor
