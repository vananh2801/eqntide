# Proposal

## Why

The desktop Equation Canvas currently rasterizes formulas once at a fixed 12 pt layout (`PX_PER_PT = 8.0` px/pt on `Native`, and `4.0`–`5.0` px/pt on `Software`/`VirtualGpu`) and scales that single bitmap with bilinear filtering (`TextureOptions::LINEAR`, no mipmaps) across the entire `1.5x`–`4.0x` zoom range and all display DPI scales. Zooming out downscales by up to 4x (causing aliasing and thin-stroke shimmer/jaggies), while zooming in on HiDPI displays or software/VM profiles upscales beyond 1:1 (causing blurry or pixelated glyph edges).

## What Changes

- Re-rasterize the Equation Canvas alpha-mask texture at the effective physical pixel density (`zoom * (96.0 / 72.0) * pixels_per_point`), lifting the `1.0` upper clamp on `raster_scale` in `render_interactive_alpha_scaled` while clamping safely against `MAX_PIXELS` and backend `max_texture_side`.
- Track both `zoom` changes (from `Ctrl + Wheel` on the canvas and the footer `Zoom` control) and `pixels_per_point` changes, keeping the existing texture scaled smoothly during active zoom interaction and triggering a crisp 1:1 re-rasterization after a short settle debounce.
- Snap the painted canvas origin and texture bounds to physical pixels so 1:1 rasterized glyphs align cleanly with the display pixel grid without half-pixel bilinear blur.
- Add an opt-in release benchmark and a native mouse/keyboard interaction benchmark (`NativeInput` / `/dev/uinput` + `EQNTIDE_IDLE_REPORT`) comparing baseline vs. crisp-zoom rendering across CPU render/paint latency, input-to-display/settle delay (zoom gestures and typing under high zoom), GPU texture upload and retained texture bytes, and process RAM (`VmRSS`/`VmHWM`) across representative equation sizes, zoom levels, DPI scales, and renderer profiles (`Native` / `Software`).

## Capabilities

### New Capabilities
- `desktop-canvas-crisp-zoom`: Zoom- and DPI-aware 1:1 physical-pixel equation canvas rasterization with debounced zoom updates, bounded texture/pixel budgets, and comparative CPU/GPU-memory/RAM/input-latency benchmarking.

### Modified Capabilities
<!-- None: existing `desktop-canvas-editing` hit-testing/navigation and `desktop-software-renderer` idle/DPI requirements remain intact. -->

## Impact

- `crates/eqntide/src/render/mod.rs`: `render_interactive_alpha_scaled` upper `raster_scale` bound and texture-dimension/pixel-budget clamping while keeping `Preview` point dimensions and `HitRegion` coordinates invariant.
- `apps/desktop/src/app/mod.rs`, `apps/desktop/src/app/events.rs`: tracked rendered scale/DPI state, zoom-settle debounce timer, and profile-aware texture sizing.
- `apps/desktop/src/app/canvas/painting.rs`, `apps/desktop/src/app/shell.rs`: zoom-change invalidation from both `Ctrl + Wheel` and footer `Zoom` control, plus physical-pixel snapping when painting the equation texture.
- `apps/desktop/src/idle_diagnostics.rs` / `apps/desktop/src/app/tests/`: opt-in timing/state diagnostics for zoom-settle & render latency, unit tests for scale calculation/clamping/debounce, and comparative release benchmarks.
- `scripts/benchmarks/`: native mouse/keyboard zoom & high-zoom typing latency replay script (`NativeInput` / `Session`) comparing before vs. after release binaries.
