# Spec Delta

## MODIFIED Requirements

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
