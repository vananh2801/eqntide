# Design

## Context

See `proposal.md` for motivation. Currently:
- `App::request_render` (`apps/desktop/src/app/events.rs`) rasterizes the AST once per `render_key` at `CANVAS_FONT_PT = 12.0` (`PX_PER_PT = 8.0`).
- `render_interactive_alpha_scaled` (`crates/eqntide/src/render/mod.rs`) computes `Preview` and `HitRegion` coordinates in typographic points (`PX_PER_PT = 8.0`), then clamps `raster_scale` to `0.25..=1.0`, scales `LBox`, and runs `rasterize_alpha_ss(..., 2)` (2x2 supersampling).
- `App::draw_canvas` (`apps/desktop/src/app/canvas/painting.rs`) paints the resulting `egui::TextureHandle` (`TextureOptions::LINEAR`, no mipmaps) into `Rect::from_min_size(origin, size_pt * scale)` where `scale = self.zoom * 96.0 / 72.0`.
- `GpuProfile::Software | VirtualGpu` caps `raster_scale` to `(ppp * 2.5 / 8.0).clamp(0.5, 1.0)` (4.0–5.0 px/pt at 1x–2x DPI), causing severe upscaling blur at high zoom.

## Goals / Non-Goals

**Goals:**
- Achieve crisp 1 texel = 1 physical pixel equation rendering across `ZOOM_RANGE` (`1.5..=4.0`) and supported DPI scales (`1.0`–`3.0`).
- Keep interactive zoom gestures (`Ctrl + Wheel` and footer `Zoom` control) smooth with bounded CPU/GPU work.
- Preserve exact hit-testing, caret placement, placeholder geometry, and idle-CPU behavior (`desktop-software-renderer`).
- Provide reproducible before/after CPU, GPU texture memory/upload, RAM, and native mouse/keyboard input-latency benchmarks.

**Non-Goals:**
- Rewriting the equation canvas onto GPU vector path tessellation or MSDF glyph atlases.
- Modifying PNG/SVG/EMF export resolution (`render_preview`, `render_interactive`, `svg::render_svg`, `emf::render_emf`).

## Decisions

### 1. Target `raster_scale` formula and upper-bound lifting
- Compute desired physical pixels per point:
  `target_px_per_pt = self.zoom * (96.0 / 72.0) * pixels_per_point`
  `desired_raster_scale = target_px_per_pt / eqntide::render::PX_PER_PT`
- Lift the hard `1.0` upper clamp in `render_interactive_alpha_scaled` (allowing `>= 0.25`, e.g., up to `4.0` before dimension clamping).
- Clamp `raster_scale` before rasterizing using the equation's point dimensions `(width_pt, height_pt)` and backend limits (`max_texture_side = ctx.input(|i| i.max_texture_side)` and `MAX_PIXELS = 6_000_000`, `MAX_WIDTH_PX = 20_000`), so a long formula never fails `PreviewTooLarge` or exceeds GPU/software texture limits.
- **Supersampling (`ss`) at high scale:** `rasterize_alpha_ss` already falls back from `2` to `1` if `ss_w * ss_h > MAX_PIXELS`; additionally, when `raster_scale > 1.0` or on `GpuProfile::Software`, we should benchmark whether `ss = 2` vs `ss = 1` gives better visual/CPU balance (note: `ab_glyph_rasterizer` already computes analytic pixel coverage per pixel, so `ss = 2` mainly resolves overlapping glyph/polygon anti-aliasing via `Union` blend mode).
- **Alternative considered:** Re-laying out at `font_pt = 12.0 * zoom` instead of `raster_scale`. Rejected because layout rounding/hinting changes would shift `HitRegion` / caret coordinates relative to `Preview`, whereas `render_interactive_alpha_scaled` already separates point layout from raster pixel scale.

### 2. Debounced zoom re-rasterization with immediate preview scaling
- Track `rendered_raster_scale: Option<f32>` (or `(rendered_zoom, rendered_ppp)`) and `zoom_reraster_deadline: Option<Instant>` on `App`.
- When `self.zoom` changes (via `Ctrl + Wheel` or footer `DragValue` / wheel) or `ctx.pixels_per_point()` changes:
  - Keep painting the existing `self.texture` scaled to the new `size` immediately so visual zooming is 100% responsive at frame rate.
  - Set/reset `zoom_reraster_deadline = Some(Instant::now() + ZOOM_SETTLE_DELAY)` (e.g. `90 ms`) and request a repaint at that deadline (`ctx.request_repaint_after(...)`).
  - Once settled (or if the user edits the equation, triggering `sync_render` immediately), clear the deadline and re-rasterize at the exact current `desired_raster_scale` without allocating extra idle wakeups afterward.
- **Alternative considered:** Re-rasterizing synchronously on every wheel tick. Could spike CPU/GPU uploads on large matrices/integrals during rapid `Ctrl + Wheel` gestures; benchmarking both will verify whether debounce is strictly needed or if small formulas can even skip debounce.

### 3. `GpuProfile::Software | VirtualGpu` policy
- Previously, `Software`/`VirtualGpu` clamped `raster_scale` to `0.5..=1.0` (4.0 px/pt at `ppp = 1.0`) because `PX_PER_PT = 8.0` was unnecessarily dense at default 2x zoom (`2.67 px/pt`).
- With 1:1 rasterization, low zooms (`1.5x`–`2.0x` at `ppp = 1.0`) actually rasterize **fewer** pixels (`0.25`–`0.333`) than the old `0.5` floor! At high zooms (`4.0x` on HiDPI), capping by `max_texture_side` and a profile-appropriate pixel ceiling (or `1:1` up to viewport/equation bounds) prevents excessive CPU software blit costs while still curing the 2.13x blur. Benchmark data will confirm exact CPU/RAM impact on `Software`.

### 4. Physical-pixel alignment when painting the canvas texture
- In `painting.rs`, align the painted `origin` (`round_to_pixels(ppp)`) and use exact texel-matched rect size (`[tex_w, tex_h] / ppp` when unclamped, or clamped logical size) when `rendered_raster_scale` matches current `zoom * (96/72) * ppp`, avoiding fractional-pixel `LINEAR` resampling blur.

### 5. Comparative Benchmark Design (Before vs After)
- **Headless release micro-benchmark** modeled after `apps/desktop/src/app/tests/icon_benchmark.rs`:
  - **Test corpus:** Small (`x^2 + y^2 = r^2`), Medium (`\int_0^\infty \frac{e^{-x^2}}{\sqrt{\pi}}\,dx`), Large (4x4 matrix of fractions/radicals).
  - **Matrix:** `zoom in [1.5, 2.0, 3.0, 4.0]`, `dpi in [1.0, 1.5, 2.0]`, `profile in [Native, Software]`.
  - **Metrics captured for Before (fixed `raster_scale` 1.0 / 0.5) vs After (1:1 `raster_scale`):**
    - CPU: `render_us` (eqntide alpha rasterize), `ui_pass_us` (`ctx.run_ui` + tessellate), `software_paint_us` (`EguiSoftwareRender::render`), and sweep cost over a simulated 10-step zoom gesture (with vs without debounce).
    - GPU memory / transfer: `upload_bytes` (`textures_delta.set` RGBA bytes uploaded to GPU) and `equation_texture_bytes` (`tex_manager` retained RGBA bytes).
    - RAM: process `VmRSS` and `VmHWM` from `/proc/self/status` (on Linux).
- **Native mouse/keyboard latency benchmark** modeled after `scripts/benchmarks/desktop_idle.py` and `palette_interaction.py` using `NativeInput` (`/dev/uinput`), KWin Wayland inspection, and `EQNTIDE_IDLE_REPORT` (`apps/desktop/src/idle_diagnostics.rs`):
  - **Scenarios:** (a) single-notch and rapid burst `Ctrl + Wheel` zoom across `1.5x <-> 4.0x`, (b) footer `Zoom` control wheel/drag adjustments, (c) keyboard formula typing (`NativeInput.text`) while zoomed at `1.5x` vs `4.0x`, and (d) post-zoom idle recovery.
  - **Latency & system metrics (median / p95):** input-to-first-visual-frame delay, zoom-to-crisp-settle latency (`rendered_raster_scale` completion), keystroke-to-render/present delay under high zoom, repaint delays, process `cpu_core_percent`, and `VmRSS`/`VmHWM` across `--wgpu` and `--software` release binaries.

## Risks / Trade-offs

- **Higher RAM/VRAM & rasterize cost at `4.0x` zoom + HiDPI `2.0x`/`3.0x` on very large equations** → Clamping `raster_scale` against `MAX_PIXELS` and `max_texture_side`, plus debouncing zoom gestures, keeps memory and CPU spikes bounded.
- **Slight transient softness during active zoom scrolling before settle** → Short ~80–100 ms debounce makes the crisp snap nearly imperceptible while avoiding multi-frame CPU stalls; benchmark numbers will validate the exact delay.
- **Software/VM profile CPU cost at 4x HiDPI** → Measuring `Software` profile explicitly in the benchmark ensures we can keep or tune a safe ceiling if needed without degrading responsiveness.
