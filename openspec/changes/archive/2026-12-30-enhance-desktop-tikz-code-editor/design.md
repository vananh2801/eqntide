# Design

## Context

The TikZ view in `apps/desktop/src/app/tikz/view.rs` edits the source directly with a multiline egui text box in a vertical scroll area. The source also feeds preview matching, compilation, export and Office round trips. The existing LaTeX Source popup in `app/canvas/source_completion.rs` combines reusable UI with equation-specific tokens, snippet expansion and validation. The main editor's keyboard filter currently removes `Ctrl+U` before text editing, and the TikZ zone cycles between the input and Template on Tab.

## Goals / Non-Goals

Keep one editable code string and an isolated inline template draft (separate egui widget and scroll IDs so cursor, scroll, and undo histories never collide). Share presentation and keyboard behavior with LaTeX Source while rendering command-only suggestion rows in TikZ. Keep lexical analysis and accepted text independent of the equation parser, while adapting completion suggestions live to the active template (including edits in the inline template editor), loaded TeX packages/libraries, local TeX installations, and user-imported `.cwl` files under an MIT-clean license boundary. Guard template **Save**, focused `Ctrl+S`, and **Preview** against missing or commented `{{TIKZ_CODE}}` placeholders with a warning dialog while leaving existing compilation policy, Office payloads and main editor vocabulary intact.

This change excludes automatic preview, a full TeX parser, bundling GPL-licensed TeXstudio `.cwl` files in the repository, point discovery, value completion, package installation, and changes to the main tab's Tab behavior.

## Decisions

### Preserve the existing multiline text control

Use a custom text layouter and derive gutter positions, current-line bounds and popup placement from the same measured rows and scroll offset. A second scrolling text view would drift when wrapped lines change height. Reserve the gutter outside the editable text, size it automatically to the exact digit count of the highest logical line (`1` digit for 1–9, growing/shrinking at `10`, `100`, `1000`, ... with `request_discard` on digit-count transitions), right-align all numbers, and paint only visible numbers. Number empty lines, including the final empty line. Draw the current-line tint below selection and glyphs.

Give the recessed TikZ code, preview, and compiler-log wells square corners (`CornerRadius::ZERO`) with balanced `SPACE_LG` (12px) spacing on all four sides inside their cards, removing vertical frame margins so the gutter fills the full height of the code well edge-to-edge. For wrapped logical lines, re-lay out continuation rows at `wrap_width - indent_x` and shift `PlacedRow.pos.x` (pixel-rounded) by the line's leading whitespace width plus one tab (two spaces), clamped safely on narrow viewports so hanging indentation never alters source text, selection, caret positioning, or pointer hit-testing.

Use the [Zed Ayu palette](https://github.com/zed-industries/zed/blob/main/assets/themes/ayu/ayu.json) as a reference with existing desktop theme tokens. Map commands to amber, environment keywords to orange, keys to blue, numbers to violet and comments to muted ink. Adapt brightness to Light, Dark and translucent Image surfaces. Apply the active accent to line emphasis, selection and the popup. Blend it into commands and keywords only where contrast and distinction survive. Changing the theme invalidates color layout without modifying text or undo.

### Share a tolerant scanner between highlighting and suggestions

Keep private TikZ editor modules under `apps/desktop/src/app/tikz/`. A left-to-right scan emits ranges for control words, environments, comments, numbers and keys with enough context to identify the token under the caret. Count escaped backslashes for `%` and stop comments at logical line breaks. Track balanced groups and recognized TikZ option contexts across lines, including `circuitikz`, `tikzcd`, `forest`, `\ctikzset`, `\tikzcdset`, `\forestset`, and `\tkzTab*`. Recover from an unclosed `[` option list when a new top-level TikZ statement command begins so later lines retain suggestions, and emit empty option sites immediately after `[` and `,` even when followed by horizontal whitespace. Split keys on top-level commas and stop suggesting keys after a top-level equals sign. Preserve spaces in keys such as `line width`. Treat incomplete or ambiguous text conservatively. Allow arbitrary user macros without validation.

Convert between source byte ranges and egui character offsets at checked boundaries. Cache scan results by source revision and recompute geometry on wrap width, font or scale changes. Avoid reparsing or copying the whole document each idle frame. A full TeX engine would require valid input and introduce latency during editing.

### Layer completion data and separate it from popup mechanics

Keep completion vocabulary modular under `apps/desktop/src/app/tikz/vocab/` with four MIT-clean sources merged on top of the static baseline:
1. **Layer 1 (`extract.rs`)**: Comment-aware extraction of user-defined macros, environments, and `\tikzset`/`\pgfplotsset`/`\tikzstyle` keys directly from the active template and code pane.
2. **Layer 2 (`packages.rs`)**: Curated offline bundles activated dynamically by `\usepackage`, `\RequirePackage`, `\usetikzlibrary`, and `\usepgfplotslibrary` (covering `pgfplots`, `circuitikz`, `tkz-euclide`, `tkz-tab`, `tikz-cd`, `chemfig`, `xcolor`, `amsmath`/`amssymb`/`mathtools`, `siunitx`, `physics`, `forest`, and common TikZ/PGFplots libraries) so wrapper `.sty` files and `xkeyval`/dynamic keys work immediately.
3. **Layer 3 (`tex_probe.rs`)**: Non-blocking background `kpsewhich` lookup and bounded `.sty`/`.code.tex` (plus safe sibling `\input`) scanning with `mtime`-aware caching and automatic disablement when `kpsewhich` is missing.
4. **User `.cwl` support (`cwl.rs`, `cwl_view.rs`)**: A clean-room parser for TeXstudio `.cwl` syntax (`#keyvals:`, commands with mandatory `{}` slot counts, `\begin{...}` environments, skipping `#S` hidden and internal entries) paired with an inline `.cwl` manager opened from the **Add CWL** header button. Clicking **Add CWL** swaps the left code pane to a header with text-only left-aligned **Add** (triggering atomic `.cwl` import into `<config_dir>/cwl/`) and right-aligned **Save** (plus `Esc`) to return to TikZ code, above a scrollable list of imported `.cwl` filenames (each with a `trash.svg` delete button that removes the file strictly within `<config_dir>/cwl/` and immediately drops its suggestions). TeXstudio's `.cwl` corpus is GPL-3.0, so no `.cwl` files are bundled in EqnTide's MIT repository.

Reusing `eqntide::catalog::COMMANDS` would leak equation-specific syntax and substitutions. Instead, use the dedicated TikZ vocabulary even inside math labels. Match case-sensitive prefixes, prioritize exact matches and keep every match reachable. For value-taking keys insert a single `=` when absent. Preserve any existing value.

Share the row renderer, placement logic, paced arrow navigation and scroll behavior from `app/completion/` while rendering command-only rows (no description column) in TikZ. Isolate TikZ state per document. Open on actual text edits (gated by layout revision so no-op `DeleteSurrounding { 0, 0 }` events cannot dismiss the popup) or explicit `Ctrl+Space`, lock the popup side and horizontal anchor per token, and show up to five rows. Ignore passive empty IME events (`Preedit("")`, `Commit("")`, zero-length `DeleteSurrounding`) while suppressing completion during active non-empty `Preedit` composition. Prevent dismissal from reopening on caret movement alone. Clear stale state on focus loss, modal entry and session switches.

### Route local editing before generic input

When the code input is enabled and focused, respect modal and overlay ownership first. Dispatch Preview and Save independently of popup acceptance. Consume `Ctrl+U` locally before the global deletion filter. Keep the filter intact everywhere else. Apply `Ctrl+T` to toggle a block and `Ctrl+U` to strip a single leading comment layer. Keep blank lines unchanged. Track the active selection direction during edits.

Use two spaces per level. Enter inherits leading whitespace, increases it after an opening environment and aligns a matching closing environment with its opener. Preserve unrelated source, including pasted tabs. Outdent removes up to two leading spaces or one leading tab. While editing, Tab and Shift+Tab dismiss suggestions and perform indentation exclusively. Because focused code/template inputs consume Tab, split the left TikZ pane into two distinct `Alt` navigation zones across all three modes: `TikzHeader` (zone `1`, cycling **Add CWL**/**Template**, enabled **Reset**/**Cancel**/**Save**, or **Add**/**Save**) and conditional `TikzCode` (zone `2`, the code/template editor or non-empty CWL file list). Provide `Alt+T` to toggle inline Template mode from code and advertise it in the localized tooltip. Keep direct zone switching available via `Ctrl+Tab` and `Ctrl+Shift+Tab` in both directions.

Use Enter or a click for acceptance. Replace the entire active name or key, preserving adjacent arguments and delimiters. Fill a missing argument frame only when appropriate. For example, completing `\fr` can yield `\frac{}{}` with the caret in the numerator. Completing within `\frac{1}{2}` preserves both arguments. Follow LaTeX Source's Ctrl+Left/Right behavior for empty unescaped slots. Record before/after text and cursor as a single undoable edit. Rendering, navigation and cancellation never dirty the source.

### Edit `tikz.tex` inline and guard against missing `{{TIKZ_CODE}}`

Keep the code-mode header unchanged (`TikZ code` 13.5 px Nunito Medium title on the left, **Add CWL** and **Template** on the right). Clicking **Template** (or pressing `Alt+T`) switches the left pane into inline template editing: the header hides `TikZ code`, **Add CWL**, and **Template**, and shows left-aligned **Reset** alongside right-aligned **Cancel** and **Save** (**Reset** and **Save** dim/disable automatically when there is nothing to reset or save). Editing `template_draft` reuses the highlighted, numbered, wrapping editor with separate persistent widget (`tikz-template-input`) and scroll (`tikz-template-scroll`) IDs so undo, cursor, and scroll state stay isolated from `tikz-code-input`. Because the template editor is inline rather than a blocking modal, the right-hand Preview/error pane remains visible and live `Ctrl+Enter` previews compile against the active draft.

Before **Save**, focused `Ctrl+S` inside the template editor, or **Preview** proceeds, scan each line with `has_active_tikz_placeholder` (stopping at the first unescaped `%` while counting escaped backslashes so `\%` stays active) to verify `{{TIKZ_CODE}}` is present outside comments. When missing, keep `template_draft` intact and display a centered warning modal (`template_missing_placeholder_warning`, which is the only TikZ template blocking modal). Dismissing the warning via **Close**, `Esc`, or backdrop click closes only the warning and restores focus to `tikz-template-input`. When valid, **Save** (or focused `Ctrl+S`) persists `tikz_template.tex`, updates `source.template` and dynamic vocabulary, closes template mode, and restores focus to `tikz-code-input` without triggering image export.

## Risks / Trade-offs

- **Unusual macros or nested options** can make key context ambiguous. Suppress uncertain key matches, keep literal input editable and test incomplete code.
- **Wrapped lines and fractional scaling** can displace numbers or suggestions. Exercise hanging-indent continuation rows, clipped lines, long labels, Unicode, minimum window sizes and both renderers.
- **Shortcut conflicts and platform IME echoes** can lose input, block Template, or prematurely close suggestions on Wayland. Test press and release events, popup ownership, passive empty IME events, active IME composition, zone transitions and modal restoration on the desktop.
- **Shared UI regressions** can affect the main tab. Retain the existing source and canvas completion suites and keep catalog logic local to TikZ.

## Migration Plan

No persisted settings schema or API changes are needed. An optional `<config_dir>/cwl/` directory is created only when the user imports `.cwl` files via **Add CWL**. Deliver the editor and scoped keyboard routing together, including the localized **Add CWL** and **Template** tooltips. Roll back the desktop changes together to restore the previous text box and Tab traversal. Existing diagrams remain ordinary source text throughout.
