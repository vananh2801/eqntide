# Proposal

## Why

With `epaint` `0.37` shaping UI text via `harfrust::ShapeOptions::new()`, OpenType `calt` contextual alternates are enabled by default and `epaint` exposes no API to disable OpenType features per font or text run. As a result, `JetBrainsMono-Regular.ttf` merges adjacent LaTeX source characters such as `|=`, `->`, `<=`, `>=`, and `!=` into single programming ligatures, obscuring the literal ASCII characters entered in the `LaTeX source` editor and inline command popup. Switching to the official `JetBrainsMonoNL-Regular.ttf` ("No Ligatures") variant already placed in `assets/fonts/JetBrainsMono-2.304/` preserves identical monospace metrics and single-glyph outlines while disabling ligature substitution.

## What Changes

- Update `register_fonts` in `desktop/src/app/gpu.rs` to embed `assets/fonts/JetBrainsMono-2.304/JetBrainsMonoNL-Regular.ttf` instead of `JetBrainsMono-Regular.ttf` for `egui::FontFamily::Monospace`.
- Remove the unused `assets/fonts/JetBrainsMono-2.304/JetBrainsMono-Regular.ttf` file so `scripts/package_native.py` stages only the 6 active `.ttf` fonts into packaged archives and installers.
- Update the JetBrains Mono file path references in `NOTICE` and the staging regression test `test_staged_fonts_exclude_pdfs_and_keep_licenses` in `tests/python/test_native_integration.py`.

## Capabilities

### New Capabilities

<!-- None: disabling font ligatures via the official No-Ligatures font variant does not introduce a new capability. -->

### Modified Capabilities

<!-- None: no spec-level behavior changes (`skip_specs: true` in `.openspec.yaml`). Existing `desktop-ui-theme` monospace sizing and `desktop-latex-typing` behavior remain unchanged. -->

## Impact

- Affected files: `desktop/src/app/gpu.rs`, `assets/fonts/JetBrainsMono-2.304/JetBrainsMonoNL-Regular.ttf`, `assets/fonts/JetBrainsMono-2.304/JetBrainsMono-Regular.ttf`, `NOTICE`, and `tests/python/test_native_integration.py`.
- Embedded desktop binary shrinks slightly (`208,576` bytes vs `273,900` bytes for the monospace asset).
- No crate dependencies, CLI behavior, bridge protocol, or settings schema changes.
