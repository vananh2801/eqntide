# Design

## Context

See [proposal.md](proposal.md) for motivation and scope.

Currently, EqnTide renders six dialogs across two host contexts:
- Five in-app centered modals in `apps/desktop/src/app/`:
  - `Finish current equation` (`dialogs/finish.rs`) — centered action row
  - `Custom matrix` (`dialogs/matrix.rs`) — right-aligned action row
  - `Shortcut conflict` (`dialogs/shortcut_conflict.rs`) — right-aligned action row
  - `Remove pinned formula` (`pins/confirmation.rs`) — centered action row (currently duplicating width math)
  - `Batch outcome details` (`batch/details.rs`) — left-aligned action row (currently bypassing `modal::button_row` with default `10x6` padding)
- One standalone notice popup (`apps/desktop/src/dialog/ui.rs`, `eqntide-desktop --dialog`) — right-aligned footer action row (`Copy details`, `OK`) over `tokens.app_bg`.

All in-app modals share `ui/modal/frame.rs`, `ui/modal/actions.rs`, and `ui/modal/focus.rs`. Today, `centered_modal` paints `Frame::popup` with `window_fill = tokens.card_bg`, while neutral buttons use `tokens.control_bg` with `Stroke::NONE` (~1.13–1.20:1 fill contrast against `card_bg`). Primary actions use `buttons::primary_button` (`primary_bg`, darkening to `primary_active_bg` with a `1px` edge stroke on focus), which makes keyboard focus nearly invisible in Light mode (white `1px` stroke against light grey) and low-contrast in Dark mode, and visually competes with newly focused secondary buttons when tabbing away from the primary button.

## Goals / Non-Goals

**Goals:**
- Provide an unmistakable, calm, borderless (`Stroke::NONE`) keyboard-focus highlight on dialog action buttons across Ayu Light, Ayu Dark, and adaptive wallpaper accents, matching the tinted `selected_bg` / `selected_fg` visual vocabulary already used in Settings option buttons.
- Improve borderless figure-ground contrast between in-app modal surfaces and neutral dialog buttons without introducing borders.
- Standardize dialog button height, minimum width, internal padding, inter-button spacing, and vertical rhythm across all six dialogs while preserving each dialog's existing action-row alignment.
- Keep non-dialog workspace buttons (`Save` in editor footer, `Convert` in Batch DOCX, About actions, etc.) completely untouched.

**Non-Goals:**
- Changing main-window primary/standard button styling or focus strokes outside dialogs.
- Changing dialog action-row alignments, button ordering, or keyboard focus trap/navigation rules.
- Introducing destructive red button variants or frame/button borders.

## Decisions

### 1. Focus-follows-accent dialog button state model (`Stroke::NONE`)
All dialog action buttons (whether primary or secondary) render through a shared dialog button helper rather than `buttons::primary_button` / `buttons::standard_button`, with zero border strokes in every state:

| State | Fill | Foreground (text & icon) | Stroke |
|---|---|---|---|
| Idle (unfocused, unhovered) | `tokens.control_bg` | `tokens.text_primary` | `Stroke::NONE` |
| Hovered (unfocused) | `tokens.control_hover_bg` | `tokens.text_primary` | `Stroke::NONE` |
| Keyboard-focused (unhovered) | `tokens.selected_bg` | `tokens.selected_fg` | `Stroke::NONE` |
| Focused + hovered, or pressed | `tokens.selected_hover_bg` | `tokens.selected_fg` | `Stroke::NONE` |
| Disabled | `tokens.control_disabled_bg` | `tokens.text_disabled` | `Stroke::NONE` |

**Rationale:** Because every modal automatically focuses its default action on open (`default_id`), the default action is immediately highlighted with `selected_bg` / `selected_fg` when the dialog appears. As the user navigates with `Tab` / `Shift+Tab` / `ArrowLeft` / `ArrowRight`, the accent highlight travels cleanly to the active button with no competing primary fill left behind. Neutral hover (`control_hover_bg`) keeps pointer hover distinct from keyboard focus so hovering another button never creates two identically tinted buttons. `ThemeTokens` already guarantees `>= 5.0:1` foreground contrast for `selected_fg` on `selected_bg` across Light, Dark, and adaptive wallpaper accents.

**Alternatives considered:**
- *Fixed solid primary (`primary_bg`) + `2px` outer focus ring*: Preserves permanent primary hierarchy when focus is on form fields (`Custom matrix`), but leaves the primary button brightly colored while another button (`Discard`/`Cancel`) is focused and adds visual noise via outer rings. Rejected in favor of matching Settings' borderless tinted selection aesthetic.
- *Tinted hover (`selected_bg`) + solid accent focus (`primary_bg`)*: Stronger contrast, but harsher than Settings' selection tone and introduces two accent intensities in a compact row.

### 2. Shared color resolver and clean `focused + hovered` handling in egui
`egui::Style::interact(&response)` maps `response.has_focus() || response.is_pointer_button_down_on()` directly to `widgets.active`, which would collapse focused-idle and focused-hovered into one color if configured only through static `WidgetVisuals`.

To distinguish focused-idle (`selected_bg`) from focused+hovered/pressed (`selected_hover_bg`) cleanly without breaking standard `egui::Button` accessibility (`WidgetInfo`, cursor, text layout):
- Extract a small pure helper `DialogButtonColors::resolve(tokens, enabled, focused, hovered, pressed)` in `ui/modal/actions.rs` (accessible to `dialog/ui.rs` as well).
- In `modal::action_button(ui, tokens, label)`, configure `egui::Button` (or allocate/paint with `WidgetInfo::labeled`) using `DialogButtonColors::resolve` so both standard text dialog buttons and `dialog/ui.rs`'s custom icon+label `Copy details` button share the exact same state machine and colors.
- Ensure disabled dialog buttons render cleanly without double-dimming opacity artifacts (using `control_disabled_bg` and `text_disabled` consistently when `!ui.is_enabled()`).

### 3. In-app modal frame surface: `panel_bg` (`Stroke::NONE`)
In `apps/desktop/src/ui/modal/frame.rs`, set the `centered_modal` frame fill explicitly to `style.visuals.panel_fill` (`tokens.panel_bg`, opaque in both Solid and Image background modes) with `Stroke::NONE` and `inner_margin(MODAL_INNER_MARGIN)` (`20px`).

**Rationale:** `card_bg` sits only ~11–15 RGB steps away from `control_bg`, causing borderless neutral buttons to blend into the modal surface. Stepping the modal surface down one layer to `panel_bg` (matching the main panels and aligning closer to `--dialog`'s `app_bg`) gives `control_bg`, `control_hover_bg`, and `selected_bg` clean, borderless figure-ground separation in both Light (`#EDEDEF` vs `#D6D8DC` / `#ECD4B6`) and Dark (`#1D2028` vs `#2F3440` / `#362918`) modes.

**Alternatives considered:**
- *Add `1px` `tokens.border` to neutral buttons or modal frame*: Explicitly rejected to preserve the borderless Ayu aesthetic.
- *Keep `card_bg` and invent new button fill tokens*: Duplicates neutral surface tokens unnecessarily and diverges from `ThemeTokens` layering.

### 4. Unified dialog button geometry and vertical rhythm
Define shared modal layout constants in `apps/desktop/src/ui/modal/actions.rs` (re-exported from `ui/modal/mod.rs`):
- `MODAL_BUTTON_PADDING = Vec2::new(16.0, 6.0)` (was `14.0 x 6.0`; `Batch details` previously fell back to `10.0 x 6.0`).
- `MODAL_BUTTON_MIN_WIDTH = 80.0` (applied to all dialog action buttons, including `OK` and `Copy details` in `dialog/ui.rs`).
- `MODAL_BUTTON_GAP = theme::SPACE_LG` (`12.0`, up from `8.0`).
- `MODAL_HEADING_SPACING = theme::SPACE_LG` (`12.0`, unifying `8.0` and `12.0` gaps below headings).
- `MODAL_ACTIONS_TOP_SPACE = 18.0` (up from `12.0` / `8.0` to visually separate action rows from headings and body content).
- `MODAL_INNER_MARGIN = 20` (unchanged).
- Button height remains `theme::BUTTON_HEIGHT` (`30.0`) with `theme::CONTROL_CORNER_RADIUS` (`6px`).

Updates to shared row helpers and dialog call sites:
- `modal::button_row` sets `item_spacing.x = MODAL_BUTTON_GAP` and `button_padding = MODAL_BUTTON_PADDING`.
- `modal::centered_button_row` computes each button's rendered width as `(text_width + MODAL_BUTTON_PADDING.x * 2.0).max(MODAL_BUTTON_MIN_WIDTH)` and sums with `MODAL_BUTTON_GAP`, allowing `row_width` to accommodate localized labels cleanly rather than clipping narrow `max_width` bounds.
- `pins/confirmation.rs` replaces its manual width calculation with `modal::centered_button_row`.
- `batch/details.rs` migrates its action row to `modal::button_row` with `Layout::left_to_right(Align::Center)` (preserving left alignment) and `modal::action_button`.
- `dialogs/finish.rs` uses `modal::action_button` for `Stop batch` as well as `Save`, `Discard`, and `Cancel`, with `MODAL_HEADING_SPACING` and `MODAL_ACTIONS_TOP_SPACE` separating sections cleanly.
- `dialog/ui.rs` uses `MODAL_BUTTON_MIN_WIDTH`, `MODAL_BUTTON_PADDING`, `MODAL_BUTTON_GAP`, and the shared dialog button state colors for both `OK` and `Copy details` (keeping `app_bg` and right alignment).

## Risks / Trade-offs

- **[Risk] Wider minimum widths and `12px` gaps may widen compact modals (`Finish current equation`, `Remove pinned formula`, `Custom matrix`) slightly beyond `240px`/`260px` inner width** → Mitigation: Allow `centered_button_row` and modal frames to size naturally to the button row (`>= 240px`/`260px` floor still holds; three `80px` buttons + two `12px` gaps = `264px`), and verify localized `en`/`vi`/`ru` labels do not clip or wrap awkwardly in headless layout tests.
- **[Risk] In `Custom matrix`, moving keyboard focus to `Rows`/`Columns`/`Delimiters` leaves all action buttons neutral with no permanent primary highlight** → Mitigation: Acceptable per the confirmed focus-follows-accent interaction model; `Save` still receives initial focus on modal open and regains the tinted highlight as soon as keyboard focus tabs back to it.
- **[Risk] Existing unit tests asserting `primary_bg` / `primary_active_bg` / `1px` focus strokes on modal buttons or `14px` button padding** → Mitigation: Update modal-specific assertions to verify the new `selected_bg`/`selected_fg` focus states, `Stroke::NONE`, `panel_bg` modal fill, and updated spacing, while keeping existing workspace button tests (`shell_cases.rs` primary/standard focus border tests for non-dialog buttons) passing untouched.
