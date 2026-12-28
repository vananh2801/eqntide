## MODIFIED Requirements

### Requirement: Pin the canvas selection
The desktop SHALL pin only the selected math fragment via the footer pin button, selection context action or fixed Ctrl+D. It SHALL keep up to ten unique snapshots, filling the first empty slot in order 1 through 9 then 0.

#### Scenario: Save a partial expression
- **WHEN** the user selects a fraction within a larger sum and activates the outline pin
- **THEN** only the fraction is saved, the pin becomes filled and the canvas selection stays intact

#### Scenario: Pin a matching selection again
- **WHEN** an identical fragment is selected and the user invokes the filled pin or pin shortcut
- **THEN** the existing pin remains in its current slot without duplication or a removal confirmation

#### Scenario: Full collection
- **WHEN** the user pins a new selection with ten occupied slots
- **THEN** the app displays “All 10 slots are full. Select a formula to replace.”, offers replacement navigation and cancellation, and closes after a successful replacement
