# Tasks

## 1. Core Zone Navigation Engine & Focus Ring Primitives

- [x] 1.1 Create `apps/desktop/src/app/zone_nav/` (`mod.rs`, `state.rs`, `input.rs`, `overlay.rs`) implementing per-tab zone definitions (`1..N`), `ZoneRegistry` frame collection, standalone `Alt`-tap detection, red-highlighted overlay rendering, `1..N` direct jump, `Tab`/`Shift+Tab` + `Enter` confirm (Option A), `Esc`/`Alt`/click cancel, `Ctrl+Tab`/`Ctrl+Shift+Tab` instant zone switching, zone-scoped `Tab`/`Shift+Tab` trapping, and modal/recorder/popup precedence; verify with unit tests covering all state transitions and edge cases.
- [x] 1.2 Create `apps/desktop/src/ui/focus.rs` providing theme/accent-aware keyboard focus ring painting (including high-contrast borders on accent-filled primary buttons across Light, Dark, and adaptive Image-background modes) and wire `keyboard_focus_visible` state; verify with theme/focus-ring unit tests.

## 2. Editor Tab Zones, Palette 2D Arrows & Sidebar Arrows

- [x] 2.1 Wire all 6 Editor zones (`Sidebar`, `Palette`, `Equation Canvas`, `LaTeX Source`, `Footer`, `Status bar`) into `draw_shell`, `sidebar.rs`, `palette/ribbon.rs`, `canvas/painting.rs`, `footer.rs`, and `status_bar.rs`, keeping `Equation Canvas` and `LaTeX Source` `Tab`/`Shift+Tab` focus-locked as no-ops while trapping `Tab`/`Shift+Tab` inside the other 4 zones and applying keyboard focus rings; verify with Editor zone navigation UI tests.
- [x] 2.2 Implement 2D arrow navigation (`ArrowUp`/`ArrowDown`/`ArrowLeft`/`ArrowRight`) with horizontal auto-scroll and last-focused tile memory on the Editor `Palette` (including `MatricesAndBoxes` trailing tools), `ArrowUp`/`ArrowDown` navigation on the `Sidebar`, and keyboard-vs-pointer activation focus behavior (Palette returns focus to Canvas/LaTeX; Sidebar/Footer keep keyboard focus); verify with Palette and Sidebar keyboard UI tests.

## 3. System Shortcuts Card & Localization

- [x] 3.1 Add `Zone overlay` (`Alt`), `Switch zone` (`Ctrl+Tab / Ctrl+Shift+Tab`), and `Move within zone` (`Tab / Shift+Tab`) to `SYSTEM_SHORTCUTS` in `apps/desktop/src/shortcuts.rs` and add localized strings to `locales/en/desktop.json`, `locales/vi/desktop.json`, and `locales/ru/desktop.json`; verify `cargo test -p eqntide-desktop shortcuts` passes with updated 14-row / 500px assertions and reserved-key checks intact.

## 4. TikZ, Batch, Settings & About Tab Zone Integration

- [x] 4.1 Wire `TikZ` (4 zones: Code pane, Preview pane, Footer, Status bar) and `Batch` (3–4 zones: Toolbar, conditional File Queue, Footer, Status bar) into `ZoneRegistry` with focus rings, scroll-into-view support, and modal/dropdown precedence; verify with TikZ and Batch zone navigation UI tests (preserving `tree_selection_cases.rs`).
- [x] 4.2 Wire `Settings` (2 zones: unified Settings Content including Keyboard Shortcuts, Status bar) and `About` (2 zones: About Content, Status bar) into `ZoneRegistry` with focus rings, scroll-to-focused-control support (including virtualized Keyboard Shortcuts rows), and shortcut-recorder precedence; verify with Settings and About zone navigation UI tests.

## 5. End-to-End Integration & Precommit Verification

- [x] 5.1 Run full workspace verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm all checks pass with zero warnings and all OpenSpec requirements are satisfied.
