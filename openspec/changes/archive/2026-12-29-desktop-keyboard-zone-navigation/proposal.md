# Proposal

## Why

Keyboard focus traversal in the EqnTide desktop application currently mixes ad-hoc focus locks (Canvas, LaTeX source, inline `\command` popup) with raw `egui` `Tab`/`Shift+Tab` traversal across all other chrome and tabs, which causes focus to jump unpredictably out of the TikZ code editor, get trapped upon entering Canvas or LaTeX, and require dozens of `Tab` presses to cross toolbar and palette buttons. Introducing an `Alt` numbered zone overlay paired with `Ctrl+Tab`/`Ctrl+Shift+Tab` fast zone switching, intra-zone `Tab`/`Shift+Tab` focus scoping, 2D palette arrow navigation, and theme-aware focus rings makes every workspace tab cleanly and predictably keyboard-navigable without breaking modals, sliders, or text editing.

## What Changes

- Add an `Alt` key-tap (standalone press-and-release without chord interference) numbered zone overlay (`1..N`) across all 5 desktop tabs (`Editor`, `TikZ`, `Batch`, `Settings`, `About`):
  - **Editor (6 zones):** `(1)` Sidebar, `(2)` Palette, `(3)` Equation Canvas, `(4)` LaTeX Source, `(5)` Footer, `(6)` Status bar.
  - **TikZ (4 zones):** `(1)` Code pane (`Template` + TikZ code editor), `(2)` Preview pane (`Zoom`), `(3)` Footer, `(4)` Status bar.
  - **Batch (3–4 zones):** `(1)` Toolbar, `(2)` File Queue (omitted when empty), `(3)` Footer, `(4)` Status bar.
  - **Settings (2 zones):** `(1)` Settings Content (all settings cards including Keyboard Shortcuts as one contiguous navigable zone), `(2)` Status bar.
  - **About (2 zones):** `(1)` About Content, `(2)` Status bar.
- Highlight the currently focused zone's number badge in red by default while the overlay is open; support direct jump-and-close via number keys (`1..N`), red-badge cycling via `Tab`/`Shift+Tab` with `Enter` confirmation (Option A), and cancel via `Esc`, a second `Alt` tap, or pointer click.
- Add instant zone cycling via `Ctrl+Tab` (next zone) and `Ctrl+Shift+Tab` (previous zone) with wraparound, moving focus directly between numbered zones without opening the overlay.
- Scope `Tab`/`Shift+Tab` (when the `Alt` overlay is closed) strictly inside the active zone's enabled controls (trapping focus within the zone and auto-scrolling scroll areas to keep focused controls visible), while keeping `Equation Canvas` and `LaTeX Source` focus-locked as no-ops and keeping arrow keys free for sliders, `DragValue` controls, dropdowns, and text/math carets.
- Add 2D arrow navigation (`ArrowUp`/`ArrowDown`/`ArrowLeft`/`ArrowRight`) with horizontal auto-scroll inside the **Palette** (including `MatricesAndBoxes` trailing tools) and `ArrowUp`/`ArrowDown` navigation in the **Sidebar**; preserve last-focused palette tile when returning via `Ctrl+Shift+Tab` or `Alt`, return focus to Canvas/LaTeX after activating a Palette tile, and keep keyboard focus in place after activating Sidebar/Footer/Settings/Batch/About controls via keyboard.
- Render a clear theme/accent-aware focus ring on keyboard-focused controls and buttons (using high-contrast borders on accent-filled primary buttons such as Save).
- Preserve higher-priority keyboard owners: centered modal dialogs (`ModalInput`), the Settings shortcut recorder, and open popups (`\command`, Pin picker, dropdown menus) take precedence over `Alt` overlay and `Ctrl+Tab`/`Ctrl+Shift+Tab`.
- Document the new navigation shortcuts (`Alt`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, and in-zone `Tab`/`Shift+Tab`) in the read-only left column of the **Keyboard Shortcuts** card in Settings (localized across all supported desktop languages).

## Capabilities

### New Capabilities
- `desktop-keyboard-zone-navigation`: Two-layer desktop keyboard navigation across all 5 tabs via `Alt` numbered zone overlay, `Ctrl+Tab`/`Ctrl+Shift+Tab` instant zone switching, zone-scoped `Tab`/`Shift+Tab`, Palette/Sidebar arrow navigation, theme-aware focus rings, and modal/popup precedence.

### Modified Capabilities
- `desktop-custom-shortcuts`: Expand the read-only left **System Shortcuts** column in Settings (and its matching right-column viewport height) to list the new zone-navigation shortcuts alongside existing fixed shortcuts, while keeping `Tab`/`Shift+Tab`/`Ctrl+Tab` reserved from palette assignment.

## Impact

- **Desktop App (`apps/desktop/src/app/`):** New zone-navigation state, `Alt`-tap detector, `Ctrl+Tab`/`Ctrl+Shift+Tab` router, zone focus registry/trap, overlay badge renderer, focus-ring styling helpers, Palette 2D arrow navigation + auto-scroll, Sidebar arrow navigation, keyboard-vs-pointer focus restoration behavior, and Settings scroll-to-focus support.
- **Shortcuts & i18n (`apps/desktop/src/shortcuts.rs`, `apps/desktop/src/app/preferences/shortcuts/view.rs`, desktop i18n catalogs):** Add read-only system shortcut entries and localized labels in all desktop languages.
- **Specs & Tests (`apps/desktop/src/app/tests/`):** Update existing shortcut row-count / viewport-height assertions and add comprehensive unit/UI tests for all 5 tabs, Alt-tap isolation, `Ctrl+Tab`/`Ctrl+Shift+Tab`, zone-scoped `Tab`/`Shift+Tab`, Palette 2D arrows, focus rings, and modal/popup precedence.
