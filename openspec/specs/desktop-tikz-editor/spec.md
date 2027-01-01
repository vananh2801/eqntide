# desktop-tikz-editor Specification

## Purpose

Provides a dedicated TikZ authoring and preview tab inside EqnTide Desktop with shell-consistent navigation and footer controls, customizable `tikz.tex` template editing, explicit preview compilation, interactive pan/zoom preview, concise error diagnostics, and standalone export.

## Requirements

### Requirement: Dedicated TikZ tab in the desktop shell
EqnTide Desktop SHALL expose a **TikZ** tab in the bottom status bar (`geometry.svg`) alongside Batch, Settings, and About. The workspace SHALL split a square-cornered (`0px`) recessed monospace editor (switching inline between **TikZ code** and **Template**) and a square-cornered recessed preview/error pane with balanced 4-side card padding (`SPACE_LG`) at minimum size, keeping the status bar free of TikZ status text.

#### Scenario: Navigating to the TikZ tab
- **WHEN** a user clicks the TikZ icon in the bottom status bar
- **THEN** EqnTide switches to the TikZ workspace showing the square-cornered code editor (**TikZ code** title with **Add CWL** and **Template** right-aligned), square-cornered preview canvas (`"Click Preview to generate TikZ image"` when empty), and TikZ footer bar with equal 4-side card spacing while fitting within the minimum window size across all registered locales without rendering TikZ status text in the bottom status bar

### Requirement: Interactive pan/zoom preview and mutually exclusive error view
The Preview pane SHALL support 1:1 drag-to-pan (`Grab`/`Grabbing` cursors, clamped bounds, double-click recenter), pointer-anchored `Ctrl+Wheel` zoom via `ZoomWriter`, a cached `2x2` repeating checkerboard quad, and guarded `perf::tooltip` hovers. On compile failure, the Preview pane SHALL show only the concise error summary and non-redundant TeX log context (stripping package-loading noise and help boilerplate) with no preview box below.

#### Scenario: Drag-to-move and double-click recenter on the preview
- **WHEN** a user drags across the rendered TikZ preview image and later double-clicks the preview pane
- **THEN** dragging pans the diagram smoothly with `Grab`/`Grabbing` cursors and double-clicking snaps the pan offset back to center

#### Scenario: Compile failure replaces preview without status bar clutter
- **WHEN** a TikZ preview compilation fails with a TeX syntax error
- **THEN** the Preview pane displays only the concise error summary (plus any extra non-redundant code context lines) with no image or empty-preview box below it, and the bottom status bar displays no TikZ error text

### Requirement: Refresh preview on Office Edit and on demand
Opening an Office TikZ edit with nonblank source SHALL start one cancellable background preview from the saved code, template, engine, DPI and background. Opening Insert, opening the standalone workspace and typing SHALL NOT automatically compile. Preview and Ctrl+Enter SHALL remain available on demand. The compiling state SHALL offer Stop until completion. Desktop file drag-and-drop SHALL remain scoped to Batch DOCX.

#### Scenario: Edit a stretched picture
- **WHEN** the user opens Edit TikZ Image with a cached PNG
- **THEN** the preview is generated from source at its natural aspect ratio without displaying or reusing the cached raster or writing to Office

#### Scenario: Edit a floating picture with only a source tag
- **WHEN** Office supplies source without a PNG on Edit
- **THEN** the same preview starts automatically and Stop cancels it without saving

#### Scenario: Preview compiles on demand and reports errors
- **WHEN** the user edits code and triggers Preview or Ctrl+Enter
- **THEN** the background job updates the canvas on success and shows concise diagnostics on failure while preserving the source

#### Scenario: Initial compilation fails
- **WHEN** the automatic preview fails
- **THEN** the user sees the error and can correct and retry the source without a stale image

### Requirement: Footer controls and inline tikz.tex template editor
The pane headers SHALL use 13.5 px Nunito Medium titles (**Preview** stays constant), right-aligning **Add CWL** / **Template** on the left and zoom plus **Preview** or **Stop** on the right; inline **Template** swaps to **Reset**, **Cancel**, and **Save**. The footer SHALL place engine, DPI, a vertical separator, and **Column scale** (left of **Image width** in Office) on the left and Save on the right. **Template** SHALL save on **Save**/`Ctrl+S` and warn if `{{TIKZ_CODE}}` is absent.

#### Scenario: Save in the current mode
- **WHEN** the TikZ workspace opens
- **THEN** Office sessions offer Save & Return to Document and standalone sessions offer a split Save button for PNG, SVG and .tex

#### Scenario: Adjust and reset preview zoom
- **WHEN** the user drags or scrolls over the single percentage control or uses Ctrl+wheel on the preview
- **THEN** preview zoom uses the main editor’s 10 percentage point steps within 20% to 400% and persists using the existing background writer
- **AND** clicking the percentage restores 100% and recenters the image without changing document width
- **AND** a previously saved minimum of 25% opens at 20%

#### Scenario: Windows actions keep consoles hidden
- **WHEN** a user opens, previews, saves or toggles a TikZ diagram on Windows
- **THEN** background tools run without displaying PowerShell or Command Prompt windows and errors remain available in the normal application UI

#### Scenario: Compact layout at minimum size
- **WHEN** the user opens TikZ at the minimum supported window size
- **THEN** both pane headers align without separate minus or plus buttons and all controls fit without clipping or overlap in each supported language
- **AND** starting compilation replaces Preview with Stop right of the zoom control in the Preview header while Save remains at the right edge of the footer
- **AND** the footer displays Engine, DPI, a vertical separator, Column scale (and Image width to its right in Office sessions), and Save without clipping or overlap in each supported language

#### Scenario: Editing and saving default tikz.tex template
- **WHEN** a user clicks **Template** (or presses `Alt+T`), edits the preamble inline with full syntax highlighting, line numbers, comments, and indentation, and clicks **Save** or presses `Ctrl+S` while focused in the template editor
- **THEN** the code header hides **TikZ code**, **Add CWL**, and **Template**, showing left-aligned **Reset** and right-aligned **Cancel** and **Save**, and saving persists `tikz_template.tex` atomically, applies it to the figure, refreshes dynamic completion vocabulary, and switches back to **TikZ code** with focus in the code editor without exporting an image
- **AND** **Save** is disabled when the draft matches the current template, **Reset** is disabled when both the draft and active template match the built-in default, **Reset** restores the built-in default while staying in template mode, and **Cancel** discards unsaved edits and returns to **TikZ code**

#### Scenario: Warn when {{TIKZ_CODE}} placeholder is missing or commented
- **WHEN** a user removes `{{TIKZ_CODE}}` or comments it out with `% {{TIKZ_CODE}}` in inline **Template** mode and clicks **Save**, presses `Ctrl+S` while focused in the template editor, or triggers **Preview**
- **THEN** EqnTide blocks saving or compiling, keeps the edited template draft open, and shows a warning dialog
- **AND** dismissing the warning dialog via **Close**, `Esc`, or clicking the backdrop closes only the warning dialog and returns focus to the inline template editor so the user can restore `{{TIKZ_CODE}}` and save

#### Scenario: Standalone export formats
- **WHEN** a user is in standalone mode on the TikZ tab and triggers Save
- **THEN** EqnTide writes the selected format (`PNG` with embedded `EqnTideTikZ` metadata, `SVG`, or `.tex`) atomically to the chosen file path

### Requirement: Office TikZ image width control
The desktop TikZ footer SHALL show a localized, editable Image Width control immediately after **Column scale** only in an Office TikZ session. Width SHALL be independent of preview zoom, column split ratio, and DPI, scoped to the session and included in unsaved changes.

#### Scenario: Edit width
- **WHEN** the user adjusts the width in centimeters and changes preview zoom or column split ratio
- **THEN** the chosen document width stays unchanged and saving uses the rendered aspect ratio without recompiling solely for width

#### Scenario: Standalone
- **WHEN** the user opens the standalone TikZ workspace
- **THEN** the footer has no image width control and exports retain their native dimensions

### Requirement: Highlighted TikZ source with logical line numbers
The desktop TikZ code pane SHALL show a right-aligned line-number gutter filling the square code well and auto-resizing to the exact digit count, indent wrapped continuation rows one tab past the line's leading whitespace, highlight the caret line, and color syntax tokens with Zed Ayu-inspired Light and Dark roles tinted by the active accent.

#### Scenario: Follow a wrapped line during editing
- **WHEN** a long line wraps across visual rows among blank lines and Vietnamese labels and the user scrolls or resizes at the minimum window size
- **THEN** each logical line has one right-aligned number starting at 1, continuation rows remain unnumbered and visually indented one tab past the line's leading whitespace without overflowing the wrap width, the caret line stays aligned, pointer hit-testing and caret placement remain accurate, and the gutter stays flush inside the square code well
- **AND** selecting all and copying includes only unmodified source text

#### Scenario: Resize the line-number gutter automatically across digit boundaries
- **WHEN** the line count crosses `9 ↔ 10`, `99 ↔ 100`, or `999 ↔ 1000`
- **THEN** the gutter width grows or shrinks to match the exact digit count without clipping, and single- and multi-digit numbers share a consistent right-aligned edge

#### Scenario: Switch themes and distinguish literal percent signs
- **WHEN** the user views `\node[above=2pt] {50\%}; % note` in Light, Dark and adaptive Image modes and toggles accent matching
- **THEN** the command, key, number and label remain distinguishable, only the final unescaped percent starts the comment and the accent updates without modifying text or selection

### Requirement: TikZ indentation and line comments
The focused TikZ code input SHALL support automatic indentation, two-space indent and outdent, `Ctrl+T` to toggle line comments and `Ctrl+U` to uncomment. Each operation SHALL preserve relative indentation where possible, keep edited lines selected for a block edit and form one undo step per action.

#### Scenario: Enter and leave a nested environment
- **WHEN** the user presses Enter with suggestions closed after `\begin{tikzpicture}` and then after a nested `\begin{scope}`
- **THEN** each new line gains one level, ordinary new lines inherit indentation and matching `\end{scope}` and `\end{tikzpicture}` align with their respective opening lines
- **AND** a commented environment marker does not affect indentation

#### Scenario: Indent a line or block while suggestions are visible
- **WHEN** the user presses `Tab` or `Shift+Tab` while editing a command or selecting multiple lines
- **THEN** suggestions close without insertion, focus stays in the code input and only the current or selected lines gain or lose one leading indentation level
- **AND** outdenting at column zero preserves all non-whitespace text and a selection ending at the next line's start excludes that line

#### Scenario: Toggle a mixed block and undo
- **WHEN** a selection includes indented code, a blank line, an existing comment and a label containing `\%` and the user presses `Ctrl+T` twice
- **THEN** the first press inserts one `%` after indentation on every nonblank line, including the existing comment, and the second removes one leading marker from each to restore the original
- **AND** `Ctrl+U` removes at most one leading comment marker per line, preserves inline and escaped percent signs and can be undone in one step

### Requirement: Independent LaTeX and TikZ completion vocabulary
The TikZ code pane SHALL offer case-sensitive prefix completion for commands, environments, and option keys from an MIT-clean layered vocabulary: TikZ/LaTeX baseline plus the shared math catalog, template/code definitions, package/library bundles, `kpsewhich` probes, and **Add CWL** imports. It SHALL preserve literal LaTeX and TikZ-native commands, rank standard LaTeX ahead of compatibility macros, and exclude compound snippet keys, point names, option values, and `#S` macros.

#### Scenario: Complete regular commands and math inside a node
- **WHEN** the user types `\dr`, `\co`, `\begin{tik`, `\begin{gath`, or math commands inside a node such as `\fr`, `\leqs`, `\imp`, `\bar`, `\cancel`, or `\underh`
- **THEN** the corresponding lists include `\draw`, `\coordinate`, `tikzpicture`, `gathered`, `\frac{}{}`, `\leqslant`, `\implies`, `\bar{}`, `\cancel{}`, or `\underhat{}` without invoking TeX compilation or an external network service
- **AND** accepting `\implies`, `\le`, `\varnothing`, or `\bar` inserts the literal LaTeX command (`\implies`, `\le`, `\varnothing`, `\bar{}`) rather than rewriting it to a main-tab canonical alias
- **AND** typing `\pin` or an unknown macro leaves the literal source editable and never invokes the equation picker

#### Scenario: Preserve TikZ-native commands and rank standard LaTeX ahead of compatibility macros
- **WHEN** the user types `\mat` or a shared prefix matching both standard LaTeX commands and MathType/OMML compatibility macros (such as `\under` matching `\underline{}` and `\underhat{}`)
- **THEN** `\matrix` resolves to the TikZ plain command `\matrix` rather than expanding to `\begin{matrix}...\end{matrix}`
- **AND** standard LaTeX commands (`Core` and `Ams`) appear ahead of unloaded CTAN fallback commands and `CompatMacro` entries for equal match quality

#### Scenario: Adapt suggestions to template edits, packages, and user CWL files
- **WHEN** the user adds custom macros/styles or packages/libraries (such as `circuitikz`, `pgfplots`, `tkz-tab`, `positioning`, `decorations.pathmorphing`) to the TikZ template, or opens **Add CWL** to view imported `.cwl` files and add/remove them inline
- **THEN** clicking **Add CWL** replaces the left code editor with an inline `.cwl` manager whose header shows left-aligned **Add** and right-aligned **Save** (text-only buttons) above a list of imported `.cwl` filenames (each with a `trash.svg` remove button) importing atomically into `<config_dir>/cwl/` without bundling GPL `.cwl` files
- **AND** imported `.cwl` symbols immediately become available for completion, removing a `.cwl` file via its trash button drops its suggestions immediately, and installed TeX packages outside built-in bundles are probed asynchronously via `kpsewhich` when available

#### Scenario: Complete only the active TikZ key even after unclosed brackets or commas
- **WHEN** the user types `\draw[thick, da`, `\node[ab`, `\draw[line wi`, or types `,` / presses `Ctrl+Space` inside `\draw[thick,|]` (even when an earlier line has an unclosed `[` before `\draw` or whitespace follows `[` or `,`)
- **THEN** the respective suggestions include `dashed`, `above`, `line width=` or active option keys and acceptance preserves adjacent keys and delimiters
- **AND** a comma inside a braced value does not begin a new key

#### Scenario: Ignore unrelated contexts
- **WHEN** the caret is after `\draw[color=`, inside a point reference, in `% \dr` or inside the optional argument of `\sqrt[3]{x}`
- **THEN** no color values, point names or unrelated TikZ keys appear and comments suppress all suggestions

### Requirement: TikZ completion follows main LaTeX Source interactions
The TikZ code pane SHALL open suggestions on direct text edits or `Ctrl+Space` in a stable popup beside the edited line with at most five visible command-only rows (no description column), exact matches first, and scrolling for remaining matches. Passive empty IME events SHALL NOT dismiss an open popup, while active preedit composition SHALL suppress suggestions. Accepting SHALL replace the active token in one undoable edit and retain code focus.

#### Scenario: Navigate and dismiss without altering code
- **WHEN** the user types a prefix with many matches, scrolls, uses Up or Down, presses Esc and then moves the caret
- **THEN** the popup keeps its anchor while filtering, renders command-only rows, respects manual scrolling, follows keyboard selection and closes on Esc without changing text
- **AND** caret movement alone does not reopen it, `Ctrl+Space` on a valid token reopens it without inserting a space and ordinary Up and Down navigate lines when closed

#### Scenario: Survive passive empty IME events while suppressing active composition
- **WHEN** suggestions open after typing `\dr` and the platform emits passive `Preedit("")`, `Commit("")`, or `DeleteSurrounding { before_chars: 0, after_chars: 0 }` events
- **THEN** the suggestion popup stays open and accepts on `Enter`, whereas non-empty `Preedit` composition dismisses suggestions until committed or cancelled

#### Scenario: Accept with the keyboard or mouse
- **WHEN** the user accepts `\frac{}{}` for `\fr` using Enter or a click
- **THEN** the popup closes, the caret enters the first argument and `Ctrl+Right` or `Ctrl+Left` cycles between empty unescaped `{}` and `[]` slots as in LaTeX Source
- **AND** undo restores `\fr` and redo restores the completion

#### Scenario: Correct an existing command in place
- **WHEN** the caret is inside `\frac{1}{2}` and the user reopens and accepts `\frac`
- **THEN** the entire command name is matched, both arguments remain intact and no duplicate braces appear

#### Scenario: Respect session and action boundaries
- **WHEN** using standalone TikZ, Office Insert or Office Edit with suggestions open
- **THEN** typing and accepting suggestions leave preview compilation on demand, `Ctrl+Enter` previews and `Ctrl+S` saves the current source under existing availability rules without accepting the highlighted row
- **AND** opening a different figure clears old suggestions and undo history for the previous figure

### Requirement: Responsive TikZ source interaction
The desktop SHALL process edits in order and reuse unchanged source analysis and text layout when only the viewport or caret moves. It SHALL preserve input fidelity without adding a typing delay or a frame cap.

#### Scenario: Scroll through a settled long document
- **WHEN** the user scrolls a 5,000-line figure and moves the caret at fixed width, fonts, scale and theme after layout settles
- **THEN** scrolling and caret motion cause zero full source scans and zero full document layouts
- **AND** the visible numbers, wrapped indentation, active line and hit targets remain aligned

#### Scenario: Edit a multiline construct
- **WHEN** the user edits an option group spanning lines, commits Vietnamese text, toggles a block comment and undoes and redoes that action in code or template mode
- **THEN** the text, selection, highlighting and completion context agree with fresh analysis of the resulting document after each action
- **AND** each block action remains one undo step and typing starts no compilation

### Requirement: Responsive and current TikZ suggestions
The desktop SHALL reuse the ordered suggestions for an unchanged active token, source, caret and vocabulary. Editing ordinary drawing coordinates SHALL leave unrelated package and CWL vocabulary available without reloading or merging it again.

#### Scenario: Navigate an unchanged popup
- **WHEN** the user opens a broad command prefix with a large imported CWL file, moves the highlight, scrolls the list and leaves it open across redraws
- **THEN** the editor performs at most one candidate search and ordering for that unchanged context
- **AND** all matches remain reachable and accepting the highlighted entry edits the correct token

#### Scenario: A vocabulary change arrives while editing
- **WHEN** a definition changes, a CWL import or removal succeeds, or package discovery completes after a template change
- **THEN** the next applicable suggestions reflect the current figure and dependencies, exclude removed entries with no remaining provider and retain existing priority
- **AND** the editor continues to accept input during discovery and suppresses suggestions during active IME composition

### Requirement: Interruptible high-resolution preview delivery
The desktop SHALL keep interaction and Stop available during background preview preparation. Cancelled or superseded jobs SHALL have no effect on the current image, export destination or Office document.

#### Scenario: Cancel during image preparation
- **WHEN** a large raster is being prepared after TeX exits and the user types in the code pane and presses Stop before delivery
- **THEN** the edit is retained, Stop takes effect without waiting on the UI thread for pixel processing and the cancelled result is discarded
- **AND** a subsequent Preview can succeed without a late result replacing it

#### Scenario: Preserve the source and export quality
- **WHEN** a successful preview exceeds the display texture limit and the user saves the matching PNG or returns it to Office
- **THEN** the displayed preview fits the renderer limit and retains the original aspect ratio
- **AND** saving retains the original tagged PNG, pixel dimensions, DPI and proportional Office sizing without a second compilation

### Requirement: Efficient TikZ preview navigation
The desktop SHALL reuse the displayed image during pan and zoom while the image and rendering context remain valid. Navigation alone SHALL cause no TeX run, PNG decode, image resampling or preview texture upload.

#### Scenario: Pan and zoom a high-DPI preview
- **WHEN** the user drags the preview, zooms repeatedly with Ctrl+Wheel between 20% and 400% and then resets zoom
- **THEN** movement follows the pointer within the existing bounds, zoom stays anchored until clamped and the header agrees with the displayed zoom
- **AND** reset returns to centered 100% zoom, the final zoom persists and the Office width is unchanged

### Requirement: Bounded TikZ workspace resources
The desktop SHALL return to the active renderer's idle policy after interaction and release obsolete preview and completion resources. Retained work and image storage SHALL remain bounded across repetitions of the same workload.

#### Scenario: Return to idle or leave the tab
- **WHEN** input, background jobs, tooltips and animations settle with TikZ focused, unfocused or hidden behind another tab
- **THEN** TikZ schedules no continuous redraws, file scans or probe launches and respects the current caret policy
- **AND** returning to the same figure restores its draft, selection, undo history and matching preview without triggering TeX

#### Scenario: Replace the preview repeatedly
- **WHEN** the same fixed set of figures and dependencies is cycled through repeated successful, failed and cancelled previews and tab changes
- **THEN** after each cycle settles, live preview images, pending jobs and suggestion results do not accumulate with the number of cycles
- **AND** opening a different figure cannot restore a previous figure's undo history or suggestions

### Requirement: Comparable TikZ performance evidence
Desktop performance reports SHALL compare matched release builds with equivalent inputs and verified outcomes. Reports SHALL distinguish UI latency, rendering work, external compiler time, idle activity and memory consumption.

#### Scenario: Compare an optimization against the baseline
- **WHEN** a TikZ performance comparison is reported
- **THEN** it identifies revisions, environment, actual renderer, scale, fixture, valid repetitions and input delivery, and separates editing, completion, scrolling, preview delivery, navigation and idle intervals
- **AND** it reports latency percentiles, frame intervals, CPU per logical core, peak and settled memory and available GPU evidence, marking unavailable measurements explicitly
- **AND** runs with missing edits, lost travel, altered output quality or interrupted input cannot count as savings

### Requirement: Adjustable TikZ column split with lightweight drag preview
The TikZ workspace SHALL split its two cards by a persisted ratio (`0.2..=0.8`, default `0.5`) across the `SPACE_MD` gap with no inter-column handle. The footer SHALL place a vertical separator before a keyboard-accessible **Column scale** control (`<left>/<right>`) with `5%` drag/wheel/arrow steps and click-to-edit entry. During primary-button drags, the workspace SHALL show two lightweight Batch-drop-styled frames with zero text reflow or disk writes until release.

#### Scenario: Default 50/50 split and clean card gap
- **WHEN** a user opens the TikZ workspace with default preferences
- **THEN** the left and right cards each occupy 50% of the available workspace width separated by the standard `SPACE_MD` gap with no interactive divider icon between them
- **AND** the footer displays a vertical separator after DPI followed by **Column scale** showing `50/50`

#### Scenario: Drag Column scale with lightweight two-frame preview
- **WHEN** a user drags the footer **Column scale** control with the primary mouse button across the `20/80` to `80/20` range
- **THEN** the workspace immediately replaces both panes with two lightweight accent-tinted dashed rounded frames displaying the live percentages in `5%` increments while performing zero TikZ source layout passes and zero preference disk writes during the drag
- **AND** releasing the pointer commits the chosen ratio, restores the real code and preview panes (plus prior keyboard focus), invalidates stale `Ctrl+Wheel` preview geometry, and persists the updated ratio once

#### Scenario: Cancel an active Column scale drag safely
- **WHEN** the user presses `Esc`, the window loses focus, a blocking modal opens, or the primary pointer button is no longer held during a **Column scale** drag
- **THEN** the workspace exits the two-frame drag preview immediately without getting stuck, restores the real panes and prior focus, and writes no disk update if the ratio was cancelled or unchanged

#### Scenario: Adjust Column scale via keyboard, wheel, or direct entry
- **WHEN** the user focuses **Column scale** in the Footer zone and presses `Left`/`Right`/`Up`/`Down`, scrolls the mouse wheel over it, or clicks/`Enter`s to type `30`, `30%`, or `30/70`
- **THEN** arrow keys and mouse wheel step the split ratio in `5%` increments within `20/80`..`80/20`, direct text entry parses and clamps the ratio within `20/80`..`80/20`, the panes update immediately, and the preference persists using the non-blocking settings path
- **AND** an open TikZ completion popup is dismissed before resizing

### Requirement: Two-tier responsive TikZ pane headers and stale preview badge
The TikZ pane headers SHALL compact in two tiers: Tier 1 hides the pane title (**TikZ code** or **Preview**) when tight; Tier 2 renders icon buttons (**Add CWL**, **Template**, **Preview**) as icon-only with tooltips while keeping the zoom control full-width. When a preview is outdated, the right header title SHALL stay **Preview**, the **Preview** button SHALL show a top-right circular accent dot with a cutout ring in both full and icon-only states, and its tooltip SHALL show the stale notice.

#### Scenario: Narrow code pane hides title first, then collapses buttons to icons
- **WHEN** the user narrows the TikZ code pane so `TikZ code` plus `Add CWL` and `Template` no longer fit, and then narrows it further to `20%` at the minimum window size across every registered locale
- **THEN** Tier 1 hides the `TikZ code` heading while keeping full `Add CWL` and `Template` buttons
- **AND** Tier 2 switches `Add CWL` and `Template` to icon-only buttons (`file-upload` and `template`) with their localized hover tooltips intact so no button clips or overflows

#### Scenario: Narrow preview pane keeps zoom full and preserves stale dot on icon-only Preview
- **WHEN** a successful TikZ preview becomes outdated after editing code and the user narrows the preview pane toward `20%` at the minimum window size across every registered locale
- **THEN** the header title remains `Preview` (never the long stale string) when visible, Tier 1 hides `Preview` when space tightens, and Tier 2 collapses the `Preview` button to its `eye` icon while keeping the `76px` zoom control at full width
- **AND** the top-right circular accent dot remains clearly visible on the `Preview` button in both full-button and icon-only states, and hovering the button shows the localized stale notice with `Ctrl+Enter`

#### Scenario: Narrow Template header and empty preview remain readable at 20% width
- **WHEN** a user views inline **Template** mode in a `20%` left pane or an empty preview placeholder in a `20%` right pane at the minimum window size across all registered locales
- **THEN** the inline **Template** header controls (`Reset`, `Cancel`, `Save`) compact horizontal spacing cleanly without clipping, and the empty preview placeholder wraps centered inside the pane bounds without horizontal clipping

### Requirement: Package-aware physics command suggestions
TikZ completion SHALL offer literal LaTeX physics commands with the argument frames of the active package. It SHALL preserve existing user definitions and completion priority. Accepting a suggestion SHALL change only the active token and applicable empty argument frame, without adding drawing templates, loading packages, editing the preamble or triggering compilation.

#### Scenario: Expand existing package vocabulary
- **WHEN** the active template loads `siunitx` and the user requests completion inside a node
- **THEN** `\qty{}{}`, `\unit{}`, `\SI{}{}`, `\si{}` and supported unit commands are reachable without duplicate entries from the shared catalog
- **AND** existing suggestions including `\qtyrange` and `\sisetup` remain available

#### Scenario: Match genuine package forms
- **WHEN** a template uses `physics`, `bm`, `braket` or `mhchem` independently
- **THEN** matching completions include the corresponding `\dv{}{}`, `\divergence`, `\bm{}`, `\Braket{}` and `\ce{}` forms
- **AND** `\braket` has two argument groups with `physics` alone and one with `braket` alone

#### Scenario: Avoid rewriting ambiguous names
- **WHEN** `physics` alone provides `\qty`, or several loaded providers make its argument form ambiguous
- **THEN** completion preserves literal `\qty` without forcing a two-argument SI frame and offers unambiguous alternatives such as `\quantity` or `\SI` when available
- **AND** a user-defined command keeps its own signature and existing filled arguments survive completion

#### Scenario: Keep equation rules local
- **WHEN** a user accepts a physics completion, changes a package in the template or undoes a completion
- **THEN** the list reflects current providers, the user's spelling survives and no Equation normalization, diagram insertion or automatic preview occurs as a result of completing a command

#### Scenario: Imported signatures conflict with a local definition
- **WHEN** a CWL file or package supplies a command with a different signature from a local definition
- **THEN** the code definition wins, followed by the template, imported CWL and package defaults, with one entry for the command

### Requirement: Built-in math packages for TikZ
New and reset TikZ templates SHALL load available alias providers without requiring a separate EqnTide style file. Preview and exported TeX SHALL use the same definitions. The application SHALL preserve customized templates and respect local definitions.

#### Scenario: Times-style text and math in the default template
- **WHEN** the user previews a TikZ fragment or exports standalone TeX with the built-in template
- **THEN** the template loads `tgtermes`, `newtxmath` and `anyfontsize` when available and tolerates missing font packages
- **AND** loading the defaults leaves the saved template file untouched

#### Scenario: Mixed notation with the built-in template
- **WHEN** a node contains `\qty{5}{\metre}`, `\quantity(x)`, `a\div b`, `\divergence F`, `\braket{a}{b}` or `\braket{a|b}`
- **THEN** SI quantities, paired delimiters, division, divergence and both inner product forms are usable together with their packages installed
- **AND** completion offers two arguments for the default measurement command

#### Scenario: Compatibility definitions and optional providers
- **WHEN** a document defines a compatibility command with xparse or loads a native provider
- **THEN** the generated compatibility layer respects that definition
- **AND** a missing optional package does not prevent plain TikZ from compiling
