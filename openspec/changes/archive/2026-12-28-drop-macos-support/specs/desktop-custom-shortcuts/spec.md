## MODIFIED Requirements

### Requirement: Fixed system pin shortcut
Pin selection SHALL use fixed Ctrl+D. Settings SHALL display it read-only in the left system shortcut column, without a separate editor. Palette assignment SHALL reject this reserved chord. Obsolete pin_shortcut customization and conflicting legacy palette overrides SHALL not replace the system action.

#### Scenario: Fixed shortcut in Settings
- **WHEN** the user opens Keyboard Shortcuts in Settings
- **THEN** Pin selection and Ctrl+D appear as a read-only row in the left table and no Apply shortcut control is shown

#### Scenario: Reserved assignment
- **WHEN** the user tries to assign Ctrl+D to a palette template
- **THEN** the standard reserved-system conflict is reported and pinning keeps its fixed binding

#### Scenario: Legacy customization
- **WHEN** stored preferences contain a custom pin_shortcut or a palette Ctrl+D assignment
- **THEN** the fixed pin binding remains active and the conflicting legacy customization is ignored
