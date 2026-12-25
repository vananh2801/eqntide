# Proposal

## Why

In the desktop application's level-fill numeric controls (`Font size` and `Zoom` in the main editor footer, plus `Overlay opacity` and `Canvas opacity` in Settings), the proportional soft-accent left fill visibly protrudes outside the button's `6px` rounded corners whenever the filled region is narrow (`< 12px`, including the default `12 pt` font size and `160%–180%` zoom) or nearly full (`> width - 6px`, such as `67–71 pt` or `390%` zoom). This occurs because `level_drag_value` paints a separate narrow `RectShape` whose corner radius is clamped by `epaint` to `min(width, height) / 2` (or dropped to an unrounded line segment below `2 * feathering`) on the left, and omits right-corner rounding until `fraction >= 0.999`.

## What Changes

- Render the level-fill overlay inside `ui::controls::level_drag_value` as a full-bounds `6px`-rounded rectangle matching the neutral track geometry, clipped strictly along its right edge at `rect.left() + fill_width` via `Painter::with_clip_rect` (while preserving the outer `ui.clip_rect()` on the left, top, and bottom edges so perimeter anti-aliasing matches the track).
- Remove the approximate `vertical_inset` and partial `CornerRadius` branching from `level_drag_value`, fixing corner alignment simultaneously across all four level-fill controls (`Font size`, `Zoom`, `Overlay opacity`, and `Canvas opacity`) at every fractional width from `0%` to `100%`.
- Update existing level-fill unit tests to measure visible clipped fill width and add regression coverage for narrow left-edge (`< 6px` and `6..12px`) and near-full right-edge (`> width - 6px`) values.

## Capabilities

### New Capabilities

- (none)

### Modified Capabilities

- `desktop-ui-theme`: Require proportional left fills in level-fill controls (`Font size`, `Zoom`, `Overlay opacity`, `Canvas opacity`) to remain flush with the `6px`-rounded track silhouette across all narrow, intermediate, and near-full values without protruding outside the control's rounded corners.

## Impact

- Affected code:
  - `apps/desktop/src/ui/controls.rs` (`level_drag_value`)
  - `apps/desktop/src/app/tests/layout_theme_tests/background_cases.rs`
  - `apps/desktop/src/app/tests/batch_settings_tests/background_cases.rs`
- Affected controls: main editor footer **Font size** and **Zoom**, Settings **Overlay opacity** and **Canvas opacity**.
- No public API, persisted settings schema, or dependency changes.
