# Proposal

## Why

Batch DOCX already shares the desktop theme but places input, configuration, actions, progress, and selection controls in disconnected sections. Reorganizing the view around the editor's toolbar, workspace, and footer pattern will give the queue more space and make selecting and converting documents predictable.

## What Changes

- Move file/folder additions to a compact top toolbar, keep the queue as the main workspace, and place batch configuration and conversion actions in a fixed footer.
- Group `Select all`, `Deselect all`, and `Clear all` in that exact left-to-right order at the right of the input card; rename `Clear list` to `Clear all` with the two input actions left-aligned.
- Use one folder tree for every queued document, grouping standalone inputs under Individual files. Remove the Folders/Files switch and flat-list presentation.
- Present compact row outcomes with accessible details, remove the selected-count labels and progress bar, retain equation totals in the left-aligned status bar across tab changes, and show a stopping state after cancellation is requested.
- Retain Ayu surfaces, theme/adaptive accent, Tabler icons, full-width alignment, and the existing output-folder actions. Keep the empty workspace blank below the input toolbar: omit presentation controls and omit drag-and-drop guidance.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-batch-conversion`: Restructure controls and actions, standardize the folder-tree queue, and define readable progress, row outcomes, and cancellation feedback.
- `desktop-ui-theme`: Align the Batch toolbar, queue, footer, and empty state with the desktop shell while retaining shared visual tokens and icon assignments.

## Impact

- Desktop batch rendering, row/selection state, run feedback, and shell footer composition in `apps/desktop/src/app/` and `apps/desktop/src/batch/`.
- Existing batch selection, layout, theme, output-action, and Office session tests.
- No new dependencies, conversion targets, output naming rules, or changes to core DOCX conversion algorithms. The existing isolated worker and cooperative cancellation remain in place.
