# Design

## Context

See `proposal.md` for motivation and the spec delta for the behavior contract. This change needs a design because the CPU symptom crosses input smoothing, hover state, and native repaint scheduling.

Observed source behavior:

- `palette_ribbon.rs` always creates a horizontal wheel-enabled scroll area, even when `max_offset == 0`. It disables rubber banding and kinetic decay, clamps offsets, and attaches tooltips to tiles.
- Locked egui 0.37.0 smooths wheel input separately from scroll-area kinetic motion. Its pending wheel delta can request immediate repaints; its tooltip path can also request immediate repaints while scrolling. Clearing the public per-frame smooth delta does not necessarily cancel the private pending wheel state.
- The custom wgpu/software runner still runs `App::draw_ui` on requested frames but skips tessellation and presentation when shapes and textures are unchanged. Immediate repaint deadlines are serviced immediately. This can plausibly allow faster UI polling when nothing moves; present/vsync pacing is not yet established as the causal difference.
- Palette tests check offsets, geometry, and interaction. The existing native benchmark's `scroll` setup sends a single wheel burst, then waits before sampling idle resources. It does not measure sustained wheel input.
- Existing diagnostics provide `ui-pass`, repaint causes, deadlines, redraw, tessellation, and paint counts. Wheel delivery currently falls into `native-other`; add a dedicated wheel counter and diagnostic palette geometry/offset state where needed, reusing the existing UI-pass counter.

## Goals / Non-Goals

**Goals:**

- Identify the source of excess work with matched native input and monotonic resource measurements before choosing the repair.
- Bound redundant processing at a fitting palette and at either boundary while retaining smooth useful scrolling and immediate direction reversal.
- Keep diagnostics bounded and opt-in, and preserve the runner's ability to skip unchanged presentation.

**Non-Goals:**

- A global FPS cap, arbitrary sleeps, rendering unchanged frames to obtain vsync, or disabling smooth scrolling/tooltips across the application.
- A library upgrade/fork, new production dependency, palette redesign, or a general input/runner rewrite.
- Claims about Windows or unavailable renderers based on Linux measurements.

## Decisions

### 1. Diagnose with input delivered during the measured interval

Reuse `NativeInput`, `exclusive_input`, isolated `Session`, and `/proc` accounting from the existing benchmark. Add active wheel workloads rather than relabeling the current idle-after-scroll case. Keep input injection and sampling in a coordinated timed loop; the current `scroll()` helper sleeps 150 ms, so account for or separate that pacing to avoid silently missing the intended cadence.

Start with a short smoke run, then use 3 valid repetitions with 5 seconds of preconditioning, 30 seconds of active input, and a separate 5-second recovery window. Deliver one notch at 10 Hz using monotonic deadlines; record intended and delivered event timing and skip invalid timing runs. Use the same workload and harness revision for baseline and candidate. Include a short 20 Hz diagnostic comparison to distinguish input-proportional work from free-running polling.

| Case | Preparation and actual input | Expected observation |
| --- | --- | --- |
| Fitting | Fractions, verified width fits; wheel each direction | Offset stays zero; bounded UI work |
| Moving control | LogicSetsSymbols, verified overflow; alternate short directions away from both edges | Tiles actually move throughout the sampled control interval |
| Left boundary | Reach zero, then continuously wheel outward | Offset stays zero; no redundant polling |
| Right boundary | Reach maximum offset, then continuously wheel outward | Offset stays at maximum; no redundant polling |
| Reach boundary | Start inside the scroll range, continue outward through the edge | Moving phase transitions cleanly to bounded blocked work |
| Reverse | After repeated blocked input, inject one inward notch | Offset changes on the next input without draining old outward motion |
| Recovery | Stop injection, keep pointer fixed | UI returns to normal hover/timer behavior |

Repeat the blocked cases over a tile and empty palette space, and over the indicator strip where present. Include a run after the tooltip has appeared and one before it appears to isolate tooltip polling. Verify actual overflow and offsets instead of assuming them from a category name or screenshot alone. Setup and screenshots stay outside measured windows.

Measure application CPU normalized to one logical core, UI frames/passes, incoming wheel events, immediate repaint causes, deadline/redraw counts, tessellation and paint/present counts. Keep per-interval totals and recovery samples in memory; export checkpoints after measurement. Record OS/session, binary and harness hashes, build options, backend, GPU profile/adapter, scale, window size, category, pointer position, offsets, and tooltip state when available. Keep expected injected wheel events distinct from unexpected keyboard/button/pointer activity in interval validation.

Alternative rejected: testing only synthetic UI frames would miss event-loop pacing; testing only idle after wheel would miss the reported active-input symptom.

### 2. Choose the narrowest causal repair after the baseline

Implement a palette-scoped no-op wheel policy based on current viewport bounds, offset, and intended direction. It must handle both zero scroll range and outward input at either boundary, including a gesture that reaches the edge. Apply it at the earliest effective input stage supported by public APIs; preserve inward input and events for other controls.

Use diagnostic evidence to choose the concrete mechanism:

- If pending wheel smoothing drives the repeated passes, stop scheduling or accumulating useless outward motion at a point that actually controls the pending work. A late `smooth_scroll_delta = 0` or disabling the scroll area alone is insufficient evidence of repair.
- If tooltip waiting adds immediate polling, retain tooltip suppression/timing using finite deadlines or palette-scoped handling rather than repeated unchanged UI requests.
- If the custom runner amplifies unchanged wheel updates, add only the scheduling behavior needed for this case, with focused tests proving independent background, input, caret, and viewport deadlines remain timely. Do not suppress arbitrary immediate repaint requests on the basis of unchanged shapes alone.

The baseline and a focused causal probe must identify which paths need changes. Keep the diagnosis and final selected mechanism in this design during apply. If public integration points cannot implement the policy without a broader library change, report that concrete limitation and revise the plan before expanding dependencies.

Alternative rejected: a blanket frame limiter would conceal unnecessary work and could delay unrelated input. Forcing paint would defeat the existing rendering optimization. Canceling only the zero-range case would leave boundary scrolling broken.

### 3. Verify work and behavior separately

Add deterministic regression tests with explicit time and wheel phases for fitting, both edges, reaching the edge, and reversing direction. Check repaint requests over time as well as offsets, using the integration level where the causal repair lives. Verify tooltip deadlines settle and input with no movement does not insert a tile. Keep existing smooth scroll, drag, fade-strip, atlas reuse, and click tests.

For performance acceptance, compare paired baseline/candidate medians on the same machine and build configuration. The engineering target is at least 50% less application CPU and UI-pass rate in each blocked case that reproduces excess polling. This is a measurement target, not a portable CPU guarantee. Cases already near idle must remain within observed repeat-to-repeat noise. A high UI-pass-to-wheel-event ratio must be explained and the wheel/tooltip-driven polling removed; a CPU decrease caused only by slower useful interaction does not pass. Do not claim success when the baseline symptom did not reproduce.

Inward reversal must change offset on the next delivered inward wheel event. Recovery must return to the pre-wheel hover CPU/pass envelope within 1 second, allowing a normal tooltip transition or Native-profile caret deadlines. Moving control scrolling and keyboard/click responsiveness must remain comparable to baseline, with no new backlog. Preserve offset clamping, three rows, fades, and warm atlas reuse at 100%, 125%, and 200% scale in deterministic tests; native runs record their actual scale.

Run the native matrix on wgpu and software backends and a representative Glow check when available. Use actual keyboard input after blocked scrolling to edit a disposable equation; verify tile clicks and dragging too. Perform the same fitting/both-edges/reverse/recovery checks on the reported OS when accessible; retain missing platform coverage explicitly.

## Risks / Trade-offs

- Dropping valid wheel input after resize/category changes or pointer movement -> derive eligibility from current geometry, respect overlays/disabled UI and modifier ownership, and test transitions.
- Accumulated outward smoothing delays reversal -> test the first inward event after a long blocked stream and avoid canceling inward deltas with obsolete outward work.
- Global scheduling changes delay background delivery or normal animations -> prefer palette scope and require deadline/background regression checks if the runner changes.
- Measurement itself causes repaint, disk I/O, or focus changes -> reuse bounded diagnostics and isolated profiles; take screenshots/checkpoints outside measurement and rerun invalid samples.
- A renderer fails to reproduce the symptom -> report its result separately; select a reproducible backend/platform for causal confirmation rather than treating non-reproduction as proof of repair.

## Migration Plan

No data migration is required. Keep a copied baseline executable before behavioral changes, compare it with the candidate built using identical release options, and retain workload/evidence with the result. Revert the scoped input/scheduling change if interaction regresses; benchmark additions can remain for diagnosis. No packaging or release is part of this change.

## Verification results

The public integration point is raw input preparation, shared by the custom wgpu/software runner and eframe's Glow hook. Completed, enabled palette geometry records direction and clamped bounds. Outward input at a blocked boundary becomes a zero-delta `TouchPhase::Cancel`, ending egui's private pending wheel smoothing. When useful motion reaches an edge, the next pass cancels the old remainder before new inward input. Later events in the same batch may reverse already accepted inward motion. Eligibility checks cover the previous pass, category, viewport/scale, enabled/modal state, pointer/layer ownership and modifiers. Motion started outside the palette is never armed for cancellation.

No runner scheduling change was necessary: task 2.4 is not applicable to scheduling. The runner calls the shared input preparation hook and counts native wheel delivery; it does not change FPS limits, background delivery, caret policy, or repaint deadlines. The deterministic repeated-wheel regression was observed to fail with preparation disabled and passes with the repair. Tests cover fitting/both edges, first inward events and batches, other controls/modifiers, stale/disabled geometry, overlays, terminal phases, DPI, tooltip recovery, and existing palette behavior.

The complete comparison uses three valid repetitions for each fitting/left/right/moving case on wgpu and software, with the same harness, release options (LTO off, 16 codegen units), 10 Hz input, 30-second active intervals, five-second preparation and five-second recovery. The host is Linux KDE Wayland at 115% scale. Wgpu uses Native profile on AMD Radeon Graphics (RADV RENOIR, Vulkan, Mesa 26.2.8); software uses Software profile. One software baseline interval affected by pointer/window changes is retained as invalid; replacement runs supply three valid repetitions. All original preferences remain unchanged.

| Renderer | Case | Median CPU/core before | After |
| --- | --- | ---: | ---: |
| wgpu | fitting | 98.91% | 4.03% |
| wgpu | left boundary | 98.78% | 6.52% |
| wgpu | right boundary | 98.74% | 6.72% |
| wgpu | moving | 26.54% | 25.59% |
| software | fitting | 99.91% | 3.49% |
| software | left boundary | 99.88% | 6.06% |
| software | right boundary | 99.92% | 6.02% |
| software | moving | 48.85% | 45.29% |

Blocked CPU falls 93–96% and UI-pass rate falls 96–98%, exceeding the 50% engineering target. Useful scrolling retains about 60 UI passes/s. Stationary-pointer recovery returns to ordinary idle/caret behavior. Each valid measured interval records zero process disk-write bytes.

Native interaction checks pass 11 cases per renderer on wgpu, software and Glow, including immediate boundary reversal, tile/empty/indicator positions, drag versus click, tile insertion, typing `x+1`, and subsequent canvas Ctrl+wheel. The input harness re-enters the pointer after Spectacle capture to restore Wayland delivery, verifies delivered native wheel cadence, and waits for draft completion/modifier delivery before the zoom check.

A short 20 Hz fitting probe changes CPU from 98.70% to 6.94%. With diagnostics disabled, short fitting/left/right checks change CPU from 98.44/98.65/98.66% to 3.17/5.35/5.53%. These are supplementary smoke checks. The user subsequently confirmed the fix works on Windows. This is qualitative validation: build/GPU profile details and matched Windows CPU measurements were not recorded, so no quantitative Windows performance claim is made.

`docs/benchmarks/palette-wheel-2026-12-11.json` retains compact evidence, binary/harness hashes, profile logs, repetition counts, rates and excluded samples. Full local artifacts remain under `target/palette-wheel/`, including original and instrumented baselines, the final candidate, raw reports/screenshots, comparisons, native interaction checks, high-rate probes and plain runs. `docs/DESKTOP_IDLE_BENCHMARK.md` documents replay commands. Mandatory fmt, clippy with warnings denied, workspace tests, rustdoc with warnings denied, Python compile/tests (106 tests, four platform skips), and strict OpenSpec validation pass. No version bump, packaging or release was performed.
