# Design

## Context

See `proposal.md` for motivation and scope.

EqnTide Desktop (`apps/desktop/`) renders five tabs (`Editor`, `TikZ`, `Batch`, `Settings`, `About`) inside a single `egui 0.37` shell (`apps/desktop/src/app/shell/mod.rs`). Currently:
- `ModalInput` (`apps/desktop/src/ui/modal/focus.rs`) stores per-frame `ModalFocusState` (`tab_ids`, `button_ids`, `default_id`) and consumes `Tab`/`Shift+Tab` before egui's default focus traversal runs.
- `Equation Canvas`, inline `\command` popup, and `LaTeX Source` lock `Tab`/`Shift+Tab` via `EventFilter { tab: true }` / `CompletionKeyConfig::intercept`.
- All other workspace panels (Sidebar, Palette, Footer, Status bar, TikZ Code/Preview, Batch, Settings, About) fall through to `egui`'s default global `Tab`/`Shift+Tab` traversal, which jumps across unrelated panels and escapes the TikZ code editor.
- `egui 0.37` / `egui-winit` emits `Key::AltLeft` / `Key::AltRight` and `Event::ModifiersChanged`, and `Ctrl+Tab` / `Ctrl+Shift+Tab` are unused and already rejected as palette shortcuts in `shortcuts.rs`.

## Goals / Non-Goals

**Goals:**
- Introduce a single cohesive keyboard zone-navigation subsystem (`apps/desktop/src/app/zone_nav/`) that owns:
  1. Per-tab zone definitions (`1..N`) and frame-collected zone metadata (`rect`, ordered enabled `control_ids`, preferred entry control).
  2. Standalone `Alt`-tap state machine and overlay rendering (numbered badges, red active highlight, `1..N` direct jump, `Tab`/`Shift+Tab` highlight step, `Enter` confirm, `Esc`/`Alt`/click cancel).
  3. Instant `Ctrl+Tab` / `Ctrl+Shift+Tab` zone switching.
  4. Zone-scoped `Tab` / `Shift+Tab` focus trap when the `Alt` overlay is closed (suppressing `egui`'s cross-zone `FocusDirection::Next`/`Previous` on workspace frames).
  5. Palette 2D arrow navigation with horizontal auto-scroll and Sidebar vertical arrow navigation.
  6. Theme-aware keyboard focus ring painting across standard, selectable, custom-painted, and primary controls.
- Keep centered modals (`ModalInput`), Settings shortcut recorder, and open popups (`\command`, Pin picker, dropdowns) at strictly higher input priority.
- Add the three zone-navigation rows to `SYSTEM_SHORTCUTS` and all locale catalogs (`locales/*.json`).

**Non-Goals:**
- Customizing/rebinding `Alt`, `Ctrl+Tab`, `Ctrl+Shift+Tab`, or `Tab`/`Shift+Tab` in Settings.
- Assigning individual letter/keytip chords to sub-buttons inside zones (future work per user direction).
- Changing `ModalInput` behavior or the standalone `DialogUi` add-in notice window.

## Decisions

### 1. Frame-collected zone registry (`ZoneRegistry`) mirroring `ModalFocusState`
- **Choice:** Record each rendered zone's bounding `Rect`, ordered enabled widget `egui::Id`s, and default entry `egui::Id` during frame layout, storing the snapshot in `App.navigation` for the next frame's pre-layout keyboard routing (exactly how `ModalInput` reads previous frame's `ModalFocusState` before widgets draw).
- **Rationale:** Matches the existing proven `egui` pattern in `ui/modal/focus.rs`, automatically adapts to dynamic UI (e.g., Batch File Queue appearing/disappearing, Office TikZ Image Width, Batch Fixed Font Size, enabled/disabled buttons, collapsed Sidebar), and avoids brittle hardcoded widget ID lists.
- **Alternative considered:** Static hardcoded ID lists per tab. Rejected because dynamic/conditional controls (Batch rows, Settings shortcut rows, Palette tiles per category, Retry/Next session buttons) change every frame.

### 2. Standalone `Alt`-tap detection
- **Choice:** Track `alt_tap_armed: bool` in `ZoneNavState`:
  - Arm on `AltLeft`/`AltRight` press (or `ModifiersChanged` transitioning `alt: false -> true`) when no other modifier (`ctrl`/`command`/`shift`) is held and no blocking modal/popup/recorder is active.
  - Disarm immediately on any other key press, text event, pointer press/click, scroll, or `WindowFocused(false)` (covering `Alt+Tab`, `Alt+<shortcut>`, `AltGr`).
  - Toggle the zone overlay only when `Alt` transitions `true -> false` while still armed.
- **Rationale:** Reliably distinguishes bare `Alt` tap from `Alt+<key>` shortcuts and OS `Alt+Tab` across Linux (X11/Wayland) and Windows.

### 3. Input priority & `Tab`/`Shift+Tab` interception order
- **Choice:** Process workspace zone navigation in `draw_shell` **only when** `!has_blocking_modal()`, `shortcut_capture.is_none()`, `!egui::Popup::is_any_open(ctx)`, `!is_pin_picker_open()`, `command_input.is_none()`, and `!office.save_format_menu_open && !tikz.save_menu_open`.
  - First handle `Alt`-tap and active overlay keys (`1..N` including numpad, `Tab`/`Shift+Tab`, `Enter`, `Esc`, pointer click). Consume handled keys and clear `FocusDirection::None` so underlying widgets and `egui` never react.
  - Next handle `Ctrl+Tab` / `Ctrl+Shift+Tab` (match Shift before plain because egui's `consume_key` ignores extra Shift in `Modifiers::NONE`, and check `modifiers.ctrl || modifiers.command` without `alt`).
  - Next handle zone-scoped `Tab` / `Shift+Tab`:
    - If focused widget is in `Equation Canvas` or `LaTeX Source`: leave untouched (existing focus-lock no-op).
    - Otherwise consume `Tab`/`Shift+Tab`, clear `FocusDirection::None`, and focus the next/previous enabled control in the active zone's `control_ids` (wrapping within the zone). When focus moves inside a scrollable container (Settings, Batch, About), mark `scroll_focused_id` so the target widget calls `response.scroll_to_me(None)` on the next paint.
- **Rationale:** Guarantees `Tab`/`Shift+Tab` can never leak across zones while keeping `ModalInput`, `DragValue`, sliders, and text editors intact.

### 4. Palette 2D arrow navigation & Sidebar vertical arrows
- **Choice:** Store `palette_focus_index: Option<usize>` (per category) and expose deterministic widget IDs for Palette tiles and trailing matrix tools (`MatricesAndBoxes`). When a Palette control has focus:
  - `ArrowLeft` / `ArrowRight` / `ArrowUp` / `ArrowDown` compute the nearest neighbor in the 3-row column layout (including the `Custom` + `2x2` matrix tool block), request focus on that tile, and compute the target horizontal `ScrollArea` offset so the focused tile is scrolled cleanly inside `viewport` (taking overflow edge strips into account).
  - Remember the last focused tile index per category so returning from Canvas via `Ctrl+Shift+Tab` or `Alt`->`2` restores that tile.
  - Ensure `needs_full_grid` remains true or explicitly renders the focused tile when keyboard-focused so off-screen tiles are always reachable.
- For Sidebar: when a Sidebar category button has focus, `ArrowUp` / `ArrowDown` cycle through the 13 category buttons (wrapping).
- **Activation focus restoration:** Distinguish keyboard activation from pointer clicks (`!response.clicked_by(PointerButton::Primary)` or tracking `keyboard_nav_active`): Palette activation always restores focus to `active_editor_focus`; Sidebar and Footer button activation via keyboard preserves focus on the activated button instead of jumping back to Canvas.

### 5. Theme-aware keyboard focus rings & red overlay badges
- **Choice:** Track `keyboard_focus_visible: bool` (set `true` on `Alt` overlay jump, `Ctrl+Tab`/`Ctrl+Shift+Tab`, zone `Tab`/`Shift+Tab`, or zone arrow navigation; cleared on pointer click).
  - Provide a shared helper `ui::focus::paint_focus_ring(ui, rect, radius, tokens, is_primary)` that paints a crisp `2.0px` stroke (`tokens.accent` for standard/selectable/icon/tile controls; high-contrast `tokens.text_primary` / outer accent halo for accent-filled primary buttons like Save).
  - Paint overlay number badges on a foreground `egui::Area` (`Order::Foreground`) anchored at the top-left inset of each zone's `Rect`: neutral high-contrast badge (`tokens.card_bg` + `tokens.border_hover` + `tokens.text_primary`) for inactive zones, and a high-contrast red badge (`Color32::from_rgb(214, 48, 49)` light / `Color32::from_rgb(235, 77, 75)` dark with white bold numeral) for the currently selected zone.

### 6. System Shortcuts table & i18n
- **Choice:** Add 3 entries to `SYSTEM_SHORTCUTS` in `apps/desktop/src/shortcuts.rs`:
  - `ShortcutsSystemZoneOverlay` → `"Alt"`
  - `ShortcutsSystemSwitchZone` → `"Ctrl+Tab / Ctrl+Shift+Tab"`
  - `ShortcutsSystemMoveWithinZone` → `"Tab / Shift+Tab"`
- Update all locale JSON catalogs in `locales/` (verified by `apps/desktop/build.rs`). `SHORTCUT_SCROLL_HEIGHT` in `apps/desktop/src/app/preferences/shortcuts/view.rs` already derives from `SYSTEM_SHORTCUTS.len()`, updating automatically from `392px` (11 rows) to `500px` (14 rows).

## Risks / Trade-offs

- **[Risk] `egui` virtualized rows in Settings Keyboard Shortcuts & Batch File Queue** (`show_rows` only instantiates visible rows) → **Mitigation:** Collect visible row widget IDs in `ZoneRegistry`, and when `Tab`/`Shift+Tab` reaches the first/last visible row of a virtualized list while more rows exist off-screen, nudge the list scroll offset so the next row mounts and receives focus cleanly; also always call `scroll_to_me(None)` on newly focused widgets inside `ScrollArea`s.
- **[Risk] `Alt` key intercepted by Linux window managers / Windows menu mnemonic** → **Mitigation:** `egui-winit` receives `Key::AltLeft`/`Key::AltRight` and `ModifiersChanged` directly for focused windows; additionally `Ctrl+Tab`/`Ctrl+Shift+Tab` provides an always-available instant zone-switching alternative.
- **[Risk] Existing tests asserting `SYSTEM_SHORTCUTS.len() == 11` or `392.0` scroll height or `Batch` cross-widget `Tab`** → **Mitigation:** Audit and update shortcut-table count/height assertions in `shortcut_tests.rs` and verify `tree_selection_cases.rs` passes within the Batch File Queue zone.
- **[Risk] Palette performance when arrow-navigating large categories** → **Mitigation:** Keep normal pointer-scroll virtualization intact (`needs_full_grid` only when keyboard focus is active inside Palette or AccessKit is enabled), and clamp horizontal offset cleanly without triggering extra atlas rasterization.
