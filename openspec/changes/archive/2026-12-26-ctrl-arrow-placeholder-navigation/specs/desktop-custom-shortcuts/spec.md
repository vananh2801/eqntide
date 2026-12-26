# Spec Delta

## MODIFIED Requirements

### Requirement: Two-column keyboard shortcuts panel directly in Settings
The desktop **Settings** tab SHALL render a full-width **Keyboard Shortcuts** card with a single-row header (**Keyboard Shortcuts**, **Reset to defaults**, search box, and category dropdown) above two borderless `30%` / `70%` `panel_bg` columns separating read-only system shortcuts on the left from customizable palette shortcuts on the right.

#### Scenario: Header places Reset to defaults to the left of search and category filters
- **WHEN** the user opens the **Settings** tab and views the **Keyboard Shortcuts** card
- **THEN** `"Keyboard Shortcuts"` sits on the left of the header row while `"Reset to defaults"`, `"Search label, LaTeX, or shortcut…"`, and `"All categories"` sit right-aligned on the same header row in left-to-right order (`title < Reset < Search < Category`), and separate muted section subheadings are omitted

#### Scenario: Left column displays split read-only system shortcuts and preserves outer page scrolling
- **WHEN** the user views the left `30%` column of the **Keyboard Shortcuts** card
- **THEN** it renders inside a borderless `panel_bg` container (`16px` inner padding, zero outer margin, matching the right column's top and bottom alignment without horizontal divider lines) listing 11 individual read-only rows (`Save equation` -> `Ctrl+S`, `Undo` -> `Ctrl+Z`, `Redo` -> `Ctrl+Y / Ctrl+Shift+Z`, `Select all` -> `Ctrl+A`, `Copy` -> `Ctrl+C`, `Cut` -> `Ctrl+X`, `Paste` -> `Ctrl+V`, `Next placeholder` -> `Ctrl+→`, `Previous placeholder` -> `Ctrl+←`, `Close popup / Exit` -> `Esc`, `Pin selection` -> `Ctrl+D`) with each label left-aligned and its borderless `control_bg` shortcut badge right-aligned, and mouse-wheel scrolling over this left column scrolls the outer Settings page

#### Scenario: Right palette table displays enlarged icons and LaTeX commands
- **WHEN** the user views the right `70%` **Palette Shortcuts** list in Settings
- **THEN** it renders inside a matching borderless `panel_bg` container (`16px` inner padding, zero outer margin, `16px` gap from the left column, `392px` vertical scroll viewport, sized to match the eleven fixed rows) where each row displays its `44.0×28.6` `PaletteAtlas` icon, canonical LaTeX `source` in monospace text (omitting human-readable name labels from the row face while keeping them in hover tooltips and search matching), shortcut button (`Set shortcut` or active chord), and clear (`×`) button when assigned

#### Scenario: Filtering and searching the palette shortcuts table
- **WHEN** the user enters a search query (matching label, LaTeX `source`, or shortcut text) or selects a category filter (`All categories`, `Assigned only`, or a specific palette group from `UI_GROUPS`)
- **THEN** the **Palette Shortcuts** list updates immediately inside the bounded scrollable container to show only matching palette items

### Requirement: Suppress Emacs/Readline deletion chords inside text inputs
While a text-editing control has focus and Settings shortcut recording is inactive, the desktop application SHALL suppress `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, and `Ctrl+W` so they do not delete text, while preserving standard editing keys (with plain `Ctrl+ArrowLeft` / `Ctrl+ArrowRight` dedicated to placeholder navigation in `LaTeX source` and the inline `\command` popup) and keeping `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, and `Ctrl+W` active on the **Equation canvas** and in the Settings shortcut recorder.

#### Scenario: Ctrl+H, Ctrl+K, Ctrl+U, and Ctrl+W do not mutate text inputs
- **WHEN** focus is inside the `LaTeX source` box, Settings shortcut search box, inline `\command` input, or an active numeric `DragValue` text field and the user presses `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, or `Ctrl+W`
- **THEN** the text content and cursor selection remain unmodified

#### Scenario: Standard text-editing and clipboard chords remain functional
- **WHEN** focus is inside a text-editing control such as `LaTeX source` and the user presses `Ctrl+Shift+Arrow*`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Home`, `Ctrl+End`, or OS clipboard chords (`Ctrl/Shift+Insert`, `Shift+Delete`), or presses `Ctrl+Arrow*` inside ordinary text inputs such as the Settings shortcut search box
- **THEN** cursor movement, word selection, word deletion, and clipboard actions behave normally

#### Scenario: Ctrl+H, Ctrl+K, Ctrl+U, and Ctrl+W remain available on Equation canvas and in Settings recorder
- **WHEN** the user records `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, or `Ctrl+W` in Settings or presses an assigned one on the focused **Equation canvas**
- **THEN** Settings records the chord normally and the Equation canvas dispatches the assigned palette template (such as `Ctrl+H` for `^{#?}`)
