# Design

## Context

See [proposal.md](proposal.md) for motivation and file inventory. `apps/desktop` runs under two backend hosts (`wgpu_runner` for native wgpu/software and `impl eframe::App` for Glow) and enforces `#![forbid(unsafe_code)]`, narrow `pub(crate)`/`pub(super)` visibility, standard Rust module structure (no `#[path = "..."]`), and 7-layer top-down ordering.

## Goals / Non-Goals

**Goals:**
- Centralize all reusable desktop performance mechanisms, tuning constants, and diagnostics under `apps/desktop/src/perf/`.
- Keep `perf/` strictly decoupled from `crate::app::App` so internal `App` state stays private and `perf/` remains independently unit-testable.
- Consolidate the four duplicated modal/editor-interactivity checks into one authoritative predicate pair on `App`.
- Consolidate the three duplicated hover/AccessKit tooltip guards and all popup/control wheel-smoothing suppression boilerplate into single-call helpers.
- Preserve exact runtime behavior, AccessKit accessibility behavior, diagnostic JSON output, and all existing tests.

**Non-Goals:**
- No behavioral changes, performance algorithm changes, or runtime env-var toggles to disable optimizations.
- No relocation of tightly domain-bound caches (`PaletteLayout` in `app/palette/ribbon.rs`, `FilterResult` in `app/preferences/shortcuts/filter.rs`, `BatchTreeCache` in `app/batch/view.rs`, `ZoomWriter` in `app/preferences/zoom_writer.rs`).
- No edits outside `apps/desktop/`.

## Decisions

### 1. `apps/desktop/src/perf/` as an `App`-independent mechanism hub

Create `apps/desktop/src/perf/` with six focused submodules plus a `mod.rs` index:

- `perf/mod.rs`: Module overview (including an index comment pointing to the 3 domain-local caches outside `perf/`) and shared tuning constants (`MIN_REFRESH_MILLIHERTZ`, `MONITOR_RECHECK_INTERVAL`, `CURSOR_JITTER_SQ_THRESHOLD`, `SYNTHETIC_ORIGIN_DIST_SQ`, `SHORTCUT_ATLAS_PAGE_ROWS`, `CTRL_WHEEL_POINT_THRESHOLD`, etc.).
- `perf/pacing.rs`: Moves `Schedule`, `ScrollAnimation`, `scroll_only`, `is_current` from `wgpu_runner/repaint.rs`, plus pure pointer-motion filter helpers (`is_synthetic_origin_move`, `is_cursor_jitter`) extracted from `wgpu_runner/event_loop.rs`.
- `perf/wheel.rs`: Consolidates wheel-smoothing lifecycle currently split across `ui/scroll.rs` and `app/palette/wheel.rs`:
  - Consumed-wheel cancellation (`mark_wheel_consumed`, `take_consumed_wheel`, `suppress_scroll_delta_y`, `absorb_wheel_step`).
  - Blocked vertical scroll stopping (`stop_blocked_wheel`).
  - Popup/menu wheel ownership and isolation (`track_popup_scroll`, `absorb_popup_wheel`, `record_menu_motion`, `left_scrolling_menu`, `closed_scrolling_menu`).
  - Horizontal boundary wheel guard (`HorizontalWheelRegion`, `record_horizontal_wheel`, `horizontal_wheel_diagnostics`) replacing `PaletteWheelRegion`.
  - Pre-pass input preparation (`prepare_input(ctx, raw, horizontal_guard: Option<&str>)`), where `horizontal_guard` is `Some(active_category)` only when the caller's editor is interactive and `None` otherwise. `App::prepare_wheel_input` becomes a 3-line wrapper delegating to `perf::wheel::prepare_input` using `self.is_editor_interactive()`.
- `perf/tooltip.rs`: Moves and expands `ui/tooltip.rs` into one guarded tooltip API:
  - `attach_tooltip(response, tooltip)` — enabled + disabled hover text, gated by `contains_pointer || is_tooltip_open || has_accesskit_node`.
  - `attach_hover_text(response, tooltip)` — enabled hover text, using the same pointer/open/AccessKit gate (replaces `show_shortcut_tooltip` in `app/preferences/shortcuts/view.rs` and unguarded `.on_hover_text(...)` calls in `app/batch/`).
  - `attach_hover_text_with(response, || tooltip)` — lazy variant for formatted or path-derived tooltips so off-pointer rows avoid allocating strings when neither hovered nor exposed to AccessKit.
  - `attach_hover_ui(response, add_contents)` — custom hover UI gated by `hovered || is_tooltip_open` (replaces the inline guard in `app/palette/ribbon.rs`, preserving its exact hover-only behavior since `labeled_palette_button` already provides AccessKit labeling).
  - Remove `apps/desktop/src/ui/tooltip.rs` (or keep zero redundant duplicate files) and update imports across `apps/desktop/src/`.
- `perf/ime.rs`: Moves `platform_input.rs` verbatim (`ImeState`, `ime_state`, `prepare_platform_input`) and removes the root-level `platform_input.rs`.
- `perf/damage.rs`: Moves `software_painter/damage.rs` (`FrameChange`, `composite`) plus `can_reuse_pixels` from `software_painter.rs`, and removes `software_painter/damage.rs`.
- `perf/diagnostics.rs`: Moves `idle_diagnostics.rs` verbatim and removes the root-level `idle_diagnostics.rs`.

*Alternative considered*: Keeping `repaint.rs`, `damage.rs`, `platform_input.rs`, and `idle_diagnostics.rs` in their original locations and only deduplicating wheel/tooltip. Rejected because tuning constants and optimization mechanisms would remain scattered across four top-level directories, failing the goal of a single maintainable home.

### 2. Single modal/editor-interactivity predicate on `App`

Add two small predicates on `App` in `apps/desktop/src/app/mod.rs`:
- `pub(super) fn has_blocking_modal(&self) -> bool` — checks `self.busy || self.pending.is_some() || self.matrix_dialog.is_some() || self.shortcut_conflict.is_some() || self.batch_details.is_some()`.
- `pub(super) fn is_editor_interactive(&self) -> bool` — checks `self.tab == 0 && !self.draft_dirty && !self.has_blocking_modal()`.

Replace the duplicated modal/editor checks in:
1. `App::prepare_wheel_input` (formerly `app/palette/wheel.rs`)
2. `App::prepare_canvas_zoom` (`app/canvas/zoom.rs`)
3. Canvas keyboard routing (`app/shell/mod.rs`)
4. Sidebar enabled check (`app/shell/mod.rs`, using `!self.has_blocking_modal()`)
5. Batch footer enabled check (`app/batch/footer.rs`, using `!self.has_blocking_modal()`)

### 2b. Cache the Batch DOCX folder tree by exact inputs

In `apps/desktop/src/app/batch/view.rs`, cache `Arc<BatchTreeCache>` (holding the cloned `BatchItem` list, `HashSet<String>` of collapsed keys, flattened `Vec<TreeRow>`, and `Vec<TreeGuide>`) in `egui` temporary data keyed by `"batch-tree-cache"`. Comparing exact `BatchItem` entries and collapsed keys matches the `FilterResult` pattern in `app/preferences/shortcuts/filter.rs`: scrolling, selection toggling, and outcome updates reuse the cached `Arc` without rebuilding `BTreeMap` path trees or connector guides, while direct queue or collapse mutations immediately invalidate the cache.

*Alternative considered*: Passing `&App` into `perf::wheel`. Rejected because it couples `perf/` to `App` and forces exposing private `App` fields.

### 3. Keep `ui/scroll.rs` focused on widget rendering & value stepping

After moving wheel-smoothing cancellation and menu-motion tracking to `perf/wheel.rs`, `ui/scroll.rs` retains styled scroll area helpers (`show_styled_scroll_area`, `show_styled_scroll_rows`), virtual row helpers, snapped value stepping (`step_snapped_value`, `step_snapped_wheel_delta`, `ctrl_wheel_steps`), and horizontal overflow fade painting, delegating smoothing suppression to `perf::wheel`.

### 4. Preserve existing test coverage cleanly

- Keep unit tests colocated with their moved modules (`perf/pacing.rs`, `perf/ime.rs`, `perf/tooltip.rs`, `perf/diagnostics.rs`, `perf/damage.rs`).
- Move `app/palette/wheel/tests.rs` cleanly (e.g., to `app/tests/palette_wheel_tests.rs` or under `app/palette/tests.rs` / `perf/wheel/tests.rs`) so there is no orphan `app/palette/wheel/` directory and no `#[path = "..."]` attribute.
- Keep `software_painter/tests.rs`, `app/tests/scroll_tests.rs`, `app/tests/standalone_save_tests.rs`, `app/pins/tests.rs`, and `app/tests/canvas_input_tests/idle_cases.rs` passing without weakening any assertion.

## Risks / Trade-offs

- **Subtle AccessKit or hover change on palette tiles** → Keep `attach_hover_ui` gated on `hovered() || is_tooltip_open()` (matching existing `ribbon.rs`), while `attach_tooltip` and `attach_hover_text` use `contains_pointer() || is_tooltip_open() || has_accesskit_node(...)`.
- **Orphan files or `#[path = "..."]` module hacks during file moves** → Explicitly remove superseded files (`app/palette/wheel.rs`, `ui/tooltip.rs`, `platform_input.rs`, `idle_diagnostics.rs`, `wgpu_runner/repaint.rs`, `software_painter/damage.rs`) and use standard Rust directory modules only.
- **Large import churn across `apps/desktop/src/`** → Keep the diff strictly scoped to module moves, import rewrites, and call-site deduplication; verify with full workspace `fmt`, `clippy`, `test`, and `doc` checks.
