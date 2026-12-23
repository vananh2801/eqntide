# Proposal

## Why

Batch DOCX, Settings and Matrix use default combo arrows while standalone Save uses a fixed chevron. The different spacing makes the controls look unrelated, and the arrow still points down when a list opens above the footer.

## What Changes

- Use the supplied Tabler carets to point toward each open list. Closed controls point down.
- Match Save's icon alignment, control height, label padding and popup spacing while retaining existing widths and colors.
- Keep Target, Size, shortcut category and matrix fence clickable across the entire field. Preserve the two separate Save actions and the upward format list.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-ui-theme` — Standardize dropdown geometry and state feedback, including the standalone Save format indicator.

## Impact

The change affects desktop UI helpers, icon registration, the five controls and their rendering and interaction tests. It leaves Office Save, folder disclosure icons, settings storage, conversion and export logic unchanged. No new dependencies are needed.
