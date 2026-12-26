# desktop-pinned-formulas Specification

## Purpose

Let desktop users save selected math fragments in stable numbered positions and reuse them with either a mouse or keyboard across sessions.

## Requirements

### Requirement: Preserve reusable placeholders
Pinned snapshots SHALL preserve empty structural slots. Picker and drag previews SHALL display their dashed placeholder outlines using canvas styling, with bounds that include empty limits, radicals and matrix cells. Display-only markers SHALL not enter saved math. Inserting a pin into the canvas SHALL focus the first empty slot within the inserted formula and support normal `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` placeholder navigation and a single undo step.

#### Scenario: Preview an incomplete integral template
- **WHEN** a pin contains an integral with empty limits and an empty radical followed by dx
- **THEN** its menu and drag previews show all three empty slots without collapsing their reserved space

#### Scenario: Insert a multi-part template
- **WHEN** the user inserts a pin whose first structure has empty slots but whose final node is ordinary text
- **THEN** focus enters the first inserted slot, ignores pre-existing placeholders elsewhere and `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` navigate normally

#### Scenario: Preserve templates across sessions and undo
- **WHEN** a template pin is saved, reloaded, inserted and undone
- **THEN** its empty structure remains saved unchanged and one undo restores the prior equation and selection

### Requirement: Pin the canvas selection
The desktop SHALL pin only the selected math fragment via the footer pin button, selection context action or fixed Ctrl+D (Cmd+D on macOS). It SHALL keep up to ten unique snapshots, filling the first empty slot in order 1 through 9 then 0.

#### Scenario: Save a partial expression
- **WHEN** the user selects a fraction within a larger sum and activates the outline pin
- **THEN** only the fraction is saved, the pin becomes filled and the canvas selection stays intact

#### Scenario: Pin a matching selection again
- **WHEN** an identical fragment is selected and the user invokes the filled pin or pin shortcut
- **THEN** the existing pin remains in its current slot without duplication or a removal confirmation

#### Scenario: Full collection
- **WHEN** the user pins a new selection with ten occupied slots
- **THEN** the app displays “All 10 slots are full. Select a formula to replace.”, offers replacement navigation and cancellation, and closes after a successful replacement

### Requirement: Dedicated full-collection replacement mode
While a new pin awaits replacement, the picker SHALL disable Ctrl+M, Delete, Trash and dragging. Trash and grip SHALL be dimmed with no hover background or active cursor. Footer hints SHALL include only selection, Enter replacement and Esc cancellation. Successful replacement SHALL close the picker and restore its invoking editor without inserting a formula. A failed save SHALL retain the picker and pending formula for retry or cancellation.

#### Scenario: Inactive management controls
- **WHEN** the full-collection replacement picker is shown and the user presses Ctrl+M/Delete or clicks or drags its management icons
- **THEN** no move, removal or confirmation starts, and the slots and pending formula remain unchanged

#### Scenario: Replace by mouse or keyboard
- **WHEN** the user selects a target by preview click or Enter
- **THEN** that slot is replaced, the picker closes and the editor selection is preserved

#### Scenario: Storage error during replacement
- **WHEN** saving a chosen replacement fails
- **THEN** the prior slots remain intact and the replacement picker remains available with its pending formula

### Requirement: Render and manage fixed slots
Ordinary navigation SHALL show all ten numbered positions without a title or occupied-count header. Replacement mode SHALL show its dedicated full-collection prompt. Occupied rows SHALL display a rendered preview followed by Trash and then the move handle at the far right. Empty rows SHALL show muted Empty text without either action.

#### Scenario: Browse by mouse
- **WHEN** the user clicks the main pin without a selection
- **THEN** the dropdown opens without changing pins or the canvas

#### Scenario: Remove a pin
- **WHEN** the user clicks Trash or presses Delete on an occupied row during ordinary navigation
- **THEN** removal confirmation opens and only approval clears that position without changing the equation

### Requirement: Command-style adaptive picker
The picker SHALL share the LaTeX command popup selection styling, scrollbar and bottom hints. It SHALL grow horizontally for longer formulas within the viewport. Slot numbers, previews and actions SHALL align vertically. A vertical separator and one 68 DIP wide pin button SHALL follow Zoom. The pin SHALL have standard button height and a centered icon without an arrow button. Footer invocation SHALL align the popup above the button’s right edge.

#### Scenario: Longer formula
- **WHEN** an occupied slot contains a longer expression
- **THEN** the picker expands horizontally up to the viewport boundary before reducing the preview scale

#### Scenario: Consistent footer placement
- **WHEN** the user opens the picker from the footer
- **THEN** the single pin button matches neighboring button heights and the picker appears above its right edge

### Requirement: Anchor the picker to its invoking surface
The footer pin SHALL keep upward `RIGHT_BOTTOM` placement. On the Equation canvas, keyboard invocation (`Ctrl+D` or `\pin`) SHALL clip the caret to `formula-scroll` and anchor below/above at `visible_caret.left()` when `<= 44.0` DIP or beside `visible_caret.right() + 6.0` at `visible_caret.center().y` when taller. In `LaTeX source`, it SHALL anchor above or below the clipped active row. Caret-anchored sessions SHALL lock anchor and side and re-clamp on resize without flipping.

#### Scenario: Canvas keyboard invocation
- **WHEN** the user opens pins through \pin or Ctrl+D on the Equation canvas
- **THEN** the picker opens below/above the canvas-viewport-clipped caret for normal carets (`<= 44.0` DIP) or to the right of `visible_caret.center().y` for tall carets (`> 44.0` DIP), preserving existing insertion and cancellation behavior

#### Scenario: Source keyboard invocation
- **WHEN** the user types \pin or presses Ctrl+D in the lower LaTeX box
- **THEN** the picker opens strictly above or below the full active source row (including wrapped, scrolled, and large-font text) without overlapping the typed line

#### Scenario: Return to the footer pin
- **WHEN** the user closes a keyboard picker and then clicks the footer pin
- **THEN** the picker opens above the pin rather than at the previous caret position

#### Scenario: Removing a wide formula keeps a caret-anchored picker in place
- **WHEN** a caret-anchored pinned-formulas picker is open near the right edge of the window with a wide formula and the user removes that formula through confirmation
- **THEN** the picker remains open at its locked anchor and vertical side instead of shifting horizontally or flipping sides after the slot list narrows

#### Scenario: Viewport resize re-clamps a caret-anchored picker without flipping sides
- **WHEN** a caret-anchored pinned-formulas picker is open and the window narrows or shortens around it
- **THEN** the popup re-clamps to remain inside the viewport while preserving its locked above-or-below side

### Requirement: Reorder without shifting
Outside replacement mode, the desktop SHALL allow handle dragging or keyboard moves to all ten slots. A held drag near or beyond the list's vertical edges SHALL continuously scroll toward hidden slots across the entire window width, including with a stationary pointer. Scrolling SHALL stop on release, cancellation, leaving the active window or returning to the vertical middle. A valid move SHALL keep the menu open, update digit recall and preserve unrelated slots.

#### Scenario: Drag to a hidden slot
- **WHEN** the user drags slot 9 toward the lower list edge while slot 0 is hidden
- **THEN** the list scrolls until slot 0 is visible and releasing over it moves or swaps the formula without inserting it

#### Scenario: Drag upward across the list
- **WHEN** the user holds a dragged formula near the upper list edge
- **THEN** the list scrolls toward earlier positions until the pointer returns to the vertical middle or the list reaches its beginning

#### Scenario: Pointer outside the list within the window
- **WHEN** a held drag moves far above or below the list, including to its left or right, while remaining inside the active app window
- **THEN** scrolling continues in the corresponding vertical direction and returning to a visible row allows the usual move or swap

#### Scenario: Swap
- **WHEN** the user holds the handle of slot 1 and drags over occupied slot 3
- **THEN** the destination highlights and dropping exchanges slots 1 and 3, with only the formula preview following the pointer and no Move or Swap label

#### Scenario: Move into a gap
- **WHEN** the user drags slot 4 over empty slot 0
- **THEN** the destination highlights and dropping fills 0 and clears 4, without a Move or Swap label

#### Scenario: Keyboard equivalent
- **WHEN** the user presses Ctrl+M on an occupied row during ordinary navigation, chooses a destination with arrows and presses Enter
- **THEN** the same move or swap occurs without inserting a formula

#### Scenario: Cancel a move
- **WHEN** the user presses Esc in move mode, drops outside or drops on the source
- **THEN** the positions and canvas remain unchanged

### Requirement: Reuse editable snapshots
During ordinary canvas navigation, choosing an occupied preview by click, Enter or digit recall SHALL insert an independent editable copy at the caret or replace the canvas selection in one undoable operation. It SHALL dismiss the picker and restore canvas focus. Source recall SHALL use source-text substitution instead.

#### Scenario: Reuse after editing the original
- **WHEN** the user edits the original equation and inserts a pinned fraction over a selection
- **THEN** the saved numerator and denominator remain editable and one canvas undo restores the replaced content without modifying the pin

### Requirement: Durable positions
The desktop SHALL persist committed pin changes locally across sessions including all gaps and SHALL report save failures without discarding prior saved positions.

#### Scenario: Restart after a swap and a removal
- **WHEN** the user restarts the desktop app
- **THEN** the same digits recall the swapped formulas and the removed slot remains empty

#### Scenario: One invalid entry
- **WHEN** a saved slot contains malformed math among valid entries
- **THEN** that position appears empty and other valid entries retain their digits

#### Scenario: Unreadable or newer storage
- **WHEN** pin storage is unreadable or uses an unsupported version
- **THEN** the app reports the problem and protects that file from automatic overwrite

#### Scenario: Duplicate saved entries
- **WHEN** the saved collection contains identical formulas in multiple positions
- **THEN** only the earliest valid occurrence is loaded and later positions remain empty

#### Scenario: Concurrent or failed writes
- **WHEN** the saved collection has changed since loading or a write fails
- **THEN** the mutation is rejected with status feedback and the prior in-memory slots remain unchanged

### Requirement: Crisp pinned previews and action icons
The picker SHALL allow taller rows for complex formulas to retain readable fractions and scripts. It SHALL paint formula previews and action icons at their raster dimensions with device-pixel-aligned origins. Trash and grip icons SHALL use 16 DIP artwork with their enabled, hovered or disabled semantic tint.

#### Scenario: Tall formula
- **WHEN** a pinned expression combines fractions and a definite integral
- **THEN** its row grows vertically to preserve readable math instead of imposing a fixed 40 DIP preview height

#### Scenario: Fractional DPI
- **WHEN** the picker is displayed at 100%, 125%, 150%, 175% or 200% DPI
- **THEN** formula previews and action icons paint with one raster pixel per device pixel at aligned origins

### Requirement: Separate row numbers and formula actions
Selection and hover backgrounds SHALL leave the slot number gutter outside. Occupied rows SHALL highlight the formula area and retain padding before the Trash and move actions, including when a scrollbar is visible. Empty rows SHALL extend their hover and selection area through the unused action columns to the row's right edge within the list viewport, without changing popup width or occupied-row action positions.

#### Scenario: Long expression beside actions
- **WHEN** a long formula is displayed in a scrollable picker
- **THEN** its preview remains inside the formula area with visible padding before the action buttons and the slot number stays outside the highlight

#### Scenario: Hover the right side of an Empty row
- **WHEN** the user hovers over the right side of an Empty row where occupied rows display management icons
- **THEN** that area belongs to the same hover surface as the Empty label with no action-sized blank gap
- **AND** the number gutter and scrollbar remain outside the highlight

#### Scenario: Select an Empty row with the keyboard
- **WHEN** arrow navigation highlights an Empty row
- **THEN** the selection background spans from the formula area's left edge through the unused action columns
- **AND** no Trash or move handle appears and occupied rows retain their existing action geometry

### Requirement: Outside-click cancellation
Clicking outside the picker SHALL dismiss navigation, clear pending replacement or movement and cancel command entry without inserting math or changing the canvas selection. Source cancellation SHALL remove only its temporary typed trigger. The footer pin SHALL save a selection or open the menu and SHALL never remove saved formulas.

#### Scenario: Cancel command navigation
- **WHEN** the user opens the picker with `\pin` and clicks the canvas outside it
- **THEN** the picker closes, command entry is cancelled and the previous equation and selection remain intact

#### Scenario: Cancel management
- **WHEN** the user clicks outside during replacement or movement
- **THEN** the menu closes and all pinned slots keep their saved contents

### Requirement: Confirm pinned formula removal
During ordinary navigation, Trash and Delete SHALL request confirmation before removing a formula. The centered modal SHALL use the session-close modal frame, dimming backdrop, centered heading identifying the slot, no subtitle, and standard-height Remove and Cancel buttons. The picker SHALL provide no Undo removal action.

#### Scenario: Approve removal
- **WHEN** the user requests removal and confirms with Remove
- **THEN** only the chosen slot clears and the picker resumes with its other slots intact

#### Scenario: Cancel or click the backdrop
- **WHEN** the confirmation is open
- **THEN** Cancel or Esc closes it without removing the formula, while clicking the dimmed backdrop keeps the confirmation open

#### Scenario: Keyboard control
- **WHEN** confirmation opens
- **THEN** Remove receives initial focus, Tab and arrow keys navigate the buttons, and Enter or Space activates the focused action without routing input to the underlying editor

### Requirement: Stable compact picker rows
The picker SHALL keep its popup width and action columns stable across idle frames, hover and selection changes, including fractional DPI. Each row SHALL allocate its height once, with the same inter-row gap as LaTeX command suggestions and a compact height for empty slots.

#### Scenario: Hover and keyboard selection
- **WHEN** the user hovers over Trash or the move handle and changes the selected row
- **THEN** neither action column shifts horizontally and no extra row spacing is introduced by those controls

### Requirement: Suspend canvas caret activity during pin navigation
While the picker is open, the canvas SHALL hide its caret, suspend blink scheduling and ignore primary and secondary pointer edits. Dismissing the picker with either mouse button SHALL preserve the caret and selection. Cut and Paste SHALL not edit the canvas behind the picker.

#### Scenario: Navigate pinned formulas without canvas blinking
- **WHEN** the user opens the pin picker
- **THEN** no canvas caret or caret underline blinks until navigation ends

#### Scenario: Dismiss using either canvas mouse button
- **WHEN** the user presses and releases the left or right mouse button on the canvas outside the picker
- **THEN** the canvas caret and selection remain unchanged and no canvas context menu opens from that dismissal

### Requirement: Pin the active editor selection
The pin and fixed shortcut SHALL act on the focused editor, including source focus, and share ten slots and duplicate detection. Source selections SHALL be validated independently before saving. Invalid selections SHALL leave slots unchanged and report errors in the bottom status bar. Source actions SHALL ignore stale canvas selections. Without a selection, the picker SHALL insert at the source caret.

#### Scenario: Valid source selection
- **WHEN** the source editor has a valid selected formula and the user clicks the pin or presses Ctrl+D
- **THEN** the selected fragment is pinned without modifying the source, including when surrounding source text is invalid

#### Scenario: Invalid source selection
- **WHEN** the user pins an incomplete selected fragment such as \frac{1}{
- **THEN** no pin is added and the bottom status bar explains the validation error

#### Scenario: Whitespace selection
- **WHEN** the user tries to pin selected source containing only whitespace
- **THEN** no slot changes and the bottom status bar reports that a non-empty formula is required

#### Scenario: Source focus without a selection
- **WHEN** the source box holds focus with a collapsed caret and the user clicks the pin
- **THEN** the picker opens for source insertion and ignores any retained canvas selection

#### Scenario: Full source pin collection
- **WHEN** all slots are occupied and the user pins a new valid source selection
- **THEN** choosing a replacement slot saves the selected formula, closes the picker and preserves the selected source text

### Requirement: Meaningful pin and drag artwork
The footer SHALL use the supplied outline pin icon, switching to the filled pin when the active canvas or source selection matches a saved formula. The reorder handle SHALL use the six-dot vertical grip. All icons SHALL retain 16 DIP artwork and existing hit areas. Enabled row actions SHALL use a readable idle tint, with the grip brightening on hover/drag and Trash turning red on hover. Replacement actions SHALL remain dimmed and inactive.

#### Scenario: Saved selection indicator
- **WHEN** a valid selected fragment on either editor matches a pinned snapshot
- **THEN** the footer displays the filled pin without changing the pin-only button behavior

#### Scenario: Recognizable row actions
- **WHEN** the user views an occupied row during ordinary navigation
- **THEN** Trash appears to the left of the six-dot drag grip, with red Trash hover feedback and a Drag to reorder tooltip on the grip

### Requirement: Follow the image background accent
The enabled outline footer pin SHALL use the active adaptive accent when Image background mode has a loaded image, an accent seed and accent matching enabled. Filled pins SHALL retain the selected accent foreground and disabled pins SHALL remain dimmed. Disabling accent matching or returning to Solid SHALL restore the normal theme icon colors without requiring a restart.

#### Scenario: Toggle adaptive pin color
- **WHEN** the user enables or disables Match accent color to background while using an image
- **THEN** the outline pin switches between the image accent and neutral theme foreground on the next frame in both light and dark modes

#### Scenario: Return to Solid background
- **WHEN** the user switches from an image with adaptive accent to Solid
- **THEN** the footer pin uses the regular theme tint again

### Requirement: Paced held-arrow pinned navigation
Pinned navigation SHALL use the command popup's 350 ms initial hold delay and 100 ms repeat interval: each fresh Up/Down press moves one slot immediately with existing wraparound. This SHALL apply to canvas- and source-origin pickers, replacement and keyboard-move destinations. Native repeat frequency SHALL NOT accelerate navigation. Release, direction change, focus loss, picker closure or a mode transition SHALL reset the hold without catch-up bursts.

#### Scenario: Hold Down in a picker
- **WHEN** the user holds Down in an ordinary, replacement or keyboard-move picker opened from either editor
- **THEN** the first step is immediate, the first repeat waits 350 ms, and later steps occur no faster than once every 100 ms
- **AND** native repeat events do not add extra steps and accepted steps reveal the selected slot

#### Scenario: Cancel a hold across picker modes
- **WHEN** the user releases the direction, changes direction, loses window focus, closes the picker or changes picker mode while holding an arrow
- **THEN** prior repeat timing is cleared and cannot carry into the next mode or opening
- **AND** digit recall, Enter, Esc and removal-confirmation navigation retain their existing behavior

### Requirement: Drag a canvas selection to pin a copy
The desktop SHALL allow a primary-pointer drag beginning within an existing Equation canvas selection to save that fragment by releasing over the enabled footer pin button. Crossing the drag threshold SHALL freeze the selected fragment for the gesture. Saving SHALL copy through the existing pin rules without editing the equation, caret or selection. Ordinary selection drags beginning outside the selection SHALL remain available.

#### Scenario: Save a selected fraction by dragging
- **WHEN** the user drags from inside a selected fraction to the footer pin button and releases there
- **THEN** only that fraction is saved once in the first empty slot in order 1 through 9 then 0
- **AND** the original equation, caret and selection remain intact with no equation undo entry

#### Scenario: Preserve ordinary selection and click behavior
- **WHEN** the user drags from outside the existing selection or clicks without crossing the drag threshold
- **THEN** normal selection or caret placement occurs without saving a pin

#### Scenario: Reuse duplicate and full-collection rules
- **WHEN** the user drops a fragment already pinned or a new fragment while all ten slots are occupied
- **THEN** a duplicate keeps its existing position, while a new fragment opens the footer-anchored replacement picker with the captured fragment pending
- **AND** replacement, cancellation and storage failures follow the existing pin workflow without editing the equation

### Requirement: Transient pin drop guidance
From selection-drag start, the enabled footer pin button SHALL show Batch DOCX-style guidance with accent tint and a dashed outline. While the pointer is over its drop area it SHALL show a stronger fill and solid outline. Feedback SHALL respect theme and display scale, preserve button geometry, and clear on release, Esc, focus loss, window exit or leaving the editor. Only a current valid drop over the enabled button SHALL save.

#### Scenario: Discover the target before hovering
- **WHEN** a selected-fragment drag begins away from the footer pin button
- **THEN** the button immediately displays the dashed guidance state without opening its menu or moving surrounding controls
- **AND** entering the button changes it to the ready state and leaving it restores guidance

#### Scenario: Cancel or release outside the target
- **WHEN** the user presses Esc, leaves the active window, changes tabs or releases outside the button during a fragment drag
- **THEN** feedback and the pending drag are cleared, saved slots and the original selection remain unchanged, and no later frame replays the drop

#### Scenario: Disabled or stale target cannot save
- **WHEN** a modal or disabled editor blocks pinning, or release has no reliable current pointer position
- **THEN** the button does not accept a drop or save a snapshot using stale target coordinates
- **AND** pinned-row reordering and external Batch DOCX file drags do not activate this gesture

### Requirement: Toggle pinned picker from the footer button
While the pinned-formula picker is open without a removal confirmation dialog active, clicking the enabled footer pin button SHALL dismiss the picker instead of keeping it open or repositioning it. Dismissal SHALL preserve saved slots and the active equation, clear any pending replacement, keyboard move, or temporary `\pin` command trigger, prevent the dismissing click from altering canvas selection, and restore focus to the invoking editor surface.

#### Scenario: Clicking the footer pin closes a footer-opened picker
- **WHEN** the user opens the pinned-formula picker by clicking the footer pin button and then clicks the footer pin button again
- **THEN** the picker closes without changing saved slots or the equation
- **AND** focus returns to the active editor surface

#### Scenario: Clicking the footer pin closes a caret-anchored picker
- **WHEN** the pinned-formula picker is open beside the Equation canvas or LaTeX source caret via `Ctrl+D` or typed `\pin` and the user clicks the footer pin button
- **THEN** the picker closes without moving above the footer button, any temporary `\pin` trigger is removed cleanly, and focus returns to the invoking editor

#### Scenario: Clicking the footer pin cancels replacement and keyboard move modes
- **WHEN** the picker is open in full-collection replacement mode or keyboard move mode and the user clicks the footer pin button
- **THEN** the pending replacement or move is cancelled, the picker closes, and saved slots and the equation remain unchanged
