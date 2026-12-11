# Tasks

## 1. Settings Persistence and UI Control

- [x] 1.1 Add `caret_underline: bool` (default `false`) to `Settings` / `RawSettings` in `apps/desktop/src/settings/mod.rs` and `App` in `apps/desktop/src/app/mod.rs` / `apps/desktop/src/app/settings_ui.rs`, plus unit tests in `apps/desktop/src/settings/tests.rs` verifying default `false` when omitted from JSON and roundtrip persistence (`cargo test -p eqntide-desktop settings::tests`).
- [x] 1.2 Add the `Active region underline` (`Off` / `On`) selector card immediately after `Startup focus` in `apps/desktop/src/app/settings_ui.rs` and add UI + persistence tests in `apps/desktop/src/app/tests/batch_settings_tests/preferences_cases.rs` (`cargo test -p eqntide-desktop batch_settings_tests::preferences_cases`).

## 2. Active-Region Caret Underline Rendering

- [x] 2.1 Add horizontal active-region resolution in `apps/desktop/src/app/canvas/geometry.rs` (climbing through transparent non-fence `<mrow>` wrappers inside enclosing `math`/`mtd`/non-fence `mrow` parents so big-operator template bodies resolve to the enclosing row, handling `<mtext>` outer-row inheritance, radicand-only horizontal bounds for non-empty `<msqrt>`, and clamping to include `caret_x`) and paint the horizontal bar along `cursor.bottom()` inside `if self.is_canvas_caret_visible(ui)` in `apps/desktop/src/app/canvas/painting.rs` when `self.caret_underline` is enabled, `selection_span().is_none()`, and not in an empty placeholder; verify with `cargo test -p eqntide-desktop canvas_input_tests`.
- [x] 2.2 Add tests in `apps/desktop/src/app/tests/canvas_input_tests/caret_cases.rs` verifying: default `Off` paints no horizontal bar, `On` paints the joined horizontal bar at `cursor.bottom()` for `x+\dfrac{1}{2x}`, `\dfrac{1}{2}`, `\text{...}` in a row, `\sqrt{1x}` (excluding `√`), and trailing `\bigcup_{i} f(x)+2` after `\dfrac{12x}{2}`, omits it during empty placeholders and active selections, keeps `text_caret` / `caret` color parity, and leaves idle blink suspension (`is_canvas_caret_visible` / `caret_blink`) unchanged (`cargo test -p eqntide-desktop canvas_input_tests`).

## 3. Final Verification

- [x] 3.1 Run full EqnTide precommit verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm all checks pass with zero warnings.
