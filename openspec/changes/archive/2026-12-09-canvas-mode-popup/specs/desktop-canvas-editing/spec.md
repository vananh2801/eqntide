# Spec Delta

## ADDED Requirements

### Requirement: Explicit canvas input-mode transition feedback
The focused, enabled Equation Canvas SHALL show `Text` when input changes into a text span and `Math` when it changes out. Navigation, clicks, and edits that change the effective input mode SHALL trigger the label. Initial focus and movement or typing within the same mode SHALL NOT trigger it.

#### Scenario: Entering and leaving a text span shows the resulting mode
- **WHEN** the user moves into a text span using an arrow key or a click
- **THEN** the popup displays `Text`
- **AND** moving back into math displays `Math`

#### Scenario: Editing changes the input mode
- **WHEN** an edit, deletion, undo, redo, or Enter action changes the effective input mode on the focused canvas
- **THEN** the popup displays the resulting `Text` or `Math` mode

#### Scenario: Same-mode input does not retrigger feedback
- **WHEN** the user moves or types within the same mode, including between two text spans
- **THEN** the popup does not appear or restart its lifetime

#### Scenario: Initial focus establishes the current mode silently
- **WHEN** the application loads an equation or the canvas first receives or regains focus
- **THEN** no mode popup appears solely because of that load or focus change
- **AND** subsequent mode transitions show the appropriate label

### Requirement: Brief mode popup lifetime
The mode popup SHALL fade in over 80 ms, stay fully visible for 700 ms, and fade out over 120 ms. A new mode transition SHALL replace the label and restart that lifetime. Caret movement, typing, and blinking within the same mode SHALL NOT restart its lifetime or make it blink.

#### Scenario: Popup expires automatically
- **WHEN** a mode transition occurs and no further transition follows
- **THEN** the popup fades in for 80 ms, holds for 700 ms, fades out for 120 ms, and is absent at 900 ms

#### Scenario: Rapid transitions replace the previous notification
- **WHEN** the mode changes again before the popup has disappeared
- **THEN** a single popup displays the latest mode and restarts its lifetime
- **AND** no previous labels are queued or stacked

### Requirement: Fixed mode popup position between transitions
The mode popup SHALL capture its screen position at each mode transition and keep that position until it expires or the next mode change. Same-mode caret movement, typing, scrolling, and zoom SHALL NOT move the popup. If transition geometry is delayed, the popup SHALL NOT anchor to a later caret or changed equation.

#### Scenario: Immediate caret movement during fade-in keeps the popup fixed
- **WHEN** the user moves the caret within the same mode immediately after a transition, including before the popup has finished fading in
- **THEN** the popup keeps its captured position and original timer
- **AND** the editing caret continues moving normally

#### Scenario: Same-mode typing and view changes preserve the captured position
- **WHEN** the user types, scrolls, changes zoom, or the caret blinks while the popup is active without changing mode
- **THEN** the popup keeps its screen position and original timer, with painting clipped to the current canvas viewport
- **AND** caret blinking does not make the popup blink

#### Scenario: A subsequent mode change captures a new position
- **WHEN** another Text/Math transition occurs before or after the previous popup expires
- **THEN** the popup captures a new position at the resulting caret and restarts its lifetime with the new mode label

#### Scenario: Delayed transition geometry does not follow later input
- **WHEN** geometry was unavailable at the mode transition and the caret or equation changes before usable geometry becomes available
- **THEN** the popup is suppressed for that transition rather than placed at the later caret

### Requirement: Harmonized caret-anchored mode popup appearance
The popup SHALL use 13 DIP UI text, 8 DIP horizontal and 4 DIP vertical padding, an 8 DIP surface radius, a solid theme-aware background, contrasting text, a subtle shadow, and no border. Its initial position SHALL be horizontally centered 8 DIP below the caret bottom at the mode transition. Its size SHALL remain independent of equation zoom.

#### Scenario: Readable popup in supported appearance modes
- **WHEN** the popup renders in Light or Dark mode, including over an image background and translucent canvas
- **THEN** the popup keeps its solid background, readable foreground, and specified logical dimensions at the active display scale
- **AND** its text and padding do not grow when equation zoom increases

#### Scenario: Caret has adequate space below it
- **WHEN** a mode transition occurs, the caret is visible, and the popup fits below it within the canvas viewport
- **THEN** the popup top sits 8 DIP below the caret bottom and its horizontal center aligns with the caret center

#### Scenario: Viewport edges require a placement adjustment
- **WHEN** the initial position would cross a canvas viewport edge
- **THEN** horizontal placement shifts only as needed to keep the popup within the viewport
- **AND** the popup appears 8 DIP above the caret if it cannot fit below but can fit above
- **AND** if neither vertical placement fits, it is clamped within the viewport when the viewport can contain it
- **AND** it never expands scrollable content or paints over adjacent application panels

#### Scenario: Caret is outside the visible viewport
- **WHEN** the caret scrolls outside the canvas viewport or usable caret geometry is unavailable
- **THEN** no mode popup is painted at a fallback or unrelated position

### Requirement: Passive mode feedback respects editor interaction
The popup SHALL receive no keyboard focus or pointer input. Focus loss, disabled editing, leaving the editor view, and command entry SHALL discard active notifications without replay. The popup SHALL NOT interfere with typing, selection, scrolling, or IME composition.

#### Scenario: Popup does not intercept input
- **WHEN** the user types, selects, clicks, or scrolls while the mode popup is visible
- **THEN** the underlying editor handles input normally and the popup does not take focus

#### Scenario: Command popup takes precedence
- **WHEN** command entry opens while a mode popup is visible
- **THEN** the mode popup disappears immediately
- **AND** closing command entry does not replay it

#### Scenario: Focus loss or disabled canvas discards feedback
- **WHEN** the user switches to LaTeX source or another view, the application loses focus, or a modal or busy state disables editing
- **THEN** any active mode popup is discarded
- **AND** returning to the enabled canvas establishes its current mode without replaying feedback

#### Scenario: IME composition remains readable
- **WHEN** IME preedit text is shown while mode feedback is active
- **THEN** initial placement avoids covering the preedit text, or the popup is suppressed if no unobstructed in-canvas placement is available
- **AND** an already placed popup is suppressed rather than moved if later preedit text overlaps it
