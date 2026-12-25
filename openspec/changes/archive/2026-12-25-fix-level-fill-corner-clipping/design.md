# Design

## Context

See `proposal.md` for motivation and affected controls.

All four level-fill controls (`Font size`, `Zoom`, `Overlay opacity`, `Canvas opacity`) share `ui::controls::level_drag_value` in `apps/desktop/src/ui/controls.rs`. The helper reserves two paint slots (`track_idx`, `fill_idx`) via `Shape::Noop` before laying out `egui::DragValue`, then populates both slots once `drag_resp.rect` is known.

Currently, `fill_idx` paints a separate `RectShape` sized to `fill_width = rect.width() * fraction`, with a `vertical_inset` heuristic for `fill_width < 6px` and `CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }` for `fraction < 0.999`. In `epaint`:
1. `RoundedRect::new` clamps every corner radius to `0.5 * rect.size().min_elem()`. Any `fill_width < 12px` silently shrinks `nw`/`sw` below `6px`, causing corner overhang even at the default `12 pt` font size (`fill_width = 6.91px`) and `170%–180%` zoom.
2. Below `2.0 * feathering` (e.g., `7 pt` = `1.15px`), `tessellate_rect` replaces the shape with an unrounded vertical line segment, ignoring `CornerRadius` altogether.
3. Because `vertical_inset` shifts the entire top/bottom edges downward/upward uniformly while `nw`/`sw` is clamped to `fill_width / 2`, the fill's left corners protrude past the outer `6px` arc across `0.5 < fill_width < 6px`.
4. Near `100%` (`width - fill_width < 6px`, e.g. `67–71 pt`, `390%` zoom, `99%` opacity), `ne = 0, se = 0` draws square right corners that poke outside the track's right `6px` arcs.

## Goals / Non-Goals

**Goals:**
- Guarantee pixel-exact alignment between the soft-accent level fill and the `6px`-rounded neutral track across every fractional width in `[0.0, 1.0]`, at all DPI scales and across all supported `egui` backends (`wgpu`, `glow`, software, headless test rasterizer).
- Keep the rendering logic centralized in `ui::controls::level_drag_value` so editor footer and Settings opacity bars stay consistent.
- Ensure unit tests verify both proportional fill width and non-protruding corner geometry at narrow and near-full boundary values.

**Non-Goals:**
- Changing the ranges, step sizes, drag speeds, mouse-wheel behavior, text-edit focus styling, or color tokens of any level-fill control.
- Altering non-level-fill widgets such as Batch progress bars or selectable buttons.

## Decisions

### Decision 1: Paint full-bounds rounded rect clipped on the right edge via `Painter::with_clip_rect`

Instead of synthesizing a smaller `RectShape` for the fill, paint the fill using the exact same `rect` and `theme::CONTROL_CORNER_RADIUS` as the track, and attach it to `fill_idx` through a child painter whose clip rectangle clamps only `max.x`:

```rust
let mut fill_clip = ui.clip_rect();
fill_clip.max.x = fill_clip.max.x.min(rect.left() + fill_width);
ui.painter().with_clip_rect(fill_clip).set(
    fill_idx,
    egui::Shape::rect_filled(
        rect,
        theme::CONTROL_CORNER_RADIUS,
        tokens.soft_accent_fill(hovered, enabled),
    ),
);
```

When `fraction >= 0.999` (or `fill_width >= rect.width()`), no right-edge clip clamping is needed so the fill inherits `ui.clip_rect()` unmodified. When `fill_width <= 0.5` (e.g., at the minimum value), `fill_idx` remains `Shape::Noop`.

**Why this works:**
- `egui::Painter::set` updates both the shape and its `clip_rect` entry on the paint list for `fill_idx`.
- Because `fill` is tessellated from the full `rect` (`76×30` or `220×30`) with `CONTROL_CORNER_RADIUS`, `epaint` applies identical `round_to_pixels`, identical quadrant vertex tables, and full unclamped `6px` radii on all four corners—never hitting `min_elem() / 2` clamping or the thin-rect line fallback.
- Clamping only `fill_clip.max.x` (while leaving `min.x`, `min.y`, `max.y` equal to `ui.clip_rect()`) preserves the full anti-aliasing feathering on the top, bottom, and left outer edges while cleanly cutting the vertical fill boundary at `rect.left() + fill_width`, including inside the right `6px` corner region when nearly full.

**Alternatives considered:**
- *Mutually exclusive split clip (clip track to `x >= split_x` and fill to `x <= split_x`)*: Avoids overdrawing the outer left/top/bottom AA fringe, but introduces a risk of 1px seams/overlaps at `split_x` on fractional DPI scales (`125%`, `150%`) if scissor rounding diverges, and suppresses the track shape entirely at `100%` (which existing tests inspect). The current renderer already overdraws `fill` atop `track` at `50%–100%` without visible artifacts.
- *Analytic clipped convex polygon (`Shape::convex_polygon` / `PathShape`)*: Avoids a scissor batch break and gives subpixel AA on the vertical edge, but `PathShape` bypasses `RectShape::round_to_pixels` and `epaint`'s precomputed circle quadrant tables, risking `0.5px` corner drift against the `RectShape` track unless both track and fill are replaced with custom polygon tessellation.
- *Minimum fill width (`>= 2 * radius = 12px`, like `egui::ProgressBar`)*: On a `76px` control, `12px` is ~16% of the entire bar, collapsing `7–16 pt` and `160%–180%` into an identical fill width and leaving the right-edge overhang unresolved.

### Decision 2: Measure visible clipped bounds in tests and add boundary regression cases

Because the fill `RectShape` now spans the full `rect` and relies on `ClippedShape::clip_rect` for its right cutoff, existing tests in `apps/desktop/src/app/tests/layout_theme_tests/background_cases.rs` and `apps/desktop/src/app/tests/batch_settings_tests/background_cases.rs` must compute the effective visible fill rectangle as `rect_shape.rect.intersect(clipped.clip_rect)`.

In addition, add targeted tests covering:
- Narrow left fills (`< 6px` such as `7 pt`, `160%` zoom, `39%` opacity; and `6..12px` such as `12 pt`, `170%` zoom) verifying the fill shape uses full `CONTROL_CORNER_RADIUS` on the full track rect and `clip_rect.max.x` matches `track.left() + fill_width` while keeping left/top/bottom AA unclipped.
- Near-full right fills (`71 pt`, `390%` zoom, `99%` opacity) verifying full `CONTROL_CORNER_RADIUS` (including `ne`/`se`) with right-edge clipping inside the track's right corners.
- Minimum (`6 pt`, `150%`, `38%`) and maximum (`72 pt`, `400%`, `100%`) states.

## Risks / Trade-offs

- **Extra scissor draw call per visible level-fill control** -> Negligible overhead (at most two controls visible simultaneously in the editor footer or two in Settings); `with_clip_rect` is already used by scroll fades, batch drop overlays, and pinned-formula popups across all desktop backends.
- **Test assertions relying on unclipped `RectShape::rect.width()`** -> Update the helper queries in the two existing test files (`layout_theme_tests/background_cases.rs` and `batch_settings_tests/background_cases.rs`) to intersect with `clipped.clip_rect`, and verify `corner_radius == theme::CONTROL_CORNER_RADIUS`.
