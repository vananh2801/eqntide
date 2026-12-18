# Spec Delta

## MODIFIED Requirements

### Requirement: Buffered raw LaTeX command input on Equation Canvas
In Math mode, a backslash (\) SHALL start command entry on the Equation Canvas. Ordinary expressions SHALL remain buffered until Enter. Exact \pin SHALL open pinned navigation immediately, and a following slot digit SHALL recall a saved formula without Enter. Inside a Text span, backslashes SHALL remain literal.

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

#### Scenario: Immediate recall
- **WHEN** the user types `\pin0` in Math mode with slot ten occupied
- **THEN** the canvas inserts slot ten exactly once without Enter or a trailing digit

### Requirement: Command suggestion navigation and Tab name completion without committing
The Equation Canvas SHALL suggest leading command names except exact \pin, which opens pinned navigation. Up/Down SHALL select a suggestion and Tab SHALL complete its name without committing. Manual scroll position SHALL persist until opening the popup, editing its buffer or changing the selection with Up/Down requires scrolling the active suggestion into view.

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

#### Scenario: Open and navigate pins
- **WHEN** the entire canvas command becomes `\pin`
- **THEN** the popup shows numbered previews with the first occupied slot highlighted and supports Up, Down and Enter to insert or Esc to cancel

### Requirement: Active editor surface focus retention across control interactions
The desktop SHALL remember the most recently focused editor surface and restore it after ordinary palette, sidebar, matrix, footer or status controls. Controls that open pin navigation or confirmation SHALL return focus to that surface when the overlay closes.

#### Scenario: Clicking sidebar, matrix, or footer controls preserves Equation Canvas focus
- **WHEN** the user is typing on the Equation Canvas and clicks a sidebar category tile, palette button, `+ row`/`− row`/`+ col`/`− col`, or output target control
- **THEN** the action applies and keyboard focus immediately returns to the Equation Canvas

#### Scenario: Clicking editor controls while typing in LaTeX source preserves LaTeX focus
- **WHEN** the user is focused in the LaTeX source box and clicks a sidebar category tile, palette item, or output target control
- **THEN** the action applies and keyboard focus returns to the LaTeX source box rather than moving away or clearing focus

#### Scenario: Source pin navigation temporarily owns keyboard input
- **WHEN** a focused LaTeX source editor opens pinned navigation or removal confirmation
- **THEN** the overlay receives its navigation keys and source focus returns on insertion, cancellation or completed replacement

### Requirement: Blinking caret on focused Equation Canvas
The focused Equation Canvas caret SHALL follow the active text-input blink rhythm during ordinary editing and reset to visible when the caret, text or command input changes. Pin navigation and its removal confirmation SHALL hide the caret and suspend blink scheduling until the overlay closes.

#### Scenario: Focused canvas caret blinks when idle and stays solid while typing
- **WHEN** the Equation Canvas is focused and idle past the active `on_duration`
- **THEN** the caret alternates between hidden and visible on the configured blink interval and resets immediately to visible upon any keystroke or caret movement

#### Scenario: Pin navigation suspends canvas blinking
- **WHEN** the pin picker or its removal confirmation is open
- **THEN** the canvas caret and underline remain hidden even if canvas focus is retained for keyboard routing

### Requirement: Argument completeness and content validation for desktop LaTeX entry
Ordinary desktop LaTeX entry SHALL validate complete, non-empty required arguments and supported content before committing a canvas command or accepting source as valid. Both surfaces SHALL share diagnostic text and LaTeX error status styling. Source pin substitution SHALL insert raw text first and report resulting validation errors through normal source parsing.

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

#### Scenario: Source pin substitution uses post-insertion validation
- **WHEN** Enter chooses a saved formula while source pin navigation is open in an invalid surrounding command
- **THEN** the saved LaTeX is inserted and navigation closes before normal source validation reports any remaining error

## ADDED Requirements

### Requirement: Desktop pinned command scope
The canvas SHALL reserve exact standalone `\pin` and its single digit shortcuts for Math mode. Picker navigation SHALL preserve the original selection until insertion and return focus to the canvas after insertion or cancellation.

#### Scenario: Empty digit
- **WHEN** the user types `\pin3` with slot 3 empty
- **THEN** the popup indicates the empty slot and remains available for another choice without editing the equation

#### Scenario: Cancel or revise
- **WHEN** the user presses Esc during ordinary pin navigation
- **THEN** the canvas content and selection remain intact

#### Scenario: Resume ordinary command editing
- **WHEN** the user presses Backspace immediately after opening `\pin`
- **THEN** the ordinary buffer returns to `\pi` and Enter inserts pi

#### Scenario: Literal input
- **WHEN** the user types `\pin1` inside a canvas Text span
- **THEN** the input remains literal and no pin is recalled

### Requirement: Route pasted LaTeX to the intended text box
A Paste event SHALL edit the focused LaTeX source box or the unobscured source box under the pointer before canvas paste dispatch. This SHALL dismiss pin navigation when necessary. Paste in the inline command textbox SHALL remain buffered until Enter, respecting its cursor and selection and avoiding a duplicated leading backslash at the start.

#### Scenario: Paste over the source box while navigating pins
- **WHEN** the picker is open and the user pastes LaTeX with the pointer over the unobscured source box
- **THEN** the picker closes, the source box receives the clipboard text and parsing follows normal source editing

#### Scenario: Paste into the focused command textbox
- **WHEN** the user pastes a complete command such as `\frac{a}{b}` at the start of the command textbox
- **THEN** the existing prefix is reused, the expression stays buffered and Enter inserts it once

#### Scenario: Paste while command focus is being established
- **WHEN** a Paste event arrives on the first command-entry frame
- **THEN** it updates the command buffer once without also inserting onto the canvas

### Requirement: Immediate source pin substitution
Typing \pin in the source editor SHALL immediately open the shared picker and suspend source editing. Choosing an occupied slot SHALL replace only the captured trigger with saved LaTeX, close the menu and restore source focus after the insertion. Insertion SHALL bypass surrounding-source validation and use normal parsing for status errors. Cancellation SHALL remove only the newly typed trigger. Insertion SHALL support normal source undo and Backspace.

#### Scenario: Replace a temporary trigger
- **WHEN** the user types \pin after x+ and chooses a saved fraction
- **THEN** only the temporary command is replaced by the fraction's LaTeX and the picker closes

#### Scenario: Insert in a command
- **WHEN** the source caret is at \in|t, the user types \pin and chooses xy
- **THEN** the source becomes \inxyt, the picker closes and normal parsing may report an error without blocking insertion

#### Scenario: Cancel temporary source input
- **WHEN** the user presses Esc or clicks outside a source picker opened by typing \pin
- **THEN** only that newly typed trigger is removed and existing source text is preserved

#### Scenario: Immediate source slot digit
- **WHEN** the user types \pin1 through \pin9 or \pin0, including combined input
- **THEN** the corresponding occupied slot replaces the temporary command once, while an empty slot keeps the picker available

#### Scenario: Undo and correct an insertion
- **WHEN** the user inserts a source pin and presses Ctrl+Z
- **THEN** the text before typing the trigger is restored, while Backspace immediately after insertion instead edits the inserted formula normally
