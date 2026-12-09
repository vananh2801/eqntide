# Proposal

## Why

The desktop editor footer can be simpler without dedicated Undo and Redo buttons. Keyboard shortcuts should continue to use the history of the focused editing surface, avoiding the footer buttons' current behavior of always operating on the structural editor.

## What Changes

- Remove Undo and Redo buttons from the editor footer in standalone and Office modes, together with spacing or separators used only by that button group.
- Preserve Ctrl+Z for Undo and Ctrl+Y / Ctrl+Shift+Z for Redo, routed by focus to Equation Canvas or LaTeX source using their existing histories.
- Preserve the read-only Undo and Redo shortcut entries in Settings and the existing synchronization between source and canvas.
- Update requirements and UI regression tests that currently expect clickable footer Undo and Redo controls.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-ui-theme`: Remove the footer Undo/Redo icon requirement and references to those controls in layout and disabled-state requirements.
- `desktop-latex-typing`: Remove obsolete button-click focus scenarios and explicitly preserve focus-based Undo/Redo behavior across both editing surfaces.
- `desktop-status-bar`: Remove the dirty-draft scenario's dependency on the removed footer buttons while retaining navigation access.

## Impact

- Desktop footer rendering and its private icon-button helper in `apps/desktop/src/app/shell.rs`.
- Desktop layout, focus, and draft-state regression tests, plus focused keyboard-history coverage.
- No change to the editor history engine, source parser, Office bridge, dependencies, or Settings shortcut definitions. A unified history across the two editing surfaces is outside this change.
