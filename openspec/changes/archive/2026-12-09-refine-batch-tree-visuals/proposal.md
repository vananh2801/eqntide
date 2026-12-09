# Proposal

## Why

The Batch DOCX queue combines row dividers, prominent tree connectors, and filled plus/minus controls, making deep hierarchies visually busy. Simplifying this chrome will give filenames more prominence while keeping parent/child relationships clear.

## What Changes

- Remove horizontal row dividers and retain subtle, neutral tree connectors.
- Replace filled plus/minus controls with transparent chevrons and a 24px interaction area, with hover and keyboard-focus feedback.
- Show 16px Tabler `folder` / `folder-open` icons according to expansion state and retain the simple `file` icon for documents.
- Align checkbox, icon, and filename columns for files and folders at the same depth, reserving an empty disclosure slot for files.
- Use `square`, `square-check`, and `square-minus` SVGs for the three selection states.
- Use a shared 24px icon grid with an 8px left inset and matching 24px square hover surfaces for chevrons, checkboxes, and folder/file icons.
- Add subtle neutral row hover feedback without changing selection behavior.
- Remove unused caret and square-framed chevron SVG alternatives.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-ui-theme`: Define quiet Batch tree chrome, disclosure controls, icon states, aligned columns, and row hover feedback.

## Impact

- Primarily `apps/desktop/src/app/batch_rows.rs`, with queue geometry in `batch_ui.rs` and existing UI/icon helpers as needed.
- Reuse bundled Tabler assets and the DPI-aware icon cache; no new icon download or dependency is expected.
- Update focused desktop UI coverage and inspect software-rendered captures.
- Queue discovery, tree ordering, tri-state selection, conversion, outputs, toolbar, footer, and status semantics are outside this visual change.
