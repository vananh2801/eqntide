# Design

## Context

In `desktop/src/app/gpu.rs` (`register_fonts`), `eqntide-desktop` registers `JetBrainsMono-Regular.ttf` as the primary font in `egui::FontFamily::Monospace`, which is used by the `LaTeX source` `TextEdit` (`desktop/src/app/canvas.rs`) and the inline `\command` popup (`desktop/src/app/keyboard.rs`).

`epaint` `0.37.0` delegates text shaping to `harfrust::Shaper::shape(buffer, harfrust::ShapeOptions::new())` with no API in `FontTweak`, `FontData`, `TextOptions`, or `TextFormat` to pass OpenType feature overrides (such as `-calt`). Because `JetBrainsMono-Regular.ttf` defines its programming ligatures under the `GSUB` `calt` feature, `harfrust` applies them unconditionally. See `proposal.md` for user-facing motivation.

## Goals / Non-Goals

**Goals:**
- Ensure every adjacent ASCII sequence in `egui::FontFamily::Monospace` (e.g., `|=`, `->`, `<=`, `>=`, `!=`, `\\`) renders as separate, literal monospace glyphs without ligature substitution.
- Preserve JetBrains Mono v2.304 single-glyph outlines, metrics, hinting, and SIL OFL 1.1 licensing.
- Keep `assets/fonts/` and native installer staging free of unreferenced `.ttf` binaries.

**Non-Goals:**
- Forking or patching `epaint` / `egui` to expose OpenType feature flags.
- Adding a Settings toggle to switch ligatures on or off at runtime.
- Changing `Nunito-Regular.ttf` (`Proportional`) or `STIXTwo*` math/preview fonts.

## Decisions

### 1. Embed official `JetBrainsMonoNL-Regular.ttf` instead of modifying TTF tables or `epaint`
- **Choice:** Point `register_fonts` (`desktop/src/app/gpu.rs`) to `../../../assets/fonts/JetBrainsMono-2.304/JetBrainsMonoNL-Regular.ttf` (already present in the repo; `GSUB features: []`).
- **Rationale:** `JetBrainsMonoNL` is JetBrains' official "No Ligatures" build from the same `v2.304` release, with identical single-character geometry, advance widths, line metrics, and `OFL.txt` license, specifically intended for environments without OpenType `calt=0` controls.
- **Alternatives considered:**
  - *Stripping `calt` from `JetBrainsMono-Regular.ttf` via `fonttools`:* Produces a locally modified font binary that is harder to audit against upstream releases.
  - *Patching `epaint` to configure `harfrust` features:* Unnecessary maintenance burden and conflicts with keeping upstream crates unmodified.
  - *Bundling both fonts behind a Settings toggle:* Increases binary and installer payload (~274 KiB extra) for behavior that is counterproductive when editing literal LaTeX syntax.

### 2. Remove unused `JetBrainsMono-Regular.ttf` and update packaging references
- **Choice:** Delete `assets/fonts/JetBrainsMono-2.304/JetBrainsMono-Regular.ttf` and update `NOTICE` plus `tests/python/test_native_integration.py` (`test_staged_fonts_exclude_pdfs_and_keep_licenses`) to assert `JetBrainsMono-2.304/JetBrainsMonoNL-Regular.ttf`.
- **Rationale:** `scripts/package_native.py` copies `assets/fonts/` recursively (excluding `*.pdf`) into the packaged `fonts/` stage; keeping unused `.ttf` files would ship dead assets in installers.

## Risks / Trade-offs

- [Reversibility if a ligature option is ever wanted later] → Mitigation: `JetBrainsMono-Regular.ttf` remains recoverable from git history or the upstream `JetBrainsMono-2.304` release archive.
- [Stale file-path references in tests or attribution] → Mitigation: Update `NOTICE` and `tests/python/test_native_integration.py` alongside `desktop/src/app/gpu.rs`, and verify both `cargo test` and the Python packaging test pass.
