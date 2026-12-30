# Proposal

## Why

Authors refining a TikZ diagram or adapting an existing one work in a plain multiline text box. They need to locate lines, change blocks and complete commands quickly while preserving the exact LaTeX that the local TeX engine will compile.

## What Changes

- Add right-aligned logical line numbers whose gutter auto-resizes to the exact digit count, current-line shading, hanging-indent word wrap (continuation rows visually indented one tab past the logical line's leading indentation), and Ayu Light/Dark syntax colors that respect the active desktop accent and canvas background.
- Make the recessed TikZ code, preview, and compiler-log wells square-cornered (`0px` radius) with flush edge-to-edge gutter geometry and balanced 4-side card padding.
- Support automatic indentation, block indentation, toggle comment (`Ctrl+T`) and uncomment (`Ctrl+U`) in the TikZ code pane.
- **BREAKING** While editing TikZ code, `Tab` and `Shift+Tab` exclusively indent and outdent. Preserve keyboard access to **Add CWL**, **Template**, and zone switching.
- Offer layered, MIT-clean completion for standard LaTeX/TikZ commands, environments, and option keys: static baseline + template/document definitions + bundled package/library sets activated by `\usepackage`/`\usetikzlibrary`/`\usepgfplotslibrary` + non-blocking background `kpsewhich` `.sty`/`.code.tex` scanning + optional user-imported TeXstudio `.cwl` files managed inline in the left pane when clicking **Add CWL** (header with left-aligned **Add** and right-aligned **Save** buttons, and a list of added `.cwl` files with per-file `trash.svg` delete buttons).
- Display command-only rows in the TikZ suggestion popup (no description column), preserve the popup across passive empty IME events, and follow the main LaTeX Source popup for selection, dismissal, insertion, undo, and empty argument navigation.
- Replace the separate **Edit tikz.tex** modal with inline `tikz.tex` editing in the left TikZ pane so template editing reuses highlighting, line numbers, hanging-indent wrap, auto-indent, comments (`Ctrl+T`/`Ctrl+U`), and completion alongside live Preview/error diagnostics. Keep **TikZ code** with **Add CWL** and **Template** on the right in code mode; when entering Template mode, replace the header with left-aligned **Reset** and right-aligned **Cancel** / **Save** (dimming **Reset** and **Save** when unchanged), route `Ctrl+S` while focused in the template editor to save and return to TikZ code (instead of exporting an image), and guard missing/commented `{{TIKZ_CODE}}` placeholders with a warning dialog.
- Keep the vocabulary independent of EqnTide equation aliases, validation, and conversions. Exclude point names and option values.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-tikz-editor` covers highlighted source, hanging-indent wrapping, square recessed wells, inline `tikz.tex` template editing (**Reset** left, **Cancel**/**Save** right, `Ctrl+S` save-and-return, and `{{TIKZ_CODE}}` warning dialog), editing operations, layered contextual completion, and user `.cwl` import in standalone and Office sessions.
- `desktop-keyboard-zone-navigation` splits the left TikZ pane into two numbered zones (`TikzHeader` for action buttons and `TikzCode` for the code/template editor or non-empty CWL list), reserves indentation keys for the focused code/template editor, and toggles inline Template mode with `Alt+T`.
- `desktop-custom-shortcuts` routes uncomment (`Ctrl+U`) before text deletion suppression in the focused TikZ code or inline template editor.

## Impact

Changes are local to the desktop TikZ pane, its theme and input handling, shared completion UI helpers, localization (`en`, `vi`, `ru`), and tests. User-imported `.cwl` files are stored atomically on demand in `<config_dir>/cwl/` (no GPL `.cwl` files are bundled in the repository), and installed TeX packages are probed asynchronously via `kpsewhich` when available. The main equation editor keeps its existing catalog and behavior. Template editing now lives inline in the left TikZ pane with **Reset** / **Cancel** / **Save**, `Ctrl+S` save-and-return, and `{{TIKZ_CODE}}` validation, while preview timing, TeX compilation, file formats, Office sessions, and bridge APIs remain unchanged.
