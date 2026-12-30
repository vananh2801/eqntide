# Spec Delta

## MODIFIED Requirements

### Requirement: Numbered workspace zones across all five desktop tabs
Each desktop tab SHALL expose ordered numbered major UI zones (`1..N`): Editor (Sidebar, Palette, Equation Canvas, LaTeX Source, Footer, Status bar), TikZ (Left header action bar, optional Code/Template/CWL list body below it, Preview pane, Footer, Status bar), Batch (Toolbar, optional File Queue when non-empty, Footer, Status bar), Settings (Settings Content, Status bar), and About (About Content, Status bar).

#### Scenario: Editor exposes six numbered zones
- **WHEN** the user is on the Editor tab and activates the `Alt` zone overlay
- **THEN** numbered badges `1` through `6` are shown for Sidebar, Palette, Equation Canvas, LaTeX Source, Footer, and Status bar in order

#### Scenario: TikZ splits the left header bar and lower body into separate zones
- **WHEN** the user is on the TikZ tab in code, inline template, or populated CWL manager mode and activates the `Alt` zone overlay
- **THEN** five zones are numbered: `(1)` Left header action bar, `(2)` Code/Template editor or CWL file list, `(3)` Preview pane, `(4)` Footer, and `(5)` Status bar
- **AND** when the inline CWL list is empty, the lower body zone is omitted so only `(1)` Left header, `(2)` Preview pane, `(3)` Footer, and `(4)` Status bar are numbered

#### Scenario: Batch omits the File Queue zone when no files are queued
- **WHEN** the user is on the Batch tab with an empty file queue and activates the `Alt` zone overlay
- **THEN** only three zones are numbered: `(1)` Toolbar, `(2)` Footer, and `(3)` Status bar, and once a file is added, File Queue becomes `(2)` with Footer as `(3)` and Status bar as `(4)`

#### Scenario: Settings combines all cards into one navigable content zone
- **WHEN** the user is on the Settings tab and activates the `Alt` zone overlay
- **THEN** two zones are numbered: `(1)` Settings Content and `(2)` Status bar

### Requirement: Zone-scoped Tab and Shift+Tab traversal inside the active zone
With overlays, modals, dropdowns, and shortcut capture closed, `Tab` and `Shift+Tab` SHALL cycle enabled controls within the active zone with wraparound. Equation Canvas and LaTeX Source SHALL lock both keys as no-ops. In TikZ, `Tab`/`Shift+Tab` SHALL cycle `TikzHeader` buttons and CWL trash buttons within their zones, while focused code or template editors SHALL reserve them for indentation and offer `Alt+T`. Arrow keys SHALL NOT move focus outside Sidebar and Palette.

#### Scenario: Tab stays trapped inside Footer while arrow keys do not jump between ordinary buttons
- **WHEN** keyboard focus is on a button in Footer, Status bar, Batch Toolbar, Settings, or About and the user presses `ArrowLeft`, `ArrowRight`, `ArrowUp`, or `ArrowDown`, followed by `Tab` and `Shift+Tab`
- **THEN** the arrow keys leave focus unchanged on that button, while `Tab` and `Shift+Tab` cycle strictly among enabled controls within the active zone (wrapping at zone boundaries)

#### Scenario: Tab moves seamlessly through Settings cards and Keyboard Shortcuts
- **WHEN** keyboard focus is in Settings Content (zone `1`) and the user presses `Tab` past the upper settings cards into Keyboard Shortcuts, then presses `Shift+Tab`
- **THEN** `Tab` advances into Keyboard Shortcuts controls (Reset, Filter, Search, and visible shortcut actions) while scrolling focused controls into view, `Shift+Tab` returns back through the upper cards, and neither key escapes into the Status bar

#### Scenario: Canvas and LaTeX Source keep Tab and Shift+Tab as focus-locked no-ops
- **WHEN** Equation Canvas or LaTeX Source has focus and the `Alt` overlay is closed and the user presses `Tab` or `Shift+Tab`
- **THEN** neither text nor caret changes and focus remains locked on that editor surface

#### Scenario: Edit TikZ code without moving focus to Template
- **WHEN** the TikZ code input has focus and the user presses `Tab` or `Shift+Tab` with or without suggestions
- **THEN** the input indents or outdents, keeps focus and never accepts a suggestion or moves focus to the header bar
- **AND** `Ctrl+Tab` and `Ctrl+Shift+Tab` jump directly between `TikzHeader`, `TikzCode`, and `TikzPreview` while dismissing any code suggestions

#### Scenario: Toggle inline Template mode from the editor
- **WHEN** the user presses `Alt+T` in the TikZ code editor while controls are enabled
- **THEN** the left pane switches inline to **Template** mode, dismissing suggestions and focusing the template editor without activating the zone overlay
- **AND** pressing `Alt+T` again or saving via `Ctrl+S` returns to **TikZ code** and restores focus to the code editor
