# EqnTide Architectural Decisions & Battle-Tested Lessons

Compact registry of **why** key UI/UX, engine, add-in, and packaging choices exist — especially approaches tried, tested, and rejected so future work does not repeat past bugs.

## Maintenance Rules (Read / Add / Update / Remove)

- **Before designing or refactoring:** Read this file alongside [EXTENSION_MAP.md](EXTENSION_MAP.md) to avoid re-introducing rejected patterns.
- **Add:** Record a 1–3 line entry only when testing, native host verification, or user feedback proves a non-obvious constraint or rejects a tempting alternative that code/specs alone do not explain. Include `(ref: <change-or-commit>)`.
- **Update:** When an earlier decision is intentionally changed or superseded, edit the existing bullet in place — never append a contradicting bullet below it.
- **Remove:** Delete entries for removed features or obsolete workarounds so this file stays accurate and compact (<200 lines).
- **Deep history:** Archived pre-2027 `design.md` files remain inspectable in Git via `git show 14ec8ca:openspec/changes/archive/<change>/design.md`.

---

## 1. Desktop UI/UX, Input & Rendering

- **CPU 2D software fallback on GPU-less VMs (never DX12 WARP):** Route software/CPU adapters (`Microsoft Basic Render Driver`, `llvmpipe`, `lavapipe`) to `hdrshot-egui-backend` + `softbuffer` instead of wgpu/WARP. `VirtualGpu` and `Software` profiles intentionally disable caret blinking, UI animations, and shadows to eliminate idle wakeups `(ref: 2026-12-10-reduce-desktop-idle-work @ 14ec8ca)`.
- **Suppress Wayland IME empty-preedit feedback loops:** Do not let `egui-winit` re-emit platform IME cursor-area updates on consumed empty preedits; on KDE Wayland + Fcitx5/Lotus that triggers a 1,800–3,300 UI-pass/s (100% CPU) hot loop `(ref: 2026-12-10-reduce-desktop-idle-work @ 14ec8ca)`.
- **Disable hidden egui shortcuts & avoid `input.zoom_delta()`:** Keep `zoom_with_keyboard` and `quit_shortcuts` disabled across all runners (`Wgpu`, `Software`, `Glow`), and compute Ctrl+wheel canvas zoom from raw wheel deltas rather than `input.zoom_delta()` (which is frame-smoothed/exponential) so cursor-anchored zoom stays deterministic `(ref: 2026-11-28-disable-hidden-egui-shortcuts, 2026-11-28-desktop-canvas-ctrl-wheel-zoom @ 14ec8ca)`.
- **Custom atomic `settings.json` (never `eframe` persistence):** Persist preferences exclusively via `apps/desktop/src/settings/` using sibling `tempfile` atomic writes and silent fallback to defaults; `eframe` persistence writes opaque RON only on exit and drops unknown fields `(ref: 2026-11-18-persist-desktop-settings @ 14ec8ca)`.
- **Flat Zed/Ayu theme & zero-jitter controls:** Keep `widget.expansion = 0.0` (prevents hover layout jitter), separate surfaces by tonal fill contrast rather than 1px borders, keep modal focus-follows-accent without extra stroke (`Stroke::NONE`), clip full rounded rects via `Painter::with_clip_rect` for level/zoom bar fills (avoids corner distortion), and keep `latex-panel` fixed-height rather than dynamically growing `(ref: 2026-11-18-modernize-desktop-ui, 2026-11-27-remove-desktop-borders, 2026-12-23-refine-dialog-buttons-and-focus, 2026-12-25-fix-level-fill-corner-clipping @ 14ec8ca)`.
- **TikZ split control & performance isolation:** Keep TikZ column split in the footer `Column scale` (`level_drag_value`) with a 2-frame drag preview rather than a center divider icon (which clashes with custom wallpapers); isolate source-edit revisions from viewport/scroll changes and use lazy `attach_hover_text_with` tooltips so scrolling and idle stay allocation-free `(ref: 2026-12-28-consolidate-desktop-perf, 2026-12-30-optimize-desktop-tikz-performance, 2026-12-30-tikz-resizable-split @ 14ec8ca)`.
- **Shared completion scanner & popup click-guard:** Reuse one tolerant scanner and virtualized popup (`apps/desktop/src/app/completion/`) across Canvas, Source Box, and TikZ instead of per-pane regexes; keep the `!toolbar.contains(pos)` guard on `clicked_elsewhere()` so clicking a toggle button never double-toggles the popup `(ref: 2026-12-25-desktop-pin-toggle-and-back-spacing, 2026-12-26-desktop-latex-autocomplete-ergonomics, 2026-12-28-unify-desktop-completion @ 14ec8ca)`.
- **Shortcut serialization & Finish modal baseline:** Serialize shortcuts using stable canonical strings (never raw `egui::Key` debug names, no macOS `Cmd+` aliases), and gate `Finish current equation` against session baseline (`saved_empty`) so emptying an edited equation still prompts instead of silently discarding `(ref: 2026-11-26-desktop-modal-ux, 2026-11-27-desktop-custom-shortcuts, 2026-12-28-drop-macos-support @ 14ec8ca)`.
- **Desktop palette grouping stays out of engine catalog:** Never embed UI gap sentinels into `eqntide::catalog::GROUPS`; map desktop tabs/subgroups in `apps/desktop/src/palette.rs` and regenerate SVGs with `scripts/assets/generate_palette_icons.py` after catalog or accent geometry edits `(ref: 2026-11-17-improve-desktop-palette-ux, 2026-11-27-palette-subgroup-column-breaks @ 14ec8ca)`.

---

## 2. Core Engine, LaTeX, Layout & Codecs

- **MTEF record 102 (`TeX Input Language`) MUST remain ASCII-only:** Empirically verified on MathType 7.12.2.466 + Word 16: MathType decodes record 102 as Windows ANSI (CP1252), turning UTF-8 Vietnamese into mojibake on `Toggle TeX` while degrading non-ASCII body glyphs on GUI save. Omit record 102 for non-ASCII/oversized sources (never substitute `?`), preserve exact UTF-16 code points in the MTEF body, and keep body-only decoding independent when comments are missing or stale `(ref: 2026-12-25-preserve-mtef-latex-fidelity @ 14ec8ca)`.
- **MathType thin space & OMML structural invariants:** Emit MTEF thin space using typeface `24` (other typefaces render replacement glyphs in MathType); default OMML `<m:mathFont>` to `"Cambria Math"` for WPS/Word compatibility; decode `tmHBRACE` to horizontal `\u{23DE}`/`\u{23DF}` (not vertical `\u{FE37}`/`\u{FE38}`); never emit `<w:r>` directly under `<m:oMathPara>` `(ref: 2026-11-18-fix-conversion-fidelity-and-wps-omml, 2027-01-01-expand-physics-support @ 14ec8ca)`.
- **Word `mc:AlternateContent` precedence:** For `Requires="mtype"`, resolve `<mc:Fallback>` for `OMaths` and do not double-count `InlineShapes`; for `Requires="w14"`, prefer `<mc:Choice>` `(ref: fix-mixed-omml-table-toggle @ 14ec8ca)`.
- **Context-local notation packages & exact decimals:** Keep `\qty` for `siunitx`, `\quantity(...)` for `physics`, `\div` for division, and `\divergence` for field operators; store decimal numbers as digit strings (never binary floats that lose trailing zeros); lower extended commands into standard editable MathML structures backed by `crates/eqntide/src/catalog/` `(ref: 2026-12-28-unify-math-symbol-metadata, 2027-01-01-expand-physics-support, 2027-01-02-refine-physics-layout-and-measurements @ 14ec8ca)`.
- **Canonical editor stops & evidence-only layout tuning:** Keep canonical caret stops in `eqntide-editor` (`Node::stops`), never filter stops visually in `apps/desktop`; reuse `render/layout/arrow.rs` shared assembly (no duplicated extender tiling loops); adjust accent/layout metrics only on visual comparison evidence (`em`-scaled clearance, stacked accent `top_accent_x`, `100%` active-region caret band) `(ref: 2026-11-18-canvas-caret-navigation-and-deletion, 2026-11-25-fix-arrow-glyph-assembly, 2027-01-02-verify-physics-accents-canvas-and-word @ 14ec8ca)`.
- **TikZ output format & tolerant span scanning:** Insert TikZ diagrams into Office/WPS as high-DPI transparent PNG (300 DPI default) with embedded `iTXt` metadata rather than SVG/EMF for cross-host reliability; emit `tikzpicture` spans only when `picture_depth` returns to `0` so unclosed environments never swallow later formulas `(ref: 2026-12-28-tikz-diagram-support @ 14ec8ca)`.

---

## 3. Office / WPS Add-ins & Bridge

- **Self-contained WPS add-in trees (no `../shared/` runtime imports):** WPS installs `wps-docs` and `wps-slides` into separate versioned directories; edit shared assets/locales once and sync copies via `scripts/sync_addin_shared.py` and `scripts/sync_addin_locales.py` `(ref: 2026-12-28-deduplicate-addins-and-tooling @ 14ec8ca)`.
- **Presentation hosts keep native OMML disabled:** PowerPoint and WPS Slides support editable EMF/PNG equation pictures with embedded metadata only; never enable or advertise native slide OMML `(ref: powerpoint-macro-addin, wps-slides-addin @ 14ec8ca)`.
- **Transactional mutations & no viewport-jumping hacks:** Never reintroduce `Repaginate()` or `Zoom.Percentage` refresh hacks in WPS Writer; require verified story handles (`Duplicate`/`SetRange`/`WholeStory`/`InStory`) and source-signature preflight checks before destructive deletion — especially for floating pictures (Word/WPS selection type `8`) and 3-line OMML table cells ending in `\r\u0007` `(ref: 2026-11-25-investigate-wps-hidden-equations, 2026-12-07-harden-office-addin-mutations, 2026-12-29-fix-word-floating-tikz, 2026-12-29-fix-wps-writer-floating-tikz @ 14ec8ca)`.
- **Non-intrusive add-in dialogs & 300s session wait:** Standalone notification dialogs must never raise/focus the main editor window or stack duplicates; WPS `/wait` uses 300s server timeout, 315s XHR timeout, and 3 transport retries backed by `GET /session/:id` liveness checks `(ref: 2026-12-07-harden-office-addin-mutations, 2026-12-22-unified-addin-dialogs @ 14ec8ca)`.

---

## 4. Packaging, Licensing & Build Hygiene

- **Clean `X.Y.Z` in manifests; prerelease suffix on Git tag only:** Putting `-beta.1` into `Cargo.toml` breaks `rpmbuild`, sorts wrong in `.deb`, and fails `validate_versions`; all 5 crates inherit `[workspace.package].version` `(ref: 2026-11-26-desktop-prerelease-versioning @ 14ec8ca)`.
- **Portable Linux glibc `2.34` container & Windows/Linux-only targets:** Never release host-linked Linux binaries (newer distros link newer `GLIBC_*`); compile inside the digest-pinned AlmaLinux 9 container. Official targets are exclusively Windows x64 and Linux x64 `(ref: 2026-12-28-drop-macos-support @ 14ec8ca)`.
- **GPL-3.0-or-later & out-of-process external tools:** All 5 Rust crates and first-party add-ins are `GPL-3.0-or-later` (keeping the MIT header on `addins/shared/excel_press.py` and upstream attributions in `NOTICE`); keep optional/external tools (TeX compilers, future Ink-to-LaTeX plugins) out-of-process `(ref: 2026-12-31-migrate-to-gpl-3-or-later @ 14ec8ca)`.
- **Prevent 100–200 GB `target/` bloat:** Keep `[profile.dev]` at `debug = "line-tables-only"` with `[profile.dev.package."*"]` `debug = false`, and run `python3 scripts/packaging/clean_build.py` when bumping versions so stale workspace hashes are removed while third-party crate caches stay warm `(ref: 2027-01-02-streamline-repo-workflow)`.
