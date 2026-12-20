# Spec Delta

## ADDED Requirements

### Requirement: Complete and reachable command suggestions
The Equation Canvas command popup SHALL expose every distinct catalog command matching the case-sensitive leading prefix, without truncating the result set. Long lists SHALL scroll within a bounded viewport. Exact matches SHALL rank first; existing fence priority for `\left` SHALL remain. Filtering and scrolling SHALL preserve buffered-expression and Tab-completion behavior.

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
