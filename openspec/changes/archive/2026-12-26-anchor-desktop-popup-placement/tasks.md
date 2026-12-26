# Tasks

## 1. Shared Max-Height Caret Placement Helpers

- [x] 1.1 Add shared popup constants and helpers in `apps/desktop/src/ui/popup.rs` (`TALL_CARET_HEIGHT_THRESHOLD = 44.0`, `LATEX_POPUP_WIDTH = 400.0`, `LATEX_POPUP_MAX_VISIBLE_ROWS = 5`, `clip_caret_to_viewport`, `text_edit_caret_rect`, `caret_popup_top_left`, `caret_popup_aligned_top_left`, `caret_mid_popup_position`, `caret_canvas_command_position`, `caret_canvas_pin_position`, `caret_popup_position`, `clamp_locked_placement`, `latex_popup_width`, `latex_popup_list_max_height`, `latex_popup_row_width`, `latex_suggestion_row`), use `button_row_height` from `apps/desktop/src/ui/scroll.rs`, and add unit tests in `apps/desktop/src/app/pins/placement.rs` verifying clipping, 44.0 DIP height-adaptive switching, midpoint/edge-pivoted placement, pixel rounding, and side-preserving viewport clamping via `cargo test -p eqntide-desktop placement`.

## 2. Equation Canvas Command Popup Anchoring

- [x] 2.1 Clip the Equation canvas caret to `formula-scroll` and move `draw_command_popup` and `draw_editor_pin_popup(ui, false)` outside `formula-scroll` in `apps/desktop/src/app/canvas/painting.rs` to eliminate outer canvas scroll drift; store `popup_anchor: Option<Pos2>` on `commands::Input` (`apps/desktop/src/commands.rs`); and update `App::draw_command_popup` (`apps/desktop/src/app/keyboard/completion.rs`) to compute `caret_canvas_command_position` once on open (`<= 44.0` DIP below/above at `visible_caret.left()`, `> 44.0` DIP beside `visible_caret.right() + CARET_GAP` centered on `visible_caret.center().y`, locked `Align2::LEFT_TOP`, re-clamped via `clamp_locked_placement` on viewport shrink) using fixed `LATEX_POPUP_WIDTH = 400.0` DIP (clamped to narrow viewports), a 5-row max viewport with standard theme `button_row_height` / `item_spacing.y`, and single-line `…` truncation.
- [x] 2.2 Update and add UI regression tests in `apps/desktop/src/app/tests/canvas_input_tests/commands_cases.rs` verifying height-adaptive anchoring (`<= 44.0` DIP below/above vs `> 44.0` DIP beside midpoint across DPI scales and `formula-scroll` cropping), stationary textbox across tall/short/zero-match/`Esc` transitions, viewport-shrink re-clamping, fixed 400.0 DIP width, 5-row viewport cap without row-5 clipping or row-6 peeking, single-line `…` truncation, and zero outer `formula-scroll` drift.

## 3. LaTeX Source Completion Direction & Anchor Locking

- [x] 3.1 Capture full active-row bounds clipped to `latex-scroll` via `text_edit_caret_rect` in `apps/desktop/src/app/canvas/source_completion.rs`, compute max-height placement using fixed `LATEX_POPUP_WIDTH = 400.0` DIP (clamped to narrow viewports) and a 5-row max viewport with standard theme `button_row_height` / `item_spacing.y`, lock direction (`LEFT_BOTTOM` when above) and horizontal left anchor per `\token` (with side-preserving `clamp_locked_placement` on resize), and truncate overflowing rows and hints on a single line with `…`.
- [x] 3.2 Add UI regression tests in `apps/desktop/src/app/tests/source_completion_tests.rs` verifying strict active-row clearance across min, default, and max `LATEX_FONT_PT_RANGE` sizes and DPI scales, locked direction and stationary horizontal left anchor per `\token`, side-preserving viewport re-clamping, fixed 400.0 DIP width, 5-row cap, and single-line `…` truncation.

## 4. Pinned Formulas Caret-Anchored Session Locking

- [x] 4.1 Pass the `formula-scroll`-clipped `visible_caret` to `sync_canvas_pin_caret` (`apps/desktop/src/app/canvas/painting.rs`) and `text_edit_caret_rect`-clipped full-row bounds to `sync_source_pin_caret` (`apps/desktop/src/app/pins/placement.rs`), use `caret_canvas_pin_position` (`<= 44.0` DIP below/above vs `> 44.0` DIP beside midpoint) for `Placement::Canvas` and `caret_popup_position` for `Placement::Source`, lock `(anchor, pivot)` on open across slot edits and removal confirmation with `clamp_locked_placement` on resize, and keep `Align2::RIGHT_BOTTOM` for `Placement::Footer`.
- [x] 4.2 Update and add UI regression tests in `apps/desktop/src/app/pins/tests.rs` verifying `Placement::Canvas` height-adaptive and clipped-caret anchoring, `Placement::Source` full-row clearance across `LATEX_FONT_PT_RANGE` and DPI scales, locked wide-formula removal, side-preserving viewport resize clamping, and footer `Align2::RIGHT_BOTTOM` behavior.

## 5. Full Workspace Verification

- [x] 5.1 Run the full precommit check suite (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, and `openspec validate "anchor-desktop-popup-placement" --strict`) and verify zero warnings and all tests pass.
