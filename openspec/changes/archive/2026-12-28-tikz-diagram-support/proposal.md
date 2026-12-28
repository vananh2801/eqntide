# Proposal

## Why

EqnTide currently converts and edits mathematical equations across Word, PowerPoint, WPS Writer, and WPS Presentation, but users who write STEM documents also rely heavily on TikZ diagrams (geometry figures, graphs, variation tables, circuits). Today they must compile TikZ externally, insert static images, and lose the editable LaTeX/TikZ source once embedded in a document.

## What Changes

- Add a local TikZ compilation and PNG metadata module in `crates/eqntide` that invokes user-installed TeX Live or MiKTeX engines (`pdflatex` default, plus `xelatex` and `lualatex`) safely (`--no-shell-escape`, `openin_any=p`/`openout_any=p`, `--safer` for LuaLaTeX, `CREATE_NO_WINDOW` on Windows, isolated temp directory, timeout), rasterizes PDF output to high-DPI PNG (preserving 1:1 physical point/cm dimensions) or exports pure-vector SVG via native DVI/XDV + `dvisvgm` (with `pdftocairo -svg` fallback), and embeds/extracts full TikZ source metadata (`code`, `template`, `engine`, `dpi`, `background`) inside PNG `iTXt` chunks (`EqnTideTikZ`).
- Add a customizable default `tikz_template.tex` template stored alongside EqnTide settings so users can add packages and TikZ libraries (`tkz-euclide`, `tkz-tab`, `pgfplots`, etc.) while keeping per-figure template snapshots inside saved images.
- Extend `crates/eqntide-bridge` with TikZ session support (`kind: "tikz"`), direct TikZ compilation, TikZ source extraction from Flat OPC / PNG / shape tags, and `\begin{tikzpicture}...\end{tikzpicture}` span analysis for Toggle TikZ.
- Add a dedicated **TikZ** tab in `apps/desktop` accessible from the bottom status bar (`geometry.svg`) alongside Batch, featuring a split Code/Preview workspace with recessed surfaces, free drag-to-move/pan and pointer-anchored `Ctrl+Wheel` zoom on the preview canvas, explicit **Preview** (`eye.svg`) compilation (no auto-compile on typing or open), a shell-consistent footer (`Engine`, `DPI`, `Zoom`, **Template** (`template.svg`) modal button, **Preview**, and **Save & Return** / standalone **Save PNG** / **Save SVG** / **Save .tex**), and a mutually exclusive Preview vs. concise deduplicated error-log view (without TikZ status or red error clutter in the bottom status bar).
- Extend all four Office/WPS add-ins (`addins/word`, `addins/powerpoint`, `addins/wps-docs`, `addins/wps-slides`) with a dedicated **TikZ** Ribbon group containing **Insert TikZ Image** (`photo-plus`), **Edit TikZ Image** (`photo-edit`), and **Toggle TikZ** (`photo-code`, separate from **Toggle LaTeX**), shape fallback metadata, and round-trip editing (double-click on Word, PowerPoint, and WPS Writer; Edit button on all four hosts including WPS Slides).

## Capabilities

### New Capabilities

- `tikz-compilation`: Local TeX Live / MiKTeX compilation (`pdflatex`, `xelatex`, `lualatex`), high-DPI PNG and native DVI/XDV + `dvisvgm` pure-vector SVG generation with exact physical dimensions, persistent default `tikz_template.tex` management, and lossless PNG `iTXt` (`EqnTideTikZ`) metadata embedding and extraction.
- `desktop-tikz-editor`: Dedicated Desktop TikZ workspace tab with split code editor and interactive pan/zoom preview canvas, explicit preview trigger, shell-style footer controls, `tikz.tex` template modal dialog, mutually exclusive concise compiler error display (keeping the status bar clean), dedicated TikZ icons, and standalone export.
- `office-tikz-integration`: Bridge protocol extensions and Word, PowerPoint, WPS Writer, and WPS Presentation add-in workflows for inserting TikZ PNG images, double-click/Edit round-tripping to the Desktop TikZ tab, dedicated Ribbon icons, and separate Toggle TikZ conversion between `\begin{tikzpicture}...\end{tikzpicture}` text and tagged PNG images.

### Modified Capabilities

## Impact

- **Core (`crates/eqntide`)**: New `tikz` module (compiler runner, PDF-to-PNG & native DVI/XDV-to-SVG pipelines, PNG `iTXt` reader/writer, `tikz_template.tex` persistence, TikZ span analyzer); `#![forbid(unsafe_code)]` preserved.
- **Bridge (`crates/eqntide-bridge`)**: Extended `protocol`, `session`, `artifacts`, and `server` routes for TikZ sessions, compilation, extraction, and span analysis; backward-compatible with existing equation routes.
- **Desktop (`apps/desktop`)**: New `AppTab::Tikz`, `app/tikz/` module, status bar `geometry.svg` icon, footer (`template.svg`, `eye.svg`), template modal, settings persistence, i18n (`En` / `Vi` / `Ru`), and standalone export.
- **Add-ins (`addins/word`, `addins/powerpoint`, `addins/wps-docs`, `addins/wps-slides`)**: Updated Ribbon XML, dedicated TikZ icons (`photo-plus`, `photo-edit`, `photo-code`), i18n, VBA/JS handlers, and rebuilt `EqnTide.dotm` and `EqnTide.ppam`.
- **Runtime prerequisites**: TikZ compilation requires a locally installed TeX distribution (TeX Live or MiKTeX); equation features remain 100% offline with zero TeX requirement.
