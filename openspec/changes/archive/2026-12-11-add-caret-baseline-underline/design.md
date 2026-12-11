# Design

## Context

`apps/desktop/src/app/canvas/geometry.rs` already resolves the active insertion region (`active_caret_region_id`) and vertical band (`caret_vertical_band`) for non-placeholder carets, while `apps/desktop/src/app/canvas/painting.rs` paints the vertical caret inside `if self.is_canvas_caret_visible(ui)` (whose idle CPU optimization skips repaint timers when unfocused/minimized/occluded and disables blink on software/virtual GPUs).

Settings preferences live in `apps/desktop/src/settings/mod.rs` (`Settings` / `RawSettings`) and render as `full_width_card` blocks in `apps/desktop/src/app/settings_ui.rs`.

## Goals / Non-Goals

**Goals:**
- Expose an `Active region underline` two-button selector (`Off` / `On`, default `Off`) immediately after `Startup focus` in Settings, persisted via `Settings::caret_underline`.
- Compute the active region's horizontal span `(left_pt, right_pt)` alongside its vertical band in `geometry.rs` and paint the horizontal segment inside `if self.is_canvas_caret_visible(ui)` in `painting.rs`.
- Preserve idle CPU optimization untouched: zero changes to `caret_blink` key fields or `request_repaint_after` scheduling.

**Non-Goals:**
- Changing empty-placeholder (`□`) caret appearance.
- Painting an underline while a text/math selection (`selection_span().is_some()`) is active.
- Changing vertical caret height or selection highlight geometry.

## Decisions

### 1. Settings persistence and UI placement
- **Decision**: Add `pub(crate) caret_underline: bool` (default `false`) to `Settings`, `RawSettings`, and `App` (applied in `App::apply_settings`). Place a `full_width_card` labeled `"Active region underline"` with `Off` / `On` selectable buttons directly below the `"Startup focus"` card in `draw_settings_tab`.
- **Rationale**: Matches `Startup focus` styling and persistence atomicity (`self.persisted.caret_underline = ...; self.settings_dirty = true;`), while `#[serde(default)]` ensures backward compatibility with existing `settings.json` files.

### 2. Active-region horizontal bounds and caret painting
- **Decision**: Complement `caret_vertical_band` with `caret_active_horizontal_band` and `caret_underline_span(origin, scale, caret_x) -> Option<(f32, f32)>` in `apps/desktop/src/app/canvas/geometry.rs`:
  - Resolves `target_id = active_caret_region_id(caret_node_id)`, climbing through transparent non-fence `<mrow>` wrappers inside an enclosing baseline parent (`math`, `mtd`, or non-fence `mrow`) so trailing body slots created by big-operator templates (`\bigcup`, `\sum`, `\int`, etc.) resolve to the enclosing row instead of trapping the caret height and underline inside the template's inner body `<mrow>`, while still stopping at fence `<mrow>`, `<msqrt>`, fraction, script, and accent boundaries.
  - For non-empty `<msqrt>`, `caret_active_horizontal_band` unions `[region.x, region.x + region.width]` across `target_node.children` (excluding the `√` sign on the left and overbar on top).
  - Otherwise uses `target_id`'s `HitRegion` (`[region.x, region.x + region.width]`).
  - Clamps `[(origin.x + left_pt * scale).min(caret_x), (origin.x + right_pt * scale).max(caret_x)]` so italic overhangs or boundary carets always connect cleanly to the horizontal bar.
- In `painting.rs`, inside `if self.is_canvas_caret_visible(ui)`, paint the vertical caret segment first, and when `self.caret_underline_span(origin, scale, caret_x)` returns `Some((left_x, right_x))` (already gated on `self.caret_underline && self.editor.selection_span().is_none()` and placed inside the non-placeholder branch), paint the horizontal segment at `y = snap(cursor.bottom())` from `snap(left_x)` to `snap(right_x)` with the exact same `Stroke` color (`pal.text_caret` or `pal.caret`) and `1.5` stroke width.
- **Rationale**: Keeps all caret painting gated behind `is_canvas_caret_visible(ui)` so `caret_blink` and idle CPU wakeups are 100% unchanged, and guarantees `canvas_does_not_underline_text_runs` (unfocused canvas) continues to emit zero underline segments.

## Risks / Trade-offs

- [Close proximity to fraction rule in narrow numerators at 100% zoom] -> Painted in the distinct caret color (`pal.caret` / `pal.text_caret`) and blinking with the caret; disabled by default (`Off`) for users who prefer a minimal vertical bar.
- [Settings scroll tests or layout tests expecting exact card heights] -> `settings-scroll` is already scrollable; verify `batch_settings_tests` and `layout_theme_tests` pass.
