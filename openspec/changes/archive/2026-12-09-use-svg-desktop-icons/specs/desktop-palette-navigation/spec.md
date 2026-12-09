# Spec Delta

## MODIFIED Requirements

### Requirement: Deterministic synchronization between palette catalog and generated SVG icons
Every `ENTRIES` item defined in `crates/eqntide/src/catalog/lookup.rs` SHALL have a corresponding generated `40x26` SVG asset and deterministic embedded source mapping, verified by automated icon checks without requiring a committed PNG sprite atlas or fixed-resolution UV manifest.

#### Scenario: Icon verification detects missing or stale palette SVGs or atlas data
- **WHEN** the icon verification test or script runs after catalog or SVG changes
- **THEN** it verifies a 1-to-1 match between all catalog `ENTRIES` IDs/sources, committed `assets/icons/sources/palette/*.svg` files, and the desktop's embedded SVG source mapping
- **AND** the asset check verifies SVG frame dimensions, allowed stroke widths, path-based lettering, and recorded SVG checksums
- **AND** ordinary desktop compilation requires neither an installed SVG conversion executable nor a committed PNG palette atlas

### Requirement: Deduplicated canonical over-accent palette entries
The desktop `Accents & Bars` palette SHALL present one canonical button per over-accent construct—retaining `\widehat{#?}`, `\widetilde{#?}`, `\overrightarrow{#?}`, and `\wideparen{#?}` while removing duplicate `hat` (`\hat{#?}`) and `tilde` (`\tilde{#?}`) entries—while keeping `\hat`, `\tilde`, and `\vec` available in canvas command completion and LaTeX parsing.

#### Scenario: Accents & Bars omits duplicate short hat and tilde tiles
- **WHEN** the user selects the `Accents & Bars` category
- **THEN** the palette displays `\widehat{#?}`, `\widetilde{#?}`, `\overrightarrow{#?}`, and `\wideparen{#?}` without separate `\hat{#?}` or `\tilde{#?}` tiles, and the SVG/source-mapping check verifies 1-to-1 sync with the updated catalog

#### Scenario: Command completion retains short accent aliases
- **WHEN** the user types `\hat`, `\tilde`, or `\vec` in Equation Canvas command mode
- **THEN** command suggestions still offer them and pressing `Enter` inserts the corresponding accent structure

## ADDED Requirements

### Requirement: DPI-aware palette artwork with bounded on-demand rendering
The palette SHALL derive icon pixels from bundled SVGs at the effective display scale, prepare artwork on demand by category, and reuse a bounded working set of category atlases. It SHALL preserve existing typography, theme tinting, icon frames, tile geometry, catalog actions, and horizontal navigation on hardware and software rendering backends.

#### Scenario: Startup prepares only the requested category
- **WHEN** the editor first displays a palette category
- **THEN** artwork for that category is prepared without rasterizing all catalog categories
- **AND** icons remain centered inside their existing `40x26` logical frames on `46x32` tiles

#### Scenario: Fractional-scale palette and shortcut previews avoid resampling
- **WHEN** palette tiles or visible shortcut previews render at a fractional display scale
- **THEN** each image is painted at its rasterized physical dimensions within its unchanged logical layout slot
- **AND** rounding the destination origin does not shrink or stretch the cached image by one pixel

#### Scenario: Warm interaction reuses palette artwork
- **WHEN** the user hovers, scrolls, changes theme, or revisits a still-cached category at the same display scale
- **THEN** no SVG rasterization or replacement atlas pixel upload is caused solely by that interaction
- **AND** color changes reuse the existing monochrome atlas

#### Scenario: Scale transitions preserve palette content and release old resources
- **WHEN** the palette moves between 100%, 125%, 150%, 200%, and 300% display scales
- **THEN** its artwork is regenerated from SVG at the new physical dimensions while category selection, scroll behavior, tooltip text, and insertion actions remain correct
- **AND** obsolete scale resources are released and repeated category cycling stays within the documented cache bound

#### Scenario: Atlas size limits preserve all category artwork
- **WHEN** a category's physical atlas would exceed the active renderer's texture-size limit
- **THEN** its artwork is divided into supported atlas pages without missing, clipped, or substituted catalog icons
