## REMOVED Requirements

### Requirement: Explicit preview trigger without auto-compile
**Reason**: Office Edit must regenerate previews even when an existing PNG is available.
**Migration**: Use the Office Edit and on-demand preview requirement below.

## ADDED Requirements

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
