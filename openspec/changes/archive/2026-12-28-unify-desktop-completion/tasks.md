# Tasks

## 1. Extract Shared Completion Core Module

- [x] 1.1 Create `apps/desktop/src/app/completion/` (`mod.rs`, `keys.rs`, `popup.rs`) owning shared `CompletionPopupState` (including deterministic candidate caching), `is_reserved_pin_prefix` (`"pin"` and `"pin0"`..`"pin9"`), cyclic `Up`/`Down` selection helpers, and `Ctrl+Arrow` empty-placeholder navigation helpers; verify module compiles cleanly under `cargo check -p eqntide-desktop --tests`.
- [x] 1.2 Move shared pre-`TextEdit` key interception (`Ctrl+Space` press + release + space-text stripping, `Tab`/`Shift+Tab` focus-lock suppression + `"\t"` stripping, `Enter`/`Shift+Enter` capture, and `set_focus_lock_filter` frame-1 workaround) into `app/completion/keys.rs` parameterized by a small `CompletionKeyConfig`; verify with unit tests for key consumption and reserved `\pin` prefixes.
- [x] 1.3 Move the shared virtualized 5-row suggestion popup renderer (`show_styled_scroll_rows`, `LATEX_POPUP_MAX_VISIBLE_ROWS` threshold, single-line `…` row layout, `scroll_to_virtual_row`, flat fallback loop, and hint footer) into `app/completion/popup.rs`; verify popup geometry and scroll helpers compile and preserve test rect-capture hooks.

## 2. Migrate Both Editor Surfaces to the Shared Core

- [x] 2.1 Refactor `apps/desktop/src/app/keyboard/completion.rs` to delegate state caching, key interception, reserved `\pin0`..`\pin9` suppression, and popup rendering to `app/completion/`, removing the unused `_choose_suggestion` parameter on `commit_command`, the 6 repeated inline `token.is_leading && input.name == "pin"` checks, and the duplicate `char_to_byte` helper; add regression tests in `canvas_input_tests/commands_cases.rs` for `Ctrl+Space` release stripping and `\pin0`..`\pin9` suppression, and verify with `cargo test -p eqntide-desktop canvas_input_tests`.
- [x] 2.2 Refactor `apps/desktop/src/app/canvas/source_completion.rs` to delegate candidate caching, key interception, placeholder jumping, and popup rendering to `app/completion/`; add/verify parity tests in `source_completion_tests.rs` and run `cargo test -p eqntide-desktop source_completion_tests`.

## 3. Workspace Verification

- [x] 3.1 Run the full desktop test suite and all four workspace precommit gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`).
