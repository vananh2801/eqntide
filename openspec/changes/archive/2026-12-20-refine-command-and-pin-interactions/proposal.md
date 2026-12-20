# Proposal

## Why

Empty pinned rows leave an unhighlighted action-sized gap, and canvas command suggestions hide valid matches through result truncation and alphabetic-only filtering. Held arrow keys also move too quickly through both menus, while saving a selected canvas fragment still lacks a direct drag-to-pin gesture.

## What Changes

- Extend Empty-row hover and selection backgrounds through the unused action area while preserving occupied-row actions and the number gutter.
- Expose all matching command suggestions in a bounded scrollable popup, recognize supported control symbols such as `\,`, and audit supported commands and aliases missing from completion.
- Share an application-controlled arrow navigation rhythm across command suggestions and pinned navigation: immediate initial step, first repeat after 350 ms, then one step every 100 ms, independent of operating-system repeat settings.
- Allow dragging an existing Equation Canvas selection onto the footer pin button to save a copy. Show Batch DOCX-style guidance from drag start and a ready state over the button; reuse duplicate detection, first-empty-slot allocation and full-collection replacement.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-latex-typing`: Complete, reachable command suggestions, control-symbol support and controlled held-arrow navigation.
- `desktop-pinned-formulas`: Empty-row highlight geometry, controlled held-arrow navigation and canvas-selection drag-to-pin behavior.

## Impact

- Desktop command filtering and prefix recognition in `apps/desktop/src/commands.rs`, popup and key dispatch in `app/keyboard/`, and source-origin pin navigation.
- Canonical completion inventory in `crates/eqntide/src/catalog/lookup.rs`, audited against existing parser support without adding new LaTeX syntax.
- Pinned row geometry, footer button feedback, shared save operations and transient state in `apps/desktop/src/app/pins/`.
- Canvas pointer arbitration in `apps/desktop/src/app/canvas/painting.rs`, with targeted headless input/geometry regressions and visual checks.
- No new dependency, storage schema, bridge API or release change is expected. Other sections of `todo.txt` are outside this change.
