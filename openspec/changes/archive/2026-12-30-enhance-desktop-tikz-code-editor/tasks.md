# Tasks

## 1. TikZ source analysis and vocabulary

- [x] 1.1 Add a private lexical scanner with checked character and byte ranges. Test multiline groups, incomplete commands, escaped percent signs, Vietnamese text and comment boundaries.
- [x] 1.2 Define an offline catalog of standard LaTeX, TikZ commands, environments and option keys. Document its sources and test that equation aliases, pin recall, point names and option values are absent.
- [x] 1.3 Resolve the active command, environment or key at the caret, recovering from unclosed `[` option lists before new statement commands and exposing empty option sites after `[` and `,`. Test exact-first ordering, case sensitivity, multiword keys, braced commas, values, unrelated optional arguments and math labels.
- [x] 1.4 Build the layered dynamic TikZ vocabulary (`vocab/`): extract user definitions from template/code, activate bundled package and library sets from `\usepackage`/`\usetikzlibrary`/`\usepgfplotslibrary`, probe installed `.sty`/`.code.tex` files asynchronously via `kpsewhich` with `mtime` caching, and add an MIT-clean `.cwl` parser plus an inline **Add CWL** manager in the left pane (left-aligned **Add** and right-aligned **Save** text-only header buttons above a list of imported `.cwl` files with `trash.svg` delete buttons importing atomically into `<config_dir>/cwl/`).

## 2. Highlighting and line layout

- [x] 2.1 Derive readable Ayu syntax roles from the active theme and accent. Test theme changes, contrast on the code background and stable distinctions between commands, numbers, keys and comments.
- [x] 2.2 Lay out highlighted text, right-aligned auto-sizing logical line numbers (from 1 digit upward), hanging-indent wrapped continuation rows (1 tab past line indent), current-line shading, and square-cornered (`0px`) recessed code/preview/error wells with balanced 4-side card padding. Test blank and clipped lines, hanging wrap hit-testing, long code, scrolling, resizing, selection, copy and unchanged source.
- [x] 2.3 Cache analysis and invalidate geometry or colors on relevant changes. Verify repeated idle frames reuse analysis and edits, zoom or theme changes refresh the correct rows.

## 3. Editing and keyboard ownership

- [x] 3.1 Implement two-space indentation, outdent and environment-aware Enter. Test nested environments, commented markers, existing tabs, reversed selections, line boundaries and single-step undo/redo.
- [x] 3.2 Handle `Ctrl+T` and `Ctrl+U` in focused editable TikZ code before deletion filtering. Test mixed blocks, blank lines, escaped percent signs, undo and unchanged behavior in Template, Settings and the main editor.
- [x] 3.3 Split the left TikZ pane into two `Alt` zones (`TikzHeader` for header action buttons and conditional `TikzCode` for the code/template editor or non-empty CWL list) and update TikZ zone tests. Verify `Tab`/`Shift+Tab` cycle strictly within `TikzHeader` or CWL trash rows, indent/outdent in focused code or inline template editors, and keep `Alt` + `Ctrl+Tab`/`Ctrl+Shift+Tab` zone switching working across all 5 zones.
- [x] 3.4 Provide `Alt+T` to toggle inline **TikZ code** / **Template** mode and update localized tooltips and **Add CWL** / **Reset** / **Cancel** / **Save** labels (`en`, `vi`, `ru`). Verify focus restoration, overlay suppression, modal priority and locale key parity.
- [x] 3.5 Move `tikz.tex` editing inline into the left TikZ pane (keeping **Add CWL** + **Template** in code mode, swapping header to left-aligned **Reset** and right-aligned **Cancel** / **Save** with disabled states when unchanged in template mode), route `Ctrl+S` while focused in the template editor to save and return to TikZ code (instead of exporting an image), and validate an active (uncommented) `{{TIKZ_CODE}}` placeholder with a localized warning dialog (`en`, `vi`, `ru`). Test missing, commented, `Esc`-dismissal, `Cancel`, `Ctrl+S` save-and-return, and valid placeholder cases.

## 4. Completion interactions

- [x] 4.1 Share popup rendering, positioning, scrolling and arrow handling with LaTeX Source while isolating TikZ state and rendering command-only suggestion rows (no description column). Test stable placement, five visible rows, reachability of all results and held-key pacing.
- [x] 4.2 Wire editing, Ctrl+Space, Esc, mouse selection and Enter. Verify no stray space, accidental newline, unwanted reopening on caret movement or acceptance on indentation, zone switch, Preview or Save.
- [x] 4.3 Replace only the active token, preserve existing arguments and option values, and navigate empty slots with Ctrl+Left/Right. Test mid-word replacements, no duplicate delimiters or equals signs, first-slot focus and one-step undo/redo.
- [x] 4.4 Reset transient state across focus and document changes, and ignore passive empty IME events (`Preedit("")`, `Commit("")`, zero-length `DeleteSurrounding`) while suppressing active preedit composition. Verify IME input, modal dismissal, switching figures and isolated undo histories. Run existing main-source and canvas completion tests.

## 5. Integration checks

- [x] 5.1 Exercise standalone export and Office Insert/Edit with valid and incomplete diagrams. Verify source fidelity, unchanged automatic Edit preview, no compilation on typing, explicit Preview and correct Save routing.
- [x] 5.2 Check minimum-window layout, long lines and popup bounds across Light, Dark and adaptive Image modes at standard and fractional scaling on both desktop renderers.
- [x] 5.3 Run `openspec validate enhance-desktop-tikz-code-editor --strict` and all repository precommit checks. Verify formatting, workspace Clippy, tests and rustdoc pass without warnings.
