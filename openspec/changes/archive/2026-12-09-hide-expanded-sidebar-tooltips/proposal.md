# Proposal

## Why

Expanded sidebar category buttons already display their names beside their icons, so repeating those names in hover tooltips adds visual noise. Tooltips remain useful when the sidebar is collapsed and only icons are visible.

## What Changes

- Suppress category-name hover tooltips while sidebar labels are visible.
- Retain category-name hover tooltips when the sidebar is collapsed.
- Preserve accessible category names in both sidebar modes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-palette-navigation`: Make sidebar category hover tooltips conditional on collapsed mode while preserving accessible names in both modes.

## Impact

- Sidebar rendering in `apps/desktop/src/app/shell.rs`.
- Desktop sidebar interaction and accessibility regression coverage.
- No new dependencies or public API changes. Palette tile tooltips, sidebar toggle tooltips, category selection, layout, and settings persistence remain outside this change.
