# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
The desktop SHALL allow a primary-pointer drag beginning within an existing Equation Canvas selection to save that fragment by releasing over the enabled footer pin button. Crossing the drag threshold SHALL freeze the selected fragment for the gesture. Saving SHALL copy through the existing pin rules without editing the equation, caret or selection. Ordinary selection drags beginning outside the selection SHALL remain available.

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
