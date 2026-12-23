# Proposal

## Why

Current desktop modal and notice dialog buttons have poor visual legibility and cramped spacing: neutral secondary buttons blend into the `card_bg` modal surface without sufficient surface contrast, keyboard focus on primary buttons uses a `1px` edge stroke that is nearly invisible in Light mode (white stroke against a light-grey modal) and low-contrast in Dark mode while darkening the button fill, and action button spacing/sizing is inconsistent across dialogs (short labels lack a minimum width, button gaps are tight at `8px`, vertical separation above button rows is cramped, and `Batch outcome details` bypasses shared modal button helpers).

## What Changes

- Replace fixed primary vs. secondary dialog button coloring with a unified borderless (`Stroke::NONE`) **focus-follows-accent** button style across all desktop modals and the standalone Office add-in notice dialog:
  - Idle (unfocused, unhovered): neutral `control_bg` fill with `text_primary` foreground.
  - Hovered (unfocused): neutral `control_hover_bg` fill with `text_primary` foreground.
  - Keyboard-focused: soft accent `selected_bg` fill with `selected_fg` foreground (matching Settings selected option buttons).
  - Focused + hovered or pressed: `selected_hover_bg` fill with `selected_fg` foreground.
  - Disabled: `control_disabled_bg` fill with `text_disabled` foreground.
- Switch centered in-app modal frame fill from `card_bg` to `panel_bg` (`Stroke::NONE`, retaining `20px` inner margin) so borderless `control_bg` action buttons separate cleanly from the modal surface in both Light and Dark modes (standalone `--dialog` retains `app_bg`).
- Harmonize dialog button geometry and spacing across all 6 dialogs while keeping each dialog's existing action-row alignment (`Finish current equation` and `Remove pinned formula` centered; `Custom matrix`, `Shortcut conflict`, and `--dialog` right-aligned; `Batch outcome details` left-aligned):
  - `30px` (`BUTTON_HEIGHT`) height, `80px` minimum button width, `16px x 6px` internal button padding, `12px` horizontal spacing between action buttons, `12px` heading-to-body spacing, and `18px` vertical separation above the action button row.
  - Route `Remove pinned formula` through the shared `modal::centered_button_row` helper and migrate `Batch outcome details` onto the shared `modal::button_row` helper.
- Leave non-dialog workspace buttons unchanged (editor footer `Save`, Batch DOCX `Convert`, About actions, etc.).

## Capabilities

### New Capabilities
<!-- None — this refines existing modal dialog, Office add-in dialog, and UI theme capabilities. -->

### Modified Capabilities
- `desktop-modal-dialogs`: Update modal frame surface (`panel_bg`), unified button geometry/spacing (`80px` min width, `16px x 6px` padding, `12px` gap, `18px` action-row top spacing), borderless focus-follows-accent dialog action buttons (`selected_bg`/`selected_fg`), and coverage of all in-app modals (`Finish current equation`, `Custom matrix`, `Shortcut conflict`, `Remove pinned formula`, `Batch outcome details`) while preserving existing alignments.
- `office-addin-dialogs`: Update standalone `--dialog` action buttons (`OK` and `Copy details`) to share the borderless focus-follows-accent styling and unified `80px` min-width, `16px x 6px` padding, and `12px` button gap while preserving right alignment and `app_bg` canvas.
- `desktop-ui-theme`: Update modal button focus requirements so dialog action buttons use borderless `selected_bg`/`selected_fg` focus highlighting without a `1px` focus stroke while non-dialog workspace primary and standard buttons preserve their existing styling.

## Impact

- Affected desktop UI modules:
  - `apps/desktop/src/ui/modal/frame.rs`
  - `apps/desktop/src/ui/modal/actions.rs`
  - `apps/desktop/src/ui/modal/mod.rs`
  - `apps/desktop/src/app/dialogs/finish.rs`
  - `apps/desktop/src/app/dialogs/matrix.rs`
  - `apps/desktop/src/app/dialogs/shortcut_conflict.rs`
  - `apps/desktop/src/app/pins/confirmation.rs`
  - `apps/desktop/src/app/batch/details.rs`
  - `apps/desktop/src/dialog/ui.rs`
- Affected tests: modal layout/focus tests in `apps/desktop/src/app/tests/`, `apps/desktop/src/app/pins/tests.rs`, and `apps/desktop/src/dialog/tests.rs`.
- No crate dependency, protocol, IPC, or settings schema changes.
