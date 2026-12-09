# Tasks

## 1. Baseline and rasterization foundation

- [x] 1.1 Capture the current release-build baseline for startup, first/warm category visits, frame CPU time, process RSS, texture bytes/pages, draw calls, binary size, and build time; deliver a reproducible comparison record with revision, machine/backend, scales, and measurement commands as described in design.md.
- [x] 1.2 Add the minimal SVG rasterizer dependency and internal shared rasterization module; verify all current bundled SVGs parse/rasterize without font discovery or external resources, premultiplied alpha is handled correctly, and `cargo deny --all-features --workspace --locked check advisories licenses bans sources` passes without policy changes.
- [x] 1.3 Implement physical-size calculation and pixel-aligned image placement helpers with focused tests covering 100%, 125%, 150%, 200%, and 300% scales, positive dimensions, alpha edges, and logical-size preservation; verify targeted desktop tests pass.

## 2. Internal UI icons and logo

- [x] 2.1 Replace the 28 UI PNG lookups with embedded SVG artwork and bounded current-scale texture caching; preserve white tint masks and sidebar stroke/viewBox variants, with tests proving physical texture dimensions, cache reuse across tint/state changes, and obsolete-scale cleanup.
- [x] 2.2 Migrate the About logo to its color SVG and current-size cache; verify gradients, 80-DIP layout, and cache invalidation using targeted tests and visual inspection.
- [x] 2.3 Adapt existing sidebar/status/secondary-view icon assertions and document SVG cache ownership near the implementation; verify unchanged navigation actions, accessibility names, button geometry, theme tinting, and disabled states through the existing desktop layout/navigation suites.

## 3. Palette source mapping and runtime atlases

- [x] 3.1 Extend the palette generator/checker with deterministic catalog-to-SVG mapping, checksums, and a standard Rust embedding module; add coverage/staleness tests and verify generation/check mode preserve all 524 current SVG artworks, canonical source mappings, optical centering, and outlined typography.
- [x] 3.2 Replace fixed atlas loading and App state with lazy current-scale category atlases and a two-category LRU working set; verify startup prepares only the initial category, warm revisits reuse texture IDs, eviction releases resources, and DPI loops retain no obsolete-scale variants.
- [x] 3.3 Implement physical atlas packing, transparent padding, UVs, and maximum-texture-side page splitting; verify tiny imposed texture limits and high DPI produce complete, unclipped icon coverage with atlas batching rather than one texture per tile.
- [x] 3.4 Integrate category atlas drawing into the existing palette ribbon without changing layout, scrolling, drag suppression, tooltips, or template insertion; adapt the palette/theme/input regression tests and verify all categories at the minimum window size.
- [x] 3.5 Document category cache lifetime, page limits, and deterministic source generation alongside the affected modules/tool instructions; verify documented generator/check commands run as written and targeted Python/desktop tests pass.

## 4. Asset pipeline cleanup and compatibility

- [x] 4.1 Remove desktop-only PNG outputs, committed palette PNG/UV data, and obsolete manifest consumers after migration; update generator tests and relevant docs/CI references, and verify `rg` finds no remaining runtime dependency on removed artifacts.
- [x] 4.2 Keep Office/WPS Ribbon exports, mirrored icons, native PNG/ICO exports, license notices, and packaging behavior intact; verify asset checks, existing Python Ribbon/package regressions, and the affected packaging reference checks pass without changing add-in behavior.
- [x] 4.3 Compile changed Python files with `python3 -m py_compile <changed-files>` and run `python3 -m unittest discover -s tests/python -p "test_*.py"`; verify a normal locked desktop build consumes committed SVG metadata without invoking a system SVG conversion executable.

## 5. Integrated quality and performance verification

- [x] 5.1 Compare Light/Dark screenshots at 100%, 125%, 150%, 200%, and 300% using the available wgpu, glow, and software backends; deliver a visual review record covering status-bar details, sidebar weight, palette lettering/arrows/placeholders, logo, and minimum-size clipping, explicitly listing unavailable platform/backend checks.
- [x] 5.2 Repeat the release baseline exercise and deliver before/after CPU, memory, texture/page/upload, draw-call, startup, category latency, binary-size, and build-time measurements; verify deterministic cache gates and investigate/resolve misses against design.md's proposed cold/warm performance targets before marking this task complete.
- [x] 5.3 Read and follow `.agents/skills/eqntide-precommit/SKILL.md`, review the complete implementation diff, and pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` with zero warnings, plus applicable dependency/asset checks.
- [x] 5.4 Validate the completed change with `openspec validate use-svg-desktop-icons --strict` and reconcile the proposal/design/specs with final implementation and recorded verification results; verify all tracked tasks have concrete evidence before handing off for archive.
