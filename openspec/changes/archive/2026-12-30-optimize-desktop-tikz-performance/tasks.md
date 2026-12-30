# Tasks

## 1. Measure the current desktop

- [x] 1.1 Add opt-in counters and timings for scans, layout, undo, vocabulary merges, queries, probes, preview stages, uploads and live resources. Test that disabled diagnostics collect nothing and exported samples omit source and paths.
- [x] 1.2 Add deterministic 100, 1,000 and 5,000-line fixtures, CWL sets and 300/600 DPI raster inputs. Verify expected text, suggestions, pixel dimensions and metadata in isolated tests.
- [x] 1.3 Extend native input replay for editing, completion, scrolling, preview navigation, cancellation and idle recovery. Test rejection of interrupted runs, dropped input and unequal travel. Document and smoke-test the commands alongside the existing desktop benchmark.
- [x] 1.4 Record the instrumented pre-optimization release revision and run unchanged pairs. Deliver a baseline report with observed variation, environment, workload outcomes and ranked costs before changing runtime behavior.

## 2. Optimize code and template editing

- [x] 2.1 Share analysis by active buffer and revision. Extend layout tests to require zero full scans and layouts during settled scrolling and caret movement, and correct invalidation on edits, width, theme, font and scale changes.
- [x] 2.2 Reduce measured scan and wrap costs on local edits. Compare optimized output with fresh analysis after multiline changes, unfinished groups, Unicode, paste and gutter digit transitions. Record the cost comparison if a full scan remains preferable.
- [x] 2.3 Profile history copies and reduce avoidable allocations in block edits and indentation. Verify one-step undo, redo branching, selection direction and Vietnamese IME commits in both editors. Compare long-document edit latency with the baseline.

## 3. Optimize completion and vocabulary discovery

- [x] 3.1 Separate template and code extraction from dependency and symbol merges. Test that coordinate edits cause zero unrelated merges or probes and that changed definitions and package lists update the correct entries.
- [x] 3.2 Reuse one ranked query across key handling and virtual rows. Assert one search per unchanged context and test prefix changes, popup scrolling, same-batch Enter, click acceptance, IME and undo.
- [x] 3.3 Move CWL filesystem work off the UI thread. Test delayed reads, atomic import, removal, failed operations and immediate list and suggestion updates after success using temporary directories.
- [x] 3.4 Coalesce TeX probe requests and bound inactive entries. Test late updates, rapid dependency changes, eviction, missing tools and timeouts with a controlled resolver. Compare cold discovery and warm popup costs.

## 4. Prepare high-DPI previews and handle cancellation

- [x] 4.1 Prepare display pixels in the compilation worker and retain original PNG bytes and natural dimensions. Verify worker execution, correct alpha and dimensions below and above the texture limit, including a limit change before upload.
- [x] 4.2 Prepare supplied non-Edit PNGs asynchronously. Test missing metadata, invalid input and figure replacement. Verify Office Edit still starts exactly one fresh compilation and Insert and typing start none.
- [x] 4.3 Check job ownership and cancellation between stages and at delivery. Use a paused worker to verify typing and Stop remain responsive, cancelled results cannot upload or save, retries work and shutdown cleans up workers.
- [x] 4.4 Verify byte-identical matching PNG export, metadata round-trip, proportional Office width, stale-preview handling and error recovery. Run SVG and TeX export regressions and separate TeX timings from image preparation.

## 5. Optimize preview motion

- [x] 5.1 Synchronize zoom input and header geometry without redundant stable-viewport passes. Count passes per wheel step and test pointer anchoring, resize, bounds, double-click, percentage reset and final zoom persistence.
- [x] 5.2 Reuse preview and checker textures during motion. Verify zero compile, decode, CPU resize and preview upload events during pan and zoom. Compare travel, frame intervals and displayed pixels against reference frames.

## 6. Bound retained resources and idle activity

- [x] 6.1 Release obsolete preview buffers, textures, queries and completed jobs. Repeat 20 fixed preview and tab cycles and check live counts after renderer cleanup, peak memory and settled memory for growth.
- [x] 6.2 Verify tab restoration and figure isolation with tests for draft, selection, undo, matching preview and stale worker delivery. Confirm no TeX invocation solely on tab return.
- [x] 6.3 Trace 30-second settled focused, unfocused and hidden intervals. Eliminate redundant TikZ wakeups and verify caret policy, background completion, prompt restoration and absence of repeated filesystem activity.

## 7. Verify the combined change

- [x] 7.1 Replay at least five valid matched release pairs per available configuration with identical instrumentation. Publish results by OS, adapter and renderer with percentiles, CPU, memory, GPU evidence, exclusions and unavailable coverage. Compare gains with baseline variation and investigate regressions.
- [x] 7.2 Run the complete desktop TikZ suite and native smoke checks for standalone, Office Insert and Edit, input composition, high-DPI display and save. Record verified outcomes and any unavailable environments separately.
- [x] 7.3 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`. Verify zero warnings and run the repository's targeted precommit checks for changed benchmark scripts or dependencies.
- [x] 7.4 Run `openspec validate optimize-desktop-tikz-performance --strict` and verify every added scenario has test or benchmark evidence before closing implementation.
