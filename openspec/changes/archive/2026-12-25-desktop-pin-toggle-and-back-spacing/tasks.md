# Tasks

## 1. Footer Pinned Formulas Toggle Dismissal

- [x] 1.1 Update `draw_pin_toolbar` in `apps/desktop/src/app/pins/view.rs` so clicking the footer pin button while `self.pins.open` is `true` (and no removal confirmation dialog is active) dismisses the picker (`dismiss_pin_navigation`, records `dismissed_frame`, clears `command_input`, and restores focus to `pin_focus_target`) instead of re-opening or repositioning to `Placement::Footer`, and verify existing pin tests compile and pass with `cargo test -p eqntide-desktop pins`.
- [x] 1.2 Add desktop unit tests in `apps/desktop/src/app/pins/tests/interaction_tests.rs` (or `apps/desktop/src/app/pins/tests.rs`) covering footer pin button toggle dismissal for footer-opened, canvas caret-anchored (`\pin` / `Ctrl+D`), source caret-anchored (`\pin` / `Ctrl+D`), full-collection replacement, and keyboard move pickers—asserting slots/equation preservation, trigger cleanup, and focus restoration—and verify with `cargo test -p eqntide-desktop pins`.

## 2. Uniform Secondary-View Back Spacing and Outer Margins

- [x] 2.1 Update `CentralPanel` vertical `inner_margin` in `apps/desktop/src/app/shell/mod.rs` to apply `theme::SPACE_LG` (`12px`) for all secondary tabs (`self.tab != 0`) while keeping `CONTENT_PADDING` (`8px`) for the Editor (`self.tab == 0`), update `ui::buttons::back_button` in `apps/desktop/src/ui/buttons.rs` to add `(theme::SPACE_LG - ui.spacing().item_spacing.y).max(0.0)` so the gap below Back is always `12px`, remove the redundant manual spacer in `apps/desktop/src/app/batch/drop.rs`, and verify existing layout tests pass with `cargo test -p eqntide-desktop layout_theme_tests batch_settings_tests`.
- [x] 2.2 Add cross-tab geometry assertions in `apps/desktop/src/app/tests/layout_theme_tests/navigation_cases.rs` verifying that Batch DOCX, Settings, and About all place the Back button at identical `12px` top/left offsets (`y = 12..42`), start their first card/workspace at `12px` below Back (`y = 54`), reserve `12px` bottom outer margin above the footer/status bar, and leave Editor's `8px` vertical padding unchanged, and verify with `cargo test -p eqntide-desktop layout_theme_tests batch_settings_tests`.

## 3. Workspace Verification

- [x] 3.1 Run the full precommit check suite (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings or failures.
