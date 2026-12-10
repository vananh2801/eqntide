# Desktop idle benchmark evidence

## Status

The matched comparison is complete: 60 valid thirty-second intervals after
five-second settling for each build (twenty cases, three repetitions). Focused
CPU medians fell from 98.15–99.54% to 0.72–0.92% of one logical core. The empty
canvas median fell from 99.54% to 0.72%, approximately 6.22% to 0.045% of total
capacity on this 16-logical-CPU host. All 120 measured intervals had zero kernel
`write_bytes`, zero preference flushes, and unchanged preferences fingerprints.

See the [per-case comparison](comparison.md), [compact distributions and
I/O counters](comparison-summary.json), and [baseline summary](baseline-summary.json).
Alternative-backend, diagnostics-disabled, IME, scroll and intermediate undo/redo checks are complete. See [coverage table](coverage.md) and [coverage details](coverage-summary.json).

## Reproduction and attribution

Environment: KDE Wayland, AMD Radeon Graphics (RADV RENOIR), Vulkan, Mesa 26.2.8, scale 1.15. CPU percentages use one logical core as 100%. The baseline is HEAD `37cee8caf8b4250e80d1f524a5579755ca8b42e1` plus opt-in instrumentation; both compared builds use release optimization with LTO off and 16 codegen units.

Startup adapter logs identify these profiles and the corresponding pre-existing
caret policies. Renderer choice and GPU profile are recorded separately:

| Measured path | GPU profile | Focused caret policy |
| --- | --- | --- |
| Matched baseline/candidate Vulkan | `Native` | Blinking enabled. |
| Software coverage | `Software` | Steady visible caret; blinking disabled. |
| Glow coverage | `Native` | Blinking enabled. |
| Wgpu coverage without diagnostics | `Native` | Blinking enabled. |

The VM/software policy disables blinking, animation time, and shadows and was
not introduced by this repair. Lack of blink-only UI passes under that policy
is expected; OS exposes may still present cached primitives. The renderer
coverage table describes these configurations rather than comparing identical
animation workloads across all backends.

The six-state native smoke used five seconds of settling and three-second measurement windows (one repetition). All six intervals were valid and had zero kernel-attributed disk writes. Screenshots verify real LaTeX input and the rendered fraction.

| Smoke case | CPU/core mean | Disk bytes |
| --- | ---: | ---: |
| empty | 101.09% | 0 |
| category:SumsAndBigOps | 101.10% | 0 |
| formula | 101.08% | 0 |
| canvas-input | 101.09% | 0 |
| focus-loss | 0.67% | 0 |
| minimized | 0.00% | 0 |

Across the entire smoke process, including setup and cleanup:

- `ui-pass`: 126883
- `paint-present`: 145
- `ime-preedit-empty`: 63954
- `ime-output-unchanged`: 126852

The repeated empty preedit events accompany unchanged IME output. `egui-winit` refreshes the native IME cursor area whenever input events are nonempty; Wayland commits that cursor rectangle and Fcitx5/Lotus responds with another empty preedit. The UI had already consumed the event, so suppressing that redundant platform refresh breaks the feedback path without dropping text or composition commits.

Palette offset feedback was not the dominant recorded cause; palette layout was left unchanged. Repaint-generation filtering also removes fulfilled requests while retaining the valid settling pass. It is separately regression-tested rather than claimed as the sole cause of the busy core.

Regression tests failed on the extracted original behavior for empty-preedit feedback, old repaint generations, native-inactive caret work, and unchanged category persistence. They pass after the corresponding repairs. Meaningful preedit, commit, surrounding deletion, text input, and changed cursor geometry remain available to platform handling.

## Reproduction files

- [Benchmark procedure](../../../../docs/DESKTOP_IDLE_BENCHMARK.md)
- [Diagnostic-only baseline patch](benchmark-instrumentation.patch)
- [Smoke resource samples](../../../../target/idle-benchmark/baseline-smoke-final/resources.json)
- [Smoke event counters](../../../../target/idle-benchmark/baseline-smoke-final/diagnostics.json)
- [Smoke rendered fraction](../../../../target/idle-benchmark/baseline-smoke-final/0-2-formula.png)

The diagnostic-only patch was checked with `git apply --check` against the baseline revision. Raw full-run data will remain under `target/idle-benchmark/`, with compact final results retained here.


## Hidden-window behavior

Targeted tests cover focused caret timing, native-inactive/minimized/occluded
caret reset, due LaTeX parsing and result application through nonvisual logic,
background wake coalescing, and activation commands independent of bridge
availability. The final binary also passed a real-input edit hidden before the
180ms debounce elapsed and displayed `x+1` after compositor restoration:
[probe evidence](../../../../target/idle-benchmark/hidden-native-final2/evidence.json)
and [restored screenshot](../../../../target/idle-benchmark/hidden-native-final2/restored-formula.png).
The diagnostic checkpoint was processed while the native window remained
minimized. Native timing here confirms the transition and final contents;
action-to-visible latency was not quantitatively benchmarked.

On this winit 0.30 Wayland backend, application-driven focus/unminimize is
unsupported. KWin restores the window after hidden IPC delivery. Native
reported-occlusion transitions and Windows/X11 controlled native acceptance
were not measured by the agent; reported occlusion is covered by targeted
tests. The separate user-reported Windows VM observation below has a narrower
evidence scope.


A targeted nonvisual caret-reset test exposed an additional restoration edge
case: no UI pass may occur between native focus loss and restoration. Resetting
the phase in `process_background` fixes that path. The test failed before the
one-line repair ([failure log](../../../../target/idle-benchmark/caret-reset-before.log)).
Earlier candidate measurements are retained as preliminary evidence; the final
comparison uses only the rebuilt binary containing this correction.


## Final matched workload

Both binaries used the same release options and measured event hooks. The
baseline's diagnostic export originally exceeded its post-interval timeout
after 33 complete intervals. Those intervals have full counter coverage; the
remaining twenty and seven intervals ran in shorter sessions. The final
candidate replays the same case order and session boundaries with the frozen
baseline driver. Export buffering in the candidate operates outside measured
intervals. In-memory hooks and collection settings remain the same.

Baseline raw directories:
[33 intervals](../../../../target/idle-benchmark/baseline/resources.json),
[20 intervals](../../../../target/idle-benchmark/baseline-repetition3/resources.json),
[7 intervals](../../../../target/idle-benchmark/baseline-repetition2-tail/resources.json).
Final candidate raw directories:
[33 intervals](../../../../target/idle-benchmark/candidate-final-chunk1/resources.json),
[20 intervals](../../../../target/idle-benchmark/candidate-final-chunk2/resources.json),
[7 intervals](../../../../target/idle-benchmark/candidate-final-chunk3/resources.json).
Each directory includes diagnostics, screenshot evidence and exact driver
source/hash snapshots. The [environment manifest](../../../../target/idle-benchmark/environment.json)
and [final source fingerprints](../../../../target/idle-benchmark/candidate-source-sha256.json)
identify the candidate worktree at measurement time and both binaries.

The final candidate has no invalid intervals. Earlier interrupted and disturbed
candidate attempts are retained under `target/idle-benchmark/` as preliminary
evidence and are excluded from the comparison. An earlier baseline attempt
without complete counters is also excluded (`baseline-interrupted`).

UI pass rates fell from approximately 1,889–3,372/s to 1.59–1.66/s in focused
cases, with no empty-preedit feedback during settled intervals. Paint/present
calls do not fall in every case: focused medians are about 3.4/s before and
4.5–4.6/s afterward. Existing compositor-triggered presentations of cached
primitives remain; the repaired hot loop was UI/event processing, not a matching
rate of actual paints. No frame cap or input delay was introduced. Focus loss
has zero UI passes, with remaining compositor redraw/present requests recorded
separately; minimized intervals have zero UI and paint work.

Empty-canvas character writes fell from approximately 52.65 KiB/s to
0.025 KiB/s, while kernel disk-write accounting stayed at zero for both builds.
This is consistent with the measured Wayland/IME and event-loop wake traffic;
character I/O includes IPC and eventfd and is not evidence of SSD writes.
The reported continuous idle disk-write symptom was not reproduced as kernel
file-write activity. Re-selecting the active category did cause an unnecessary
preferences save and is separately repaired and regression-tested.


## Backend and interaction coverage

Each representative backend case settled for five seconds, then measured thirty
seconds, with three valid repetitions per case. Software and glow each have
twelve valid intervals. The final wgpu release with `EQNTIDE_IDLE_REPORT` absent
also has twelve valid intervals, with no diagnostic report created. One plain
idle interval disturbed by pointer movement is retained and excluded, and its
replacement is in `coverage-plain-empty-rerun`.

Glow initially changed its normal window dimensions after its first scale/minimum
size negotiation. No interval was measured in that failed attempt
(`coverage-glow-startup-failed`). The current driver waits for a stable normal
window at the required minimum before accepting coordinates. The original
baseline/candidate comparison retains its identical frozen driver snapshots;
this readiness correction affects later backend coverage only.

Native Fcitx5/Lotus Smooth mode with VNI produced `tiếng` and `tiếng ` on all
three backends, verified in source state and rendered screenshots. Nonempty
protocol preedit and surrounding-delete preservation are covered by focused
Rust tests; this input method delivers native Unicode commits. Wheel input
visibly shifted the overflowing LogicSetsSymbols palette on all three paths.
The native edit probes captured each intermediate source:
`\frac{x+1}{2}` -> `\frac{x+1}{2}y` -> undo -> `\frac{x+1}{2}` -> redo ->
`\frac{x+1}{2}y`. All probes passed with render/parse work settled.

Raw interaction folders are `input-final-{wgpu,software,glow}` and
`edit-final-{wgpu,software,glow}` under `target/idle-benchmark/`; every edit probe
includes screenshots and `evidence.json`. Quantitative action-to-visible latency
was not measured. Agent-run Windows/X11 acceptance and native reported-occlusion
transitions remain unmeasured. Glow has UI-pass instrumentation but no native paint/present hook;
the diagnostics-disabled release intentionally records external resources only.

## Subsequent user-reported Windows VM observation

The user reports that Windows idle CPU is low on their VM, comparable to Linux,
and that the caret does not blink. No Windows build identity, renderer, active
GPU profile, numeric samples, or matched baseline were recorded. This provides
qualitative Windows VM coverage; the controlled Linux CPU percentages and
before/after reduction must not be assigned to that Windows observation.

A steady focused caret is consistent with the existing `VirtualGpu`/`Software`
policy, although the profile on that VM is not confirmed. Native-GPU Windows,
Windows IME composition/commit, focus/DPI changes, and minimize/restore acceptance
remain pending in [KNOWN_ISSUES.md](../../../../docs/KNOWN_ISSUES.md#windows-validation-pending-for-desktop-idle-work-fixes).
The report does not change the measured comparison data or completed task count.


## Verification

The scoped diff was reviewed against `eqntide-precommit`: unsafe-code guards,
narrow visibility, module boundaries, English comments, declaration order and
atomic sibling temporary-file writes are preserved. All mandatory checks pass
with no Rust warnings:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --all-targets --locked`: 738 passed, 7 ignored
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
- Changed Python files compile; Python discovery: 103 tests, 4 skipped
- `openspec validate reduce-desktop-idle-work --strict`

[Verification manifest](verification.json) records the final binary hash and
commands. Detailed gate logs are under `target/idle-benchmark/`. Rust source
fingerprints did not change after those gates or during the final comparison.
The later Python readiness adjustment was compiled and passed full Python
checks. The existing Python SVG inventory assertion was updated to account for
six already-tracked batch-control source SVGs without generated PNG variants;
no icon assets were rewritten by this change.
