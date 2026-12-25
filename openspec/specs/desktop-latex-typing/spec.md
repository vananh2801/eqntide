# desktop-latex-typing Specification

## Purpose

Enables fast, uninterrupted LaTeX command typing on the desktop Equation canvas through buffered command input and preserves continuous keyboard focus across editor surfaces and UI controls.

## Requirements

### Requirement: Buffered raw LaTeX command input on Equation canvas
In Math mode, a backslash (\) SHALL start command entry on the Equation canvas. Ordinary expressions SHALL remain buffered until Enter. Exact \pin SHALL open pinned navigation immediately, and a following slot digit SHALL recall a saved formula without Enter. Inside a Text span, backslashes SHALL remain literal.

#### Scenario: Brace arguments do not prematurely jump into placeholder boxes
- **WHEN** the user types `\mathbb{R}` or `\math` followed by `{` while entering a command on the Equation canvas
- **THEN** the characters remain in the active command buffer and do not jump into an incomplete structural placeholder before `Enter` is pressed

#### Scenario: Subscripts, superscripts, and spaces stay in the command buffer
- **WHEN** the user types `\int_0^1 x dx` or `\lim_{x \to 0}` after starting a command with `\` on the Equation canvas
- **THEN** `_`, `^`, `{`, `}`, and spaces remain part of the buffered LaTeX expression without splitting into nested boxes or auto-committing early

#### Scenario: Enter commits the complete buffered LaTeX expression once
- **WHEN** the user presses `Enter` with a valid buffered expression such as `\mathbb{R}`, `\int_0^1`, or `\lim_{x \to 0}`
- **THEN** the editor parses and inserts the full MathML expression into the Equation canvas in a single undoable step and clears the command buffer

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
The Equation canvas SHALL suggest leading command names except exact \pin, which opens pinned navigation. Up/Down SHALL select a suggestion and Tab SHALL complete its name without committing. Manual scroll position SHALL persist until opening the popup, editing its buffer or changing the selection with Up/Down requires scrolling the active suggestion into view.

#### Scenario: Tab fills the suggested command name without committing
- **WHEN** the user types `\math`, highlights `\mathbb` in the suggestion list, and presses `Tab`
- **THEN** the command buffer updates to `\mathbb` and remains open so the user can continue typing `{R}` and later commit with `Enter`

#### Scenario: Space does not commit or dismiss the command buffer
- **WHEN** the user types `\lim_{x` followed by a space on the Equation canvas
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

### Requirement: Textbox cursor navigation and editing in the command popup
While the Equation canvas `\` command popup is open, the buffered command input after the leading `\` SHALL behave as a single-line textbox supporting `ArrowLeft`, `ArrowRight`, `Home`, `End`, selection modifiers, `Delete`, `Backspace`, and clipboard shortcuts at the active cursor position.

#### Scenario: Left and Right arrows move the cursor and edit mid-buffer
- **WHEN** the user types `\frac{1}{2}`, presses `ArrowLeft` three times, and types `0` or presses `Backspace`
- **THEN** the insertion or deletion occurs at the cursor position inside the command buffer (producing `\frac{10}{2}` or `\frac{}{2}`) rather than appending to or popping from the end

#### Scenario: Home, End, and Delete operate on the popup command buffer
- **WHEN** the command buffer contains `alpa`, the user presses `Home`, moves with `ArrowRight`, and uses `Delete` or inserts `h`
- **THEN** the cursor jumps to the start/end of the command buffer and `Delete` removes the character after the cursor without affecting the underlying Equation canvas

#### Scenario: Backspace on an empty command buffer closes the popup
- **WHEN** the command buffer after `\` is empty and the user presses `Backspace`
- **THEN** the command popup closes without modifying the Equation canvas and returns focus to the Equation canvas

#### Scenario: Tab places the cursor at the end of the completed command name
- **WHEN** the user types `\math`, highlights `\mathbb` in the suggestion list, and presses `Tab`
- **THEN** the command buffer updates to `mathbb` with the cursor positioned at the end so subsequent characters such as `{R}` append cleanly

### Requirement: Pointer click and selection inside the command popup textbox
Clicking or dragging inside the command popup's input textbox SHALL place the cursor or select text within the command buffer without dismissing the popup, while returning keyboard focus to the Equation canvas when the popup closes or commits.

#### Scenario: Clicking inside the command textbox repositions the cursor without closing
- **WHEN** the command popup displays `\int_0^1` and the user clicks between `_` and `0` in the popup textbox and types `a`
- **THEN** the popup stays open, the cursor moves to the clicked character boundary, and the buffer updates to `int_a0^1`

#### Scenario: Clicking outside onto the Equation canvas or LaTeX source dismisses the popup
- **WHEN** the command popup is open and the user clicks on the Equation canvas outside the popup or into the `LaTeX source` box
- **THEN** the command popup closes without committing the unsubmitted buffer

#### Scenario: Committing or canceling from the popup textbox restores Equation canvas focus
- **WHEN** the user edits inside the command popup textbox and then presses `Enter`, presses `Esc`, or clicks a suggestion item
- **THEN** the action completes (`Enter`/click commits, `Esc` discards) and keyboard focus returns immediately to the Equation canvas

### Requirement: Initial focus on window launch and session activation
When the desktop window opens, loads an incoming equation session, or returns from non-editor tabs to the editor view, the application SHALL focus the user's configured startup focus target (`Equation canvas` or `LaTeX source`).

#### Scenario: Launching with default startup focus places caret on Equation canvas
- **WHEN** the desktop application starts with default preferences (`startup_focus` set to `Equation canvas`)
- **THEN** the Equation canvas receives keyboard focus immediately without requiring a pointer click

#### Scenario: Launching with LaTeX source startup focus focuses the LaTeX box
- **WHEN** the user configures `startup_focus` to `LaTeX source` and opens the desktop application or switches back to the editor tab
- **THEN** the LaTeX source box receives keyboard focus immediately

### Requirement: Active editor surface focus retention across control interactions
The desktop SHALL remember the most recently focused editor surface and restore it after ordinary palette, sidebar, matrix, footer or status controls. Controls that open pin navigation or confirmation SHALL return focus to that surface when the overlay closes.

#### Scenario: Clicking sidebar, matrix, or footer controls preserves Equation canvas focus
- **WHEN** the user is typing on the Equation canvas and clicks a sidebar category tile, palette button, `+ row`/`− row`/`+ col`/`− col`, or output target control
- **THEN** the action applies and keyboard focus immediately returns to the Equation canvas

#### Scenario: Clicking editor controls while typing in LaTeX source preserves LaTeX focus
- **WHEN** the user is focused in the LaTeX source box and clicks a sidebar category tile, palette item, or output target control
- **THEN** the action applies and keyboard focus returns to the LaTeX source box rather than moving away or clearing focus

#### Scenario: Source pin navigation temporarily owns keyboard input
- **WHEN** a focused LaTeX source box opens pinned navigation or removal confirmation
- **THEN** the overlay receives its navigation keys and source focus returns on insertion, cancellation or completed replacement

### Requirement: Blinking caret on focused Equation canvas
The focused Equation canvas caret SHALL follow the active text-input blink rhythm during ordinary editing and reset to visible when the caret, text or command input changes. Pin navigation and its removal confirmation SHALL hide the caret and suspend blink scheduling until the overlay closes.

#### Scenario: Focused canvas caret blinks when idle and stays solid while typing
- **WHEN** the Equation canvas is focused and idle past the active `on_duration`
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
- **WHEN** the user enters `\mathbb{1^2}`, `\mathbb{1}`, `\mathbb{a}`, `\mathcal{1}`, `\mathcal{a}`, `\mathscr{1}`, or `\mathfrak{1+2}` in the Equation canvas command popup or `LaTeX source` box
- **THEN** `Enter` is blocked in the command popup (or `LaTeX source` reports an error and disables saving), both inputs display the identical `LaTeX error: ...` status-bar message explaining the allowed characters and suggesting placing exponents/subscripts outside the braces (such as `\mathbb{R}^2`), and the input remains editable

#### Scenario: General math style modifiers allow compound expressions and serialize as one command
- **WHEN** the user enters `\mathbf{x^2 + 2x - 1 = 0}`, `\mathbf{x^2}`, `\mathrm{H_2O}`, `\mathrm{m/s^2}`, `\mathit{AB}`, or `\boldsymbol{\alpha}`
- **THEN** the expression is accepted as valid, commits cleanly to the Equation canvas, serializes back into `LaTeX source` as a single enclosing style command (such as `\mathbf{x^{2}+2x-1=0}`) rather than per-token wrappers, and remains exportable to MathType MTEF/OLE and OMML

#### Scenario: Source pin substitution uses post-insertion validation
- **WHEN** Enter chooses a saved formula while source pin navigation is open in an invalid surrounding command
- **THEN** the saved LaTeX is inserted and navigation closes before normal source validation reports any remaining error

### Requirement: Fence template completion for `\left` on Equation canvas
Typing `\left` (or `\left` with an opening delimiter prefix) in the Equation canvas command popup SHALL suggest all supported paired, interval, bra-ket, and single-sided fence templates ahead of arrow commands. Selecting a fence suggestion with `Enter` SHALL insert the template with the caret inside its inner placeholder slot, while completing a custom `\left...\right` expression SHALL parse verbatim on `Enter`.

#### Scenario: Typing `\left` suggests all fence types and Enter focuses the inner placeholder
- **WHEN** the user opens the Equation canvas command popup, types `\left`, and presses `Enter` (or navigates with `ArrowDown`/`ArrowUp` to another fence form such as `\left[ \right]` and presses `Enter`)
- **THEN** the popup lists all fence forms with `\left( \right)` first, and pressing `Enter` inserts the selected fence template and places the caret inside its inner placeholder slot between the delimiters

#### Scenario: Typing `\left(` keeps fence suggestions while full custom `\left(x+1\right)` parses verbatim
- **WHEN** the user types `\left(` in the command popup and presses `Enter`, vs. continuing to type `\left(x+1\right)` and pressing `Enter`
- **THEN** `\left(` inserts `\left( #? \right)` with the caret inside the placeholder slot, whereas `\left(x+1\right)` parses as a complete LaTeX expression containing `x+1`

### Requirement: Balanced `\left` and `\right` delimiter validation across desktop inputs
Both the Equation canvas command popup and the `LaTeX source` box SHALL validate that every `\left`, `\right`, and `\middle` command has a valid delimiter token and that `\left` and `\right` delimiters are balanced within each braced scope. Any unclosed `\left` (without a matching `\right`), unmatched `\right`, or `\middle` outside `\left...\right` SHALL be rejected with the unified `LaTeX error: Invalid LaTeX command...` status-bar presentation.

#### Scenario: Unclosed `\left` in `LaTeX source` or command popup reports an error
- **WHEN** the user enters `\left`, `\left(`, `\left( x`, `\left( \frac{1}{2}`, `\left( x \right`, `x \right)`, or `{\left( x}` in the `LaTeX source` box or presses `Enter` in the Equation canvas command popup
- **THEN** the input is rejected with an `Invalid LaTeX command...` error (marking `LaTeX source` invalid and blocking session save, or keeping the command buffer open on the canvas)

### Requirement: Undo and Redo follow the focused editing surface
Undo and Redo keyboard shortcuts SHALL operate on the existing history of the focused editing surface: equation edits on Equation canvas and text edits in LaTeX source. Ctrl+Z SHALL undo; Ctrl+Y and Ctrl+Shift+Z SHALL redo. Existing platform modifier conventions and input gating SHALL remain unchanged.

#### Scenario: Undo and Redo on Equation canvas use equation history
- **WHEN** Equation canvas has focus and the user presses Ctrl+Z, Ctrl+Y, or Ctrl+Shift+Z
- **THEN** the corresponding Undo or Redo action uses the equation history and synchronizes the resulting equation to LaTeX source as before

#### Scenario: Undo and Redo in LaTeX source use text history
- **WHEN** LaTeX source has focus and the user presses Ctrl+Z, Ctrl+Y, or Ctrl+Shift+Z
- **THEN** the corresponding action uses the source text history without directly dispatching a Canvas Undo or Redo
- **AND** the resulting text follows the existing validation and synchronization process, including preserving invalid drafts for editing

#### Scenario: Switching editing focus selects the corresponding history
- **WHEN** the user switches focus between LaTeX source and Equation canvas and then invokes Undo or Redo
- **THEN** the action uses the newly focused surface's history without merging the two histories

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

### Requirement: Complete and reachable command suggestions
The Equation canvas command popup SHALL expose every distinct catalog command matching the case-sensitive leading prefix, without truncating the result set. Long lists SHALL scroll within a bounded viewport. Exact matches SHALL rank first; existing fence priority for `\left` SHALL remain. Filtering and scrolling SHALL preserve buffered-expression and Tab-completion behavior.

#### Scenario: Shorter fence prefix retains matches
- **WHEN** the user compares suggestions for `\lef` and `\left`
- **THEN** every command reachable for `\left` is also reachable for `\lef`, including all fence templates and matching arrows
- **AND** no result is hidden by an eight-result limit

#### Scenario: Broad prefix can reach later results
- **WHEN** more than eight commands match the current prefix, including an empty prefix after `\`
- **THEN** mouse scrolling and arrow navigation can reach every matching command within a popup that stays inside the window
- **AND** manual scrolling does not snap to the highlighted row until the buffer or keyboard selection changes

#### Scenario: Preserve exact match and case
- **WHEN** the user types `\alpha` or `\Alpha`
- **THEN** the corresponding exact lowercase or uppercase command ranks first and remains independently selectable

#### Scenario: Raw expressions remain editable
- **WHEN** the user continues from `\frac` to `\frac{1}{2}` or completes `\left(x+1\right)`
- **THEN** the complete expression remains buffered and Enter parses it verbatim rather than replacing it with a suggestion
- **AND** exact `\pin` retains immediate pinned-navigation behavior

### Requirement: Supported control-symbol and alias completion
The popup SHALL suggest supported standalone control symbols, including `\,`, `\:`, `\;` and `\!`, with meaningful labels. Supported standalone symbols and spacing aliases missing from completion SHALL be included; context-only syntax SHALL NOT be offered as an independently insertable formula. Selecting a completion SHALL preserve required-argument validation and the command's existing meaning.

#### Scenario: Punctuation command is discoverable and insertable
- **WHEN** the user types any of `\,`, `\:`, `\;` or `\!`
- **THEN** its exact spacing command is suggested and Enter inserts the corresponding spacing in one undoable operation
- **AND** Tab completes its name without committing

#### Scenario: Named spacing aliases are discoverable
- **WHEN** the user types `\thinspace`, `\medspace`, `\thickspace` or `\negthinspace`
- **THEN** the corresponding exact command is suggested and inserts the same spacing as its existing parser meaning

#### Scenario: Parser-supported standalone symbols are reachable
- **WHEN** the user types a supported standalone symbol such as `\digamma`, `\clubsuit` or `\Vert`
- **THEN** that symbol can be reached through completion even when it has no palette tile

#### Scenario: Argument and context syntax remain guarded
- **WHEN** the user completes a command requiring arguments, or types contextual syntax within a buffered expression
- **THEN** existing argument validation and raw-expression parsing continue to apply
- **AND** contextual tokens such as an unmatched `\right` are not offered as standalone insertions

### Requirement: Paced held-arrow command navigation
An initial Up/Down press SHALL immediately move one suggestion with existing wraparound. Holding that direction SHALL first repeat after 350 ms and then advance one suggestion every 100 ms, independent of operating-system repeat frequency. Releasing the key, changing direction, losing window focus, changing the buffer or dismissing the popup SHALL reset the hold. Missed frames SHALL NOT cause a burst of catch-up steps.

#### Scenario: Tap and hold timing
- **WHEN** the user presses and holds Down with suggestions available
- **THEN** selection advances once immediately, remains there before 350 ms, advances once at the first frame at or after 350 ms, and subsequently advances no faster than once per 100 ms
- **AND** each accepted step scrolls its selected row into view

#### Scenario: Native repeat events do not accelerate selection
- **WHEN** the operating system sends many repeat key events during one hold
- **THEN** command selection follows the application timing without duplicate steps from separate input routes

#### Scenario: Reset navigation ownership
- **WHEN** a held key is released, direction changes, window focus is lost, the buffer changes or the popup closes
- **THEN** the previous hold cannot continue or transfer into a newly opened popup
- **AND** a fresh direction press moves once immediately and starts a new 350 ms delay

#### Scenario: Delayed rendering does not skip multiple suggestions
- **WHEN** rendering resumes after several repeat intervals elapsed during a hold
- **THEN** at most one repeat step occurs in that frame and the next repeat waits another 100 ms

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
