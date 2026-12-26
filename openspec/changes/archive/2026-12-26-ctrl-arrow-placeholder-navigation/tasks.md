# Tasks

## 1. Shared Placeholder Shortcut Matching & Equation Canvas Navigation

- [x] 1.1 Add a shared helper for exact `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` placeholder navigation detection (matching `ctrl` or non-macOS `command`, excluding `shift`, `alt`, and `mac_cmd`) in `apps/desktop/src/app/keyboard/mod.rs` and verify it compiles cleanly via `cargo check -p eqntide-desktop --all-targets --locked`
- [x] 1.2 Update Equation canvas keyboard dispatch in `apps/desktop/src/app/keyboard/mod.rs` to route `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` to `Move::NextPlaceholder` / `Move::PreviousPlaceholder` while removing `Key::Tab` placeholder dispatch and preserving `EventFilter { tab: true, ... }` in `apps/desktop/src/app/canvas/painting.rs`; update canvas tests in `apps/desktop/src/app/tests/session_tests.rs`, `apps/desktop/src/app/tests/matrix_tests.rs`, and add canvas `Tab`/`Shift+Tab` locked no-op coverage, verifying with `cargo test -p eqntide-desktop --locked session_tests matrix_tests`

## 2. Canvas Inline `\command` Popup Placeholder Navigation

- [x] 2.1 Update `handle_command_key` and `draw_command_popup` in `apps/desktop/src/app/keyboard/completion.rs` to jump empty `[]`/`{}` placeholders on `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` before the generic `modifiers.command` dismissal guard and before `egui::TextEdit` (consuming the chord as a no-op when no empty slots exist), while keeping `.lock_focus(true)` and `tab: true` and swallowing `Tab`/`Shift+Tab` (and `\t` text events) as a no-op
- [x] 2.2 Update command popup tests in `apps/desktop/src/app/tests/canvas_input_tests/commands_cases.rs` to test `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` cycling, wraparound, closing suggestions when jumping off a token, no-op behavior when no empty slots exist, and `Tab`/`Shift+Tab` locked no-op behavior, verifying with `cargo test -p eqntide-desktop --locked commands_cases`

## 3. LaTeX Source Box Placeholder Navigation & Autocomplete

- [x] 3.1 Update `prepare_source_completion_before_edit` (and module docstrings) in `apps/desktop/src/app/canvas/source_completion.rs` to remove `Tab` suggestion acceptance (leaving `Enter` and pointer click only), swallow `Tab`/`Shift+Tab` (and `\t` text events) as a focus-locked no-op while keeping `tab: true`, and consume `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` before `egui::TextEdit` to cycle empty `[]`/`{}` slots with wraparound (no-op when no empty slots exist, preserving `Ctrl+Shift+Arrow*` word selection)
- [x] 3.2 Update LaTeX source tests in `apps/desktop/src/app/tests/source_completion_tests.rs` to verify `Enter`/click-only suggestion acceptance, `Tab`/`Shift+Tab` locked no-op behavior (both when suggestions are open and closed), `Ctrl+ArrowRight`/`Ctrl+ArrowLeft` placeholder cycling and wraparound (including closing suggestions when jumping off a token and staying put when no empty slots exist), verifying with `cargo test -p eqntide-desktop --locked source_completion_tests`

## 4. Settings Display & Localized Hints

- [x] 4.1 Update `SYSTEM_SHORTCUTS` in `apps/desktop/src/shortcuts.rs` (`Next placeholder` -> `"Ctrl+→"`, `Previous placeholder` -> `"Ctrl+←"`) and update `shortcuts.chord.next_placeholder`, `shortcuts.chord.previous_placeholder`, `completion.source_select_hint`, and `session.complete_command` across `locales/en/desktop.json`, `locales/vi/desktop.json`, and `locales/ru/desktop.json`
- [x] 4.2 Update shortcut and i18n assertions in `apps/desktop/src/app/tests/shortcut_tests.rs` and `apps/desktop/src/app/tests/batch_settings_tests/i18n_cases.rs` (if affected), verifying with `cargo test -p eqntide-desktop --locked shortcut_tests i18n_cases`

## 5. Workspace Verification

- [x] 5.1 Run full precommit verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings and all tests pass
