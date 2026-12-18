# Spec Delta

## MODIFIED Requirements

### Requirement: Two-column keyboard shortcuts panel directly in Settings
The desktop **Settings** tab SHALL render a full-width **Keyboard Shortcuts** card with a single-row header (**Keyboard Shortcuts**, **Reset to defaults**, search box, and category dropdown) above two borderless `30%` / `70%` `panel_bg` columns separating read-only system shortcuts on the left from customizable palette shortcuts on the right.

#### Scenario: Header places Reset to defaults to the left of search and category filters
- **WHEN** the user opens the **Settings** tab and views the **Keyboard Shortcuts** card
- **THEN** `"Keyboard Shortcuts"` sits on the left of the header row while `"Reset to defaults"`, `"Search label, LaTeX, or shortcut…"`, and `"All categories"` sit right-aligned on the same header row in left-to-right order (`title < Reset < Search < Category`), and separate muted section subheadings are omitted

#### Scenario: Left column displays split read-only system shortcuts and preserves outer page scrolling
- **WHEN** the user views the left `30%` column of the **Keyboard Shortcuts** card
- **THEN** it renders inside a borderless `panel_bg` container (`16px` inner padding, zero outer margin, matching the right column's top and bottom alignment without horizontal divider lines) listing 11 individual read-only rows (`Save equation` -> `Ctrl+S`, `Undo` -> `Ctrl+Z`, `Redo` -> `Ctrl+Y / Ctrl+Shift+Z`, `Select all` -> `Ctrl+A`, `Copy` -> `Ctrl+C`, `Cut` -> `Ctrl+X`, `Paste` -> `Ctrl+V`, `Next placeholder` -> `Tab`, `Previous placeholder` -> `Shift+Tab`, `Close popup / Exit` -> `Esc`, `Pin selection` -> `Ctrl+D`) with each label left-aligned and its borderless `control_bg` shortcut badge right-aligned, and mouse-wheel scrolling over this left column scrolls the outer Settings page

#### Scenario: Right palette table displays enlarged icons and LaTeX commands
- **WHEN** the user views the right `70%` **Palette Shortcuts** list in Settings
- **THEN** it renders inside a matching borderless `panel_bg` container (`16px` inner padding, zero outer margin, `16px` gap from the left column, `392px` vertical scroll viewport, sized to match the eleven fixed rows) where each row displays its `44.0×28.6` `PaletteAtlas` icon, canonical LaTeX `source` in monospace text (omitting human-readable name labels from the row face while keeping them in hover tooltips and search matching), shortcut button (`Set shortcut` or active chord), and clear (`×`) button when assigned

#### Scenario: Filtering and searching the palette shortcuts table
- **WHEN** the user enters a search query (matching label, LaTeX `source`, or shortcut text) or selects a category filter (`All categories`, `Assigned only`, or a specific palette group from `UI_GROUPS`)
- **THEN** the **Palette Shortcuts** list updates immediately inside the bounded scrollable container to show only matching palette items


## ADDED Requirements

### Requirement: Fixed system pin shortcut
Pin selection SHALL use fixed Ctrl+D (Cmd+D on macOS). Settings SHALL display it read-only in the left system shortcut column, without a separate editor. Palette assignment SHALL reject this reserved chord. Obsolete pin_shortcut customization and conflicting legacy palette overrides SHALL not replace the system action.

#### Scenario: Fixed shortcut in Settings
- **WHEN** the user opens Keyboard Shortcuts in Settings
- **THEN** Pin selection and Ctrl+D appear as a read-only row in the left table and no Apply shortcut control is shown

#### Scenario: Reserved assignment
- **WHEN** the user tries to assign Ctrl+D to a palette template
- **THEN** the standard reserved-system conflict is reported and pinning keeps its fixed binding

#### Scenario: Legacy customization
- **WHEN** stored preferences contain a custom pin_shortcut or a palette Ctrl+D assignment
- **THEN** the fixed pin binding remains active and the conflicting legacy customization is ignored
