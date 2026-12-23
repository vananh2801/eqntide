# Tasks

## 1. Shared Modal Frame, Spacing, and Dialog Button Primitives

- [x] 1.1 Update `apps/desktop/src/ui/modal/frame.rs` so `centered_modal` paints a borderless `panel_bg` (`style.visuals.panel_fill`, `Stroke::NONE`) modal frame with `MODAL_INNER_MARGIN` (`20px`) and add unit tests verifying Light and Dark modal frame fill and borderless stroke (`cargo test -p eqntide-desktop modal`).
- [x] 1.2 Add shared dialog spacing constants (`MODAL_BUTTON_PADDING = 16x6`, `MODAL_BUTTON_MIN_WIDTH = 80.0`, `MODAL_BUTTON_GAP = 12.0`, `MODAL_HEADING_SPACING = 12.0`, `MODAL_ACTIONS_TOP_SPACE = 18.0`), `DialogButtonColors::resolve`, and `modal::action_button` in `apps/desktop/src/ui/modal/actions.rs` (re-exported via `ui/modal/mod.rs`), updating `button_row` and `centered_button_row` to apply `12px` gaps, `16x6` padding, and `>= 80px` per-button widths; verify unit tests cover idle (`control_bg`/`text_primary`), neutral hover (`control_hover_bg`/`text_primary`), focused (`selected_bg`/`selected_fg`), focused+hovered/pressed (`selected_hover_bg`/`selected_fg`), disabled (`control_disabled_bg`/`text_disabled`), `Stroke::NONE` across all states in Light, Dark, and adaptive accent modes, and centered row width math (`cargo test -p eqntide-desktop modal`).

## 2. In-App Modal Dialog Adoption

- [x] 2.1 Update `apps/desktop/src/app/dialogs/finish.rs`, `apps/desktop/src/app/dialogs/matrix.rs`, and `apps/desktop/src/app/dialogs/shortcut_conflict.rs` to use `modal::action_button`, `MODAL_HEADING_SPACING` (`12px`), and `MODAL_ACTIONS_TOP_SPACE` (`18px`) while preserving each dialog's existing heading/action alignment and keyboard focus cycling; update and run modal layout and focus tests in `apps/desktop/src/app/tests/` to verify focus-follows-accent fills, borderless rendering, spacing, and `>= 80px` widths (`cargo test -p eqntide-desktop --test` / `cargo test -p eqntide-desktop session_tests shortcut_tests`).
- [x] 2.2 Update `apps/desktop/src/app/pins/confirmation.rs` to replace its manual width calculation with `modal::centered_button_row` and `modal::action_button` with `MODAL_ACTIONS_TOP_SPACE` (`18px`), keeping centered heading and centered buttons, and verify pin removal modal tests pass (`cargo test -p eqntide-desktop pins`).
- [x] 2.3 Update `apps/desktop/src/app/batch/details.rs` to use `modal::button_row` (preserving left-aligned heading and left-aligned action row), `modal::action_button`, `MODAL_HEADING_SPACING` (`12px`), and `MODAL_ACTIONS_TOP_SPACE` (`18px`), and verify Batch details modal tests assert focus highlighting on `Close`/`Open folder` and updated button geometry (`cargo test -p eqntide-desktop batch_settings_tests`).

## 3. Standalone Office Add-In Notice Dialog

- [x] 3.1 Update `apps/desktop/src/dialog/ui.rs` so `OK` and `Copy details` use the shared `DialogButtonColors` state colors (`Stroke::NONE`), `MODAL_BUTTON_MIN_WIDTH` (`80px`), `MODAL_BUTTON_PADDING` (`16x6`), and `MODAL_BUTTON_GAP` (`12px`) while keeping the `app_bg` canvas, right-aligned footer, and copy-check icon feedback; update and run `apps/desktop/src/dialog/tests.rs` to verify borderless focus-follows-accent rendering (including icon tint on focused `Copy details`), neutral hover, and tight content-fitted height without clipping (`cargo test -p eqntide-desktop dialog`).

## 4. Workspace Verification

- [x] 4.1 Verify non-dialog workspace buttons (`Save` footer, Batch `Convert`, and existing `shell_cases` primary/standard focus border tests) remain unchanged and run full repository quality checks with zero warnings: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
