# Pre-archive review

Reviewed on 2026-12-09 against the current working tree and the declared SVG icon scope.

## Fixed findings

1. **Fractional DPI resampling.** Reproduced a cached `50x33` palette icon painting at `50x32` pixels at 125%. Added `SvgImage` to keep logical allocation separate from exact physical paint dimensions, and used it consistently for UI icons, palette tiles, shortcut previews, and About. Explicit button accessibility metadata preserves labels and selection. New tests cover 120%, 125%, 150%, 175%, and 200% as well as visible shortcut artwork.
2. **Missing SVG crashes validation.** The palette source checker hashed files before checking for missing sources. It now returns a clear missing-file diagnostic and nonzero status without a traceback; covered with an isolated filesystem regression.
3. **Malformed desktop SVG accepted by Python checking.** Replaced substring detection with XML/root validation; covered with malformed XML in a temporary directory.
4. **Obsolete generated chunks retained after catalog shrinkage.** Source generation now removes only obsolete `part_*.rs` generated modules; a temporary-directory regression verifies the retained/new module and removal.

## Verification

- Fresh workspace fmt, clippy with denied warnings, all-target tests, rustdoc with denied warnings, dependency audit, Python discovery, and icon/source synchronization checks pass.
- Workspace: 689 passed, 7 ignored. Python: 92 passed, 4 environment/platform skips (96 total).
- Tests requiring loopback/Unix sockets and user-session service validation ran outside the restricted sandbox; their fixtures remain isolated. No test or dependency policy was weakened.
- Three alternating release benchmark runs per executable; see `benchmark.md` and durable `review-benchmark.json` for results and measurement limits.
- Repeated native Vulkan and OpenGL capture for the reviewed painter: both passed, 50 images each. Compositor-clamped high-DPI views are explicitly recorded rather than treated as full-window verification. Final capture metadata checks both width and height; all recorded full-window classifications were verified on both axes.
- Reviewed cache eviction/DPI transitions, alpha/tinting, logical geometry, atlas page limits, generated source coverage, and retained native/Ribbon exports. No remaining blocking finding in this scope.

## Finalization

Synced both declared capability deltas and validated all 39 main specs. Verified that every delta is fully applied, unrelated requirements and existing Purpose text are preserved, and all 18 tracked tasks are complete. Archived as `2026-12-09-use-svg-desktop-icons`. The local commit series separates desktop rendering, asset tooling and packaging checks, and the synchronized specs/archive. No release tag or publish is included.
