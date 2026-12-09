# Proposal

## Why

Desktop navigation icons look soft at small sizes, and both UI icons and mathematical palette artwork are displayed from fixed-resolution PNGs despite having SVG sources. Rendering those sources at the current physical size can improve DPI fidelity while keeping steady-state rendering inexpensive through bounded texture caches.

## What Changes

- Embed SVG sources for all internal desktop UI icons, all catalog palette icons, and the About logo; rasterize at the physical dimensions required by the current display scale.
- Cache monochrome UI textures independently of tint and build palette atlases lazily by category, retaining a bounded working set instead of rasterizing all 524 catalog icons at startup.
- Preserve icon assignments, logical sizes, sidebar stroke adjustments, palette typography, theme colors, accessibility, and navigation behavior.
- Replace desktop PNG/committed palette-atlas synchronization with deterministic SVG/catalog metadata checks; retain PNG/ICO exports required by native window icons, installers, and Office/WPS Ribbon consumers.
- Verify visual quality, cache reuse, backend parity, CPU latency, texture memory, and draw batching before accepting the migration.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-ui-theme`: DPI-aware SVG rendering and bounded reusable icon textures for internal UI icons and the About logo.
- `desktop-palette-navigation`: Runtime SVG-derived category atlases and deterministic catalog-to-SVG synchronization without a required committed PNG atlas.

## Impact

- Desktop dependency/lockfile changes for a minimal SVG rasterizer; dependency policy must pass without relaxing `deny.toml`.
- `apps/desktop/src/ui/icons.rs`, `app/palette_ui.rs`, `app/palette_ribbon.rs`, `app/about_ui.rs`, palette metadata, and relevant App state/tests.
- Asset generation/checking in `scripts/assets/`, `tests/python/test_icons.py`, and affected asset documentation or build references.
- No public conversion API changes, version bump, icon redesign, or change to equation rendering, Office/WPS Ribbon behavior, native icon exports, or packaging format.
