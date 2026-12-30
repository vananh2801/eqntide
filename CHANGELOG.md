# Changelog

All notable changes to EqnTide are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- EqnTide's own Office and WPS add-ins, shared helpers and build scripts now use GPL-3.0-or-later. Earlier MIT grants remain valid for the add-ins through v1.18.0. Third-party code and assets retain their original licenses.
- Release notes now link to GitHub's source ZIP for the exact tag. `SHA256SUMS.txt` covers the four native downloads. Use `cargo fetch --locked` to obtain registry sources before building offline.

## [1.18.0] - 2026-12-31

### Changed
- **Redistribution terms** for the five native Rust packages change to GPL-3.0-or-later after v1.17.5. Earlier MIT grants remain in effect. Office and WPS add-ins stay under MIT. See [contribution terms](https://github.com/vananh2801/eqntide/blob/v1.18.0/CONTRIBUTING.md).
- In **About**, select the license to read the terms offline. Each Office and WPS add-in includes its own MIT and icon notices.

### Added
- **Corresponding Source** is available alongside the four native downloads. The archive includes locked Rust dependencies, local patches and offline build instructions. Verify any of the five downloads against `SHA256SUMS.txt`.

## [1.17.5] - 2026-12-30

### Added
- **TikZ previews and standalone `.tex` exports** now include fallback definitions for commands such as `\underhat`, `\enclose`, and `\cancel` only when the figure uses them. Packages and macros you define in the template take precedence.

### Changed
- **TikZ completion** now draws math suggestions from the equation editor’s command catalog. For equally close matches, standard LaTeX commands appear before compatibility macros. Accepting a suggestion preserves the spelling of commands such as `\implies` and `\bar`, and `\matrix` stays a TikZ command.
- **Equation editor** suggestions and palette templates now use standard LaTeX for boxed expressions, named functions, and double overlines and underlines. The `\operatorname` and `\hspace` snippets start with empty arguments.

### Fixed
- Completing `\textstyle` or `\displaystyle` now inserts a valid group in both LaTeX source and the equation canvas, keeping the style local to the expression.

## [1.17.4] - 2026-12-30

### Added
- In the **TikZ workspace**, the footer now has a **Column scale** control that sets the width split between the code and preview panes from `20/80` to `80/20` (default `50/50`). Drag it, scroll over it, or use the arrow keys to change the split in 5% steps. Click it to type a value such as `35`, `35%`, or `35/65`. While you drag, both panes switch to lightweight placeholders so resizing stays smooth with large figures. The split is saved when you release the pointer, and `Esc`, switching windows, or opening a dialog cancels the drag.
- The **TikZ code editor** now has syntax highlighting with a line-number gutter, contextual completion for commands, environments, and options, automatic indentation, `Ctrl+T` / `Ctrl+U` to toggle line comments, an inline **Template** editor (`Alt+T`), and an inline **Add CWL** manager for importing your own `.cwl` completion files, all localized in English, Vietnamese, and Russian.

### Changed
- TikZ pane headers now adapt to the pane width in every language. When space is tight they hide the title, then show **Add CWL**, **Template**, and **Preview** as icon-only buttons with tooltips, while the zoom control keeps its full width. The inline **Template** buttons and the empty-preview message also fit cleanly in narrow panes.
- An outdated TikZ preview no longer replaces the **Preview** title with a long message. Instead, the **Preview** button shows a small accent dot and a tooltip that explains the preview is outdated.
- TikZ editing and previews stay responsive in large figures: preview preparation, completion lookups, `.cwl` imports, and TeX package discovery now run in the background, and pan and zoom reuse the displayed image.
- Updated Rust dependencies and patched the `tiny_http` and Linux D-Bus security advisories.

## [1.17.3] - 2026-12-29

### Fixed
- **Toggle LaTeX** now ignores `$...$`, `$$...$$`, `\(...\)`, and `\[...\]` expressions inside complete `\begin{tikzpicture}...\end{tikzpicture}` blocks and skips bare-LaTeX fallback for TikZ selections across Word, PowerPoint, WPS Writer, and WPS Presentation. Protection covers `Ctrl+A`, full or partial highlights, selections crossing TikZ boundaries, collapsed carets inside multiline blocks, and floating `EqnTideTikZSource` boxes, while keeping outer formulas (including pasted `.tex` documents) and **Toggle TikZ** unchanged.
- **Multiline equations and TikZ source** now preserve Office paragraph marks and soft line breaks (`CR`, `CRLF`, `LF`, and vertical tab) across Desktop paste/reopen, TeX compilation, and Word, PowerPoint, WPS Writer, and WPS Presentation add-ins, preventing comments from swallowing following commands and ensuring multiline slide equations round-trip cleanly with scannable display delimiters.

## [1.17.2] - 2026-12-29

### Changed
- **Desktop keyboard navigation** now groups controls into zones on all five tabs. Tap `Alt` and press a zone number to jump there, or use `Ctrl+Tab` and `Ctrl+Shift+Tab` to cycle between zones. Use `Tab` and `Shift+Tab` within a zone. A focus ring highlights the active control.
- In the **Editor**, use the arrow keys to browse sidebar categories and palette tiles. Press `Esc` from the sidebar, palette, footer, or status bar to return to the canvas or LaTeX source where you last edited.
- Use the arrow keys to adjust **numeric controls** or press `Enter` to type a value. In **dropdowns**, press `Enter` to open the list and use the arrow keys to browse. In either case, press `Enter` to confirm or `Esc` to cancel.

## [1.17.1] - 2026-12-29

### Added
- In Office and WPS, use **Image Width** to set the diagram width in centimeters independently of preview zoom and DPI. Editing starts at the existing picture width. New diagrams default to one third of the page’s text width, even inside tables, or one third of the slide width in presentations.

### Changed
- In the **TikZ workspace**, Template now sits above the code, zoom above the preview, and Preview or Stop next to Save. Drag or scroll to zoom from 20% to 400% in steps of 10 percentage points. Click the percentage to reset to 100% and center the diagram.

### Fixed
- **Edit TikZ Image** now rebuilds the preview from saved source and uses the rendered aspect ratio when saving, even if the original picture was stretched.
- In **Word and WPS Writer**, Edit and Toggle recognize floating diagrams after they have been moved. Floating diagrams toggle to floating text boxes and back, preserving placement and text wrapping without inserting source into the surrounding paragraph. Inline diagrams still toggle to inline text.

## [1.17.0] - 2026-12-28

### Added
- **Local TikZ diagram compilation & metadata (`eqntide`)**: Added safe local TeX Live / MiKTeX compilation (`pdflatex` default, plus `xelatex` and `lualatex`) with `--no-shell-escape`, `openin_any=p`/`openout_any=p`, LuaLaTeX `--safer`, hidden Windows console (`CREATE_NO_WINDOW`), timeout, and cooperative cancellation. Generates high-DPI transparent PNGs with exact physical dimensions and lossless `iTXt` (`EqnTideTikZ`) source metadata, pure-vector SVG exports via native DVI/XDV + `dvisvgm` (with `pdftocairo -svg` fallback), persistent customizable `tikz_template.tex` preambles, and UTF-16 `\begin{tikzpicture}` span analysis.
- **Bridge TikZ API (`eqntide-bridge`)**: Extended `/session/open`, `/session/:id/update`, and `/session/:id/wait` for `kind: "tikz"` sessions and added authenticated `POST /tikz/compile`, `POST /tikz/extract`, and `POST /analyze/tikz` routes.
- **Desktop TikZ workspace (`eqntide-desktop`)**: Added a dedicated **TikZ** tab (`geometry.svg`) with a split Code/Preview workspace, explicit **Preview** (`eye.svg`, `Ctrl+Enter`) and **Stop** controls, free drag-to-move/pan (`Grab`/`Grabbing`, double-click recenter), pointer-anchored `Ctrl+Wheel` zoom with asynchronous `ZoomWriter` persistence, cached repeating transparency checkerboard, guarded tooltips, concise deduplicated error-only Preview diagnostics (keeping the status bar clean), a **Template** (`template.svg`) modal for `tikz.tex`, standalone **Save PNG** / **Save SVG** / **Save .tex** exports, and full `en`/`vi`/`ru` localization.
- **Office & WPS TikZ integration (`addins`)**: Added a dedicated **TikZ** Ribbon group across Word (`EqnTide.dotm`), PowerPoint (`EqnTide.ppam`), WPS Writer, and WPS Presentation with **Insert TikZ Image** (`photo-plus`), **Edit TikZ Image** (`photo-edit`), and **Toggle TikZ** (`photo-code`, separate from **Toggle LaTeX**), supporting physical-size PNG insertion, double-click/Edit round-tripping, and batch/single Toggle TikZ with per-block error isolation.

## [1.16.0] - 2026-12-28

### Changed
- **Supported platforms**: Dropped macOS support completely—including the manual macOS candidate workflow, `.pkg`/`.app` packaging and WPS registration hooks, Objective-C URL handler, `MacOsPkg` update flow, `Cmd+` shortcut alias, and Darwin dependency audit targets—focusing official releases exclusively on **Windows (x64)** and **Linux (x64)**.
- **CLI document conversion & version parity**: Routed `eqntide-cli` document conversion through the shared engine document conversion service with unified `1.0..=200.0` pt `--font-size` validation, atomic output staging, and full release version reporting via `--version`.
- **Desktop Batch DOCX performance**: Cached the Batch DOCX folder tree and guarded batch tooltips to avoid redundant per-frame work.
- **Workspace architecture & add-in deduplication**: Consolidated desktop performance mechanisms, unified math symbol metadata and LaTeX completion pipelines, and deduplicated shared WPS/VBA add-in scripts, locale generation, and install helpers.

## [1.15.1] - 2026-12-27

### Changed
- **Placeholder navigation shortcuts**: Rebound placeholder navigation across the visual canvas, command popups, and LaTeX source box to `Ctrl+Arrow` (dropping `Tab` accept in the LaTeX source box), and updated Settings shortcut labels and completion hints to match.
- **Desktop frame pacing & scrolling performance**: Coalesced native redraws and reused unchanged geometry and software buffers; added display-aware scroll pacing, incremental 64×64 software tile damage with opaque-tile compositing, cached palette layouts with offscreen column culling, cached shortcut filtering with preview paging, background wheel preference saves, and synchronized canvas zoom with equation edits.
- **GitHub Release notes**: Automated release publishing to extract and publish the matching `CHANGELOG.md` section as the GitHub Release body.

### Fixed
- **Dropdown & scroll input isolation**: Isolated dropdown wheel scrolling from background views and stopped residual vertical and palette scroll smoothing when wheel input is consumed or popups close via `Escape`, outside click, keyboard selection, programmatic dismissal, or popup borders.
- **Accessibility & palette clipping**: Preserved AccessKit tooltips on desktop controls and guarded against empty or inverted palette clip rectangles.

## [1.15.0] - 2026-12-26

### Added
- **Desktop LaTeX autocomplete & catalog**: Expanded LaTeX command templates and contextual catalog entries across `en`, `ru`, and `vi` locales, with unified LaTeX autocomplete, `Tab` placeholder navigation, and virtualized completion popups.
- **Standalone desktop exports**: Added standalone PNG, EMF, and MathML export formats in the desktop equation editor.
- **MTEF & LaTeX source fidelity**: Preserved literal MTEF text, verified TeX comments, and explicit scoped LaTeX across editor edits, undo, bridge sessions, exports, and Toggle LaTeX workflows.
- **Braced ordinary operators**: Added parsing, layout, OMML/MTEF round-tripping (including isolated `TF_TEXT` punctuation), auto-collapse on typing, and braced paste support for braced ordinary math operators.
- **Unified localized add-in dialogs & Office/WPS localization**: Added unified localized add-in notification dialogs in the desktop bridge, localized Word/PowerPoint VBA ribbons (`MessageBoxW` fallback) and WPS Writer/Slides ribbons, progress, and offline alerts, backed by offline `ui.language` synchronization.
- **Icons**: Registered filled Tabler dropdown caret icons.

### Changed
- **Desktop UI & typography**: Unified five-tier corner radii and two-weight Nunito typography, aligned dropdown spacing with directional open-state carets, highlighted focused dialog actions with unified button spacing, and consolidated shared UI controls and feature views.
- **Release CI scope**: Paused automated macOS binary CI and release publication and moved experimental Apple Silicon candidate builds to the manual `.github/workflows/macos-candidate.yml` workflow.

### Fixed
- **Desktop popups & controls**: Anchored caret popups with max-height locking and 5-row truncation, clipped level-fill controls to full rounded track corners, unified Back button spacing and 12 px secondary tab margins, toggled the pinned-formula picker closed from the footer pin button, prevented duplicate tooltips on settings opacity controls, scoped footer controls to the active tab, removed the contrasting footer strip in add-in dialogs, and rendered hidden dialog frames directly on Windows with centered popups.
- **Add-ins & localization sync**: Kept `ui.language` outside WPS `jsaddons` to avoid trust prompts, handled Windows CRLF/UTF-8/path separators during add-in locale synchronization, and unified single-formula toggle failure statistics across Word, PowerPoint, and WPS add-ins.
