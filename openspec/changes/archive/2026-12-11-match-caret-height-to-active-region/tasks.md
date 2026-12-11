# Tasks

## 1. Active-Region Caret Geometry

- [x] 1.1 Extract a shared ink-fitted vertical-band helper `region_vertical_band` in `apps/desktop/src/app/canvas/geometry.rs` (`[region.y.min(baseline - 0.45 * em_pt), (region.y + region.height).max(baseline)]`) used by both `selection_rect` and `caret_rect`, and verify `cargo check -p eqntide-desktop --tests` compiles cleanly.
- [x] 1.2 Implement active-insertion-region resolution in `apps/desktop/src/app/canvas/geometry.rs` so non-placeholder carets resolve to the enclosing row container (skipping transparent wrappers `mstyle`, `mpadded`, `mphantom`) when on a token inside a row, retain local slot bounds inside fixed-arity structures (fractions, scripts, decorative embellishment bases), and compute the union of radicand children inside non-empty `<msqrt>` while preserving 76% empty-placeholder containment and `text_caret` coloring; verify with `cargo test -p eqntide-desktop caret`.
- [x] 1.3 Update caret geometry tests in `apps/desktop/src/app/tests/canvas_input_tests/caret_cases.rs`, `accent_caret_cases.rs`, and `placeholder_caret_cases.rs` to cover `\dfrac{1}{2}`, `x+\dfrac{1}{2x}`, `\text{...}` next to `\dfrac{1}{2}`, non-empty `\sqrt{1x}` / `\sqrt{\frac{1}{2}}`, and 100% decorative accent bases (while preserving empty-placeholder containment tests), and verify all tests in `canvas_input_tests` pass (`cargo test -p eqntide-desktop canvas_input_tests`).
- [x] 1.4 Remove dead caret-sizing code if no longer referenced (`placeholder_metrics.rs`, `active_embellishment_base`, `clamp_vertical_to_embellishment`, or unused test helpers) and verify zero clippy warnings with `cargo clippy --workspace --all-targets --locked -- -D warnings`.

## 2. Final Verification

- [x] 2.1 Run full EqnTide precommit verification (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm all checks pass with zero warnings.
