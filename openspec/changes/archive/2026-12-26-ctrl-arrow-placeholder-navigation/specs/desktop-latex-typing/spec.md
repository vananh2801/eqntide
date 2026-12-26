# Spec Delta

## ADDED Requirements

### Requirement: Equation canvas placeholder navigation via Ctrl+Arrow
While the Equation canvas has focus, `Ctrl+ArrowRight` (without `Shift` or `Alt`) SHALL move the caret to the next placeholder slot and `Ctrl+ArrowLeft` (without `Shift` or `Alt`) SHALL move the caret to the previous placeholder slot. `Tab` and `Shift+Tab` SHALL remain focus-locked on the Equation canvas as a no-op without moving the caret or changing keyboard focus.

#### Scenario: Ctrl+ArrowRight and Ctrl+ArrowLeft navigate Equation canvas placeholders
- **WHEN** the Equation canvas contains a multi-slot template such as `\frac{#?}{#?}` or a matrix and has keyboard focus
- **THEN** pressing `Ctrl+ArrowRight` advances the caret to the next placeholder slot and pressing `Ctrl+ArrowLeft` moves the caret to the previous placeholder slot

#### Scenario: Tab and Shift+Tab keep focus on the Equation canvas without moving placeholders
- **WHEN** the Equation canvas has focus and the user presses `Tab` or `Shift+Tab`
- **THEN** the caret position remains unchanged and keyboard focus remains on the Equation canvas

## MODIFIED Requirements

### Requirement: Command suggestion navigation and Tab name completion without committing
The Equation canvas command popup SHALL suggest matches for the active `\token` except `\pin` (filtering redundant templates on non-empty bounds/args and replacing empty frames), opening on edits or `Ctrl+Space`. When open, `Up`/`Down` navigate, `Enter`/click accept and close, and `Esc` hides the list. `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` SHALL jump empty `[]`/`{}` slots instead, while `Tab`/`Shift+Tab` stays a focus-locked no-op. Manual scroll persists until selection or edits scroll it.

#### Scenario: Tab fills the suggested command name without committing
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

#### Scenario: Tab places the cursor at the end of the completed command name
- **WHEN** the user enters `\sqrt[|]{} + \frac{1}{}` in the Equation canvas command buffer and presses `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, and `Ctrl+ArrowLeft` (or presses `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` on `\{\} + \[\] + \text{ } + \frac{1}{2}` with no empty placeholders, or presses `Tab`/`Shift+Tab`)
- **THEN** `Ctrl+ArrowRight` and `Ctrl+ArrowLeft` jump forward and backward with wraparound across empty unescaped `[]` and `{}` slots (`\sqrt[]{|}` -> `\frac{1}{|}` -> `\sqrt[|]{}` -> `\frac{1}{|}`), closing suggestions if the caret moves off a valid token, while escaped delimiters, `\text{ }`, and buffers without empty slots leave the caret unchanged without word-jumping or closing the popup; `Tab` and `Shift+Tab` leave the buffer, caret, suggestion list, and command-textbox focus unchanged without inserting `\t`; accepting `\mathbb` via `Enter` or click places the cursor inside `{}` and slotless `\alpha` places the cursor at the end

### Requirement: LaTeX source box command autocomplete
Typing or editing a `\token` in the focused LaTeX source box (except `\pin`) SHALL open a caret-anchored catalog suggestion list (including contextual commands). `Ctrl+Space` SHALL reopen it only on a `\token`; plain navigation/clicks SHALL NOT. Suggestions filter redundant templates when non-empty bounds or arguments follow; empty frames replace cleanly. `Up`/`Down` navigate, `Enter`/click accept and close, `Tab`/`Shift+Tab` SHALL remain a focus-locked no-op, and `Esc` hides while keeping text.

#### Scenario: Typing a command in LaTeX source opens caret-anchored suggestions and inserts snippet on Enter or Tab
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

### Requirement: Placeholder Tab navigation in the LaTeX source box
While the LaTeX source box is focused and pin navigation is not open, `Ctrl+ArrowRight` and `Ctrl+ArrowLeft` (without `Shift` or `Alt`) SHALL jump forward and backward with wraparound across empty unescaped `[]` and `{}` slots (closing open suggestions if the caret moves off a `\token`), leaving the caret unchanged without word-jumping when no empty slot exists. `Tab` and `Shift+Tab` SHALL remain focus-locked as a no-op without inserting `\t` or moving focus out of the source box.

#### Scenario: Tab and Shift+Tab cycle across empty bracket and brace placeholders
- **WHEN** the LaTeX source box contains `\sqrt[|]{} + \frac{1}{}` and the user presses `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, `Ctrl+ArrowRight`, and then `Ctrl+ArrowLeft`
- **THEN** the caret jumps sequentially to `\sqrt[]{|}`, then `\frac{1}{|}`, wraps to `\sqrt[|]{}`, and `Ctrl+ArrowLeft` wraps back to `\frac{1}{|}`

#### Scenario: Escaped delimiters and non-empty groups are skipped
- **WHEN** the LaTeX source box contains `\{\} + \[\] + \text{ } + \frac{1}{2}` and the user presses `Ctrl+ArrowRight`, `Ctrl+ArrowLeft`, `Tab`, or `Shift+Tab`
- **THEN** neither escaped `\{\}`/`\[\]` nor space-containing `\text{ }` nor filled `{1}`/`{2}` is treated as an empty placeholder, the caret stays put without word-jumping, no `\t` character is inserted, and focus remains in the LaTeX source box

#### Scenario: Ctrl+ArrowRight closes open source suggestions when jumping off the active token
- **WHEN** the LaTeX source box contains `\frac{\al|}{}` with the suggestion list open for `\al` and the user presses `Ctrl+ArrowRight`
- **THEN** the caret jumps to the second empty `{}` slot (`\frac{\al}{|}`) and the suggestion list closes
