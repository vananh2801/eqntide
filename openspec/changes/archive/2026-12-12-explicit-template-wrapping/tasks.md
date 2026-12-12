# Tasks

## 1. Selection-only wrapping and trailing big-op slot placement in editor & catalog

- [x] 1.1 Update `Editor::insert_template` in `crates/eqntide-editor/src/structures.rs` so it never absorbs an unselected preceding token (`take_previous = false`), while keeping `Editor::insert_template_wrapping_previous` for inline keyboard shorthands (`^`, `_`, `/`). Update `crates/eqntide-editor/src/tests/editing_cases.rs` to verify empty-placeholder insertion without selection vs. selection wrapping vs. `insert_template_wrapping_previous`. Verify with `cargo test -p eqntide-editor`.
- [x] 1.2 Update template selection filling in `crates/eqntide-editor/src/structures.rs` (reusing shared big-operator detection from `crates/eqntide-editor/src/node.rs` / `deletion.rs`) so `Sums`, `BigOperators`, and `Integrals` templates with a trailing `<mrow/>` operand slot place an active selection into that trailing right-hand slot and focus the lower limit `□`, while `\lim`/`\min`/`\max` keep filling the lower limit and slot-free symbols (`\int`, `\sum`, `\prod`, etc.) replace the selection. Add unit tests in `crates/eqntide-editor/src/tests/editing_cases.rs` and verify with `cargo test -p eqntide-editor`.
- [x] 1.3 Narrow `attaches_to_previous` in `crates/eqntide/src/catalog/templates.rs` to inline script/fraction shorthands (or document and adjust `crates/eqntide/src/catalog/tests.rs`) so catalog templates like `\vec{#?}`, `\widehat{#?}`, `\boxed{#?}`, and `\prescript` do not report auto-attachment without a selection. Verify with `cargo test -p eqntide`.

## 2. Desktop palette, command popup, and inline keyboard integration

- [x] 2.1 Update `App::insert_template` (`apps/desktop/src/app/palette_ui.rs`) and `App::commit_command_input` (`apps/desktop/src/app/keyboard/completion.rs`) to call `self.editor.insert_template(&template)` unconditionally, and update `App::handle_canvas_text` (`apps/desktop/src/app/keyboard/mod.rs`) so direct `^` and `_` keys (like `/`) call `insert_template_wrapping_previous`. Add desktop canvas tests in `apps/desktop/src/app/tests/canvas_input_tests/` covering palette tiles (`\widehat{#?}`, `\boxed{#?}`, `\sum\limits_{#?}^{#?} #?`, `\int`), `\command` popup (`\widehat`, `\vec`), inline `^`/`_`/`/` shorthands, and active-selection wrapping (`\widehat`, `\sum\limits_{#?}^{#?} #?`, `\lim_{#? \to #?}`, bare `\int`). Verify with `cargo test -p eqntide-desktop`.

## 3. Final Verification

- [x] 3.1 Run the full EqnTide precommit verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm all checks pass with zero warnings.
