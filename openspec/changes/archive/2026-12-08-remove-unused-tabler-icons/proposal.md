# Proposal

## Why

Five Tabler icons remain generated and embedded although the desktop UI no longer renders them. Removing these assets and stale registrations reduces maintenance and reconciles an outdated empty-state icon requirement with current behavior.

## What Changes

- Remove `square-root-2`, `underline`, `omega`, `dots`, and `file-upload` from Tabler SVG sources, generated desktop PNGs, generator lists, embedded lookup, and manifest.
- Remove unused secondary sidebar icon assignments while preserving the currently displayed first icon.
- Update the desktop theme requirement to describe the current controls-only Batch DOCX empty state.
- Keep all 524 palette SVGs, palette atlas, brand assets, and Office/WPS ribbon assets.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-ui-theme`: Remove the obsolete `file-upload` empty-drop-zone assignment and specify the existing controls-only empty state.

## Impact

Affected areas: `assets/icons/sources/tabler/`, `assets/icons/generated/desktop/`, `scripts/assets/render_icons.py`, `apps/desktop/src/ui/icons.rs`, sidebar assignments in `apps/desktop/src/palette.rs`, and associated checks. No public API, dependency, equation catalog, or visible UI change is intended.
