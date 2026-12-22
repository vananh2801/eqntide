# Proposal

## Why

When launched standalone (outside an Office add-in session), the desktop app's primary footer button currently only exports raw MathML (`.mathml`), even though most standalone users want to save rendered equation images for slides, notes, or documents. The core `eqntide` engine already renders both high-DPI transparent PNGs (`render_preview`) and font-independent vector EMF files with embedded MTEF (`render_emf`), so surfacing PNG and EMF alongside MathML in a single split button makes standalone export immediately useful across Windows, macOS, and Linux without adding new dependencies.

## What Changes

- Replace the standalone footer **Save MathML** button with a primary split button (`Save PNG`, `Save EMF`, or `Save MathML` on the left; `chevron-down` toggle on the right) while leaving the Office session button (**Save & Return to Document**) unchanged.
- Add an upward-opening, right-aligned format dropdown popup anchored above the split button using the same visual language (corner radii, spacing, selectable row fills, and hover states) as the Pinned Formulas and LaTeX command-completion popups.
- Selecting `PNG`, `EMF`, or `MathML` in the dropdown updates the active standalone save format and closes the popup without immediately launching the OS save dialog; clicking the primary half, pressing `Ctrl+S`, or choosing **Save** in the unsaved-changes modal exports in the active format.
- Render standalone PNG exports with black glyphs on a transparent background via `eqntide::render_preview` and standalone EMF exports as vector outlines with embedded MTEF via `eqntide::render_emf`, applying the active `symbol_notation` and footer `font_pt`, appending the matching extension when omitted, and writing files atomically via `tempfile`.
- Persist the selected standalone save format (`save_format`: `png` default, `emf`, or `mathml`) in versioned desktop settings with per-field validation and safe fallback to `png`.
- Add localized English (`en`), Vietnamese (`vi`), and Russian (`ru`) labels, tooltips, and file-dialog filters for the new split button and formats.

## Capabilities

### New Capabilities
- `desktop-standalone-export`: Standalone footer split-button format selector (`PNG`, `EMF`, `MathML`), upward right-aligned popup menu behavior, and atomic image/MathML export pipeline using active symbol notation and font size.

### Modified Capabilities
- `desktop-ui-theme`: Update the editor footer minimum-size requirement and add split-button / upward format-menu styling expectations consistent with Pinned Formulas and command completion popups.
- `desktop-custom-shortcuts`: Update the Save button tooltip-only shortcut scenario so standalone mode covers `"Save PNG"`, `"Save EMF"`, and `"Save MathML"` labels without `"(Ctrl+S)"` on the button face.
- `desktop-settings-persistence`: Add persisted `save_format` (`png` | `emf` | `mathml`, default `png`) to settings scope, per-field sanitization, and immediate-save behavior.

## Impact

- **Desktop UI & session flow** (`apps/desktop/src/app/session.rs`, `apps/desktop/src/app/shell.rs`, `apps/desktop/src/app/mod.rs`, `apps/desktop/src/ui/widgets.rs`): Split primary button widget, popup menu state/rendering/dismissal, and async PNG/EMF/MathML export with atomic writes.
- **Settings persistence** (`apps/desktop/src/settings/mod.rs`, `apps/desktop/src/settings/schema.rs`): New `StandaloneSaveFormat` enum (`png` / `emf` / `mathml`) registered in `SETTINGS_SCHEMA`.
- **Localization** (`locales/{en,vi,ru}/desktop.json`): Localized standalone save button labels, tooltips, format menu entries, and OS save-dialog filters.
- **Tests**: Desktop UI layout, theme, shortcut, i18n, settings schema, and session/export tests referencing `"Save MathML"` or standalone save behavior.
- **Dependencies**: None added; reuses existing `eqntide::render_preview`, `eqntide::render_emf`, `eqntide::apply_symbol_notation`, `rfd`, `tempfile`, and bundled `chevron-down.svg`.
