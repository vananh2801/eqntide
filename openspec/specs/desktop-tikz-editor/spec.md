# desktop-tikz-editor Specification

## Purpose

Provides a dedicated TikZ authoring and preview tab inside EqnTide Desktop with shell-consistent navigation and footer controls, customizable `tikz.tex` template editing, explicit preview compilation, interactive pan/zoom preview, concise error diagnostics, and standalone export.

## Requirements

### Requirement: Dedicated TikZ tab in the desktop shell
EqnTide Desktop SHALL expose a **TikZ** tab in the bottom status bar (`geometry.svg`) alongside Batch, Settings, and About. The workspace SHALL split a recessed monospace code editor (bounded to card padding and rounded corners when scrolling at minimum size) and a recessed preview pane, reusing shell footer/status chrome while keeping the status bar free of TikZ status and error text.

#### Scenario: Navigating to the TikZ tab
- **WHEN** a user clicks the TikZ icon in the bottom status bar
- **THEN** EqnTide switches to the TikZ workspace showing the code editor, preview canvas (`"Click Preview to generate TikZ image"` when empty), and TikZ footer bar while fitting within the minimum window size in both English and Vietnamese without rendering TikZ status text in the bottom status bar

### Requirement: Interactive pan/zoom preview and mutually exclusive error view
The Preview pane SHALL support 1:1 drag-to-pan (`Grab`/`Grabbing` cursors, clamped bounds, double-click recenter), pointer-anchored `Ctrl+Wheel` zoom via `ZoomWriter`, a cached `2x2` repeating checkerboard quad, and guarded `perf::tooltip` hovers. On compile failure, the Preview pane SHALL show only the concise error summary and non-redundant TeX log context (stripping package-loading noise and help boilerplate) with no preview box below.

#### Scenario: Drag-to-move and double-click recenter on the preview
- **WHEN** a user drags across the rendered TikZ preview image and later double-clicks the preview pane
- **THEN** dragging pans the diagram smoothly with `Grab`/`Grabbing` cursors and double-clicking snaps the pan offset back to center

#### Scenario: Compile failure replaces preview without status bar clutter
- **WHEN** a TikZ preview compilation fails with a TeX syntax error
- **THEN** the Preview pane displays only the concise error summary (plus any extra non-redundant code context lines) with no image or empty-preview box below it, and the bottom status bar displays no TikZ error text

### Requirement: Refresh preview on Office Edit and on demand
Opening an Office TikZ edit with nonblank source SHALL start one cancellable background preview from the saved code, template, engine, DPI and background. Opening Insert, opening the standalone workspace and typing SHALL NOT automatically compile. Preview and Ctrl+Enter SHALL remain available on demand. The compiling state SHALL offer Stop until completion. Desktop file drag-and-drop SHALL remain scoped to Batch DOCX.

#### Scenario: Edit a stretched picture
- **WHEN** the user opens Edit TikZ Image with a cached PNG
- **THEN** the preview is generated from source at its natural aspect ratio without displaying or reusing the cached raster or writing to Office

#### Scenario: Edit a floating picture with only a source tag
- **WHEN** Office supplies source without a PNG on Edit
- **THEN** the same preview starts automatically and Stop cancels it without saving

#### Scenario: Preview compiles on demand and reports errors
- **WHEN** the user edits code and triggers Preview or Ctrl+Enter
- **THEN** the background job updates the canvas on success and shows concise diagnostics on failure while preserving the source

#### Scenario: Initial compilation fails
- **WHEN** the automatic preview fails
- **THEN** the user sees the error and can correct and retry the source without a stale image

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
