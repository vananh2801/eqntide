# Tasks

## 1. Shared Scrollbar Theme & Scoped Wrapper

- [x] 1.1 Expose shared canvas-matched scrollbar palette/geometry helpers in `desktop/src/theme.rs` (unifying `6.0px` thickness, `10.0px` inner margin, `scroll_inactive`, `scroll_hover` (darker in Dark mode, lighter in Light mode), `scroll_active` = `scroll_hover`, and `scroll_track` = `extreme_bg` across `CanvasPalette` and `ThemeTokens`) and update `theme::tests` to assert the unified `6.0px` `ScrollStyle` defaults (`cargo test -p eqntide-desktop theme::tests`).
- [x] 1.2 Add a scoped scroll-area helper in `desktop/src/ui/scroll.rs` that applies the unified scrollbar `ScrollStyle` and `Visuals` on the outer `Ui` while restoring inner widget `Visuals` inside the content closure, and add unit coverage verifying outer scrollbar colors vs. preserved inner text/button `fg_stroke` (`cargo test -p eqntide-desktop ui::scroll`).

## 2. Apply Unified Scrollbar Style & Isolate Tab Scroll IDs

- [x] 2.1 Update `draw_settings_tab` (`desktop/src/app/settings_ui.rs`), `draw_about_tab` (`desktop/src/app/about_ui.rs`), and `draw_batch_tab` (`desktop/src/app/batch_ui.rs`) to use the shared styled scroll helper and distinct explicit `id_salt` values (`"settings-scroll"`, `"about-scroll"`, `"batch-files-scroll"`), then add/update regression tests in `desktop/src/app/tests/layout_theme_tests.rs` verifying `Settings` -> `Back` -> `About` shows zero scrollbar shapes on frame 1 when `About` fits and verifying `6.0px` width + hover/drag color transitions (`cargo test -p eqntide-desktop layout_theme_tests`).
- [x] 2.2 Update `draw_palette_shortcuts_list` (`desktop/src/app/shortcuts_ui.rs`) and `draw_command_popup` (`desktop/src/app/keyboard.rs`) to use the shared styled scroll helper (keeping `draw_palette_grid` scrollbar-hidden), and update scrollbar width assertions in `desktop/src/app/tests/shortcut_tests.rs` and `desktop/src/app/tests/layout_theme_tests.rs` (`cargo test -p eqntide-desktop shortcut_tests layout_theme_tests`).

## 3. Workspace Verification

- [x] 3.1 Run the full pre-commit verification suite (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings or failures.
