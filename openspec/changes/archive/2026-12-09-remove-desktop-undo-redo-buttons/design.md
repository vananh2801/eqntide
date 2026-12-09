# Design

## Context

See `proposal.md` for motivation. The footer currently calls structural editor Undo/Redo directly. Canvas keyboard handling is focus-gated; LaTeX source is a text editor with its own Undo/Redo state. Valid source updates replace the equation as an undoable structural transaction, while Canvas edits regenerate the source text.

## Goals / Non-Goals

**Goals:** Preserve the current ownership of keyboard history while removing the footer history group cleanly. Validate behavior through input events on both editing surfaces.

**Non-Goals:** Unifying histories, changing source parsing/debounce, changing text-edit grouping, or introducing global Undo/Redo dispatch.

## Decisions

### Remove only the footer history group and its unused helper

Delete the Undo/Redo controls and separator or spacing serving only that group in `shell.rs`. Remove `footer_icon_button` if it has no remaining callers. Keep Save aligned to the right and preserve output target, Font size, and Zoom controls. Merely hiding the controls would retain unused rendering paths, so remove the group instead. Unrelated shared icon assets do not need removal.

### Preserve existing focus-based keyboard ownership

Keep Canvas dispatch in `handle_canvas_keyboard` and source dispatch in `egui::TextEdit`. A global handler would bypass the source text history and change current behavior. Keep the fixed system shortcut entries and reserved shortcut conflict checks in Settings. Existing modal, busy, invalid-draft, and inline-command input handling remains in effect.

### Preserve synchronization and distinct histories

Source edits, including text Undo/Redo, continue through the existing parser and update the structural editor when valid. Canvas Undo/Redo continues to regenerate source. No migration or shared history layer is needed.

### Adapt tests to observable behavior

Remove assertions and simulated clicks that require footer history buttons, retaining coverage for the remaining controls and focus restoration. Add meaningful keyboard regressions for both surfaces and focus switching; verify the footer has no Undo/Redo controls in standalone and Office modes under both themes.

## Risks / Trade-offs

- Removing the group can leave an orphan divider or change Save alignment -> retain layout coverage at minimum window size for both session modes.
- Existing UI tests locate history icons -> update those expectations without dropping unrelated focus, numeric control, and draft-state coverage.
- Distinct histories can produce different Undo steps after switching focus -> preserve this accepted behavior and test dispatch ownership instead of promising a shared timeline.

## Migration Plan

No persisted settings or data migration is required. Ship the footer removal with updated regressions. Reverting the footer and its tests restores the previous buttons without changing saved equations or settings.
