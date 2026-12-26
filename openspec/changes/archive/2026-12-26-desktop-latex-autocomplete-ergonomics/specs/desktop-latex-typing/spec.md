# Spec Delta

## ADDED Requirements

### Requirement: LaTeX source box command autocomplete
Typing or editing a `\token` in the focused LaTeX source box (except `\pin`) SHALL open a caret-anchored catalog suggestion list (including contextual commands). `Ctrl+Space` SHALL reopen it only on a `\token`; plain navigation/clicks SHALL NOT. Suggestions filter redundant bound/delimiter templates when non-empty bounds or arguments follow; empty frames replace cleanly. `Up`/`Down` navigate, `Enter`/`Tab`/click accept and close, and `Esc` hides while keeping text.

#### Scenario: Typing a command in LaTeX source opens caret-anchored suggestions and inserts snippet on Enter or Tab
- **WHEN** the user types `x + \fra` in the focused LaTeX source box and presses `Enter`, presses `Tab`, or clicks `\frac`
- **THEN** only `\fra` is replaced with `\frac{}{}`, the caret is positioned inside the first `{}` (`x + \frac{|}{}`), the suggestion list closes, and the edit integrates with normal `Ctrl+Z` / `Ctrl+Y` source undo history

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

### Requirement: Placeholder Tab navigation in the LaTeX source box
While the LaTeX source box is focused and neither the suggestion list nor pin navigation is open, `Tab` SHALL move the caret to the next empty unescaped `[]` or `{}` placeholder slot and `Shift+Tab` SHALL move to the previous one, wrapping around across the source text. When no empty placeholder exists, the caret SHALL remain unchanged without inserting a tab character or moving keyboard focus out of the source box.

#### Scenario: Tab and Shift+Tab cycle across empty bracket and brace placeholders
- **WHEN** the LaTeX source box contains `\sqrt[|]{} + \frac{1}{}` with the suggestion list closed and the user presses `Tab`, `Tab`, `Tab`, and then `Shift+Tab`
- **THEN** the caret jumps sequentially to `\sqrt[]{\|}`, then `\frac{1}{|}`, wraps to `\sqrt[|]{}`, and `Shift+Tab` wraps back to `\frac{1}{|}`

#### Scenario: Escaped delimiters and non-empty groups are skipped
- **WHEN** the LaTeX source box contains `\{\} + \text{ } + \frac{1}{2}` with the suggestion list closed and the user presses `Tab` or `Shift+Tab`
- **THEN** neither escaped `\{\}` nor space-containing `\text{ }` nor filled `{1}`/`{2}` is treated as an empty placeholder, the caret stays put, no `\t` character is inserted, and focus remains in the LaTeX source box

## MODIFIED Requirements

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

### Requirement: Command suggestion navigation and Tab name completion without committing
The Equation canvas command popup SHALL suggest matches for the active `\token` except `\pin` (filtering redundant bound/delimiter templates on non-empty bounds/args and replacing empty frames in full), auto-opening on edits and on `Ctrl+Space` on a `\token`. When open, `Up`/`Down` navigate, `Enter`/click accept and close, and `Esc` hides only the list. `Tab`/`Shift+Tab` SHALL jump across empty `[]`/`{}` slots instead. Manual scroll persists until selection or edits scroll it.

#### Scenario: Tab fills the suggested command name without committing
- **WHEN** the user types `\math`, highlights `\mathbb` in the open suggestion list, presses `Tab`, and then presses `Enter`
- **THEN** `Tab` does NOT accept `\mathbb` (leaving `math` and the open suggestion list unchanged without inserting `\t`), `Enter` updates the command buffer to `\mathbb{}` with the caret inside `{}` (`\mathbb{|}`) and closes the suggestion list without committing or flashing an error, and the user can type `R` and press `Enter` to commit `\mathbb{R}`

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
- **WHEN** the user enters `\sqrt[|]{} + \frac{1}{}` in the Equation canvas command buffer and presses `Tab`, `Tab`, `Tab`, and `Shift+Tab` (or presses `Tab`/`Shift+Tab` on `\{\} + \[\] + \text{ } + \frac{1}{2}` with no empty placeholders)
- **THEN** `Tab` and `Shift+Tab` jump forward and backward with wraparound across empty unescaped `[]` and `{}` slots (`\sqrt[]{|}` -> `\frac{1}{|}` -> `\sqrt[|]{}` -> `\frac{1}{|}`), closing suggestions if the caret moves off a valid token, while escaped delimiters, `\text{ }`, and buffers without empty slots leave the caret unchanged without inserting `\t`, accepting suggestions, or losing command-textbox focus; accepting `\mathbb` via `Enter` or click places the cursor inside `{}` and slotless `\alpha` places the cursor at the end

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
