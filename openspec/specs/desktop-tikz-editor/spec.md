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

### Requirement: Explicit preview trigger without auto-compile
Editing TikZ code or opening an existing TikZ diagram in the TikZ tab SHALL NOT automatically invoke the TeX compiler. Compilation SHALL run only when the user explicitly clicks **Preview** (or presses `Ctrl+Enter`), displaying a compiling state with a **Stop** action until the background job finishes, fails, or is cancelled. Desktop file drag-and-drop SHALL remain scoped to Batch DOCX rather than reopening TikZ PNGs.

#### Scenario: Reopening an existing TikZ image from Office does not auto-compile
- **WHEN** an existing TikZ PNG is opened from an Office session
- **THEN** EqnTide loads its code, template, engine, and DPI and displays the existing image preview immediately without invoking TeX until the user clicks **Preview**

#### Scenario: Preview compiles on demand and reports errors
- **WHEN** a user edits TikZ code and clicks **Preview**
- **THEN** EqnTide compiles on a background thread, updates the preview canvas on success, or replaces the preview pane with the concise error summary and non-redundant log context without losing the user's code on failure

### Requirement: Footer controls and tikz.tex template modal
The TikZ footer SHALL provide **Engine**, **DPI**, **Zoom** (async `ZoomWriter` on wheel), **Template** (`template.svg`), **Preview** (`eye.svg`), and a right-aligned primary action (**Save & Return to Document** in Office sessions, or split **Save PNG** / **Save SVG** / **Save .tex** standalone). **Template** SHALL open a modal to edit `tikz.tex`, apply per figure, save default `tikz_template.tex`, or reset.

#### Scenario: Editing and saving default tikz.tex template
- **WHEN** a user clicks **Template**, adds a LaTeX package, and chooses **Save Default**
- **THEN** EqnTide persists the updated template to `tikz_template.tex` atomically and uses it for subsequent previews and new TikZ figures

#### Scenario: Standalone export formats
- **WHEN** a user is in standalone mode on the TikZ tab and triggers Save
- **THEN** EqnTide writes the selected format (`PNG` with embedded `EqnTideTikZ` metadata, `SVG`, or `.tex`) atomically to the chosen file path
