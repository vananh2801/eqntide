# desktop-latex-typing Specification

## Purpose

Enables fast, uninterrupted LaTeX command typing on the desktop Equation Canvas through buffered command input and preserves continuous keyboard focus across editor surfaces and UI controls.

## Requirements

### Requirement: Buffered raw LaTeX command input on Equation Canvas
In Math mode, a backslash (`\`) starts command entry on the Equation Canvas. The editor SHALL buffer the expression until `Enter`. Inside a Text span, a backslash SHALL be inserted as a literal character.

#### Scenario: Brace arguments do not prematurely jump into placeholder boxes
- **WHEN** the user types `\mathbb{R}` or `\math` followed by `{` while entering a command on the Equation Canvas
- **THEN** the characters remain in the active command buffer and do not jump into an incomplete structural placeholder before `Enter` is pressed

#### Scenario: Subscripts, superscripts, and spaces stay in the command buffer
- **WHEN** the user types `\int_0^1 x dx` or `\lim_{x \to 0}` after starting a command with `\` on the Equation Canvas
- **THEN** `_`, `^`, `{`, `}`, and spaces remain part of the buffered LaTeX expression without splitting into nested boxes or auto-committing early

#### Scenario: Enter commits the complete buffered LaTeX expression once
- **WHEN** the user presses `Enter` with a valid buffered expression such as `\mathbb{R}`, `\int_0^1`, or `\lim_{x \to 0}`
- **THEN** the editor parses and inserts the full MathML expression into the Equation Canvas in a single undoable step and clears the command buffer

#### Scenario: Standalone template command name still supports placeholder fallback on Enter
- **WHEN** the user types only a standalone structural template command name such as `\frac`, `\sqrt`, `\widehat`, `\vec`, `\boxed`, `\overset`, or `\pmatrix` without brace arguments and presses `Enter`
- **THEN** the editor inserts the structural template with visible placeholder boxes and wraps any active selection (without absorbing an unselected preceding token); argument-requiring non-structural commands (`\text`, `\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\hspace`, `\textstyle`, `\displaystyle`, and `\enclose`) SHALL NOT fall back to an empty node or hardcoded default on bare `Enter` and SHALL require complete, non-empty braced arguments

#### Scenario: Invalid buffered expression stays editable on Enter
- **WHEN** the user presses `Enter` on an incomplete or invalid buffered LaTeX expression
- **THEN** the editor reports the error in the bottom status bar using the unified `LaTeX error: ...` error style (without duplicating the error inside the floating command popup) and preserves the buffer with concise popup hints (`Enter insert · Esc cancel` / `No matching command — Esc to cancel`, omitting redundant `Backspace to edit`) so the user can keep editing (clearing the active error) or cancel with `Esc`

### Requirement: Command suggestion navigation and Tab name completion without committing
The Equation Canvas command popup SHALL suggest matching command names while the user types the leading command token, using `Up`/`Down` to highlight suggestions and `Tab` only to complete the highlighted command name in the buffer without committing. The suggestion list SHALL preserve manual scroll offsets and auto-scroll the highlighted suggestion into view only when the popup opens, the command buffer text changes, or `Up`/`Down` changes the selection.

#### Scenario: Tab fills the suggested command name without committing
- **WHEN** the user types `\math`, highlights `\mathbb` in the suggestion list, and presses `Tab`
- **THEN** the command buffer updates to `\mathbb` and remains open so the user can continue typing `{R}` and later commit with `Enter`

#### Scenario: Space does not commit or dismiss the command buffer
- **WHEN** the user types `\lim_{x` followed by a space on the Equation Canvas
- **THEN** the space is appended to the command buffer and the expression is not committed

#### Scenario: A space after a bare command name leaves the buffer unchanged
- **WHEN** the command buffer contains only a command name such as `\text` and the user presses Space
- **THEN** the buffer stays open with the same command name

#### Scenario: Manual scrolling in the suggestion list does not snap back to the focused row
- **WHEN** the command popup shows a scrollable list of suggestions and the user scrolls with the mouse wheel or drags the scrollbar away from the currently highlighted row
- **THEN** the suggestion list remains at the user's scrolled offset across subsequent frames without snapping back to the highlighted row

#### Scenario: Editing the command buffer or pressing Up/Down scrolls the focused suggestion into view
- **WHEN** the user has manually scrolled away from the highlighted suggestion and then edits the command textbox content (including typing, deletion, or `Tab` completion) or presses `ArrowUp` or `ArrowDown`
- **THEN** the suggestion list scrolls so the newly highlighted row is visible in the viewport

#### Scenario: Non-editing cursor movement inside the command textbox preserves the scroll offset
- **WHEN** the user has manually scrolled the suggestion list and moves the text cursor with `ArrowLeft`, `ArrowRight`, `Home`, `End`, or a pointer click inside the command textbox without altering the buffer text
- **THEN** the suggestion list keeps its current scroll offset

#### Scenario: Reopening the command popup resets the suggestion scroll to the initial selection
- **WHEN** the user scrolls down in a command popup, cancels with `Esc`, and later opens a fresh `\` command popup
- **THEN** the newly opened popup scrolls to show the initial highlighted suggestion at the top of the list rather than remaining at the previous session's scroll offset

### Requirement: Textbox cursor navigation and editing in the command popup
While the Equation Canvas `\` command popup is open, the buffered command input after the leading `\` SHALL behave as a single-line textbox supporting `ArrowLeft`, `ArrowRight`, `Home`, `End`, selection modifiers, `Delete`, `Backspace`, and clipboard shortcuts at the active cursor position.

#### Scenario: Left and Right arrows move the cursor and edit mid-buffer
- **WHEN** the user types `\frac{1}{2}`, presses `ArrowLeft` three times, and types `0` or presses `Backspace`
- **THEN** the insertion or deletion occurs at the cursor position inside the command buffer (producing `\frac{10}{2}` or `\frac{}{2}`) rather than appending to or popping from the end

#### Scenario: Home, End, and Delete operate on the popup command buffer
- **WHEN** the command buffer contains `alpa`, the user presses `Home`, moves with `ArrowRight`, and uses `Delete` or inserts `h`
- **THEN** the cursor jumps to the start/end of the command buffer and `Delete` removes the character after the cursor without affecting the underlying Equation Canvas

#### Scenario: Backspace on an empty command buffer closes the popup
- **WHEN** the command buffer after `\` is empty and the user presses `Backspace`
- **THEN** the command popup closes without modifying the Equation Canvas and returns focus to the Equation Canvas

#### Scenario: Tab places the cursor at the end of the completed command name
- **WHEN** the user types `\math`, highlights `\mathbb` in the suggestion list, and presses `Tab`
- **THEN** the command buffer updates to `mathbb` with the cursor positioned at the end so subsequent characters such as `{R}` append cleanly

### Requirement: Pointer click and selection inside the command popup textbox
Clicking or dragging inside the command popup's input textbox SHALL place the cursor or select text within the command buffer without dismissing the popup, while returning keyboard focus to the Equation Canvas when the popup closes or commits.

#### Scenario: Clicking inside the command textbox repositions the cursor without closing
- **WHEN** the command popup displays `\int_0^1` and the user clicks between `_` and `0` in the popup textbox and types `a`
- **THEN** the popup stays open, the cursor moves to the clicked character boundary, and the buffer updates to `int_a0^1`

#### Scenario: Clicking outside onto the Equation Canvas or LaTeX source dismisses the popup
- **WHEN** the command popup is open and the user clicks on the Equation Canvas outside the popup or into the `LaTeX source` box
- **THEN** the command popup closes without committing the unsubmitted buffer

#### Scenario: Committing or canceling from the popup textbox restores Equation Canvas focus
- **WHEN** the user edits inside the command popup textbox and then presses `Enter`, presses `Esc`, or clicks a suggestion item
- **THEN** the action completes (`Enter`/click commits, `Esc` discards) and keyboard focus returns immediately to the Equation Canvas

### Requirement: Initial focus on window launch and session activation
When the desktop window opens, loads an incoming equation session, or returns from non-editor tabs to the editor view, the application SHALL focus the user's configured startup focus target (`Equation canvas` or `LaTeX source`).

#### Scenario: Launching with default startup focus places caret on Equation Canvas
- **WHEN** the desktop application starts with default preferences (`startup_focus` set to `Equation canvas`)
- **THEN** the Equation Canvas receives keyboard focus immediately without requiring a pointer click

#### Scenario: Launching with LaTeX source startup focus focuses the LaTeX box
- **WHEN** the user configures `startup_focus` to `LaTeX source` and opens the desktop application or switches back to the editor tab
- **THEN** the LaTeX source editor receives keyboard focus immediately

### Requirement: Active editor surface focus retention across control interactions
The desktop application SHALL remember whether `Equation canvas` or `LaTeX source` most recently held editor focus and restore focus to that exact surface after clicking palette items, sidebar categories, matrix buttons, footer actions, or status bar controls.

#### Scenario: Clicking sidebar, matrix, or footer controls preserves Equation Canvas focus
- **WHEN** the user is typing on the Equation Canvas and clicks a sidebar category tile, palette button, `+ row`/`− row`/`+ col`/`− col`, or output target control
- **THEN** the action applies and keyboard focus immediately returns to the Equation Canvas

#### Scenario: Clicking editor controls while typing in LaTeX source preserves LaTeX focus
- **WHEN** the user is focused in the LaTeX source box and clicks a sidebar category tile, palette item, or output target control
- **THEN** the action applies and keyboard focus returns to the LaTeX source box rather than moving away or clearing focus

### Requirement: Blinking caret on focused Equation Canvas
When the Equation Canvas holds keyboard focus and cursor blinking is enabled in the active UI visuals, the canvas caret SHALL blink on the same timing rhythm as text inputs and reset immediately to visible whenever the caret moves, text is typed, or command input changes.

#### Scenario: Focused canvas caret blinks when idle and stays solid while typing
- **WHEN** the Equation Canvas is focused and idle past the active `on_duration`
- **THEN** the caret alternates between hidden and visible on the configured blink interval and resets immediately to visible upon any keystroke or caret movement

### Requirement: Argument completeness and content validation for desktop LaTeX entry
On the desktop editor (both the Equation Canvas command popup and the `LaTeX source` box), argument-requiring LaTeX commands SHALL be validated for complete, non-empty braced arguments and supported argument content before committing on `Enter` or marking `LaTeX source` valid. Errors from both surfaces SHALL use the identical diagnostic text and `LaTeX error: ...` status-bar presentation.

#### Scenario: Bare or empty-braced argument-requiring commands block Enter and show unified status feedback
- **WHEN** the user types `\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\hspace`, `\textstyle`, `\displaystyle`, or `\enclose` without complete braced arguments—or enters empty braces such as `\text{}`, `\mathbb{}`, `\mathbb{ }`, or `\operatorname{}`—and presses `Enter`
- **THEN** `Enter` is blocked, the equation remains unchanged, the popup stays open with the command buffer preserved (auto-completing a selected prefix to the canonical bare command name when matched from suggestions), and an actionable message is displayed in the bottom status bar using the unified `LaTeX error: ...` error presentation without duplicating the error inside the command popup

#### Scenario: Space-only text command remains valid
- **WHEN** the user types `\text{ }` and presses `Enter`
- **THEN** the editor commits a space-only `<mtext>` span without error

#### Scenario: Unsupported characters or nested structures inside specialized alphabet commands are blocked
- **WHEN** the user enters `\mathbb{1^2}`, `\mathbb{1}`, `\mathbb{a}`, `\mathcal{1}`, `\mathcal{a}`, `\mathscr{1}`, or `\mathfrak{1+2}` in the Equation Canvas command popup or `LaTeX source` box
- **THEN** `Enter` is blocked in the command popup (or `LaTeX source` reports an error and disables saving), both inputs display the identical `LaTeX error: ...` status-bar message explaining the allowed characters and suggesting placing exponents/subscripts outside the braces (such as `\mathbb{R}^2`), and the input remains editable

#### Scenario: General math style modifiers allow compound expressions and serialize as one command
- **WHEN** the user enters `\mathbf{x^2 + 2x - 1 = 0}`, `\mathbf{x^2}`, `\mathrm{H_2O}`, `\mathrm{m/s^2}`, `\mathit{AB}`, or `\boldsymbol{\alpha}`
- **THEN** the expression is accepted as valid, commits cleanly to the Equation Canvas, serializes back into `LaTeX source` as a single enclosing style command (such as `\mathbf{x^{2}+2x-1=0}`) rather than per-token wrappers, and remains exportable to MathType MTEF/OLE and OMML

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

### Requirement: Undo and Redo follow the focused editing surface
Undo and Redo keyboard shortcuts SHALL operate on the existing history of the focused editing surface: equation edits on Equation Canvas and text edits in LaTeX source. Ctrl+Z SHALL undo; Ctrl+Y and Ctrl+Shift+Z SHALL redo. Existing platform modifier conventions and input gating SHALL remain unchanged.

#### Scenario: Undo and Redo on Equation Canvas use equation history
- **WHEN** Equation Canvas has focus and the user presses Ctrl+Z, Ctrl+Y, or Ctrl+Shift+Z
- **THEN** the corresponding Undo or Redo action uses the equation history and synchronizes the resulting equation to LaTeX source as before

#### Scenario: Undo and Redo in LaTeX source use text history
- **WHEN** LaTeX source has focus and the user presses Ctrl+Z, Ctrl+Y, or Ctrl+Shift+Z
- **THEN** the corresponding action uses the source text history without directly dispatching a Canvas Undo or Redo
- **AND** the resulting text follows the existing validation and synchronization process, including preserving invalid drafts for editing

#### Scenario: Switching editing focus selects the corresponding history
- **WHEN** the user switches focus between LaTeX source and Equation Canvas and then invokes Undo or Redo
- **THEN** the action uses the newly focused surface's history without merging the two histories
