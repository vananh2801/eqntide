# Tasks

## 1. Compact Sidebar Theme and Layout

- [x] 1.1 Update `SIDEBAR_TAB_HEIGHT` in `desktop/src/theme.rs` from `34.0` to `30.0` (matching `BUTTON_HEIGHT`) and verify `cargo test -p eqntide-desktop theme` passes.
- [x] 1.2 Update `app-sidebar` width (`174.0` -> `146.0`), `SIDEBAR_CATEGORY_ICON_SIZE` (`22.0` -> `20.0`), `SIDEBAR_BUTTON_HEIGHT` (`42.0` -> `34.0`), and `sidebar-batch` height (`120.0` -> `108.0`) in `desktop/src/app/shell.rs`, and update the hardcoded sidebar/palette bounds in `desktop/src/app/tests/canvas_input_tests.rs` plus layout assertions in `desktop/src/app/tests/layout_theme_tests.rs` to verify `58x34` category tiles, `20x20` icons, and `30px` tabs render unclipped across `1056x560` and all supported DPIs (`cargo test -p eqntide-desktop`).

## 2. Pre-Commit Workspace Verification

- [x] 2.1 Run full workspace formatting, clippy, test, and doc checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings or failures.
