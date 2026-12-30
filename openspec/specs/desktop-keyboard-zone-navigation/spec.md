# desktop-keyboard-zone-navigation Specification

## Purpose

Provides structured two-layer keyboard navigation across all five EqnTide Desktop workspace tabs using an `Alt` numbered zone overlay, `Ctrl+Tab`/`Ctrl+Shift+Tab` direct zone cycling, zone-trapped `Tab`/`Shift+Tab` focus traversal, Palette/Sidebar arrow navigation, and theme-aware focus rings while preserving modal, popup, slider, and editor input priority.

## Requirements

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

### Requirement: Standalone Alt-tap toggles the numbered zone overlay with red active highlight
Pressing and releasing `Alt` alone without another key press, pointer click, or window focus loss SHALL toggle the numbered zone overlay on the active workspace tab. While open, the badge of the currently selected zone (defaulting to the zone currently holding focus) SHALL render with a high-contrast red highlight.

#### Scenario: Tapping Alt opens the overlay with the active zone highlighted in red
- **WHEN** focus is on Equation Canvas (zone `3`) and the user presses and releases `Alt` alone
- **THEN** the numbered zone overlay appears with badge `3` highlighted in red and all other zone badges in neutral high-contrast styling

#### Scenario: Alt chord shortcuts and Alt+Tab do not open the overlay
- **WHEN** the user presses `Alt+F`, `Ctrl+Alt+V`, or `Alt+Tab` (causing window focus loss) and then releases `Alt`
- **THEN** the zone overlay does not open and any assigned `Alt` shortcut executes normally

#### Scenario: Number keys jump directly and dismiss the overlay
- **WHEN** the zone overlay is open on Editor and the user presses `2` (top-row or numpad)
- **THEN** keyboard focus moves immediately to the Palette zone and the overlay closes

#### Scenario: Tab and Shift+Tab move the red highlight and Enter confirms
- **WHEN** the zone overlay is open with badge `3` highlighted in red and the user presses `Tab`, then `Shift+Tab`, then `Tab`, then `Enter`
- **THEN** the red highlight moves `3 -> 4 -> 3 -> 4` without moving underlying focus until `Enter` is pressed, and pressing `Enter` moves focus to zone `4` (LaTeX Source) and closes the overlay

#### Scenario: Esc, a second Alt tap, or a pointer click cancels the overlay
- **WHEN** the zone overlay is open and the user presses `Esc`, taps `Alt` again, or clicks anywhere with the pointer
- **THEN** the overlay closes immediately and focus remains where it was before opening the overlay (or moves to the clicked target on click)

### Requirement: Instant adjacent zone switching with Ctrl+Tab and Ctrl+Shift+Tab
When no modal, shortcut recorder, or blocking popup is active, pressing `Ctrl+Tab` SHALL move keyboard focus immediately to the next numbered zone (with wraparound) and pressing `Ctrl+Shift+Tab` SHALL move keyboard focus immediately to the previous numbered zone (with wraparound) without opening the `Alt` overlay.

#### Scenario: Returning from Equation Canvas to Palette with Ctrl+Shift+Tab
- **WHEN** focus is on Equation Canvas (zone `3`) after inserting a symbol from Palette (zone `2`) and the user presses `Ctrl+Shift+Tab`
- **THEN** keyboard focus jumps directly back to the Palette zone (restoring its last focused tile when available) without opening the `Alt` overlay

#### Scenario: Ctrl+Tab wraps from the last zone back to zone 1
- **WHEN** focus is on Status bar (the last zone of the active tab) and the user presses `Ctrl+Tab`
- **THEN** keyboard focus wraps to zone `1` of the active tab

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

### Requirement: Two-mode keyboard interaction for numeric sliders and DragValue controls
Focusing a numeric slider or `DragValue` control (`Font size`, `Zoom`, `TikZ Zoom`, `TikZ Width`, `Overlay opacity`, `Canvas opacity`, `Batch Fixed Font Size`) via keyboard SHALL enter Adjust mode (displaying the normal control face with a focus ring rather than text-edit mode) where `ArrowUp`/`ArrowRight` increment and `ArrowDown`/`ArrowLeft` decrement. Pressing `Enter` SHALL enter manual text-edit mode, where `Enter` commits and `Esc` reverts the edit while returning focus to Adjust mode.

#### Scenario: Focused numeric slider adjusts with arrows and enters manual edit only on Enter
- **WHEN** the user focuses `Font size` or `Overlay opacity` via keyboard navigation, presses `ArrowRight`, `ArrowUp`, `ArrowLeft`, and `ArrowDown`, then presses `Enter`, types a new value, and presses `Enter` (or presses `Esc` to cancel)
- **THEN** initial focus shows the bar face with a focus ring without opening text-edit mode, `ArrowUp`/`ArrowRight` increment and `ArrowDown`/`ArrowLeft` decrement by one discrete step, pressing `Enter` opens manual text entry, pressing `Enter` commits the typed value and returns to Adjust mode, and pressing `Esc` restores the pre-edit value and returns to Adjust mode

### Requirement: Keyboard dropdown open, selection, and Escape dismissal
When a dropdown trigger or standalone Save split-format caret button has keyboard focus, pressing `Enter` SHALL open its option list and focus the selected option, `ArrowUp`/`ArrowDown` SHALL cycle options cleanly regardless of upward or downward popup placement while `Tab`/`Shift+Tab` stays trapped inside the list, `Enter` SHALL select and close, and `Esc` SHALL dismiss without changing the value while restoring focus to the trigger.

#### Scenario: Upward and downward dropdowns and Save format menus navigate cleanly with keyboard
- **WHEN** the user focuses an upward-opening dropdown (`Batch Target`, `TikZ Engine`), a downward dropdown (`Settings Category Filter`), or a standalone Save format menu caret via keyboard, presses `Enter`, navigates with `ArrowDown`/`ArrowUp`, presses `Tab`, and presses `Esc`
- **THEN** `Enter` opens the option list with the selected option focused, `ArrowDown`/`ArrowUp` wrap cleanly through all options, `Tab` does not escape behind the popup, and `Esc` hides the list without altering the value while restoring keyboard focus to the trigger button

### Requirement: Escape from Editor chrome zones returns to the last active editor surface
When on the Editor tab with no modal, overlay, popup, or manual numeric edit active and keyboard focus is inside a chrome zone (`Sidebar`, `Palette`, `Footer`, or `Status bar`), pressing `Esc` SHALL return keyboard focus to the most recently active editor surface (`Equation Canvas` or `LaTeX Source`) without triggering window close, while pressing `Esc` when focus is already on `Equation Canvas` SHALL retain its existing close/finish behavior.

#### Scenario: Escape from Editor chrome returns to Canvas or LaTeX Source
- **WHEN** the user was last editing in `LaTeX Source` (or `Equation Canvas`), jumps to `Sidebar`, `Palette`, `Footer`, or `Status bar`, and presses `Esc`
- **THEN** keyboard focus immediately returns to `LaTeX Source` (or `Equation Canvas`) without opening the Finish dialog, whereas pressing `Esc` while already focused on `Equation Canvas` continues to request close/finish

### Requirement: Palette 2D arrow navigation and Sidebar vertical arrow navigation
While keyboard focus is inside the Editor **Palette**, `ArrowLeft`, `ArrowRight`, `ArrowUp`, and `ArrowDown` SHALL move focus across the three-row tile grid and trailing matrix tool block alongside `Tab`/`Shift+Tab`, scrolling the palette horizontally whenever the focused tile would fall outside the viewport. While keyboard focus is inside the Editor **Sidebar**, `ArrowUp` and `ArrowDown` SHALL move focus vertically across category buttons alongside `Tab`/`Shift+Tab`.

#### Scenario: Arrow keys navigate the 3-row Palette and auto-scroll hidden columns into view
- **WHEN** keyboard focus is on a Palette tile in an overflowing category and the user presses `ArrowRight` repeatedly past the visible edge, then `ArrowDown`
- **THEN** focus moves across columns and rows in 2D grid order and the palette horizontal scroll offset updates so the focused tile remains fully visible

#### Scenario: Activating Palette vs Sidebar and Footer controls via keyboard
- **WHEN** the user activates a Palette tile with `Enter` or `Space`, versus activating a Sidebar category or Footer toggle button with `Enter` or `Space`
- **THEN** activating a Palette tile inserts its template, remembers that tile for subsequent returns, and restores focus to the active Equation Canvas or LaTeX Source, whereas activating a Sidebar or Footer button via keyboard keeps keyboard focus on that control

### Requirement: Theme-aware keyboard focus ring on focused controls
Keyboard-focused buttons, palette tiles, sidebar categories, dropdown triggers, checkboxes, and action controls across all five workspace tabs SHALL display a clearly visible focus ring derived from the active theme accent color, switching to a high-contrast border on accent-filled primary buttons so the focus ring remains legible in Light, Dark, and adaptive Image-background modes.

#### Scenario: Focused standard and primary buttons show legible theme-aware focus rings
- **WHEN** keyboard navigation focuses a standard button, palette tile, or status navigation icon, and then moves focus to the primary `Save` button in Light, Dark, or adaptive Image-background mode
- **THEN** the standard control renders a visible accent-colored focus ring and the accent-filled primary `Save` button renders a high-contrast focus border that does not blend into the button fill

### Requirement: Modal, shortcut recorder, and popup input precedence
When a centered modal dialog (`ModalInput`), the Settings shortcut recorder, an inline `\command` popup, the Pin picker, or an open dropdown menu is active, `Alt` zone overlay activation and `Ctrl+Tab`/`Ctrl+Shift+Tab` zone switching SHALL be suppressed so the active overlay, modal, or recorder retains exclusive ownership of keyboard input.

#### Scenario: Open modal keeps ModalInput Tab trap and blocks Alt overlay
- **WHEN** the Custom Matrix or Finish modal is open and the user taps `Alt`, presses `Ctrl+Tab`, or presses `Tab`/`Shift+Tab`
- **THEN** the zone overlay does not open, `Ctrl+Tab` does not move focus behind the modal, and `Tab`/`Shift+Tab` continue cycling within the modal's enabled controls
