# Proposal

## Why

Users report elevated CPU and GPU load while scrolling the palette and dropdown menus on Linux and a Windows 10 VM. Earlier Linux tests showed much lower CPU use at the palette edges than during movement, and left dropdown costs and GPU utilization unmeasured.

## What Changes

- Reuse palette layout and shortcut filter results while scrolling. Limit per-frame tile work to the visible area while preserving navigation and accessible actions.
- Stop unnecessary wheel processing in dropdowns at their limits. Check Settings, the shortcuts list, LaTeX suggestions and the pinned formula picker for the same behavior.
- Measure frame construction and rendering separately. Evaluate partial redraws where measurements show that full-frame work is expensive and pixel correctness can be guaranteed.
- Target a 30% relative reduction in CPU use during active scrolling for each primary workload. Compare GPU activity separately where observable. Preserve distance, responsiveness, visual quality and existing refresh behavior.

## Capabilities

### New Capabilities

### Modified Capabilities

- `desktop-palette-navigation` gains bounded per-pass work during movement and stable interaction as columns enter the viewport.
- `desktop-custom-shortcuts` gains reuse of unchanged filter results with immediate updates on relevant edits.
- `desktop-ui-theme` gains wheel isolation, prompt reversal and bounded work at dropdown boundaries.
- `desktop-software-renderer` gains cross-renderer scroll verification and safe reuse of unchanged content during movement.

## Impact

The change covers EqnTide Desktop's Rust UI, input handling, native rendering paths, tests and benchmark scripts. It requires matched release comparisons on Linux and a Windows 10 VM. It leaves public APIs, settings formats, add-ins and default renderer selection intact. No new external dependencies are added; the existing `hdrshot-egui-backend 0.2.0` dependency is locally vendor-patched via `[patch.crates-io]` (`vendor/hdrshot-egui-backend/`) to support selective software tile compositing.
