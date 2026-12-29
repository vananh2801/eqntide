## MODIFIED Requirements

### Requirement: Footer controls and tikz.tex template modal
The code and preview headers SHALL use the standard 13.5 px Nunito Medium section title and right-align **Template** and zoom controls respectively. The footer SHALL show engine and DPI selectors on the left without duplicate captions. **Preview** or **Stop** SHALL sit immediately before the rightmost Save action. **Template** SHALL open a modal to edit `tikz.tex`, apply per figure, save default `tikz_template.tex`, or reset.

#### Scenario: Save in the current mode
- **WHEN** the TikZ workspace opens
- **THEN** Office sessions offer Save & Return to Document and standalone sessions offer a split Save button for PNG, SVG and .tex

#### Scenario: Adjust and reset preview zoom
- **WHEN** the user drags or scrolls over the single percentage control or uses Ctrl+wheel on the preview
- **THEN** preview zoom uses the main editor’s 10 percentage point steps within 20% to 400% and persists using the existing background writer
- **AND** clicking the percentage restores 100% and recenters the image without changing document width
- **AND** a previously saved minimum of 25% opens at 20%

#### Scenario: Windows actions keep consoles hidden
- **WHEN** a user opens, previews, saves or toggles a TikZ diagram on Windows
- **THEN** background tools run without displaying PowerShell or Command Prompt windows and errors remain available in the normal application UI

#### Scenario: Compact layout at minimum size
- **WHEN** the user opens TikZ at the minimum supported window size
- **THEN** both pane headers align without separate minus or plus buttons and all controls fit without clipping or overlap in each supported language
- **AND** starting compilation replaces Preview with Stop while Save remains at the right edge

#### Scenario: Editing and saving default tikz.tex template
- **WHEN** a user clicks **Template**, adds a LaTeX package, and chooses **Save Default**
- **THEN** EqnTide persists the updated template to `tikz_template.tex` atomically and uses it for subsequent previews and new TikZ figures

#### Scenario: Standalone export formats
- **WHEN** a user is in standalone mode on the TikZ tab and triggers Save
- **THEN** EqnTide writes the selected format (`PNG` with embedded `EqnTideTikZ` metadata, `SVG`, or `.tex`) atomically to the chosen file path

### Requirement: Office TikZ image width control
The desktop TikZ footer SHALL show a localized, editable Image Width control immediately after DPI only in an Office TikZ session. Width SHALL be independent of preview zoom and DPI, scoped to the session and included in unsaved changes.

#### Scenario: Edit width
- **WHEN** the user adjusts the width in centimeters and changes preview zoom
- **THEN** the chosen document width stays unchanged and saving uses the rendered aspect ratio without recompiling solely for width

#### Scenario: Standalone
- **WHEN** the user opens the standalone TikZ workspace
- **THEN** the footer has no image width control and exports retain their native dimensions
