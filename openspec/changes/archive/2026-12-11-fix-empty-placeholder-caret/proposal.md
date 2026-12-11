# Proposal

## Why

On startup, the empty equation shows a dashed placeholder but its caret sits against the outside edge and extends above it. Standalone carets also use a separate font-height rule, making their vertical placement inconsistent with the side of a placeholder at the same insertion position.

## What Changes

- Recognize rendered empty placeholders consistently, including the empty root and empty structural slots, and keep their caret inside the visible box.
- Size and vertically position standalone math carets like the side of a hypothetical placeholder at the active insertion baseline and math style, including before and after tall structures.
- Replace the fixed normal-caret ascent/descent ratios and outside-accent height expansion with placeholder-derived geometry; retain interior accent clearance where needed.
- Use centered 76%-height carets in empty placeholders with a clearer left gap; derive non-empty accent/bar/brace base carets at 88% of shared rendered content height so their height stays uniform across characters and follows content growth or shrinkage.
- Cover startup, deletion to empty, imported empty equations, undo/redo, structural navigation, zoom, and display scale with regression and visual checks.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-canvas-editing`: Consistent placeholder-contained and standalone caret geometry based on the active insertion row and style.

## Impact

Desktop canvas geometry, placeholder classification, horizontal-coordinate helpers, and canvas interaction tests are affected. Existing renderer placeholder regions and measurement APIs provide the geometry reference. Equation content, exports, navigation semantics, and dependencies do not need to change.
