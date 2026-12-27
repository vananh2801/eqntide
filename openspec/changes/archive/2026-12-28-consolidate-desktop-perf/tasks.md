# Tasks

## 1. Create `apps/desktop/src/perf/` Foundation and Move Standalone Mechanisms

- [x] 1.1 Create `apps/desktop/src/perf/mod.rs` with the desktop optimization index (including doc pointers to the three domain-local caches) and shared tuning constants, wire `mod perf;` in `apps/desktop/src/main.rs`, and verify `cargo check -p eqntide-desktop --all-targets --locked` compiles.
- [x] 1.2 Move `idle_diagnostics.rs` -> `perf/diagnostics.rs` and `platform_input.rs` -> `perf/ime.rs`, delete the old root files, update all call sites/tests, and verify unit tests for `perf::diagnostics` and `perf::ime` pass (`cargo test -p eqntide-desktop perf:: --locked`).
- [x] 1.3 Move `wgpu_runner/repaint.rs` -> `perf/pacing.rs` (including pointer-jitter and synthetic-origin filter helpers from `wgpu_runner/event_loop.rs`) and `software_painter/damage.rs` + `can_reuse_pixels` -> `perf/damage.rs`, delete the superseded files, update `wgpu_runner` and `software_painter`, and verify `cargo test -p eqntide-desktop --locked` passes for pacing and software painter tests.

## 2. Consolidate Guarded Tooltips into `perf/tooltip.rs`

- [x] 2.1 Move `ui/tooltip.rs` -> `perf/tooltip.rs` with `attach_tooltip`, `attach_hover_text`, and `attach_hover_ui`, delete `ui/tooltip.rs` and `show_shortcut_tooltip`, replace the inline guard in `app/palette/ribbon.rs`, and update all callers across `apps/desktop/src/`. Verify tooltip and AccessKit unit tests pass (`cargo test -p eqntide-desktop perf::tooltip --locked`).

## 3. Consolidate Wheel Smoothing, Popup Isolation, and Modal Guards

- [x] 3.1 Add `has_blocking_modal(&self) -> bool` and `is_editor_interactive(&self) -> bool` on `App` in `apps/desktop/src/app/mod.rs` and replace the four duplicated modal/editor checks across `app/canvas/zoom.rs`, `app/shell/mod.rs`, and wheel pre-processing. Verify `cargo test -p eqntide-desktop canvas --locked` passes.
- [x] 3.2 Create `apps/desktop/src/perf/wheel.rs` consolidating wheel-smoothing cancellation, blocked-wheel stopping, popup/menu scroll isolation (`track_popup_scroll`, `absorb_popup_wheel`, `absorb_wheel_step`), horizontal boundary guard (`record_horizontal_wheel`, `horizontal_wheel_diagnostics`), and `prepare_input(ctx, raw, horizontal_guard)`. Remove `app/palette/wheel.rs`, relocate its tests cleanly without `#[path = "..."]`, simplify `ui/scroll.rs`, `ui/dropdown.rs`, `ui/controls.rs`, `app/session/save_controls.rs`, `app/palette/ribbon.rs`, and `app/mod.rs`, and verify all scroll and palette wheel tests pass (`cargo test -p eqntide-desktop wheel --locked` and `cargo test -p eqntide-desktop scroll --locked`).
- [x] 3.3 Wire shared tuning constants from `perf/mod.rs` into `app/preferences/shortcuts/view.rs` (`SHORTCUT_ATLAS_PAGE_ROWS`) and `ui/scroll.rs` (`CTRL_WHEEL_POINT_THRESHOLD`), ensuring zero duplicate magic constants remain, and verify `cargo test -p eqntide-desktop shortcuts --locked` passes.
- [x] 3.4 Cache the Batch DOCX folder tree and connector guides (`BatchTreeCache`) in `app/batch/view.rs`, add lazy `attach_hover_text_with` in `perf/tooltip.rs`, route Batch DOCX tooltips in `app/batch/{rows,footer,details}.rs` through `perf::tooltip`, replace the duplicated modal check in `app/batch/footer.rs` with `has_blocking_modal()`, index `BatchTreeCache` in `perf/mod.rs`, and verify batch tree cache and lazy tooltip unit tests pass.

## 4. Integration Review and Full Verification Gate

- [x] 4.1 Review all touched files against `.agents/skills/eqntide-precommit/SKILL.md` (7-layer ordering, narrow visibility, no single-letter locals outside allowed exceptions, `#![forbid(unsafe_code)]`, concise English docs, no `#[path = "..."]`).
- [x] 4.2 Run the full workspace pre-commit gate and verify zero warnings/failures: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`.
