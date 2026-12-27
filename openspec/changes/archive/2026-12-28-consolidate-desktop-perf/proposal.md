# Proposal

## Why

The frame-pacing and scrolling optimizations shipped in `v1.15.1` are spread across more than a dozen files in `apps/desktop/src/`, with duplicated editor-interactivity/modal guards, three separate hover/AccessKit tooltip guards, and global wheel pre-processing embedded inside `app/palette/wheel.rs`. Consolidating these cross-cutting optimization mechanisms into a single `apps/desktop/src/perf/` module eliminates shotgun-surgery edits when adding new dialogs, popups, or tooltips and provides one clear entry point for inspecting and tuning desktop performance mechanisms.

## What Changes

- Introduce a dedicated `apps/desktop/src/perf/` module that centralizes reusable, `App`-independent desktop optimization mechanisms, tuning constants, and diagnostics:
  - `perf/mod.rs`: Central optimization index (including pointers to domain-local caches) and shared tuning constants.
  - `perf/pacing.rs`: Move native frame pacing (`Schedule`, `ScrollAnimation`, `scroll_only`, `is_current`) from `wgpu_runner/repaint.rs` plus pointer-jitter filtering helpers/constants from `wgpu_runner/event_loop.rs`.
  - `perf/wheel.rs`: Consolidate wheel-smoothing cancellation, blocked-wheel suppression, popup/menu scroll isolation, and horizontal boundary wheel guards from `ui/scroll.rs` and `app/palette/wheel.rs` (removing `app/palette/wheel.rs`), driven by pure inputs without coupling to `App`.
  - `perf/tooltip.rs`: Unify the three duplicated hover/AccessKit tooltip guards (`ui/tooltip.rs`, `show_shortcut_tooltip` in `app/preferences/shortcuts/view.rs`, and the tile hover guard in `app/palette/ribbon.rs`) into one shared guarded-tooltip API (`attach_tooltip`, `attach_hover_text`, `attach_hover_text_with`, `attach_hover_ui`) while preserving each caller's exact AccessKit and hover semantics.
  - `perf/ime.rs`: Move passive Wayland/platform IME echo suppression from `platform_input.rs`.
  - `perf/damage.rs`: Move `FrameChange`, incremental 64x64 dirty-tile compositing, and buffer-age pixel reuse checks from `software_painter/damage.rs` and `software_painter.rs`.
  - `perf/diagnostics.rs`: Move bounded opt-in idle and scroll diagnostics from `idle_diagnostics.rs`.
- Add a single authoritative modal/editor-interactivity predicate helper on `App` (`has_blocking_modal` / `is_editor_interactive`) replacing the duplicated checks across `palette/wheel.rs`, `canvas/zoom.rs`, `shell/mod.rs`, and `batch/footer.rs`.
- Extend the same caching and guarded-tooltip optimizations to Batch DOCX:
  - Cache the flattened folder tree and connector guides (`BatchTreeCache` in `app/batch/view.rs`) across scroll frames until queue items or collapsed folders change.
  - Route Batch DOCX row, footer, and details tooltips through `perf::tooltip::attach_hover_text` / `attach_hover_text_with` so off-pointer rows skip tooltip wake-ups and deferred path/message string allocations.
- Simplify widget/UI call sites (`ui/dropdown.rs`, `ui/controls.rs`, `ui/scroll.rs`, `app/session/save_controls.rs`, `app/palette/ribbon.rs`, `app/canvas/zoom.rs`, `app/preferences/shortcuts/view.rs`, `app/batch/*`, `wgpu_runner.rs`, `wgpu_runner/event_loop.rs`, `software_painter.rs`) to call the consolidated `perf` helpers.
- Keep the tightly domain-bound caches (`PaletteLayout` in `app/palette/ribbon.rs`, `FilterResult` in `app/preferences/shortcuts/filter.rs`, `BatchTreeCache` in `app/batch/view.rs`, and `ZoomWriter` in `app/preferences/zoom_writer.rs`) in their owning modules and index them from `perf/mod.rs`.

## Capabilities

### New Capabilities
<!-- None. -->

### Modified Capabilities
- `desktop-batch-conversion`: Reuse unchanged folder-tree rows and connector guides across scroll frames and avoid off-pointer tooltip work while preserving hover and AccessKit descriptions.

## Impact

- **Affected crate**: `apps/desktop` only (`crates/eqntide`, `crates/eqntide-editor`, `crates/eqntide-bridge`, `apps/cli`, `vendor/hdrshot-egui-backend`, add-ins, and benchmark scripts are untouched).
- **Behavior & APIs**: Zero intentional behavioral, visual, CLI, settings schema, diagnostic output format, or benchmark changes; preserves `#![forbid(unsafe_code)]`, narrow `pub(crate)`/`pub(super)` visibility, and all existing tests.
- **No new dependencies** and no runtime feature flags/toggles added.
