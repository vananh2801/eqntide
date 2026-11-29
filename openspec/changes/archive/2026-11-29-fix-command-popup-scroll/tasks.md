# Tasks

## 1. Command Input Scroll Tracking

- [x] 1.1 Add `pub needs_scroll: bool` to `commands::Input` in `desktop/src/commands.rs`, set it to `true` in `Input::opened()`, `Input::insert_char()`, `Input::backspace()`, `Input::delete()`, and `Input::set_name_end()`, and add unit tests in `desktop/src/commands.rs` verifying `needs_scroll` is set on open and content-changing operations while cursor-only moves (`move_left`, `move_right`, `move_home`, `move_end`) leave it unchanged (`cargo test -p eqntide-desktop commands::tests --locked`).

## 2. Popup Render & Navigation Wiring

- [x] 2.1 Update `desktop/src/app/keyboard.rs` (`handle_command_key`, `draw_command_popup`, and `commit_command`) so `needs_scroll` is set on `ArrowUp`/`ArrowDown` selection changes and `text_resp.changed()`, and `resp.scroll_to_me(None)` is called only when `is_selected && scroll_to_selected` while clearing `input.needs_scroll = false` after rendering candidates; add headless egui tests in `desktop/src/app/tests/canvas_input_tests.rs` covering wheel-scroll preservation, `ArrowUp`/`ArrowDown` auto-scroll, textbox edit auto-scroll, non-editing cursor move preservation, and popup reopen reset (`cargo test -p eqntide-desktop canvas_input_tests --locked`).

## 3. Workspace Verification

- [x] 3.1 Run full EqnTide pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and verify zero warnings or failures.
