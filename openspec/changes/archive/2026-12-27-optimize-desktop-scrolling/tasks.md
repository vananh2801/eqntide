# Tasks

## 1. Establish comparable baselines

- [x] 1.1 Add opt-in counters for layout builds, tile preparation, filter passes, popup geometry and offset, rasterizations and uploads. Test that disabled tracing has no per-frame allocation and enabled traces preserve input behavior.
- [x] 1.2 Extend the Linux benchmark with the workloads in design.md. Verify that an unchanged endpoint with zero travel, interrupted input and truncated traces fail validation.
- [x] 1.3 Add a Windows 10 VM replay and process sampler. Verify target window, injected and received wheel counts, actual renderer and CPU normalization in a smoke run.
- [x] 1.4 Document both replay procedures and GPU counter sources in the benchmark guide. Test a report with missing GPU data and verify that it displays unavailable rather than zero.
- [x] 1.5 Record pre-optimization release runs on Linux and the Windows 10 VM. Verify at least three valid samples per case, isolated settings, matching viewport geometry and separate active, blocked and recovery intervals.

## 2. Phase 1 — Reduce repeated UI work

- [x] 2.1 Share prepared category geometry and ordered sources between palette layout and icon lookup. Test all categories against the original ordering and verify no rebuilds or icon uploads during stable scrolling.
- [x] 2.2 Restrict tile preparation to intersecting columns plus the bounded margin. Test the count in a narrow viewport, partially visible columns, full scroll width and trailing matrix tools.
- [x] 2.3 Preserve stable identities and accessible actions across clipping. Test hover, tooltips, focus, press-drag-release, click, resize, DPI, category and icon-style transitions.
- [x] 2.4 Reuse the latest shortcut filter results and invalidate them on relevant changes. Test search, language, filtering, assignment, clearing, conflict resolution, reset, reload and empty results after scrolling.
- [x] 2.5 Replay active palette and category menu workloads. Record before/after counters in the benchmark notes and verify that scrolling the menu alone triggers no full table search.

## 3. Phase 2 — Isolate wheel input

- [x] 3.1 Share the validated boundary handling between native and eframe input paths. Run existing palette wheel tests and add coverage for stale geometry, disabled controls, modal layers, focus loss, modifier changes and reversals in a single batch.
- [x] 3.2 Protect shared dropdowns and the fixed Save menu. Test both popup directions, fitting lists, top and bottom limits, immediate reversal, unchanged parent offsets, selection, Escape and outside dismissal.
- [x] 3.3 Test touchpad phases, scrollbar drag, close and reopen, pointer transfer and fresh Ctrl/Command wheel input. Verify that no residual motion moves the new target and every fresh action reaches it.
- [x] 3.4 Check Settings, Palette Shortcuts, canvas and source suggestions and the pin picker for repeated blocked updates. Record findings and add regression tests for reproduced cases, preserving outer scrolling, keyboard reveal and pin drag auto-scroll.
- [x] 3.5 Replay blocked and recovery cases at 10 and 20 Hz. Document the update and paint counts and verify return to the expected idle profile without moving the pointer.

## 4. Phase 3 — Reduce rendering cost where measured

- [x] 4.1 Profile UI work, tessellation, uploads, software rasterization and presentation separately. Record phase comparisons and test that scrolling a settled palette leaves equation rasterization and upload counts unchanged.
- [x] 4.2 Remove any confirmed redundant rendering work while preserving required paints. Verify exposure handling, pending visual deadlines and concurrent edits with runner regression tests.
- [x] 4.3 If software rasterization dominates, prototype localized redraw and compare with full redraw at matched animation times. Test unknown buffer age, failed presentation, resize, DPI, background, caret, tooltip and popup transitions. Document the decision and retain full redraw if savings or parity are unproven.
- [x] 4.4 Verify backend parity for wgpu, software and Glow where available. Record measured GPU activity with counter scope and mark unsupported measurements explicitly in the benchmark notes.

## 5. Integration verification

- [x] 5.1 Repeat matched release comparisons on Linux and the Windows 10 VM. Report median relative CPU change against the 30% goal separately for moving palette and moving dropdown, GPU findings, input counts, distance, p95 timings, recovery and any missed targets.
- Deferred 5.2 per user request. Physical 60, 120 and 144 Hz display checks are outside this change. Keep the existing scheduler tests and input comparisons.
- [x] 5.3 Run the repository precommit checks and `openspec validate optimize-desktop-scrolling --strict`. Verify formatting, lint, tests, documentation and change validation pass.
