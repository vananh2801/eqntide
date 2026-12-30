# Design

## Context

See `proposal.md` for motivation and scope.

In the desktop shell (`apps/desktop/src/app/shell/mod.rs`), `Panel::bottom("app-footer")` is rendered **before** `CentralPanel` on every frame. In the TikZ tab:
- `apps/desktop/src/app/tikz/view.rs` splits the workspace with a hardcoded `CODE_PANE_FRACTION = 0.48` and a `SPACE_MD` (`8px`) gap between two `tokens.group_frame()` cards (`SPACE_LG = 12px` inner padding on all sides).
- `apps/desktop/src/app/tikz/layout.rs` caches `TikzScan` and `TikzLayout::galley`, keyed on `wrap_width.round()`. Changing `wrap_width` invalidates all text blocks, making 60–144 Hz live text reflow during dragging expensive for large TikZ files (up to 5,000 lines in performance fixtures) and on the software renderer.
- `apps/desktop/src/app/tikz/footer.rs` currently renders `Engine` (`111px`), `DPI` (`91px`), and (in Office sessions) `Image width` (`~160px`) on the left, plus `Save` on the right — leaving `~400px` of free horizontal space even at `MIN_WINDOW_SIZE` (`1058px`) in the longest locale (`ru`) in Office mode.
- `apps/desktop/src/app/batch/drop.rs` already defines the app's lightweight full-workspace placeholder style (accent-tinted surface fill, `SURFACE_CORNER_RADIUS` rounded dashed outline via `ui::layout::rounded_outline`, and `covered_focus` save/restore).
- `apps/desktop/src/ui/controls.rs` already provides `level_drag_value` with Krita-style left fill, two-mode keyboard adjust/edit (`ZoneKind::Footer`), and hover wheel stepping.

## Goals / Non-Goals

**Goals:**
- Provide a clean, keyboard-accessible `Column scale` footer control (`20/80`..`80/20`, default `50/50`, `5%` drag/wheel/arrow steps, click-to-edit) with a vertical separator on its left and positioned left of `Image width`.
- Achieve zero text reflow, zero syntax scan, zero disk I/O, and zero frame latency during pointer drags by rendering two lightweight Batch-drop-styled preview frames until release.
- Prevent header clipping or overlap across `20%..80%` at `MIN_WINDOW_SIZE` (`1058px`) in all registered locales (`en`, `vi`, `ru`) via deterministic, single-pass two-tier compaction.
- Replace the long stale preview title string with a compact, high-contrast circular accent dot on the top-right corner of the `Preview` button (plus stale tooltip).
- Persist `tikz_split_ratio` safely in versioned settings with zero idle writes.

**Non-Goals:**
- No interactive drag handle or icon between the two TikZ cards (keep the clean `SPACE_MD = 8px` gap).
- No double-click reset gesture on the split control.
- No changes to TikZ compilation, preview rasterization, Office document width scaling, CLI, or Bridge.

## Decisions

### 1. Footer-only `Column scale` control using `level_drag_value`
- **Choice**: Place `ui::layout::vertical_separator(ui, tokens)` followed by a localized `Column scale` label and `ui::controls::level_drag_value` (`id_salt = "tikz-split-ratio"`, range `0.2..=0.8`, `key_steps_per_unit = 20.0`, `wheel_steps_per_unit = Some(20.0)`, drag speed tuned so 5% snaps smoothly across the control width) immediately before `draw_tikz_width` in `draw_tikz_options`.
- **Format & Parsing**: Format as `"{left}/{right}"` where `left = (val * 100.0).round() as u32` and `right = 100 - left` (e.g. `50/50`, `35/65`). Custom parser accepts `"35"`, `"35%"`, or `"35/65"` (parsing the leading percentage before `/` if present), converts to `pct / 100.0`, and clamps to `0.2..=0.8`.
- **Drag snapping vs. direct entry**: Drag (`from_get_set` setter when dragging), arrow keys (`20.0` steps/unit), and wheel (`20.0` steps/unit) all snap to `5%` (`0.05`) increments. Direct manual text entry clamps into `0.2..=0.8` and snaps to `1%` (`0.01`) so explicit user input like `33` is honored cleanly (matching the schema's `step_inv = 100.0`). Clicking the control uses default `DragValue` behavior (enters direct text edit mode, matching `draw_tikz_width`).
- **Alternatives considered**:
  - *Center divider icon (`grip-vertical`)*: Rejected because it duplicates control surface, competes visually with custom wallpaper backgrounds in the gap, and lacks natural keyboard accessibility.
  - *Separate horizontal `egui::Slider`*: Rejected because `level_drag_value` matches `Zoom` and `Image width` visually, already supports two-mode `ZoneKind::Footer` keyboard navigation, and fits compactly in the footer.

### 2. Zero-latency two-frame Batch-drop-styled drag preview
- **Choice**: Track transient drag state in `TikzState`:
  ```rust
  pub(super) struct SplitDragState {
      pub(super) start_ratio: f32,
      pub(super) preview_ratio: f32,
      pub(super) covered_focus: Option<egui::Id>,
  }
  ```
- **Single-frame execution flow**:
  1. `draw_tikz_footer` runs first (`Panel::bottom("app-footer")`).
  2. When the `Column scale` `DragValue` starts dragging (`drag_started_by(PointerButton::Primary)`):
     - Dismiss any open TikZ completion popup (`self.dismiss_tikz_completion()`).
     - Capture `covered_focus = ui.memory(|mem| mem.focused())`.
     - Initialize `self.tikz.split_drag = Some(SplitDragState { start_ratio, preview_ratio, covered_focus })`.
  3. While actively dragging (`dragged_by(PointerButton::Primary)` and `ui.input(|i| i.pointer.primary_down())` and `ui.is_enabled()` and window focused and `Esc` not pressed):
     - Update only `split_drag.preview_ratio` (snapped to `5%` in `0.2..=0.8`) without mutating `self.persisted.tikz_split_ratio` or flushing settings.
     - In `draw_tikz_tab` (runs immediately after footer in `CentralPanel` on the **same frame**), detect `self.tikz.split_drag` and render two lightweight frames sized to `preview_ratio` and `1.0 - preview_ratio` (separated by `SPACE_MD`), styled after `apps/desktop/src/app/batch/drop.rs`:
       - Fill: `base.lerp_to_gamma(tokens.accent, accent_weight)` (opaque `card_bg` in dark mode / white in light mode, tinted subtly with `tokens.accent`).
       - Outline: dashed rounded rectangle (`theme::SURFACE_CORNER_RADIUS`, `ui::layout::rounded_outline`, dash `6.0`, gap `4.0`, `1.0px` accent-blended stroke).
       - Centered content in each frame: left pane title (`TikZ code`, or `Template` / `Add CWL` when those inline views are active) + live `"{left_pct}%"` on the left, and `Preview` + live `"{right_pct}%"` on the right.
     - Skipping `draw_tikz_code`, `draw_tikz_cwl_manager`, and `draw_tikz_preview` while dragging eliminates 100% of text layout, syntax analysis, scroll-area measurement, and preview rendering during drag.
  4. On drag end:
     - **Cancel path** (`Esc` pressed, `!ui.is_enabled()`, window unfocused, or tab left): drop `split_drag`, restore `covered_focus`, keep `start_ratio` untouched (zero disk writes).
     - **Commit path** (`drag_stopped()` or `!primary_down()`): drop `split_drag`, restore `covered_focus`, and if `(preview_ratio - start_ratio).abs() > f32::EPSILON`, assign `self.persisted.tikz_split_ratio = preview_ratio`, set `self.preferences.settings_dirty = true` (flushed atomically once at end of frame).
  5. For discrete non-drag changes (wheel, arrow keys, manual text commit): dismiss completion popup if open, update `self.persisted.tikz_split_ratio` directly, and persist via `self.save_wheel_zoom()` (non-blocking coalesced background writer; falls back to `flush_settings()` if unavailable) so rapid wheel ticks or held arrow keys never stall the UI thread.
- **Preview wheel geometry sync**: Add `split_ratio_bits: u32` to `PreviewWheelRegion` in `view.rs` and bail out of `prepare_tikz_preview_zoom` when `self.tikz.split_drag.is_some()` so the first `Ctrl+Wheel` zoom after resizing always anchors to the updated preview center.

### 3. Deterministic two-tier responsive pane headers
- **Choice**: Compute the header tier up front from `ui.available_width()` (which is already fixed by `draw_pane`'s `inner.x`) using measured font galleys and standard spacing/padding tokens—zero multi-pass flicker and zero `request_discard()`.
- **Width math** (using `ui.fonts_mut` + `ui.spacing().button_padding.x * 2.0` + `UI_ICON_SIZE` + `ui.spacing().icon_spacing` + `theme::SPACE_SM`):
  - **Left Code header**:
    - `full_controls_w = width(Add CWL full) + SPACE_SM + width(Template full)`
    - `full_with_title_w = width(TikZ code) + SPACE_MD + full_controls_w`
    - If `avail >= full_with_title_w` -> **Tier 0**: show title + full icon-and-text buttons.
    - Else if `avail >= full_controls_w` -> **Tier 1**: hide title, show full icon-and-text buttons.
    - Else -> **Tier 2**: hide title, render icon-only buttons (`file-upload`, `template`, min size `Vec2::splat(theme::BUTTON_HEIGHT)`, localized tooltips + accessible `WidgetInfo::labeled`).
  - **Right Preview header**:
    - `action_full_w`: measured width of `[eye Preview]` (or `[Stop]` / `[Stopping…]` when compiling).
    - `full_controls_w = NUMERIC_CONTROL_WIDTH + SPACE_SM + action_full_w`
    - `full_with_title_w = width(Preview) + SPACE_MD + full_controls_w`
    - If `avail >= full_with_title_w` -> **Tier 0**: show `Preview` title + full zoom + full action button.
    - Else if `avail >= full_controls_w` -> **Tier 1**: hide title, show full zoom + full action button.
    - Else -> **Tier 2**: hide title, keep full `76px` zoom control, render `Preview` action as icon-only (`eye`, tooltip + accessible label). (`Stop` / `Stopping…` already fit inside `180px` alongside `76px` zoom in all 3 locales at Tier 1.)
  - **Left inline Template header (`Reset` | `Cancel` `Save`)**:
    - Measure `width(Reset) + SPACE_SM + width(Cancel) + SPACE_SM + width(Save)`. If larger than `avail` (e.g. `ru` at `20%` on `1058px`), reduce local `button_padding.x` (e.g. `4.0`) and `item_spacing.x` (`4.0`) within the header scope so all three buttons remain unclipped.
  - **Empty preview placeholder**:
    - Render wrapped centered text (`egui::Label::new(...).wrap()` inside a centered container padded by `SPACE_MD`) so long strings (`en`/`ru`) wrap cleanly without horizontal clipping at `20%` width.

### 4. Subtle stale-preview notification dot on the `Preview` button
- **Choice**:
  - Always pass `self.tr(TextKey::TikzPreview)` as the right pane title (removing `TextKey::TikzPreviewStale` from the heading).
  - When `stale` is true (`preview.is_some() && error_log.is_none() && job.is_none() && matching_preview().is_none()`):
    - Paint a circular indicator at the top-right corner of `preview_resp.rect` (`center = pos2(rect.right() - 2.0, rect.top() + 2.0)`):
      - Outer cutout ring: radius `5.0px` filled with `tokens.card_bg.to_opaque()` (separates the dot cleanly from the button border in Light, Dark, and translucent wallpaper modes).
      - Inner dot: radius `3.5px` filled with `tokens.accent` (or `tokens.disabled_accent()` if the button is disabled because source code is empty).
    - Attach `self.tr(TextKey::TikzPreviewStale)` (which already includes `· Ctrl+Enter` across all 3 locales) as the `Preview` button's hover tooltip instead of `TikzPreviewTooltip`.
  - Because `draw_pane` sets the clip rect to the outer card rect (`SPACE_LG = 12px` margin around the header), the corner dot is never clipped in either full-button or icon-only layouts.

### 5. Settings schema & persistence (`tikz_split_ratio`)
- **Choice**:
  - Add constants in `apps/desktop/src/settings/mod.rs`:
    - `pub(crate) const TIKZ_SPLIT_RATIO_RANGE: std::ops::RangeInclusive<f32> = 0.2..=0.8;`
    - `pub(crate) const DEFAULT_TIKZ_SPLIT_RATIO: f32 = 0.5;`
  - Add `pub(crate) tikz_split_ratio: f32` to `Settings` (default `DEFAULT_TIKZ_SPLIT_RATIO`).
  - Register `SettingSpec::float_range("tikz_split_ratio", TIKZ_SPLIT_RATIO_RANGE, 100.0, DEFAULT_TIKZ_SPLIT_RATIO, ...)` in `SETTINGS_SCHEMA` (`apps/desktop/src/settings/schema.rs`).
  - Update `apps/desktop/src/settings/tests.rs` schema coverage and round-trip/clamping/migration tests.

## Risks / Trade-offs

- **[Risk] `level_drag_value` internal drag speed vs. 5% step feel** -> Tune `speed` explicitly (e.g., `0.005` per logical pixel so ~10px drag = 5% step, covering the full 60% span in ~120px of comfortable pointer motion) and snap inside `from_get_set` so the readout moves cleanly in 5% increments (`20/80`, `25/75`, ..., `80/20`) without jitter.
- **[Risk] Dragging `Column scale` while the pointer releases outside the window on Wayland/X11** -> Check both `drag_stopped()` and `!ui.input(|i| i.pointer.primary_down())` so the two-frame drag preview always exits cleanly and never traps the workspace.
- **[Risk] Existing TikZ tests assume `CODE_PANE_FRACTION = 0.48` or assert `TextKey::TikzPreviewStale` in the header title** -> Audit and update `apps/desktop/src/app/tikz/tests.rs` and `apps/desktop/src/app/tikz/tests/export_cases.rs` (especially line 867) to reflect the default `50/50` split, footer `Column scale` control, and stale dot/tooltip behavior.
- **[Risk] `two_mode_drag_value` manual text entry committing while a `split_drag` is active** -> Keep `split_drag` strictly tied to primary-button pointer dragging (`drag_started_by(Primary)` / `dragged_by(Primary)`); manual text entry (`Enter` or click) commits directly without entering the two-frame drag preview.

## Migration Plan

- Same-version schema reconciliation in `apps/desktop/src/settings/schema.rs` automatically inserts `"tikz_split_ratio": 0.5` once on startup for existing `settings.<version>.json` files, while versioned SemVer migration carries the field forward on upgrades. No manual migration or rollback steps are required; older builds ignore the extra JSON key safely.
