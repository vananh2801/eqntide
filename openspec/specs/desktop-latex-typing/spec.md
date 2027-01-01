# desktop-latex-typing Specification

## Purpose

Enables fast, uninterrupted LaTeX command typing on the desktop Equation canvas through buffered command input and preserves continuous keyboard focus across editor surfaces and UI controls.

## Requirements

### Requirement: Buffered raw LaTeX command input on Equation canvas
In Math mode, a backslash (\) SHALL start command entry on the Equation canvas. Ordinary expressions SHALL remain buffered until committed with `Enter` while the suggestion list is closed. Exact \pin SHALL open pinned navigation immediately, and a following slot digit SHALL recall a saved formula without Enter. Inside a Text span, backslashes SHALL remain literal.

#### Scenario: Brace arguments do not prematurely jump into placeholder boxes
- **WHEN** the user types `\mathbb{R}` or `\math` followed by `{` while entering a command on the Equation canvas
- **THEN** the characters remain in the active command buffer and do not jump into an incomplete structural placeholder before `Enter` is pressed with the suggestion list closed

#### Scenario: Subscripts, superscripts, and spaces stay in the command buffer
- **WHEN** the user types `\int_0^1 x dx` or `\lim_{x \to 0}` after starting a command with `\` on the Equation canvas
- **THEN** `_`, `^`, `{`, `}`, and spaces remain part of the buffered LaTeX expression without splitting into nested boxes or auto-committing early

#### Scenario: Enter commits the complete buffered LaTeX expression once
- **WHEN** the suggestion list is closed and the user presses `Enter` with a valid buffered expression such as `\mathbb{R}`, `\int_0^1`, or `\lim_{x \to 0}`
- **THEN** the editor parses and inserts the full MathML expression into the Equation canvas in a single undoable step and clears the command buffer

#### Scenario: Standalone template command name still supports placeholder fallback on Enter
- **WHEN** the suggestion list is closed and the user presses `Enter` on an empty structural template such as `\frac{}{}`, `\sqrt{}`, `\sqrt[]{}`, `\left(  \right)`, `\begin{pmatrix}  &  \\  &  \end{pmatrix}`, or a bare structural command name such as `\frac`, `\sqrt`, `\widehat`, `\vec`, `\boxed`, `\overset`, or `\pmatrix`
- **THEN** the editor inserts the structural template with visible placeholder boxes and wraps any active selection (without absorbing an unselected preceding token); argument-requiring non-structural commands (`\text`, `\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\mathord`, `\hspace`, `\textstyle`, `\displaystyle`, and `\enclose`) SHALL NOT fall back to an empty node or hardcoded default on commit and SHALL require complete, non-empty braced arguments

#### Scenario: Invalid buffered expression stays editable on Enter
- **WHEN** the suggestion list is closed and the user presses `Enter` on an incomplete or invalid buffered LaTeX expression
- **THEN** the editor reports the error in the bottom status bar using the unified `LaTeX error: ...` error style (without duplicating the error inside the floating command popup) and preserves the buffer with concise popup hints so the user can keep editing (clearing the active error) or cancel with `Esc`

#### Scenario: Immediate recall
- **WHEN** the user types `\pin0` in Math mode with slot ten occupied
- **THEN** the canvas inserts slot ten exactly once without Enter or a trailing digit

### Requirement: Command suggestion navigation and Enter completion without committing
The Equation canvas command popup SHALL suggest matches for the active `\token` except `\pin` (filtering redundant templates on non-empty bounds/args and replacing empty frames), opening on edits or `Ctrl+Space`. When open, `Up`/`Down` navigate, `Enter`/click accept and close, and `Esc` hides the list. `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` SHALL jump empty `[]`/`{}` slots instead, while `Tab`/`Shift+Tab` stays a focus-locked no-op. Manual scroll persists until selection or edits scroll it.

#### Scenario: Tab stays a no-op while Enter fills the suggested command name without committing
- **WHEN** the user types `\math`, highlights `\mathbb` in the open suggestion list, presses `Tab`, and then presses `Enter`
- **THEN** `Tab` does NOT accept `\mathbb`, insert `\t`, or leave command-textbox focus (leaving `math` and the open suggestion list unchanged), `Enter` updates the command buffer to `\mathbb{}` with the caret inside `{}` (`\mathbb{|}`) and closes the suggestion list without committing or flashing an error, and the user can type `R` and press `Enter` to commit `\mathbb{R}`

#### Scenario: Selecting an indefinite symbol with Enter closes the list before a second Enter commits
- **WHEN** the user types `\int`, selects `\int` (without limits) in the open suggestion list, and presses `Enter`
- **THEN** the buffer holds `\int`, the suggestion list closes without committing to the canvas, and pressing `Enter` again commits `\int` (or typing ` x dx` then `Enter` commits `\int x dx`)

#### Scenario: Nested backslash tokens inside longer expressions receive suggestions
- **WHEN** the user types `\lim_{x \t` or `\frac{\al` in the Equation canvas command buffer
- **THEN** the suggestion list opens for the active nested token (`\t` or `\al`), accepting `\to` or `\alpha` replaces only that nested token (`\lim_{x \to` or `\frac{\alpha`), and the suggestion list closes so the user can finish the expression and commit with `Enter`

#### Scenario: Esc closes the suggestion list first and cancels the popup when the list is already closed
- **WHEN** the suggestion list is open in the Equation canvas command popup and the user presses `Esc` once, and then presses `Esc` a second time
- **THEN** the first `Esc` hides only the suggestion list while keeping the command buffer open and editable, and the second `Esc` discards the buffer, closes the command popup, and returns focus to the Equation canvas

#### Scenario: Caret movement does not reopen a dismissed suggestion list while Ctrl+Space reopens it on a token
- **WHEN** the suggestion list has been closed after accepting `\int` and the user presses `ArrowLeft` then `ArrowRight` or clicks inside the textbox, versus pressing `Ctrl+Space` while the caret is on `\int`
- **THEN** moving the caret or clicking keeps the suggestion list closed, whereas pressing `Ctrl+Space` on `\int` reopens the suggestion list for `\int` (and pressing `Ctrl+Space` when the caret is not on a `\token`, such as inside `\frac{1|}`, does not open it)

#### Scenario: Mid-word Ctrl+Space replaces the full control word and preserves trailing arguments on Equation canvas
- **WHEN** the user moves the caret mid-word inside the Equation canvas command buffer (`\to|k`, `\in|t`, `\|frac{1}{2}`, `\in|t_{1}^{2}`, `\sq|rt[3]{x}`) or inside an empty trailing template frame (`\int_{|}^{}`, `\fra|c{}{}`), presses `Ctrl+Space`, and accepts a suggestion
- **THEN** non-empty bounds/delimiters hide redundant bound or multi-slot templates and replace only the control word without trailing letters or duplicate slots, empty frames replace the entire frame cleanly, and the suggestion list closes

#### Scenario: Space does not commit or dismiss the command buffer
- **WHEN** the user types `\lim_{x` followed by a space on the Equation canvas
- **THEN** the space is appended to the command buffer and the expression is not committed

#### Scenario: A space after a bare command name leaves the buffer unchanged
- **WHEN** the command buffer contains only a bare leading alphabetic command name such as `\text` while the suggestion list is open and the user presses Space
- **THEN** the buffer stays open with the same command name

#### Scenario: Manual scrolling in the suggestion list does not snap back to the focused row
- **WHEN** the command popup shows a scrollable list of suggestions and the user scrolls with the mouse wheel or drags the scrollbar away from the currently highlighted row
- **THEN** the suggestion list remains at the user's scrolled offset across subsequent frames without snapping back to the highlighted row

#### Scenario: Editing the command buffer or pressing Up/Down scrolls the focused suggestion into view
- **WHEN** the user has manually scrolled away from the highlighted suggestion and then edits the command textbox content or presses `ArrowUp` or `ArrowDown`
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
While the Equation canvas `\` command popup is open, the buffered command input after the leading `\` SHALL behave as a single-line textbox supporting `ArrowLeft`, `ArrowRight`, `Home`, `End`, selection modifiers, `Delete`, `Backspace`, and clipboard shortcuts at the active cursor position, with `Ctrl+ArrowRight` and `Ctrl+ArrowLeft` (without `Shift` or `Alt`) dedicated to cycling empty `[]` and `{}` placeholder slots.

#### Scenario: Left and Right arrows move the cursor and edit mid-buffer
- **WHEN** the user types `\frac{1}{2}`, presses `ArrowLeft` three times, and types `0` or presses `Backspace`
- **THEN** the insertion or deletion occurs at the cursor position inside the command buffer (producing `\frac{10}{2}` or `\frac{}{2}`) rather than appending to or popping from the end

#### Scenario: Home, End, and Delete operate on the popup command buffer
- **WHEN** the command buffer contains `alpa`, the user presses `Home`, moves with `ArrowRight`, and uses `Delete` or inserts `h`
- **THEN** the cursor jumps to the start/end of the command buffer and `Delete` removes the character after the cursor without affecting the underlying Equation canvas

#### Scenario: Backspace on an empty command buffer closes the popup
- **WHEN** the command buffer after `\` is empty and the user presses `Backspace`
- **THEN** the command popup closes without modifying the Equation canvas and returns focus to the Equation canvas

#### Scenario: Ctrl+Arrow jumps empty placeholders while Tab stays a no-op in the command buffer
- **WHEN** the user enters `\sqrt[|]{} + \frac{1}{}` in the Equation canvas command buffer and presses `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, and `Ctrl+ArrowLeft` (or presses `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` on `\{\} + \[\] + \text{ } + \frac{1}{2}` with no empty placeholders, or presses `Tab`/`Shift+Tab`)
- **THEN** `Ctrl+ArrowRight` and `Ctrl+ArrowLeft` jump forward and backward with wraparound across empty unescaped `[]` and `{}` slots (`\sqrt[]{|}` -> `\frac{1}{|}` -> `\sqrt[|]{}` -> `\frac{1}{|}`), closing suggestions if the caret moves off a valid token, while escaped delimiters, `\text{ }`, and buffers without empty slots leave the caret unchanged without word-jumping or closing the popup; `Tab` and `Shift+Tab` leave the buffer, caret, suggestion list, and command-textbox focus unchanged without inserting `\t`; accepting `\mathbb` via `Enter` or click places the cursor inside `{}` and slotless `\alpha` places the cursor at the end

### Requirement: Pointer click and selection inside the command popup textbox
Clicking or dragging inside the command popup's input textbox SHALL place the cursor or select text within the command buffer without dismissing the popup, while returning keyboard focus to the Equation canvas when the popup closes or commits.

#### Scenario: Clicking inside the command textbox repositions the cursor without closing
- **WHEN** the command popup displays `\int_0^1` and the user clicks between `_` and `0` in the popup textbox and types `a`
- **THEN** the popup stays open, the cursor moves to the clicked character boundary, and the buffer updates to `int_a0^1`

#### Scenario: Clicking outside onto the Equation canvas or LaTeX source dismisses the popup
- **WHEN** the command popup is open and the user clicks on the Equation canvas outside the popup or into the `LaTeX source` box
- **THEN** the command popup closes without committing the unsubmitted buffer

#### Scenario: Committing or canceling from the popup textbox restores Equation canvas focus
- **WHEN** the user clicks a suggestion item in the command popup, versus pressing `Enter` or `Esc` when the suggestion list is closed
- **THEN** clicking a suggestion inserts the snippet into the buffer, closes the suggestion list, and keeps focus in the command textbox, whereas committing with `Enter` or canceling with `Esc` when the list is closed completes the action and returns keyboard focus immediately to the Equation canvas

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
- **WHEN** the suggestion list is closed and the user presses `Enter` on bare `\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\mathord`, `\hspace`, `\textstyle`, `\displaystyle`, or `\enclose`—or on empty braces such as `\text{}`, `\mathbb{}`, `\mathbb{ }`, `\mathord{}`, or `\operatorname{}`
- **THEN** commit is blocked, the equation remains unchanged, the command popup stays open with the buffer preserved, and an actionable message is displayed in the bottom status bar using the unified `LaTeX error: ...` error presentation without duplicating the error inside the command popup

#### Scenario: Space-only text command remains valid
- **WHEN** the user types `\text{ }` with the suggestion list closed and presses `Enter`
- **THEN** the editor commits a space-only `<mtext>` span without error

#### Scenario: Unsupported characters or nested structures inside specialized alphabet commands are blocked
- **WHEN** the user enters `\mathbb{1^2}`, `\mathbb{1}`, `\mathbb{a}`, `\mathcal{1}`, `\mathcal{a}`, `\mathscr{1}`, or `\mathfrak{1+2}` in the Equation canvas command popup (committing with the suggestion list closed) or `LaTeX source` box
- **THEN** commit is blocked in the command popup (or `LaTeX source` reports an error and disables saving), both inputs display the identical `LaTeX error: ...` status-bar message explaining the allowed characters and suggesting placing exponents/subscripts outside the braces (such as `\mathbb{R}^2`), and the input remains editable

#### Scenario: General math style modifiers allow compound expressions and serialize as one command
- **WHEN** the user enters `\mathbf{x^2 + 2x - 1 = 0}`, `\mathbf{x^2}`, `\mathrm{H_2O}`, `\mathrm{m/s^2}`, `\mathit{AB}`, or `\boldsymbol{\alpha}`
- **THEN** the expression is accepted as valid, commits cleanly to the Equation canvas, serializes back into `LaTeX source` as a single enclosing style command (such as `\mathbf{x^{2}+2x-1=0}`) rather than per-token wrappers, and remains exportable to MathType MTEF/OLE and OMML

#### Scenario: Source pin substitution uses post-insertion validation
- **WHEN** Enter chooses a saved formula while source pin navigation is open in an invalid surrounding command
- **THEN** the saved LaTeX is inserted and navigation closes before normal source validation reports any remaining error

### Requirement: Fence template completion for `\left` on Equation canvas
Typing `\left` (or `\left` with an opening delimiter prefix) in the Equation canvas command popup SHALL suggest all supported fence templates ahead of arrow commands. Accepting a fence suggestion while the list is open SHALL insert its paired delimiter snippet with the caret inside and close the list; pressing `Enter` when the list is closed SHALL commit either the empty fence template with a visual placeholder slot or the completed custom `\left...\right` expression verbatim.

#### Scenario: Typing `\left` suggests all fence types and Enter focuses the inner placeholder
- **WHEN** the user opens the Equation canvas command popup, types `\left`, presses `Enter` on `\left( \right)` (or navigates to `\left[ \right]` and presses `Enter`), and then presses `Enter` again without typing inner content
- **THEN** the popup lists all fence forms with `\left( \right)` first, the first `Enter` inserts `\left(  \right)` into the buffer with the caret inside and closes the suggestion list, and the second `Enter` commits the fence template onto the canvas with the caret inside its inner placeholder slot

#### Scenario: Typing `\left(` keeps fence suggestions while full custom `\left(x+1\right)` parses verbatim
- **WHEN** the user types `\left(`, accepts `\left( \right)`, types `x+1` inside the delimiters, and presses `Enter` (or types `\left(x+1\right)` directly and presses `Enter` with the list closed)
- **THEN** `\left(x+1\right)` parses and commits verbatim as a fenced expression containing `x+1`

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
The desktop command suggestion list SHALL expose every distinct catalog command matching the active case-sensitive `\token` prefix without truncating the result set, including expanded palette-aligned templates for roots, big operators/limits, `\begin{...}` environments, matrices, number sets, labeled decorations, `\mathord`, and enclosures. Long lists SHALL scroll within a bounded viewport, exact matches SHALL rank first, and `\left` fence priority SHALL remain.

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

#### Scenario: Expanded template families are discoverable by prefix
- **WHEN** the user types `\sqrt`, `\int`, `\sum`, `\lim`, `\begin`, `\vmatrix`, `\mathbb`, `\overbrace`, `\xrightarrow`, `\mathord`, or `\enclose`
- **THEN** the matching catalog templates (including `\sqrt[]{}`, stacked and `\nolimits` integral/sum/big-op bounds, `\lim_{ \rightarrow }`, full `\begin{...}` environment blocks, `\mathbb{R}`/`\mathbb{Z}`/`\mathbb{N}`/`\mathbb{Q}`/`\mathbb{C}`, labeled brace/arrow forms, `\mathord`, and enclosure presets) are suggested and insertable

#### Scenario: Raw expressions remain editable
- **WHEN** the user continues from `\frac` to `\frac{1}{2}` or completes `\left(x+1\right)`
- **THEN** the complete expression remains buffered and committing with `Enter` (when the suggestion list is closed) parses it verbatim rather than replacing it with a suggestion
- **AND** exact `\pin` retains immediate pinned-navigation behavior

### Requirement: Supported control-symbol and alias completion
The suggestion list SHALL suggest supported standalone control symbols (`\,`, `\:`, `\;`, `\!`) and spacing aliases with meaningful labels. Context-only tokens (`\limits`, `\nolimits`, `\right`, `\middle`) SHALL NOT be offered as standalone leading canvas insertions, while remaining available for nested canvas tokens and the LaTeX source box. Selecting a completion SHALL preserve required-argument validation and existing meaning.

#### Scenario: Punctuation command is discoverable and insertable
- **WHEN** the user types any of `\,`, `\:`, `\;` or `\!` in the Equation canvas command popup, accepts it with `Enter` or click to close the list, and presses `Enter`
- **THEN** its exact spacing command is suggested, the first `Enter` or click completes it in the buffer and closes the list (while `Tab` does not accept it), and committing with `Enter` inserts the corresponding spacing in one undoable operation

#### Scenario: Named spacing aliases are discoverable
- **WHEN** the user types `\thinspace`, `\medspace`, `\thickspace` or `\negthinspace`
- **THEN** the corresponding exact command is suggested and inserts the same spacing as its existing parser meaning

#### Scenario: Parser-supported standalone symbols are reachable
- **WHEN** the user types a supported standalone symbol such as `\digamma`, `\clubsuit` or `\Vert`
- **THEN** that symbol can be reached through completion even when it has no palette tile

#### Scenario: Argument and context syntax remain guarded
- **WHEN** the user searches for `\right`, `\middle`, `\limits`, or `\nolimits` as a standalone leading command on the Equation canvas versus inside a nested canvas expression or in the LaTeX source box
- **THEN** contextual tokens are excluded from standalone leading canvas suggestions and offered only in non-standalone contexts, while existing argument validation and raw-expression parsing continue to apply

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

### Requirement: LaTeX source box command autocomplete
Typing or editing a `\token` in the focused LaTeX source box (except `\pin`) SHALL open a caret-anchored catalog suggestion list (including contextual commands). `Ctrl+Space` SHALL reopen it only on a `\token`; plain navigation/clicks SHALL NOT. Suggestions filter redundant templates when non-empty bounds or arguments follow; empty frames replace cleanly. `Up`/`Down` navigate, `Enter`/click accept and close, `Tab`/`Shift+Tab` SHALL remain a focus-locked no-op, and `Esc` hides while keeping text.

#### Scenario: Typing a command in LaTeX source opens caret-anchored suggestions and inserts snippet on Enter or click
- **WHEN** the user types `x + \fra` in the focused LaTeX source box and presses `Tab`, versus pressing `Enter` or clicking `\frac`
- **THEN** `Tab` does NOT accept `\frac`, insert `\t`, or leave the LaTeX source box (keeping `x + \fra` and the open suggestion list unchanged), whereas pressing `Enter` or clicking `\frac` replaces only `\fra` with `\frac{}{}`, positions the caret inside the first `{}` (`x + \frac{|}{}`), closes the suggestion list, and integrates with normal `Ctrl+Z` / `Ctrl+Y` source undo history

#### Scenario: Accepting a multi-slot or environment snippet positions the caret at the first slot
- **WHEN** the user types `\sqrt[` or `\beg` in the LaTeX source box and accepts `\sqrt[]{}` or `\begin{pmatrix}...\end{pmatrix}`
- **THEN** the active token is replaced with `\sqrt[]{}` (caret inside `[]`) or `\begin{pmatrix}  &  \\  &  \end{pmatrix}` (caret at the first cell) and the suggestion list closes

#### Scenario: Esc closes the source suggestion list without deleting typed text
- **WHEN** the user types `\int` in the LaTeX source box so the suggestion list is open and presses `Esc`
- **THEN** the suggestion list closes, `\int` remains unchanged in the source box, and subsequent `Enter`, `Up`, and `Down` keys behave as normal multiline text editing

#### Scenario: Plain caret movement does not reopen suggestions while Ctrl+Space reopens on a token
- **WHEN** the user dismisses the source suggestion list, moves the caret with arrow keys or clicks onto `\int`, and later presses `Ctrl+Space`
- **THEN** arrow navigation and clicks keep the suggestion list closed (preserving multiline `Up`/`Down` navigation), whereas `Ctrl+Space` reopens suggestions for `\int` and does nothing when the caret is not on a `\token`

#### Scenario: Contextual commands are suggested in the LaTeX source box while exact \pin stays reserved
- **WHEN** the user types `\lim`, `\nol`, `\rig`, or `\mid` in the LaTeX source box versus exact `\pin`
- **THEN** contextual commands such as `\limits`, `\nolimits`, `\right`, and `\middle` are suggested for matching prefixes, while exact `\pin` continues to open the shared pin picker immediately

#### Scenario: Mid-word Ctrl+Space replaces the full control word and preserves trailing arguments
- **WHEN** the user places the caret inside an existing control word in the LaTeX source box (such as `\to|k`, `\in|t`, `\|frac{1}{2}`, `\in|t_{1}^{2}`, or `\sq|rt[3]{x}`), or inside an empty trailing template frame (`\int_{|}^{}`, `\sqrt[|]{}`, `\fra|c{}{}`), presses `Ctrl+Space`, and accepts a suggestion
- **THEN** non-empty bounds/delimiters hide redundant bound or multi-slot templates while replacing only the control word and preserving `{1}{2}`/`[3]{x}`/`_{1}^{2}`, whereas empty template frames replace the entire frame cleanly, and `Ctrl+Z` restores the prior text

### Requirement: Placeholder Ctrl+Arrow navigation in the LaTeX source box
While the LaTeX source box is focused and pin navigation is not open, `Ctrl+ArrowRight` and `Ctrl+ArrowLeft` (without `Shift` or `Alt`) SHALL jump forward and backward with wraparound across empty unescaped `[]` and `{}` slots (closing open suggestions if the caret moves off a `\token`), leaving the caret unchanged without word-jumping when no empty slot exists. `Tab` and `Shift+Tab` SHALL remain focus-locked as a no-op without inserting `\t` or moving focus out of the source box.

#### Scenario: Ctrl+ArrowRight and Ctrl+ArrowLeft cycle across empty bracket and brace placeholders
- **WHEN** the LaTeX source box contains `\sqrt[|]{} + \frac{1}{}` and the user presses `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, and then `Ctrl+ArrowLeft`
- **THEN** the caret jumps sequentially to `\sqrt[]{|}`, then `\frac{1}{|}`, wraps to `\sqrt[|]{}`, and `Ctrl+ArrowLeft` wraps back to `\frac{1}{|}`

#### Scenario: Escaped delimiters and non-empty groups are skipped
- **WHEN** the LaTeX source box contains `\{\} + \[\] + \text{ } + \frac{1}{2}` and the user presses `Ctrl+ArrowRight`, `Ctrl+ArrowLeft`, `Tab`, or `Shift+Tab`
- **THEN** neither escaped `\{\}`/`\[\]` nor space-containing `\text{ }` nor filled `{1}`/`{2}` is treated as an empty placeholder, the caret stays put without word-jumping, no `\t` character is inserted, and focus remains in the LaTeX source box

#### Scenario: Ctrl+ArrowRight closes open source suggestions when jumping off the active token
- **WHEN** the LaTeX source box contains `\frac{\al|}{}` with the suggestion list open for `\al` and the user presses `Ctrl+ArrowRight`
- **THEN** the caret jumps to the second empty `{}` slot (`\frac{\al}{|}`) and the suggestion list closes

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

### Requirement: Equation canvas placeholder navigation via Ctrl+Arrow
While the Equation canvas has focus, `Ctrl+ArrowRight` (without `Shift` or `Alt`) SHALL move the caret to the next placeholder slot and `Ctrl+ArrowLeft` (without `Shift` or `Alt`) SHALL move the caret to the previous placeholder slot. `Tab` and `Shift+Tab` SHALL remain focus-locked on the Equation canvas as a no-op without moving the caret or changing keyboard focus.

#### Scenario: Ctrl+ArrowRight and Ctrl+ArrowLeft navigate Equation canvas placeholders
- **WHEN** the Equation canvas contains a multi-slot template such as `\frac{#?}{#?}` or a matrix and has keyboard focus
- **THEN** pressing `Ctrl+ArrowRight` advances the caret to the next placeholder slot and pressing `Ctrl+ArrowLeft` moves the caret to the previous placeholder slot

#### Scenario: Tab and Shift+Tab keep focus on the Equation canvas without moving placeholders
- **WHEN** the Equation canvas has focus and the user presses `Tab` or `Shift+Tab`
- **THEN** the caret position remains unchanged and keyboard focus remains on the Equation canvas

### Requirement: Cross-surface completion key-handling and reserved-pin parity
The Equation canvas command popup and the `LaTeX source` box SHALL share identical completion key-interception and reserved-prefix behavior: both surfaces SHALL consume both press and release events for `Ctrl+Space` without inserting a space character, and both surfaces SHALL suppress catalog completion suggestions for `\pin` and reserved pin recall prefixes (`\pin0` through `\pin9`).

#### Scenario: Ctrl+Space release never leaks a trailing space on Equation canvas or LaTeX source
- **WHEN** the user presses and releases `Ctrl+Space` while the caret is on a `\token` in either the Equation canvas command popup or the `LaTeX source` box
- **THEN** suggestions open for the active token and neither the press nor the release inserts a literal space character into the text buffer

#### Scenario: Reserved pin recall prefixes suppress suggestions on both surfaces
- **WHEN** the user types `\pin` or `\pin1` on either the Equation canvas command buffer or the `LaTeX source` box
- **THEN** catalog command suggestions do not open for the reserved pin prefix on either surface while ordinary commands starting with `\pi` (such as `\pi`) continue to suggest normally

### Requirement: Physics completions in both equation editors
The LaTeX source box and Equation canvas command buffer SHALL offer the supported physics command forms and aliases with case-sensitive names, correct argument frames and nested completion in unit arguments. Unit-only names SHALL be scoped to unit contexts without hiding existing math commands.

#### Scenario: Fill a quantity
- **WHEN** a user accepts `\qty` for `\qt` in either editor
- **THEN** the editor inserts `\qty{}{}` with focus inside the value slot and Ctrl+Right moves to the unit slot
- **AND** completing `\ki` in the unit slot offers `\kilo` and preserves an already typed value

#### Scenario: Complete an existing derivative
- **WHEN** a user completes the command in `\pdv[2]{f}{x}` or selects an order-bearing derivative template from an empty command
- **THEN** filled arguments remain intact and new empty frames are inserted only once
- **AND** accepting a suggestion in the canvas buffer keeps it editable until the separate commit action

### Requirement: Consistent physics validation and editing
Both equation inputs SHALL apply the same argument and option rules to typed and pasted physics expressions. Invalid drafts SHALL remain editable without changing the committed equation. Valid input SHALL support ordinary undo and redo.

#### Scenario: Recover from a missing unit
- **WHEN** the user enters `\qty{5}{}` in source or tries to commit it on the canvas
- **THEN** both show the same missing-unit diagnostic and preserve the draft while blocking invalid save or commit
- **AND** correcting it to `\qty{5}{\metre}` permits a single insertion with an editable value and unit

#### Scenario: Revise a quantity after insertion
- **WHEN** a user changes the exponent in an acceleration unit and invokes undo and redo
- **THEN** the active editor history restores each value and the other editor displays the corresponding equation without stale source

### Requirement: Source and completion consistency on the canvas
Typed and pasted Equation commands SHALL preserve verified source on insertion, copy, undo and redo. Equation suggestions SHALL include primary forms and their supported input aliases with shipped English, Vietnamese and Russian labels.

#### Scenario: Mixed input follows the usual canvas serialization rules
- **WHEN** the user enters `\mathbf{x^2 + y}+\SI{5}{\meter}+\mathord{,}` in one canvas operation
- **THEN** the source is `\mathbf{x^{2}+y}+\qty{5}{\metre}+{,}`
- **AND** undo and redo operate on the entire insertion

#### Scenario: Insert and edit source on the canvas
- **WHEN** the user inserts `\qty{5}{\metre}` or pastes `\vb{F}=\qty{5}{\newton}` on the canvas
- **THEN** the measurement survives a subsequent unrelated edit and undo, and the vector exports as `\mathbf{F}`

#### Scenario: Complete an alias without changing the draft spelling
- **WHEN** the user requests matches for `\vb`, `\vb*`, `\bm`, `\SI` or `\si` in LaTeX source or the canvas command buffer
- **THEN** the matching alias appears once with its own argument frame and accepting it retains its spelling
- **AND** `\meter` and `\liter` are offered alongside `\metre` and `\litre` only in a unit argument
- **AND** committing or exporting `\SI{5}{\meter}` yields `\qty{5}{\metre}`
