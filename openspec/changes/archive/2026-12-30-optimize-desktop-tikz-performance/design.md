# Design

## Context

See proposal.md and specs/desktop-tikz-editor/spec.md. The working tree at 32653df contains the enhanced editor introduced in c2911c0 after v1.17.3. TikZ in v1.17.0 already had a background compiler, image texture, repeated checkerboard and background zoom persistence. Comparing these releases directly would mix feature and performance differences.

Inspection identified several candidates for measurement. The existing layout cache already reuses settled text and paints visible line numbers. A changed buffer triggers a full scan and styled layout job. Vocabulary synchronization re-extracts both sources and merges all layers on a code revision. Popup preparation and drawing can each filter, clone and sort the same candidates. After worker decode, the UI can still resize and convert every pixel. Ctrl+Wheel requests another UI pass to synchronize the header. Their relative costs remain unmeasured.

## Goals / Non-Goals

Keep input, required UI state and final texture submission on the UI thread. Make repeated work depend on changes to the relevant inputs. Preserve the shared editor interactions, existing renderer policies and all compilation, save and Office contracts.

Exclude a custom text editor, new renderer, speculative TeX compilation, persistent caches, lower output DPI and artificial input throttling. External TeX runtime is measured separately and remains outside the optimization target.

## Decisions

### 1. Establish reproducible evidence first

Extend the opt-in diagnostics under `apps/desktop/src/perf/` and the native benchmark approach in `docs/DESKTOP_IDLE_BENCHMARK.md`. Use the same instrumentation on both builds. Buffer counters in memory and export outside timed intervals. Never log user source, paths or clipboard content. Isolate settings and use generated fixtures.

| Workload | Replay and verify |
| --- | --- |
| Editing | 100, 1,000 and 5,000 lines, short and wrapped rows, Vietnamese labels, edits near both ends, block operations and undo. Verify text and selection. |
| Completion | Empty and populated CWL directories, broad and narrow prefixes, scroll and accept, change template dependencies. Separate cold discovery from warm navigation. |
| Motion | Scroll code, drag preview and zoom through the supported range. Record delivered input, actual travel, final zoom and header, including blocked edges and recovery. |
| Preview | Replay fixed PNGs at 300 and 600 DPI, including one beyond the texture limit. Separately exercise real TeX, failure, Stop and Office Edit. |
| Lifecycle | Repeat 20 preview and tab cycles with fixed inputs. Sample live resources after each cycle and 30 seconds of settled focused, unfocused and hidden state separately. |

Use a warm-up followed by at least five valid paired repetitions, alternating build order. Record OS, revision, window, refresh, scale, backend, adapter, GPU profile, blink policy and tool versions. Compare wgpu, software and Glow separately where available. Keep VM, native GPU and OS results distinct. Exclude interrupted or unequal replays with reasons.

Measure input receipt to the first UI update reflecting it, frame intervals, UI passes and presentation attempts separately. Report p50/p95 and sample counts, process CPU normalized to one core, peak and settled resident memory, live texture bytes, child process costs, actual disk writes and GPU activity where observable. Distinguish estimates from device measurements. Use 16.7 ms at 60 Hz as a motion target and show the 120/144 Hz budgets as references. A UI timestamp cannot establish display latency.

Require deterministic work counts and functional parity in tests. For native comparisons, establish repeatability with unchanged builds first. Report paired differences against that variation. Retain optimizations with a repeatable gain in the targeted latency or resource metric and no reproducible regression in input, motion or settled resources. Investigate noisy or conflicting results before claiming improvement. Fixed timing assertions in CI would conflate host load with correctness.

### 2. Separate source changes from viewport changes

Keep egui TextEdit and its paragraph reuse. Use a distinct buffer identity for code and template plus a revision for actual mutations, including paste, undo, IME commit, programmatic edits and figure replacement. Share the current analysis across gutter, layout and completion. Preserve wrap width, scale, font atlas, spacing and palette invalidation. Keep one active measured layout and avoid accumulating a layout per revision.

Profile hanging-wrap work and the history clone in `editing.rs` separately. Reuse unchanged wrapped rows where profitable. If scanning dominates, resume at a known safe boundary and reuse a suffix only when text and parser state converge, including multiline options and following arguments. Fall back to a complete scan on uncertainty. Compare against full analysis after every test edit. A line-only parser loses cross-line context. Keep single-step edits and redo branching even if egui requires some history copying.

### 3. Reuse the active completion query

Track code and template definitions and dependencies independently. Compare extracted symbols and dependencies before rebuilding bundles or merging CWL, package and local entries. Advance the vocabulary generation when visible entries or insertion semantics change. Keep one active query keyed by figure, buffer revision, caret/selection and vocabulary generation. Share ranked indices between keyboard routing and the virtual popup. Resolve acceptance against the latest edit in a batch. A cache for every prefix would retain unnecessary strings.

Read and parse managed CWL files off the UI thread and publish complete snapshots through the existing event sender. Preserve atomic imports and make a successful change visible immediately on publication. Coalesce discovery into one active batch and the latest outstanding dependency set. Retain existing file bounds, timeouts and missing-tool behavior. Limit inactive probe entries by evicting least recently used inactive results. Check generations before publication so an obsolete batch cannot revive removed symbols.

### 4. Prepare a display image independently of the export

Capture the renderer limit with the request. Keep original tagged PNG bytes and natural dimensions derived from the original pixels and DPI. Move limit-based resizing, color conversion and shared PNG allocation into the worker. Drop temporary pixel buffers as soon as possible. Send the prepared image through the existing completion event. Verify job identity, cancellation and the current renderer limit before upload. If the limit shrank, prepare again from retained bytes off-thread without invoking TeX.

Apply the same preparation boundary to supplied non-Edit PNGs, including Base64 and metadata handling. Office Edit with nonblank source continues to ignore the supplied raster and compile once. Preserve explicit refresh, stale-source indication and exact source matching before save. Never reuse a displayed thumbnail for export.

Check cancellation between expensive stages and at delivery. A codec call may finish before cancellation is observed. Keep Stop asynchronous, suppress late results and retain cleanup on shutdown. Avoid dropping a joining worker in an interactive figure switch. Keep ownership of retiring jobs until completion and bound outstanding work. Uploading directly from workers would complicate renderer lifetime and cancellation.

### 5. Keep navigation and idle work local

Resolve wheel input against the preview viewport before drawing its percentage when geometry is known. Preserve pointer anchoring, clamping, double-click reset and final background persistence. Allow a corrective pass for changed geometry. Measure ordinary zoom steps for redundant passes. Keep the checkerboard and preview textures across motion.

Retain the active draft, undo state and last successful matching data across tab switches. Release replaced textures, obsolete results and dismissed suggestion lists. Start with one retained preview to avoid repeated upload on return. Verify the renderer frees retired textures after presentation. Use event delivery and existing caret deadlines instead of polling. Only consider evicting the hidden display texture if measured memory savings justify re-upload latency.

## Risks / Trade-offs

- Stale analysis or suggestions after asynchronous updates → Compare against fresh results and test delayed delivery, switching buffers, IME and undo.
- Large overlapping pixel buffers → Track peak bytes during preparation and live resources after renderer cleanup. Allocator retention alone does not establish a leak.
- A faster path changes output or input travel → Reject mismatched runs and compare original PNG bytes, metadata, physical sizes and UI outcomes.
- Missing native or GPU counters → Record coverage gaps and keep controlled fixtures separate from real input and compiler measurements.

## Migration Plan

Land diagnostics and baseline fixtures first. Evaluate editor, vocabulary, preview and navigation changes independently against the same baseline, then verify the combined result. Revert any regressing subsystem independently while keeping its regression tests and measurement tools. No settings, template, document or protocol migration is required.
