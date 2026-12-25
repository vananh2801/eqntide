## ADDED Requirements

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
