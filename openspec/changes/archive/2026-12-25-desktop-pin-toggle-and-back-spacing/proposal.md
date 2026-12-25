# Proposal

## Why

Two small desktop interaction and layout inconsistencies degrade everyday polish: clicking the footer **Pinned Formulas** button while its picker is open does not dismiss the list (unlike clicking outside or toggling the standalone Save format button), and the **Back** button in **Settings** and **About** sits 4 logical pixels higher than in **Batch DOCX** with mismatched vertical margins (`8px` top/bottom and `16px` below Back vs `12px` across all sides in Batch DOCX). Fixing both aligns popup dismissal behavior and secondary-view framing across the desktop app.

## What Changes

- Clicking the enabled footer **Pinned Formulas** button while the pinned-formula picker is open dismisses the picker across all open modes (footer-opened, caret-anchored from Equation canvas or LaTeX source, full-collection replacement mode, and keyboard move mode), cleans up any temporary `\pin` command trigger, records `dismissed_frame`, and restores focus to the invoking editor without modifying the equation or saved slots.
- Standardize **CentralPanel** outer margins across all secondary tabs (**Batch DOCX**, **Settings**, and **About**) to `12px` (`theme::SPACE_LG`) on all four sides (top, bottom, left, right), while keeping the **Editor** tab (`tab == 0`) at its existing `8px` (`CONTENT_PADDING`) vertical margin.
- Standardize the vertical spacing below the shared **Back** button to `12px` (`theme::SPACE_LG`) across **Batch DOCX**, **Settings**, and **About** regardless of the container's `item_spacing.y`, so the Back button sits identically at `y = 12..42` and the first card/workspace starts at `y = 54` in all three secondary views.

## Capabilities

### New Capabilities

### Modified Capabilities

- `desktop-pinned-formulas`: Add toggle-to-dismiss behavior when clicking the footer pin button while the picker is already open, matching outside-click dismissal across all open picker modes.
- `desktop-ui-theme`: Require uniform `12px` top, bottom, left, and right outer margins and a uniform `12px` gap below the shared Back button across Batch DOCX, Settings, and About while preserving Editor panel spacing.

## Impact

- Affected crate: `apps/desktop/` (`eqntide-desktop`).
- Affected modules:
  - `apps/desktop/src/app/pins/view.rs` (toggle dismissal on footer pin button click)
  - `apps/desktop/src/app/shell/mod.rs` (`CentralPanel` vertical margin for secondary tabs)
  - `apps/desktop/src/ui/buttons.rs` (`back_button` bottom gap calculation independent of `item_spacing.y`)
  - `apps/desktop/src/app/batch/drop.rs` (remove redundant manual `SPACE_LG - SPACE_MD` compensation)
  - Desktop UI unit tests in `apps/desktop/src/app/pins/tests/` and `apps/desktop/src/app/tests/layout_theme_tests/`
- No public API, persistence format, or dependency changes.
