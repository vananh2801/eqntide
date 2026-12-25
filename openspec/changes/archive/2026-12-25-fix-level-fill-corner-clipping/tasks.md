# Tasks

## 1. Level-Fill Corner Clipping Fix

- [x] 1.1 Update `ui::controls::level_drag_value` in `apps/desktop/src/ui/controls.rs` to paint the fill as the full `rect` with `theme::CONTROL_CORNER_RADIUS`, clipping only `fill_clip.max.x` to `rect.left() + fill_width` via `ui.painter().with_clip_rect(fill_clip).set(fill_idx, ...)` when `0.5 < fill_width < rect.width()` (and using `ui.clip_rect()` directly when `fraction >= 0.999`), removing the `vertical_inset` and partial-corner workaround; verify `cargo check -p eqntide-desktop --all-targets --locked` succeeds.
- [x] 1.2 Update existing level-fill assertions in `apps/desktop/src/app/tests/layout_theme_tests/background_cases.rs` and `apps/desktop/src/app/tests/batch_settings_tests/background_cases.rs` to compute visible fill bounds via `rect_shape.rect.intersect(clipped.clip_rect)` and add boundary regression tests covering narrow left fills (`7 pt`, `12 pt`, `160%`, `170%`, `39%`), near-full right fills (`71 pt`, `390%`, `99%`), and `0%`/`100%` extremes (asserting full `CONTROL_CORNER_RADIUS`, full track `rect`, right-edge clip cutoff, and unclipped left/top/bottom AA margins); verify targeted tests pass with `cargo test -p eqntide-desktop background_cases --locked`.

## 2. Workspace Quality & Verification

- [x] 2.1 Run pre-commit quality gates (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and verify all pass with zero warnings.
