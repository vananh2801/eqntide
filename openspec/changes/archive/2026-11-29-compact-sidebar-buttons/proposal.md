# Proposal

## Why

At the default `1056x560` desktop window size, the `174px` left sidebar stretches its 14 category tiles to `72x42` DIP (`22x22` icons) and its three bottom navigation tabs to `34px` tall, making the sidebar tiles feel oversized compared to the `46x32` palette tiles and leaving almost no breathing room between the category grid and the navigation tabs.

## What Changes

- Narrow the editor left sidebar panel from `174px` to `146px` (`122px` inner width), freeing `28px` of horizontal space for the palette ribbon and Equation Canvas.
- Compact the 14 sidebar category tiles in the `2x7` grid from `72x42` DIP (`22x22` Tabler icons) to `58x34` DIP (`20x20` Tabler icons), keeping `6px` inter-tile spacing and adding natural vertical separation above the bottom navigation block.
- Standardize the three bottom sidebar navigation tabs (`Batch DOCX`, `Settings`, `About`) from `34px` to `30px` height (`BUTTON_HEIGHT`) to match the footer and standard action buttons, shrinking the bottom navigation panel height from `120px` to `108px`.
- Leave footer controls, palette tiles, and modal/settings/batch button tiers unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-palette-navigation`: Update sidebar category tile and Tabler icon dimensions from `72x42` (`22x22` icons) to `58x34` (`20x20` icons) inside the `146px`-wide sidebar.
- `desktop-ui-theme`: Unify sidebar navigation tab height (`Batch DOCX`, `Settings`, `About`) from the separate `34px` tier into the `30px` standard button height tier.

## Impact

- Affected source files: `desktop/src/theme.rs`, `desktop/src/app/shell.rs`.
- Affected test files: `desktop/src/app/tests/canvas_input_tests.rs`, `desktop/src/app/tests/layout_theme_tests.rs`.
- Affected OpenSpec specs: `openspec/specs/desktop-palette-navigation/spec.md`, `openspec/specs/desktop-ui-theme/spec.md`.
