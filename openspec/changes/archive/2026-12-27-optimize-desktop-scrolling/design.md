# Design

## Context

See [proposal.md](proposal.md) for scope. In [the earlier Linux comparison](../../../../docs/DESKTOP_IDLE_BENCHMARK.md#palette-wheel-measurements-2026-12-1011), moving the palette used 25.59% of one logical core with wgpu and 45.29% with software rendering. Both recorded about 60 UI passes per second. The later frame pacing study exercised typing and Ctrl+wheel zoom. Neither study establishes current dropdown cost, GPU utilization or Windows VM performance.

The desktop uses egui. The custom wgpu and software runners compare whole scenes before painting. A moving strip can invalidate that comparison. Glow relies on eframe. The palette already cancels blocked wheel motion before the next input batch. The shortcut category selector uses a separate vertical scroll area and the Save menu has three fixed options.

## Goals / Non-Goals

**Goals**

- Eliminate repeated work when only the scroll position changes. Keep resource use bounded as users visit different categories or edit a search.
- Preserve wheel and touchpad response, click and drag identity, keyboard navigation, screen reader access and independent scroll positions.
- Identify which costs come from input processing, UI construction, rendering or the window system.

**Non-Goals**

- No changes to wheel sensitivity, global inertia, zoom shortcuts, default backend, VSync, UI geometry or refresh limits.
- No persistent caches or changes to the settings schema. No assumption that a VM uses a particular GPU.

## Decisions

### Establish a matched baseline before optimizing

Extend the existing native benchmark and frame timing diagnostics. Use the same release options, isolated settings, fixture, input sequence, window geometry, scale, refresh configuration and renderer within each pair. Capture the commit, binary hash, OS and adapter from the run. On the Windows 10 VM record vCPU count and virtual graphics configuration. Check the actual backend using the run's GPU log. The KDE Wayland harness requires a separate Windows input and process measurement adapter.

| Workload | Stimulus | Verify |
| --- | --- | --- |
| Moving palette | Logic, Sets & Symbols in a narrow window, alternate inside the scroll range | Horizontal travel, visible tiles, unchanged equation |
| Moving dropdown | Keyboard Shortcuts category filter over All categories, constrained height | Option travel, stable parent offsets and committed selection |
| Blocked input | Fractions, both ends of each overflowing control, fitting Batch, Matrix and Save menus | No repeated wheel-only polling, correct first reversal |
| Recovery | Stop input with stationary pointer, dismiss popup, move to another control | Normal idle work, no leaked motion or lost fresh input |

Calibrate stroke length for each workload on the baseline so the moving interval stays away from the limits. Freeze the sequence for both builds. Start with 10 wheel steps/s for 30 seconds, five seconds of preparation and five seconds of recovery, with at least three valid repetitions per case. Include a 20 Hz stress case and separate precise touchpad checks. Verify received events, cumulative absolute travel, end positions and selections. Equal endpoints alone can hide a stationary list. Reject interrupted runs and flag dropped input as a failure.

For each pair, compute median process CPU as 100 times process CPU seconds divided by wall seconds. Report relative savings as 100 times (baseline minus candidate) divided by baseline, marking a zero baseline undefined. The 30% goal applies to each moving workload separately. Report misses and profile remaining costs. Do not average across machines, workloads or renderers.

Use process GPU engine counters where exposed. Label device-wide samples separately and keep VM guest and host data distinct. Mark unavailable GPU data explicitly. Draw counts cannot establish GPU utilization. Compare UI passes, paints, texture uploads, CPU rasterizations, p95 UI time, p95 wheel-to-next-paint and paint intervals where supported. The latter measures backend cadence. Physical display timing requires separate evidence. Physical display validation at 60, 120 and 144 Hz is deferred by request. Flag regressions beyond run-to-run variation.

### Phase 1. Reuse immutable data and bound tile work

In `app/palette/ribbon.rs`, category layout and the source list used by `app/palette/view.rs` both traverse the same catalog. Prepare ordered groups, tile positions, column extents, matrix tool bounds and atlas sources together. Keep one immutable entry per finite category with logical geometry as a dependency. Recalculate clipping and offset bounds for every viewport. Retain the existing two-set atlas policy and its scale, style, notation and texture limit checks. Caching individual scroll offsets as layouts would grow with every gesture.

Use the effective content clip rectangle to find intersecting columns, including partially visible tiles and a one-column margin on each side. Reserve full content width. Assign stable tile identities by category and catalog position before skipping any controls. Preserve pressed and focused targets, accessible names, drag cancellation and matrix controls. Keep a complete accessibility representation where required. Clipping only the pixels still leaves the work of constructing every button.

In `app/preferences/shortcuts`, reuse the ordered catalog and keep the most recent filtered rows. Key by normalized query, filter, language and binding revision. Update the revision on assignment, clearing, conflict resolution, reset and settings reload. Read current actions and previews from live state. Retain existing visible-row rendering, batching icon preview atlas requests in overlapping 16-row pages (`2 * 16` rows) so scrolling across row boundaries avoids rebuilding atlases every frame, and guard row and control tooltips behind pointer hover, open-tooltip state, or active AccessKit nodes so off-pointer rows do not schedule unnecessary tooltip wake-ups. A single result avoids unbounded storage of previous queries. Measure the cost of checking default bindings before caching that state.

### Phase 2. Limit cancellation to the owning control

Extract the existing palette boundary check into shared wheel handling. Record the completed pass, enabled state, popup or layer identity, viewport, axis, scale, bounds and last applied direction. Prefer the topmost valid target under the pointer. Revalidate focus, pass, layout, modal state and modifiers before using previous geometry. On uncertainty allow ordinary input handling.

Cancel only residual motion attributable to a blocked or dismissed owner before processing fresh input. Preserve direction reversals within a batch, gesture phases, native touchpad motion, scrollbar drag and Ctrl/Command zoom. Keep new input for another control intact. Suppressing only the current vertical delta can leave smoothing scheduled for later frames. Global cancellation can swallow unrelated gestures.

Apply this to shared selectors and protect the fixed Save popup. Check Settings, the shortcut table, canvas and source suggestions and the pin picker independently. Extend handling only to reproduced cases. Preserve intentional outer scrolling, manual suggestion positions, keyboard selection reveal and pinned-row drag auto-scroll.

### Phase 3. Select rendering changes from measurements

First compare UI time, scene changes, geometry generation, upload bytes and software raster time after phases 1 and 2. Eliminate redundant equation work and identical presentations. For wgpu, measure actual GPU cost before adding rendering complexity. Keep Glow on its existing eframe path.

The Linux no-VSync measurements showed repeated egui wheel smoothing samples well above the monitor refresh rate. Schedule only the immediate follow-up from the same scroll-only pass at the next display interval measured from its start. Never hold fresh input for that interval. Independent visual deadlines, native exposure and background work retain their existing schedule. If the display rate is unavailable or unreliable, keep immediate delivery. Invalidate cached monitor data on window movement, resize and scale changes. This applies to the native wgpu and software runners, with no fixed FPS setting.

If software rasterization still dominates, prototype redrawing the union of previous and current changed bounds on a known valid retained surface. Implemented as 64×64 dirty-tile tracking and opaque-tile compositing via the locally vendor-patched `hdrshot-egui-backend` (`vendor/hdrshot-egui-backend/`): each tile tracks whether a surviving opaque base covers every pixel with full alpha so wallpaper/clear restoration is skipped on opaque tiles while removed or translucent meshes still restore their background before blitting only changed tiles and presenting their enclosing damage rectangle. Fall back to a full redraw whenever the surface is not yet shown or has pending texture deltas, on resize, display-scale, clear-color, or background changes, on forced paints or OS exposure events, on unknown or stale `softbuffer` buffer age (`age == 0` or exceeding identical-frame history), or after a failed presentation. Compare captured pixels with a full redraw at the same animation time. Keep the simpler full redraw if the prototype lacks measurable benefit or parity.

## Risks / Trade-offs

- **Stale menu geometry** → Clear ownership on dismissal, focus loss and scale changes. Test rapid close and reopen with reversed wheel input.
- **Incorrect actions after skipping hidden tiles** → Test pointer down, motion, release, keyboard focus and accessibility across viewport boundaries.
- **Misleading VM counters** → Report process CPU and observable GPU counters independently and retain raw run metadata.
- **Overly broad damage tracking** → Compare full and partial redraws during resize, overlay transitions and concurrent background completion.

## Migration Plan

Land instrumentation first. Compare each phase against the original baseline and the preceding phase. Keep UI reuse, input handling and renderer changes independently reversible. Revert the affected phase on visual, input or resource regressions. No user migration is needed.
