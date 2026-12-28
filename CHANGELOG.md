# Changelog

All notable changes to EqnTide are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
