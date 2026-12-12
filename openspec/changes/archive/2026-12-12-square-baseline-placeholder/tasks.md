# Tasks

## 1. Renderer placeholder box layout (`eqntide`)

- [x] 1.1 Share `PLACEHOLDER_ATTR` (`"data-eqntide-placeholder"`) and update `crates/eqntide/src/render/layout/row.rs` (`atoms_mi`) so placeholder leaf nodes lay out at uppercase cap height on the baseline (`asc = 0.66 * em`, `desc = 0.0`, `0.04 * em` horizontal bearings -> `w = 0.74 * em`, no `U+25A1` glyph draw items), while literal `<mi>□</mi>` / `<mo>□</mo>` keep natural glyph metrics. Add unit tests in `crates/eqntide/src/render/` verifying `HitRegion` dimensions, baseline alignment (`bottom == baseline`), `Script`/`ScriptScript` scaling, `\widehat{□}`/`x^{□}` framing, and literal `<mi>□</mi>` preservation. Verify with `cargo test -p eqntide`.

## 2. Desktop alignment and visual/caret verification (`eqntide-desktop`)

- [x] 2.1 Reuse `eqntide::render::PLACEHOLDER_ATTR`, update `paint_placeholder` (`apps/desktop/src/app/canvas/painting.rs`) and `placeholder_caret_rect` (`apps/desktop/src/app/canvas/geometry.rs`) so the outer dashed stroke renders a cap-height `1:1` square flush from `0.66 * em` down to the baseline with proportional corner radius, stroke width, and corner-symmetric dash cadence, and verify via canvas tests in `apps/desktop/src/app/tests/canvas_input_tests/placeholder_caret_cases.rs` (`placeholder_slots_are_cap_height_baseline_squares_across_zoom_and_accents`) across zoom and DPI. Verify with `cargo test -p eqntide-desktop`.

## 3. Precommit Verification

- [x] 3.1 Run the full EqnTide precommit verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm all checks pass with zero warnings.
