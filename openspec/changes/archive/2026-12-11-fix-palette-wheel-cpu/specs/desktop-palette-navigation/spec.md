# Spec Delta

## ADDED Requirements

### Requirement: Bounded work for wheel input that cannot move the palette
The desktop palette SHALL process wheel input that cannot change its clamped horizontal offset without continuously polling unchanged UI between incoming wheel events. Necessary input delivery and finite visual transitions SHALL remain supported. After input stops, wheel-only processing SHALL settle without requiring pointer movement.

#### Scenario: Continuous wheel input over a fitting category
- **WHEN** all category items fit the viewport and the user repeatedly wheels over a tile or empty palette space
- **THEN** the horizontal offset remains zero with no vertical movement or unintended equation changes
- **AND** the input does not produce a self-sustaining sequence of immediate UI updates solely for the unchanged palette
- **AND** stopping wheel input returns processing to the normal hover state while the pointer remains in place

#### Scenario: Continued outward wheel input at either boundary
- **WHEN** an overflowing palette is at its left or right boundary and the user continues wheeling outward
- **THEN** the offset remains clamped and the unchanged palette does not cause continuous immediate UI updates between wheel events
- **AND** the behavior holds over tiles, empty palette space, and overflow indicators where present

#### Scenario: A moving wheel gesture reaches a boundary
- **WHEN** a wheel gesture moves an overflowing palette and then reaches a boundary
- **THEN** it stops at that boundary without continuing unchanged UI polling solely to exhaust outward wheel motion
- **AND** the final visible tiles and overflow indicators match the clamped position

### Requirement: Responsive palette input after blocked scrolling
After wheel input is blocked by a palette boundary, the palette SHALL respond to input in the opposite direction without waiting for earlier outward motion to decay. Blocked palette wheel input SHALL preserve existing tile actions, drag navigation, tooltips, and input handling outside the palette.

#### Scenario: Reverse direction at a boundary
- **WHEN** the user wheels outward at either boundary and then wheels inward
- **THEN** the next inward wheel input moves the palette away from the boundary without a pause caused by queued outward motion

#### Scenario: Resume normal interaction after blocked wheel input
- **WHEN** the user stops blocked wheel input and then hovers, clicks a tile, drags the palette, or types into the editor
- **THEN** each action retains its established behavior without an accidental tile activation from scrolling
- **AND** hover tooltips resume with their normal timing

#### Scenario: Wheel input moves to another control
- **WHEN** the pointer leaves the palette after blocked scrolling and the user wheels over another scrollable or zoomable control
- **THEN** the target control receives the new input according to its existing wheel and modifier rules
