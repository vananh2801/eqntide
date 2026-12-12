# Tasks

## 1. Baseline Benchmark Capture

- [x] 1.1 Add an opt-in release micro-benchmark test in `apps/desktop/src/app/tests/` (modeled after `icon_benchmark.rs`) covering small, medium, and large equations across `zoom` (`1.5`, `2.0`, `3.0`, `4.0`), `dpi` (`1.0`, `1.5`, `2.0`), and `GpuProfile` (`Native`, `Software`), measuring CPU time (`render_us`, `ui_pass_us`, `software_paint_us`), GPU texture transfer/retention (`upload_bytes`, `equation_texture_bytes`), and RAM (`VmRSS`, `VmHWM`).
- [x] 1.2 Add a native mouse/keyboard zoom & high-zoom typing latency benchmark script under `scripts/benchmarks/` reusing `NativeInput` (`/dev/uinput`), `Session`, and `EQNTIDE_IDLE_REPORT` (`idle_diagnostics.rs`) to measure `Ctrl + Wheel` burst latency, footer zoom latency, keystroke-to-render delay at `1.5x` vs `4.0x`, CPU%, RAM, and post-zoom idle recovery, and run both 1.1 and 1.2 on the unmodified baseline (`--wgpu` and `--software`).

## 2. Core Render Scaling & Bounds

- [x] 2.1 Update `render_interactive_alpha_scaled` in `crates/eqntide/src/render/mod.rs` to lift the `1.0` upper clamp on `raster_scale` (supporting HiDPI + high zoom) while clamping safely against `MAX_PIXELS` and `MAX_WIDTH_PX`, keeping `Preview` point dimensions and `HitRegion` coordinates unchanged.
- [x] 2.2 Add unit tests in `crates/eqntide/src/render/mod.rs` verifying `raster_scale > 1.0` produces proportionally sized `AlphaMask` dimensions with invariant `Preview`/`HitRegion` point geometry and safe clamping on large formulas.

## 3. Desktop Zoom-Aware Rasterization & Pixel Snapping

- [x] 3.1 Track `rendered_raster_scale` and a `zoom_reraster_deadline` on `App` (`apps/desktop/src/app/mod.rs`, `events.rs`), computing target `raster_scale` from `zoom * (96.0 / 72.0) * pixels_per_point` clamped by `ctx.input(|i| i.max_texture_side)` and `MAX_PIXELS`, with immediate `sync_render` on equation edits and debounced re-rasterization on zoom/DPI settle.
- [x] 3.2 Hook zoom/DPI changes in both `Ctrl + Wheel` (`apps/desktop/src/app/canvas/painting.rs`) and footer `Zoom` control (`apps/desktop/src/app/shell.rs`), and snap painted canvas texture `origin` and texel-matched rect dimensions to physical pixels in `painting.rs`.
- [x] 3.3 Add desktop tests covering zoom-settle re-rasterization for both `Ctrl + Wheel` and footer `Zoom`, `pixels_per_point` changes, oversized texture clamping, and bounded idle wakeups after zoom settles (`cargo test -p eqntide-desktop`).

## 4. Before vs After Benchmark & Quality Gate

- [x] 4.1 Re-run both the opt-in release micro-benchmark (Task 1.1) and the native mouse/keyboard latency replay (Task 1.2) on the updated `--wgpu` and `--software` release builds, saving a unified comparison report (`before` vs `after` CPU%, render/paint time, input-to-display & zoom-settle median/p95 delay, GPU texture bytes/uploads, RAM `VmRSS`/`VmHWM`, and post-zoom idle wakeups).
- [x] 4.2 Run the full EqnTide pre-commit checks (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`) and confirm zero warnings.
