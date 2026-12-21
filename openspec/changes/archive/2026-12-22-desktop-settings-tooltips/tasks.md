# Tasks

## 1. Settings Option Tooltips (`settings_ui.rs`)

- [x] 1.1 Add a helper attaching both `on_hover_text` and `on_disabled_hover_text`, update `draw_binary_choice_card` to require per-option tooltip text, and attach concise tooltips to every option button in `Appearance`, `Icon style`, `Symbol notation`, `Startup focus`, and `Active region underline` (leaving card headings tooltip-free); verify `cargo test -p eqntide-desktop` passes.
- [x] 1.2 Attach concise tooltips to every interactive control in `App background` (`Solid`, `Image`, `Choose image…`, `Clear`, `Match accent color to background`, `Overlay opacity`, and `Canvas opacity`), including disabled-hover tooltips and surface-specific opacity descriptions; verify `cargo test -p eqntide-desktop` passes.

## 2. Keyboard Shortcuts Tooltips (`shortcuts_ui.rs`)

- [x] 2.1 Attach tooltips to `Reset to defaults` (enabled and disabled), the category filter dropdown, the shortcut search field, and the palette shortcut capture buttons (`Set shortcut` / bound chord / `Press shortcut…`) while preserving existing clear (`×`) and row tooltips and leaving the `Keyboard Shortcuts` heading tooltip-free; verify `cargo test -p eqntide-desktop` passes.

## 3. Verification & Regression Tests

- [x] 3.1 Add desktop UI tests verifying that hovering each Settings option control displays a tooltip, hovering card headings displays no tooltip, and passive hover across Settings options does not mark `settings_dirty` or rewrite the settings file; verify `cargo test -p eqntide-desktop` passes.
- [x] 3.2 Run full workspace pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings.
