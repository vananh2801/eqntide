## MODIFIED Requirements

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
