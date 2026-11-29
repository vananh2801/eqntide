# Tasks

## 1. Editor Surface & Palette Refinements (A.1, A.2, A.3)

- [x] 1.1 Paint a two-part overflow indicator (a `12px` solid `panel_bg` edge strip containing a directional chevron joined to a `14px` fade gradient) inside `draw_palette_grid` (`desktop/src/app/palette_ribbon.rs`) when `offset > 0.5` or `offset < max_offset - 0.5`, and verify with unit/UI tests in `desktop/src/app/tests/` that overflowing categories emit both strips and chevrons inside `viewport` while non-overflowing categories do not.
- [x] 1.2 Add a muted `"Type LaTeX here…"` `hint_text` (`FontId::monospace(self.latex_font_pt)`) to `TextEdit::multiline` in `draw_latex_panel` (`desktop/src/app/canvas.rs`), lower `tooltip_delay` to `0.2` in `ThemeTokens::apply_style_with_accent` (`desktop/src/theme.rs`), and verify both via desktop UI tests (`cargo test -p eqntide-desktop`).

## 2. Footer Gating & Status Bar Warnings (B.1, B.2)

- [x] 2.1 Update `draw_footer` (`desktop/src/app/shell.rs`) so `MathType`/`OMML`, `Font size`, and `Zoom` stay enabled while `draft_dirty == true` (keeping `Undo`, `Redo`, and `Save` disabled during `draft_dirty`), and update/verify footer `draft_dirty` tests in `desktop/src/app/tests/`.
- [x] 2.2 Update `draw_status_bar` (`desktop/src/app/shell.rs`) to stop emitting cross-target OMML warnings when `self.target == "mathtype"` while leaving the bridge dot accent unchanged, and verify with status-bar unit/UI tests in `desktop/src/app/tests/`.

## 3. Settings App Background Collapse (C.4)

- [x] 3.1 Update `draw_app_background_card` (`desktop/src/app/settings_ui.rs`) so the thumbnail row, `Choose image…`, `Clear`, `Match accent color to background`, `Overlay opacity`, and `Canvas opacity` render only when `self.background_mode == BackgroundMode::Image` (keeping `background_error` visible below the toggle), leaving `Keyboard Shortcuts` unchanged; update `desktop/src/app/tests/` to verify `Solid` hides and `Image` restores those controls.

## 4. Modal Button Labels, Alignment, and Sizing (D)

- [x] 4.1 Update `draw_matrix_dialog` (`desktop/src/app/dialogs.rs`) to rename `"Insert matrix"` to `"Save"` (keeping right alignment and initial focus on `Save`), and update `draw_dialogs` (`desktop/src/app/dialogs.rs`) to rename `"Discard / cancel session"` / `"Continue editing"` to `"Discard"` / `"Cancel"` with horizontally centered buttons and fitted modal width; update modal & system-equation UI tests in `desktop/src/app/tests/` to verify button geometry, alignment, and keyboard focus navigation.

## 5. Workspace Verification

- [x] 5.1 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`, confirming zero warnings and all tests passing.
