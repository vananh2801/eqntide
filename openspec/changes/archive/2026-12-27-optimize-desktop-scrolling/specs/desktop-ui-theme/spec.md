# Spec Delta

## ADDED Requirements

### Requirement: Wheel isolation in desktop dropdowns
While the pointer is over an open desktop dropdown, wheel input SHALL affect only its list. Wheel input alone SHALL leave the selection unchanged. Blocked motion SHALL settle without continued immediate redraws and allow the first inward wheel step to move an overflowing list.

#### Scenario: A dropdown scrolls over a scrollable parent
- **WHEN** the user scrolls the Keyboard Shortcuts category menu with options above or below the visible portion
- **THEN** only the popup list moves and all options remain reachable
- **AND** the Settings page, the shortcuts table and the committed filter stay unchanged

#### Scenario: Continuous wheel input at a limit
- **WHEN** the user repeatedly wheels outward at either edge of a dropdown, over a list that fits (including the Save format menu), or over popup chrome, borders, or its scrollbar
- **THEN** the underlying view stays fixed and the menu remains open
- **AND** after any finite feedback there are no immediate updates driven solely by the blocked motion between events or after the last event

#### Scenario: Reversal after a blocked wheel
- **WHEN** the user reverses wheel direction at a boundary of an overflowing dropdown
- **THEN** the first inward step moves the list without waiting for earlier outward motion to decay

#### Scenario: Dismissal during motion
- **WHEN** a scrolling dropdown closes via Escape, an outside click, keyboard selection (`Enter`/`Space`), or programmatic dismissal and the user then scrolls a different control
- **THEN** residual menu motion never moves the underlying view or commits an unintended choice
- **AND** the new control receives the fresh input with its usual modifier behavior
