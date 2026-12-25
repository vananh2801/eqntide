# Design

## Context

See `proposal.md` for motivation and scope.

1. **Pinned Formulas button**: In `apps/desktop/src/app/pins/popup.rs`, `draw_pin_popup` intentionally excludes pointer clicks inside `self.pins.toolbar` from `clicked_elsewhere()` dismissal so the footer pin button's own click handler controls toggling. However, `draw_pin_toolbar` in `apps/desktop/src/app/pins/view.rs` unconditionally sets `self.pins.placement = Placement::Footer` and calls `self.pin_selection()`, which either re-opens or no-ops when `self.pins.open` is already `true`. The standalone Save format menu in `apps/desktop/src/app/session/save_controls.rs` already implements the reference toggle pattern.
2. **Secondary-view Back spacing**: In `apps/desktop/src/app/shell/mod.rs`, `CentralPanel` applies `theme::SPACE_LG` (`12px`) vertical margin only when `self.tab == 1` (Batch DOCX), leaving `tab == 2` (Settings) and `tab == 3` (About) on `CONTENT_PADDING` (`8px`). Simultaneously, `ui::buttons::back_button` in `apps/desktop/src/ui/buttons.rs` unconditionally calls `ui.add_space(theme::SPACE_MD)` (`8px`). Because Batch zeroes `ui.spacing_mut().item_spacing.y` and adds a manual `theme::SPACE_LG - theme::SPACE_MD` (`4px`) spacer in `apps/desktop/src/app/batch/drop.rs`, Batch gets `12px` top + `12px` below Back (`workspace.top() == 54.0`), whereas Settings and About keep default `item_spacing.y = 8px` and get `8px` top + `16px` below Back (shifting Back up by `4px` while the first card still starts at `y = 54.0`).

## Goals / Non-Goals

**Goals:**
- Make clicking the footer pin button reliably toggle off an open picker in every open mode (footer, canvas caret, source caret, replacement, keyboard move) while preserving focus restoration and click suppression.
- Align `CentralPanel` outer margins (`12px` all four sides) and Back-to-content spacing (`12px`) identically across Batch DOCX, Settings, and About without changing Batch's existing workspace geometry (`workspace.top() == 54.0`) or Editor's `8px` vertical padding.

**Non-Goals:**
- Changing keyboard shortcuts (`Ctrl+D` behavior while the picker is open) or selection-drag-to-pin gestures.
- Altering internal card-to-card spacing inside Settings or About, or changing the Editor tab (`tab == 0`) layout.

## Decisions

### Decision 1: Handle open-picker dismissal directly in `draw_pin_toolbar` before changing `placement`
- **Choice**: In `apps/desktop/src/app/pins/view.rs`, when `response.clicked() && self.pins.selection_drag.is_none()`, branch on `self.pins.open`:
  - If `self.pins.open` is `true` (and `!self.has_pin_removal_confirmation()`): capture `target = self.pin_focus_target()`, call `self.dismiss_pin_navigation()`, set `self.pins.dismissed_frame = Some(ui.ctx().cumulative_frame_nr())`, call `self.dismiss_command_input()`, and set `self.pending_focus_restore = Some(target)`.
  - Otherwise: set `self.pins.placement = Placement::Footer` and call `self.pin_selection()`.
- **Rationale**: Checking `self.pins.open` first mirrors `save_controls.rs`, avoids mutating `self.pins.placement` before dismissal (preventing caret-anchored popups from jumping to the footer), and reuses the exact cleanup sequence from `popup.rs`'s `clicked_elsewhere()` branch (which handles `finish_source_pin(None)` for `\pin` in Source, clears `pending`/`moving`/`dragging`, and suppresses underlying canvas clicks for the current frame).
- **Alternative considered**: Removing the `!toolbar.contains(pos)` guard from `popup.rs`'s `clicked_elsewhere()`. Rejected because `draw_pin_toolbar` runs *before* `draw_pin_popup` in the same frame, so `draw_pin_toolbar` would re-invoke `pin_selection()` first (causing unintended side effects such as mutating `placement` or re-triggering replacement/pin logic) before `draw_pin_popup` could dismiss it.

### Decision 2: Use `self.tab != 0` for `CentralPanel` vertical `SPACE_LG` margin and make `back_button` spacing `item_spacing.y`-aware
- **Choice**:
  1. In `apps/desktop/src/app/shell/mod.rs`, change the `CentralPanel` vertical `inner_margin` condition from `if self.tab == 1` to `if self.tab != 0` so Batch DOCX (`1`), Settings (`2`), and About (`3`) all use `theme::SPACE_LG` (`12px`) on top, bottom, left, and right, while Editor (`0`) remains on `CONTENT_PADDING` (`8px`).
  2. In `apps/desktop/src/ui/buttons.rs`, update `back_button` to add `(theme::SPACE_LG - ui.spacing().item_spacing.y).max(0.0)` after `icon_standard_button` so the total visual gap between `Back` and the next widget/container is always `theme::SPACE_LG` (`12px`) regardless of whether the caller uses default `item_spacing.y = 8px` or `item_spacing.y = 0px`.
  3. In `apps/desktop/src/app/batch/drop.rs`, remove the now-redundant `ui.add_space(theme::SPACE_LG - theme::SPACE_MD)` line immediately following `self.draw_back_to_editor_button(ui)`.
- **Rationale**: Computing the remaining gap inside `back_button` guarantees single-source-of-truth `12px` spacing below Back across all secondary views without changing `item_spacing.y` inside Settings or About (which would alter card-to-card spacing inside their scroll areas). Batch DOCX's exact geometry (`Back` at `y = 12..42`, `workspace.top() == 54.0`, `12px` margins on all sides) remains byte-for-byte identical.
- **Alternative considered**: Setting `ui.spacing_mut().item_spacing.y = 0.0` at the top of Settings and About like Batch does. Rejected because Settings and About rely on default `item_spacing.y` inside their `ScrollArea` and card layouts; scoping or resetting it per-tab is error-prone compared to handling the delta once in `back_button`.

## Risks / Trade-offs

- **Risk**: In `draw_pin_toolbar`, if `self.pins.open` is `true` while a drag gesture just ended on the pin button, `selection_drag` might still be active on the same frame. → **Mitigation**: Keep the existing `&& self.pins.selection_drag.is_none()` guard on `response.clicked()` and verify existing `selection_drag_tests.rs` continue to pass unchanged.
- **Risk**: Existing layout tests for Settings or About might implicitly assume `8px` top/bottom margin. → **Mitigation**: Verify all existing `batch_settings_tests` and `layout_theme_tests`, and add explicit cross-tab geometry assertions comparing `Back` rect (`top == 12.0`, `left == 12.0`) and first-card/workspace `top` (`54.0`) across Batch DOCX, Settings, and About, plus Editor's preserved `8px` top offset.
