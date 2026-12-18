# Proposal

## Why

Desktop users repeatedly type the same formulas and incomplete templates. Ten stable saved positions with rendered previews let users recall them visually or from the keyboard across sessions.

## What Changes

- Pin the selected canvas fragment or a validated source selection into ten persistent slots, labeled 1–9 and 0, with shared duplicate detection.
- Use one wide footer pin button and fixed Ctrl+D/Cmd+D. A selection is pinned; without a selection the picker opens. Only Trash/Delete request removal confirmation.
- Open keyboard pickers beside the invoking canvas/source caret and footer pickers above the pin button.
- Recall formulas through immediate \pin navigation or a following slot digit. Source recall substitutes the typed trigger verbatim, with cancellation cleanup and normal undo/error feedback.
- Preserve template placeholders in saved math and previews, focusing the first inserted empty slot on canvas recall.
- Move into gaps or swap occupied slots, with drag scrolling across the window. At capacity, offer a replacement-only picker that closes after a successful save.
- Use outline/filled pin artwork, a six-dot grip, adaptive image-accent tint and compact, sharp previews consistent with LaTeX suggestions.

## Capabilities

### New Capabilities

- desktop-pinned-formulas covers selection capture, template recall, stable slots, persistence, picker presentation and management.

### Modified Capabilities

- desktop-custom-shortcuts adds the fixed reserved pin action to the read-only system column and sizes both columns for eleven rows.
- desktop-latex-typing adds canvas pin navigation, immediate digit recall, source trigger substitution and paste routing.

## Impact

Changes are confined to desktop editor interaction, rendering, chrome, shortcut dispatch, local pin storage and bundled icons. The shared LaTeX grammar, conversion/document formats, CLI and Office integrations retain their existing behavior.
