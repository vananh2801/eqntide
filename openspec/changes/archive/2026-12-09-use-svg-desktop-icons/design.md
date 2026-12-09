# Design

## Context

See `proposal.md` for motivation. `ui/icons.rs` lazily uploads 48px PNGs keyed only by icon name; callers display them at 16 or 20 DIP. The offline renderer changes sidebar category strokes to 2.45 and the viewBox to `0.5 0.5 23 23`, so embedding raw Tabler SVGs without this treatment would change their appearance.

`app/palette_ui.rs` decodes one 2016x1232 atlas for all 524 palette entries and draws UV regions at 40x26 DIP. This is 9.47 MiB of RGBA pixels per retained copy, irrespective of compressed file size. Individual palette SVGs already contain outlined lettering and no external image/font references. The About logo currently uploads a 512px PNG for an 80-DIP image. The software renderer consumes egui primitives and texture deltas, so it can share rasterized SVG output with wgpu and glow.

The existing `desktop-palette-navigation` spec explicitly requires a committed PNG atlas. Its delta replaces that contract with SVG/source-map synchronization; existing artwork and navigation requirements remain applicable.

## Goals / Non-Goals

**Goals:**
- Resolve icon pixels at the display's effective `pixels_per_point`, with bounded resources and reusable warm frames.
- Keep a common rasterization path for hardware and software backends and retain atlas batching for palette tiles.
- Make cold cost, retained pixel bytes, cache misses, and upload behavior measurable.

**Non-Goals:**
- Direct GPU path rendering, a new equation renderer, animated SVGs, arbitrary user-supplied SVGs, font discovery, or networking.
- Redesigning DOCX artwork or changing icon sizes, button padding, status-bar geometry, or existing native/Ribbon exports.

## Decisions

### 1. A shared CPU SVG rasterizer with application-owned caches

Use `resvg` directly behind an internal UI rasterization module with default features disabled; only bundled path/shape/gradient content is needed. Keep normal Rust builds independent of external conversion executables. Check the resolved dependency tree and `cargo deny` before retaining the dependency.

Prefer a single application-owned cache over adding `egui_extras` loaders alongside a separate palette atlas cache: direct control avoids redundant image-loader copies and makes cache lifetime and atlas composition explicit. SVG parsing and rasterization occur on cache misses, not during each paint. Native window icons and Office exports still use their existing raster formats.

Convert the rasterizer's premultiplied RGBA output using the matching egui image constructor; do not multiply alpha twice. Reuse the same resulting textures across all existing renderer backends.

### 2. Physical-size keys, monochrome masks, and preserved artwork

Calculate positive integer pixel dimensions by rounding logical dimensions multiplied by effective `pixels_per_point`; never key by an unrounded float or Equation Canvas zoom. Include asset identity and artwork variant in UI cache keys. Keep the logical allocation separate from physical painting using `SvgImage`. Round only the painted origin and derive painted extents from the cached raster dimensions. Rounding both ends of a nominal logical rectangle can otherwise turn a 33-pixel raster into a 32-pixel destination at 125%, resampling it again. Use the same wrapper for UI buttons, palette tiles, shortcut previews, and the About logo; preserve explicit accessible button names and selection state.

Normalize Tabler `currentColor` to white for tintable masks and preserve the current sidebar stroke/viewBox treatment as an explicit artwork variant. Palette SVGs preserve authored opacity and path lettering; the brand logo preserves its full colors. Apply theme/selected/disabled colors only at paint time. Tint is not a raster cache key.

Keep UI textures only for the current display scale, with a finite set of authored sizes/variants. Keep a single current-size About logo texture. Discard superseded scale resources after a safe frame transition. Do not retain extra staging pixel buffers after upload; count any backend-owned CPU copies separately in measurements.

### 3. Lazy category atlases with a two-category working set

Replace the monolithic palette atlas with atlases for the active category, built from its ordered canonical sources. Cache at most two categories (current plus most recently used) at the current display scale; evict the least recently used inactive category. A DPI change invalidates old category atlases rather than retaining a cache per monitor/DPI. Retain parsed palette trees only with their category cache entry, if parsing reuse proves useful.

Build each missing category atlas synchronously on its first use, measuring cold latency explicitly. This keeps the initial implementation small and avoids introducing loading placeholders or stale-category frames. Startup builds only the initial category. Optimize this bounded build if the performance acceptance targets below are missed; do not conceal a regression by pre-rendering all categories or restoring fixed PNG input.

Pack physical-size cells with transparent padding, compute UVs from actual pixel bounds, and respect the active maximum texture side. Split oversized categories into deterministic pages. Render palette tile quads from those pages so the common category path retains a shared texture instead of one texture switch per icon. Retain the existing tile layout, clipping, overflow fades, drag/wheel handling, tooltips, and insertion lookup. The virtualized Settings shortcut list uses the same two-set cache for only its visible row sources at its existing 44x28.6-DIP size, so cross-category rows remain visible without rendering the whole catalog.

Alternatives considered: independent SVG textures simplify loading but can increase texture switches across palette tiles; a full runtime atlas preserves batching but needlessly rasterizes all 524 entries and scales whole-catalog memory with DPI. Category atlases balance cold work, memory, and batching.

### 4. Deterministic SVG asset data replaces desktop PNG artifacts

Adapt `generate_palette_icons.py` to emit the existing standalone SVG artwork plus a deterministic catalog source/asset/checksum mapping and a Rust embedding table in a standard module. Verification checks complete catalog coverage, uniqueness, geometry, path lettering, and stale source data. Rust builds consume committed sources/mappings without running Python or a system SVG renderer.

Offline SVG generation may still rasterize temporary sheets to preserve the generator's existing optical centering; remove the committed fixed-resolution atlas and UV manifest only after all consumers migrate. Keep generated writes atomic using sibling temporary files where applicable.

Update `render_icons.py` to stop producing unused desktop PNGs while retaining original Tabler sources, the four Office Ribbon PNG exports and their checksums, mirrors, and license checks. Preserve `export_brand_icons.py` and native icon exports. Remove obsolete desktop/atlas assets and assumptions from tests/docs after checking every consumer, including packaging and CI references.

### 5. Verification and performance acceptance

Before implementation, capture a release-build baseline on the same machine/backend used for comparison. Record hardware, OS, display scale, build options, and baseline revision. Exercise startup, first and repeated visits to all categories, scrolling/hover, About, theme changes, and repeated monitor-scale transitions.

Compare 100%, 125%, 150%, 200%, and 300% scales in Light/Dark mode; cover wgpu, glow, and software where available. Inspect status DOCX/settings/info icons, sidebar weights, small palette glyphs/placeholders, arrows/integrals, typography, logo gradients, and clipping at 1058x570. Report unavailable OS/backend combinations rather than claiming they passed.

Deterministic gates:
- Warm interactions cause zero SVG rasterizations and zero icon texture pixel uploads solely due to hover, tint, scrolling, or unchanged frames.
- Palette resource count stays at two categories at the current scale after frame cleanup; repeated category/DPI loops do not retain old variants.
- All bundled artwork rasterizes successfully; runtime palette pages fit texture limits; typical palette rendering retains atlas batching.

Proposed engineering targets, not measured guarantees: cold category preparation below 50ms p95 on the reference machine; warmed interaction CPU/frame time within 10% of baseline, allowing a 1ms absolute noise floor. Measure cold preparation separately from warmed frame cost. If a target is missed, profile parsing/rasterization/packing/upload independently and optimize before marking the performance task complete; document results and any residual limitation explicitly.

Report process RSS, cache-accounted RGBA bytes, GPU texture bytes when measurable, texture/page counts, draw calls, startup time, cold category p50/p95, and warm frame p50/p95. Compressed SVG/PNG byte sizes are not runtime memory measurements. Report executable size and clean/incremental build impact separately. Avoid brittle wall-clock unit-test assertions; use counters/resource tests for deterministic guarantees and a reproducible performance exercise for timing.

## Risks / Trade-offs

- Cold SVG work costs more than consuming ready pixels -> bound the initial work to one category and profile misses before accepting the change.
- Fractional-pixel strokes and detailed 16px artwork can still look soft -> rasterize at physical size, align placement, and inspect screenshots; SVG is not a promise of perfectly sharp subpixel geometry.
- More dependencies/build size -> minimal rasterizer features and unchanged dependency-policy gates; no system font scanning.
- Cache eviction causes cold revisits -> two-category bound deliberately trades occasional rebuilds for predictable retained memory.
- Runtime atlases have backend texture limits and padding artifacts -> page splitting and checks at high DPI and constrained texture limits.
- Raw SVG differs from generated PNG treatment -> preserve sidebar normalization, tint masks, alpha, optical centering, and logo colors explicitly.

## Migration Plan

1. Capture the current release baseline, introduce and audit the minimal rasterization dependency, then migrate UI icons and logo.
2. Introduce deterministic SVG embedding metadata and category atlases; adapt existing rendering/resource assertions.
3. Remove desktop-only PNG/atlas artifacts after the application and validation tools no longer consume them; keep native/Ribbon exports.
4. Complete visual/backend/performance verification and repository checks. No settings/data migration or release version bump is required.
5. If a material regression cannot be resolved, revert the migration and restore its committed desktop PNG artifacts together; do not leave a second runtime icon pipeline enabled permanently.
