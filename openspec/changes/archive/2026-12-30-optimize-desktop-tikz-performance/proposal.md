# Proposal

## Why

Long TikZ figures, large completion dictionaries and high-DPI previews can compete with typing and navigation for UI time and memory. The editor added after v1.17.3 introduces new work on each edit, so a matched baseline is needed to distinguish that cost from preview and zoom behavior present since v1.17.0.

## What Changes

- Measure typing, completion, scrolling, pan, zoom, preview delivery, cancellation and idle recovery with repeatable desktop workloads. Compare release builds on the same renderer and hardware.
- Reuse unchanged source analysis, wrapped layout and completion results. Reduce copying during edits and undo while keeping Vietnamese input, caret placement, selection and keyboard behavior intact.
- Refresh vocabulary layers only as their inputs change. Keep file access and TeX package discovery from blocking interaction or accumulating obsolete work.
- Prepare preview pixels in the background, keep pan and zoom responsive with the existing texture and avoid redundant UI passes. Retain full-quality exports and accurate Office dimensions.
- Bound retained resources across repeated previews and tab switches. Preserve drafts, undo history for the active figure and the ability to save a matching preview.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-tikz-editor` gains requirements for responsive editing and completion, interruptible preview preparation, reuse during navigation, bounded idle and retained work, and reproducible performance comparisons.

## Impact

The implementation affects `apps/desktop/src/app/tikz/`, its tests and opt-in desktop performance diagnostics and benchmark workloads. It builds on the existing desktop renderer and idle policies. No changes are planned to the tab layout, shortcuts, compiler options, export formats, bridge protocol, add-ins or runtime dependencies.
