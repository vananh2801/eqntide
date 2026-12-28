## ADDED Requirements

### Requirement: Office TikZ image width control
The desktop TikZ footer SHALL show a localized, editable Image Width control immediately after Zoom only in an Office TikZ session. Width SHALL be independent of preview zoom and DPI, scoped to the session and included in unsaved changes.

#### Scenario: Edit width
- **WHEN** the user adjusts the width in centimeters and changes preview zoom
- **THEN** the chosen document width stays unchanged and saving uses the rendered aspect ratio without recompiling solely for width

#### Scenario: Standalone
- **WHEN** the user opens the standalone TikZ workspace
- **THEN** the footer has no image width control and exports retain their native dimensions
