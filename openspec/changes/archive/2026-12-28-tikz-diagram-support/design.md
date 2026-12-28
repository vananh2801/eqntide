# Design

## Context

EqnTide currently renders mathematical equations in pure Rust (`crates/eqntide/src/render`) and integrates with Word (VBA `.dotm`), PowerPoint (VBA `.ppam`), WPS Writer (JS), and WPS Presentation (JS) through an authenticated local HTTP bridge (`crates/eqntide-bridge` on `127.0.0.1:17890`) and an egui desktop application (`apps/desktop`). See `proposal.md` for motivation.

Key constraints shaping this design:
- `#![forbid(unsafe_code)]` across all workspace crates; zero external TeX runtime bundled inside EqnTide binaries.
- Users of the TikZ feature have TeX Live or MiKTeX installed locally (`pdflatex` default, plus `xelatex` and `lualatex`).
- Equation workflows must remain 100% offline, instant, and unaffected when TeX is not installed.
- All four hosts must display identical, reliable diagrams without broken shading/clipping or missing fonts.

## Goals / Non-Goals

**Goals:**
- Safe, cancelable, bounded-timeout local TeX compilation (`pdflatex` default, `xelatex`, `lualatex`) with a persistent, user-editable `tikz_template.tex`.
- Universal cross-host image insertion using high-DPI transparent PNG (default 300 DPI) preserving 1:1 physical point/cm dimensions and carrying full UTF-8 TikZ metadata inside PNG `iTXt` (`EqnTideTikZ`) plus fallback Office/WPS shape tags.
- Explicit preview-on-demand TikZ tab in EqnTide Desktop reusing existing shell, footer, modal dialog, performance primitives, and standalone export patterns.
- Ribbon **Insert TikZ Image** (`photo-plus`), **Edit TikZ Image** (`photo-edit`), **Toggle TikZ** (`photo-code`, separate from **Toggle LaTeX**), and round-trip double-click/Edit support across Word, PowerPoint, WPS Writer, and WPS Slides.

**Non-Goals:**
- Writing a custom Rust TikZ/PGF interpreter or bundling TeX Live/MiKTeX/TinyTeX inside the installer.
- Merging TikZ into `Toggle LaTeX` or converting `.docx` TikZ images inside the `.docx` batch OMML/MathType converter.
- Inserting native SVG into Office/WPS documents in v1 (standalone desktop export supports SVG when `dvisvgm` is available).
- Emulating double-click via `WindowSelectionChange` in WPS Presentation (`libjswppapi` lacks `WindowBeforeDoubleClick`).

## Decisions

### 1. Output format for Office/WPS: High-DPI PNG over SVG/EMF
- **Decision:** Insert **300 DPI transparent PNG** (configurable `150` / `300` / `600` DPI) across all four Office/WPS hosts; offer `Save PNG`, `Save SVG` (via `dvisvgm`), and `Save .tex` in Desktop standalone mode.
- **Rationale:** PNG works identically on all Word/PowerPoint versions and WPS Office on Windows and Linux, preserves complex TikZ shadings/patterns/opacity/fonts faithfully from PDF, keeps 1:1 physical sizing via `width_pt = width_px * 72 / dpi`, and carries UTF-8 metadata cleanly in standard `iTXt` chunks.
- **Alternatives considered:** SVG (unreliable in WPS JS API and older Word; Office SVG renderer mishandles complex `dvisvgm` clips/shadings and can sanitize XML metadata); EMF (no cross-platform PDF-to-EMF tool with full alpha/shading fidelity).

### 2. Rasterization & SVG tool chain (TeX Live & MiKTeX compatible)
- **Decision (PNG):** Compile `.tex` to `.pdf` using the selected engine (`pdflatex` default, `xelatex`, `lualatex`) with `--no-shell-escape -interaction=nonstopmode -halt-on-error`, `openin_any=p`, `openout_any=p`, `--safer` for LuaLaTeX, and `CREATE_NO_WINDOW` on Windows so no console window flashes during compilation, then rasterize PDF to PNG via an ordered local tool probe:
  1. `pdftocairo -png -singlefile -r <dpi>` (with `-transp` when transparent)
  2. Ghostscript (`gs` on Unix; `gswin64c` / `mgs` / `rungs` on Windows) with `-sDEVICE=pngalpha` (or `png16m`) `-r<dpi>`
  3. `pdftoppm -png -singlefile -r <dpi>` (fallback when opaque or when transparency tools are unavailable)
- **Decision (SVG):** Export pure-vector SVG using the native LaTeX DVI/XDV toolchain: prepend `\def\pgfsysdriver{pgfsys-dvisvgm.def}`, compile with `pdflatex -output-format=dvi`, `xelatex -no-pdf`, or `lualatex --output-format=dvi`, and convert with `dvisvgm --no-fonts --exact-bbox` (avoiding `dvisvgm --pdf`'s Ghostscript `< 10.01` / `mutool` restriction). Fall back to PDF + `pdftocairo -svg` if `dvisvgm` is missing or fails. When a post-processor fails after TeX succeeds, preserve only the failing tool's error log rather than prepending successful TeX stdout.
- **Rationale:** Covers Linux TeX Live, Windows TeX Live, and Windows MiKTeX without extra installs, produces compact pure-vector SVGs even with TikZ `patterns` and Vietnamese text, and keeps error diagnostics relevant.

### 3. Two-layer metadata storage (`iTXt` + Shape tag)
- **Decision:** Embed JSON `{"v":1,"code":"...","template":"...","engine":"pdflatex","dpi":300,"background":"transparent"}` into PNG chunk `iTXt` (`EqnTideTikZ`) using pure Rust (`flate2` + `crc32fast`), AND write a fallback shape marker `EqnTideTikZ:<json>` (or compact marker if oversized) to `AlternativeText` (plus PowerPoint `Tags`: `EQNTIDE_TIKZ_FLAG`, `EQNTIDE_TIKZ_TAG`).
- **Rationale:** PNG files remain self-contained when saved or shared; `AlternativeText` enables O(1) double-click detection without unpacking Flat OPC on ordinary images, powers PowerPoint/WPS Slides extraction (which lack `WordOpenXML`), and survives Office "Compress Pictures".
- **Toggle TikZ output:** Converting Image → Code always outputs the clean `code` (`\begin{tikzpicture}...\end{tikzpicture}`) per user preference, while Edit/double-click restores both `code` and `template`.

### 4. Template management (`tikz_template.tex`)
- **Decision:** Persist default `tikz_template.tex` atomically in the EqnTide config directory (`config_dir()/tikz_template.tex`). Place `{{TIKZ_CODE}}` inside `\begin{document}...\end{document}`. If user input begins with `\documentclass`, compile it verbatim without wrapping.
- **Rationale:** Lets users freely add custom packages (`tkz-euclide`, `tkz-tab`, `pgfplots`, Vietnamese font setup) once, while per-figure template snapshots inside PNG `iTXt` keep older figures reproducible across machines.

### 5. Bridge & Desktop integration contracts
- **Bridge (`crates/eqntide-bridge`):**
  - Extend `SessionOpenRequest` with `#[serde(default)] pub kind: Option<String>` (`"equation"` default, `"tikz"` for TikZ) and optional TikZ metadata fields on `SessionOpenResponse`, `SessionUpdateRequest`, and `SessionOutput`.
  - Add authenticated routes:
    - `POST /tikz/compile`: compiles snippet with default or supplied template/engine/dpi, embeds `iTXt`, publishes PNG to private preview dir, returns `{ status, png_path, width_pt, height_pt, tag, code, engine, dpi }` (HTTP 422 with `error` and `log` on compile failure).
    - `POST /tikz/extract`: extracts `TikzSourceMetadata` from `flat_opc`, `png_base64`, or `tag`.
    - `POST /analyze/tikz`: locates `\begin{tikzpicture}...\end{tikzpicture}` spans with UTF-16 offsets and `enclosing_index`.
  - When Desktop already compiled a preview PNG for the current TikZ state, `POST /session/:id/update` accepts `tikz_png_base64` directly so Save & Return writes the PNG atomically without compiling a second time.
- **Desktop (`apps/desktop`):**
  - Add `AppTab::Tikz` with the `geometry.svg` status-bar icon next to Batch; keep the status bar free of TikZ status and red error text.
  - Split Code (left) / Preview (right) recessed-card layout with explicit **Preview** (`eye.svg`, `Ctrl+Enter`) + **Stop**, **Template** (`template.svg`) modal (`Reset Default`, `Apply`, `Save Default`, `Cancel`), and shell-style footer (`Engine`, `DPI`, `Zoom`, `Template`, `Preview`, `Save & Return` / standalone split Save).
  - Preview pane supports free drag-to-move/pan (`Grab`/`Grabbing` cursors, clamped visible bounds, double-click recenter), pointer-anchored `Ctrl+Wheel` zoom + background `ZoomWriter` persistence, cached `2x2` repeating checkerboard texture (`O(1)` quad), and guarded tooltips (`perf::tooltip`).
  - Preview pane is mutually exclusive between the diagram image (or `"Click Preview to generate TikZ image"` / compiling placeholder) and compilation diagnostics; on compile failure, show only the red error summary and any non-redundant TeX log context (stripping package-loading noise and TeX boilerplate) without rendering an empty preview box underneath.
  - Reopening an existing TikZ PNG from an Office session displays its existing image immediately and never auto-compiles until **Preview** is clicked (no desktop file-drop reopen).

## Risks / Trade-offs

- **[Risk] Office "Compress Pictures" strips PNG `iTXt` chunks** → Mitigation: mirror compact TikZ metadata in shape `AlternativeText` / PowerPoint `Tags` and read PNG `iTXt` first with tag fallback.
- **[Risk] Untrusted `.docx` contains malicious `\write18` or infinite TeX macro loop** → Mitigation: never auto-compile on double-click/open; always pass `--no-shell-escape`, run inside a fresh `tempfile::tempdir()`, and enforce a 30s hard timeout + manual Stop button that kills the child process.
- **[Risk] Long TikZ preamble exceeds shape `AlternativeText` length limits in some Office hosts** → Mitigation: store full metadata unconditionally in PNG `iTXt`, and cap/prioritize `code` + essential fields in `AlternativeText` while keeping a marker prefix `EqnTideTikZ:` so Word/WPS Writer fall back to `WordOpenXML` PNG `iTXt`.
- **[Risk] Footer overflow at `MIN_WINDOW_SIZE` (`1058 x 570`) in Vietnamese** → Mitigation: add an automated egui layout regression test mirroring `localized_batch_controls_fit_minimum_window` for both `En` and `Vi`.
