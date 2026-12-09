# SVG icon verification and benchmark

## Environment and method

- Baseline: `b59e4ad9ab4d860158c7ad0ff15d30dca38b3578`, isolated checkout at `/tmp/eqntide-svg-baseline` with the same opt-in benchmark harness.
- Linux Fedora 45, AMD Ryzen 7 7730U (16 logical CPUs), 7.1 GiB RAM; native Vulkan adapter AMD Radeon Graphics / RADV RENOIR, Mesa 26.2.8.
- Release flags for both builds: `CARGO_BUILD_JOBS=2 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`. These override the repository's LTO release defaults equally for reproducible local measurements.
- Three alternating process runs per implementation, 140 records per run: five display scales, two themes, all 13 categories plus About. Each record has one cold UI/tessellation sample and eight warmed UI/tessellation and software-paint samples after four settling frames.
- Raw JSON, logs, binaries, machine information, and screenshots are under `/tmp/eqntide-svg-results/`. The final comparison reruns without concurrent compilation or GPU capture.
- Cold UI startup includes font/icon creation and tessellation; it is not OS process-launch-to-first-present latency. Software timings include the production software renderer's cached rasterization/blit work, without window-system presentation. GPU texture bytes below are RGBA accounting, not a vendor VRAM counter. Primitive counts are batching proxies, not instrumented GPU draw calls or timestamp queries.

## Reproduction

```bash
CARGO_BUILD_JOBS=2 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  EQNTIDE_ICON_BENCH_DIR=/tmp/eqntide-svg-results/repeat \
  cargo test -p eqntide-desktop --release --locked icon_rendering_benchmark -- --ignored --nocapture

WINIT_X11_SCALE_FACTOR=1 EQNTIDE_ICON_CAPTURE_BACKEND=wgpu \
  EQNTIDE_ICON_CAPTURE_DIR=/tmp/eqntide-svg-results/wgpu \
  cargo test -p eqntide-desktop --locked native_icon_capture -- --ignored --nocapture --test-threads=1
# Repeat the native command with backend=glow and its own output directory.
```

The baseline checkout receives only the identical benchmark harness and module registration before measurement; product code remains at the baseline revision. Saved executable harnesses and `/tmp/eqntide-svg-results/run_comparison.py` repeat both implementations without rebuilding during timed runs.

## Results (initial implementation)

Numbers below read baseline -> SVG. Texture values are the maximum simultaneously retained internal icon RGBA bytes across editor categories at that scale, including the two-category working set. Timing percentiles pool the same categories/themes across three runs; these are observed measurements, not portable performance promises.

| Scale | Icon RGBA MiB | Cold UI p95 ms | Warm UI p50 ms | Software paint p50 ms |
|---|---:|---:|---:|---:|
| 100% | 9.62 -> 0.71 | 18.37 -> 3.93 | 0.216 -> 0.223 | 0.278 -> 0.281 |
| 125% | 9.62 -> 1.21 | 14.74 -> 3.90 | 0.224 -> 0.231 | 0.408 -> 0.411 |
| 150% | 9.62 -> 1.67 | 15.92 -> 4.16 | 0.236 -> 0.237 | 0.576 -> 0.561 |
| 200% | 9.62 -> 2.86 | 19.98 -> 4.63 | 0.308 -> 0.293 | 3.305 -> 2.674 |
| 300% | 9.62 -> 6.43 | 16.31 -> 5.25 | 0.348 -> 0.332 | 8.915 -> 7.837 |

| Scale | Warm UI p95 ms | Software paint p95 ms |
|---|---:|---:|
| 100% | 0.277 -> 0.288 | 0.311 -> 0.312 |
| 125% | 0.288 -> 0.310 | 0.499 -> 0.510 |
| 150% | 0.370 -> 0.344 | 1.799 -> 1.283 |
| 200% | 0.539 -> 0.479 | 5.813 -> 5.208 |
| 300% | 0.616 -> 0.543 | 12.369 -> 11.011 |

- Median cold first UI frame at 100%: **23.39 -> 4.95 ms**. The largest observed SVG cold frame across all categories/scales/About was 11.04 ms, below the proposed 50 ms category target.
- Warm UI and software-paint p50/p95 stay within the proposed 10% / 1 ms noise-floor allowance at every tested scale in the final isolated comparison.
- Every measured warm frame uploaded **zero icon/texture pixel bytes**. The separate counter regression also verifies zero SVG rasterizations for unchanged sizes, theme/tint changes, and still-cached categories.
- Tessellated primitive counts match baseline per category/theme/scale (maximum 142); atlas batching is preserved. This does not measure GPU shader duration or exact driver draw-call counts.
- First 100% editor-frame process RSS: median **43.8 -> 28.8 MiB**. Peak RSS across the cumulative five-scale/all-category/software-renderer sweep: **173.7 -> 178.6 MiB**. RSS includes code, fonts, framebuffers, software primitive caches, allocator retention, and transient work; it must not be equated to icon texture bytes or extrapolated to native GPU processes. Cache-bound tests verify old texture handles are released, but total RSS is not guaranteed to fall at every DPI/workload.
- Release application size: **33.72 -> 34.80 MiB**, an increase of 1.08 MiB (3.2%). The lockfile adds 16 packages; resvg font discovery/text/raster-image features are disabled.
- Initial baseline release test build took 6m46s including cold dependencies, while subsequent changed builds reused dependencies. These builds are not comparable clean-build measurements, so no clean-build speedup claim is made. A dependency-warm SVG application rebuild took 18.72s; a subsequent no-op build took 0.31s. Exact logs retain lock-wait/compiler costs.


## Visual and compatibility verification

- Generated all 524 SVGs with Inkscape and confirmed no artwork changed; catalog/source/hash checks pass.
- Software screenshots cover complete 1058x570 logical views at 100%, 125%, 150%, 200%, and 300%, in both themes, including Fractions, Functions, Integrals, Greek, and About.
- Native Vulkan and OpenGL captures each cover the same 50 combinations. At 100%, 125%, and 150% the complete minimum window is captured. At 200% and 300% the compositor clamps the window to 1920x988 physical pixels: these captures verify visible icons at the requested scale, but cannot establish complete minimum-window layout. Full-window verification at those scales uses offscreen software output. Each backend's `captures.json` records the exact dimensions and limitation.
- Visual inspection checks neutral/selected icon colors, sidebar stroke weight, small status icons, palette placeholders and lettering, integral arrows, logo colors, and clipping. A black-mask issue found during screenshot review was fixed and covered by the `currentColor` white-mask regression.
- Windows/macOS native rendering is unavailable on this Linux host. GPU execution time, actual per-process VRAM allocation, and native cold-launch-to-first-present latency are not directly instrumented; no claim is made for those metrics.

## Results after pre-archive review

Review found and fixed a fractional-DPI painting defect: a 33-pixel cached palette image could be painted into 32 pixels at 125%. `SvgImage` now preserves the cached pixel extent while keeping logical widget sizes fixed, including sidebar/status icons, shortcut previews, and the logo. Explicit accessibility labels and selected states remain intact.

The final reviewed executable and original baseline executable were then run alternately three times each, without concurrent build or GPU capture. These are fresh observations, so absolute timings naturally differ from the initial run above. Durable aggregate results and executable hashes are in [review-benchmark.json](review-benchmark.json); raw samples and fresh screenshots are under `target/svg-icon-review/` (untracked build output).

| Scale | Cold UI p95 ms | Warm UI p50 ms | Software paint p50 ms |
|---|---:|---:|---:|
| 100% | 20.58 -> 4.31 | 0.236 -> 0.229 | 0.301 -> 0.291 |
| 125% | 14.41 -> 4.00 | 0.244 -> 0.241 | 0.438 -> 0.419 |
| 150% | 15.83 -> 4.30 | 0.279 -> 0.258 | 0.927 -> 0.608 |
| 200% | 20.89 -> 4.90 | 0.347 -> 0.321 | 4.215 -> 3.203 |
| 300% | 16.91 -> 5.80 | 0.418 -> 0.352 | 10.418 -> 8.595 |

All warm frame p50/p95 values satisfy the design's 10% / 1 ms noise-floor allowance; every measured warm texture upload is zero. Resource accounting remains the same because the fix changes painting bounds, not cached raster sizes. These timings are CPU measurements; GPU shader duration and native cold-launch latency remain uninstrumented.

Source checking also now reports a missing palette SVG without a traceback, rejects malformed desktop SVG XML, and removes obsolete generated Rust chunks when catalog size decreases. Each behavior has a passing regression test. Final workspace results are 689 Rust tests passed (7 ignored), and 96 Python tests run (92 passed, 4 skipped).

## Checks

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo test --workspace --all-targets --locked`: 689 passed, 7 intentionally ignored, zero failures. The newly ignored benchmark/native-capture tests were run explicitly as described above.
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`: passed.
- `cargo deny --all-features --workspace --locked check advisories licenses bans sources`: advisories, licenses, bans, and sources passed without policy changes.
- Python syntax compilation and discovery: 96 tests run, 92 passed and 4 environment/platform skips; palette and Tabler/Ribbon source checks passed.
- Native wgpu capture: passed, 50 images plus dimensions manifest. Native glow capture: passed, 50 images plus dimensions manifest; both retain the explicit compositor limitations above.
- Full palette regeneration preserved all existing SVG artwork; all 524 assets rasterize successfully. Cache counters, two-set eviction, current-scale sizes, premultiplied alpha, full-color logo, and constrained atlas pages have dedicated passing regressions.
- Native/Ribbon PNG/ICO consumers retain their original artwork and formats. This change does not migrate settings or bump the version. The commit series separates desktop rendering, asset tooling and packaging checks, and the specs/archive.
- `openspec validate use-svg-desktop-icons --strict`: passed; all 18 tracked tasks are complete.
