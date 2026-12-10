# Design

## Context

See proposal.md for motivation. The default wgpu and direct software paths share `apps/desktop/src/wgpu_runner.rs`; glow uses eframe. At the start of investigation, the shared runner had a wait/deadline scheduler and shape reuse, but its repaint messages retained only a deadline, discarding egui's cumulative pass number. This difference from eframe's stale-request filtering was a candidate cause, rather than proof of the reported root cause.

The canvas schedules its own caret deadlines. Platform/IME output is processed on UI passes; palette scrolling can request another pass when offsets differ. These are independent candidate sources of wakeups. Settings already use a dirty flag and atomic saves. Existing native icon capture runs an eframe harness with X11 selected, so it bypasses both the production runner and the affected Wayland path.

Exploratory live measurements were not controlled benchmarks: settings changed during several intervals. The final eight-second unchanged-settings sample reported 101-103% process CPU relative to one core and zero process disk-write bytes. Earlier thread samples placed most CPU on the UI thread. On this 16-logical-CPU host, one core is about 6.25% of total CPU capacity. Preserve that distinction in all reports.

The investigation started on KDE Wayland with AMD Vulkan rendering. `/dev/uinput` was readable and writable, but native input automation had not yet been verified. The completed measurements and later user observations are recorded in `benchmark.md`.

The existing GPU policy disables text-cursor blinking, animation time, and shadows for `VirtualGpu` and `Software`. A focused caret is steady in those profiles. `Native` retains the visuals' configured blink behavior. GPU profile and renderer selection are separate; running on a VM or passing `--wgpu` alone does not establish the active caret policy.

The existing `desktop-latex-typing` main spec already conditions canvas blinking
on the active visuals enabling it. This change's renderer delta preserves that
condition and makes the existing steady-caret case explicit.

## Goals / Non-Goals

**Goals:** Attribute idle activity with a repeatable real-input workload, repair measured causes in the production path, and prove reduced work with preserved editor behavior. Keep benchmark collection from generating the I/O being investigated.

**Non-Goals:** Renderer replacement, dependency upgrades, permanent always-on profiling, version bumps, packaging, conversion throughput work, or changing the existing profile-specific caret/animation policy. Do not disable blinking where enabled to conceal a loop, or claim Windows or X11 measurements from a Wayland run.

## Decisions

### 1. Native input automation is a verified prerequisite

Use a development-only uinput-capable tool such as ydotool or an isolated evdev environment. Start with a small move/click/type smoke check against the benchmark window and verify the visible result before collecting data. Keep the tool out of production dependencies. If it cannot operate on this compositor, record the failure and resolve the native input route before claiming an automated benchmark; synthetic egui events alone are insufficient.

Drive only the identified benchmark window, confirm focus and window geometry before typing, and release held keys/buttons on abort. Store screenshots or equivalent visible-state evidence around state transitions, outside measured idle intervals. Fixed coordinates are acceptable only after validating geometry, scale, and target state. Unexpected user input, incorrect focus, or an unverified transition invalidates the affected repetition rather than being counted as idle.

Alternative: extend the headless/icon capture harness only. Rejected as the primary measurement because it misses compositor, clipboard, IME, and production scheduling behavior; retain it for focused regression coverage.

### 2. Isolate state and match the binaries being compared

Create temporary per-run configuration and local-data roots with fixture preferences, an empty document, and no Office session. Verify the actual settings, lock, and IPC paths before launching the run. Preserve the real Wayland runtime directory and display environment. Verify the benchmark PID is the new binary rather than a launch forwarded to an existing instance, and ensure bridge or startup jobs have settled before measurement.

Record source revision, executable hash, build profile, renderer, adapter, GPU profile, blink setting, display protocol, scale, window geometry, theme, zoom, category, focus, background mode, and CPU count. Build the parent revision and final revision with matching release options and animation policies. The installed binary can corroborate symptoms but cannot substitute for a source-matched baseline. Keep workloads identical across both builds.

### 3. Repeat explicit state transitions and idle windows

For each case allow at least five seconds for settling, measure thirty seconds without injected input, and repeat three times. Extend settling when diagnostic counters show pending finite work; do not silently discard an unbounded loop as warmup. Exercise:

| Case | Setup and verification |
| --- | --- |
| Empty focused canvas | Move pointer outside the app; retain canvas focus and the active profile's caret policy: timed blinking when enabled, steady visibility when disabled. |
| Sidebar and palette hover | Park pointer on a control; wait for hover/tooltip transitions to finish. |
| Category sweep | Select every category, including SumsAndBigOps and categories with horizontal overflow; verify each selection before its idle interval. |
| Formula editing | Type fixed LaTeX into the source box, verify the rendered equation, then idle; separately verify canvas keyboard input. |
| Focus loss | Move focus to a controlled neutral window without changing editor contents, then restore it. |
| Minimize/restore | Verify visibility transition and current content on restoration. |

Use the affected native Wayland wgpu path as the primary reproduction. Repeat representative empty, hover, edit, and restore cases on software and glow when supported; report unsupported cases explicitly. Confirm a successful baseline reproduction before drawing a causal before/after conclusion.

### 4. Separate resource accounting from event attribution

An external sampler uses monotonic time and `/proc` deltas for process/thread CPU, disk `write_bytes`, character I/O, syscall counts, and scheduling. CPU percentage uses one core as 100%; any total-machine normalization is separately labeled. Track preferences content and replacements, not only modification time. Character writes and eventfd/socket traffic are not physical disk writes, and kernel write accounting is not a hardware SSD-write measurement.

Add opt-in, bounded in-memory diagnostics around the real runner: input/event class counts, UI passes, repaint causes and originating pass/deadline, stale requests, deadline wakeups, tessellation/paint/present calls, native IME-output changes, and preference flushes. Count actual renderer work separately from requested repaints. Enable identical instrumentation on the baseline and candidate so diagnostic overhead is comparable; confirm the result on the final release with diagnostics disabled as well. Export an explicit atomic checkpoint after each interval, never continuously to a log; use the existing isolated instance IPC channel so a checkpoint does not activate the editor. Also export on clean shutdown. A per-session input ownership lock prevents overlapping native controllers. Benchmark files belong to the harness output directory, not the application preferences directory.

Alternative: infer rendering frequency from `write` counts or debugger snapshots. Rejected as primary evidence because wakeups can be IPC and snapshots do not explain repeated scheduling.

### 5. Let attribution select the smallest repair

First distinguish genuine input, egui animation/caret deadlines, stale repaint requests, palette offset feedback, platform/IME event feedback, and background events. Trace the dominant source until it explains the observed UI-pass rate and CPU use. Test stale-request filtering using pass-generation semantics compatible with valid egui multi-pass follow-up requests; do not discard all requests originating in the preceding pass.

If unchanged IME/platform output creates a feedback loop, suppress only redundant updates while preserving changed cursor geometry, composition state, focus, and scale. If scroll offset comparisons repeatedly schedule work, normalize against the actual clamped state and stop when settled. If caret work persists after focus loss or hiding, gate visual deadlines on native focus/visibility and reset appropriately on restore. Apply these repairs only where measurements or regression cases establish the corresponding cause. No frame cap or hover delay is an acceptable substitute for removing a loop.

Preferences checks must compare effective persisted values so unchanged category selection cannot repeatedly mark settings dirty. Preserve immediate atomic saves for actual edits and pointer-release coalescing for drags.

### 6. Define completion by behavior and comparable evidence

For settled, no-pending-work idle intervals, require zero recurring application file writes and no preferences replacements. Investigate any nonzero disk-write sample by destination; report delayed driver/cache activity separately rather than labeling it a settings regression.

With focus, UI work must be bounded by recorded caret/intentional deadlines instead of continuous redraw. When blinking is disabled, a steady caret must not create blink-only UI deadlines. Without focus, or while minimized with no pending work, visual-only activity must settle. Report CPU distributions and reductions for every case; do not invent a hardware-independent CPU pass threshold or average away a persistently hot category. A reproducible unexplained busy core means the fix is incomplete even if the average improves.

Verify hover, scrolling, typed formula output, undo/redo, caret reset, LaTeX debounce, IME composition/commit, and focus/restore correctness. Use recorded action-to-visible-result timing where available; report unmeasured latency or IME coverage explicitly. Keep regression tests centered on the observed cause plus valid multi-pass/background-event delivery, then run the repository's four mandatory workspace checks.

## Risks / Trade-offs

- Native input tooling may not be accepted by the compositor -> verify the smoke check first and retain explicit failure evidence.
- User input, focus changes, or startup jobs can contaminate results -> verify state, classify input, and invalidate affected samples.
- Instrumentation may alter timing -> bound memory, avoid interval logging, compare equally instrumented builds, and confirm the final plain release.
- Aggressive stale-request or hidden-window filtering can lose valid events -> test multi-pass followups, background completions, activation, and restoration.
- Idle fixes can affect IME and accessibility -> retain semantic updates and record unsupported native coverage instead of claiming it passed.
- CPU and kernel I/O vary with drivers and host load -> preserve raw repetitions and environment metadata; use event attribution and unchanged-file checks alongside CPU summaries.

## Migration Plan

No settings schema migration or production data changes are required. Land benchmark support and the measured repair with focused tests, retain before/after results, and disable profiling by default. Roll back the specific scheduling/platform-output repair if interactive regressions appear; the opt-in benchmark remains useful independently.


## Implementation findings

The native measurements attributed the busy core to empty Wayland preedit
feedback after unchanged IME cursor output. The repair consumes those passive
notifications only after UI handling, and retains meaningful composition,
commits, deletion, changed cursor geometry and scale. Palette offset handling
was not changed. Repaint generation filtering preserves egui's settling pass.

Inactive windows also need nonvisual event delivery: a coalesced native wake is
independent of pending visual repaint requests, and the shared runner services
background events and viewport commands through `run_logic`. The glow path
uses eframe's corresponding `App::logic`. Focused visual caret updates remain
scheduled when blinking is enabled, while native-inactive/minimized/occluded
canvas carets reset. The pre-existing steady caret in VM/software profiles is
preserved, including after restoration.

The installed winit 0.30 Wayland backend implements `focus_window` as a no-op
and ignores `set_minimized(false)`. Native restoration checks therefore use
KWin after verifying hidden IPC delivery; they do not claim unsupported
application-driven focus. Adding a Wayland activation protocol integration is
outside this idle-work change. Synthetic regression tests verify the emitted
activation commands and hidden completion; agent-run Windows/X11 native
validation is unavailable in this session.

Diagnostic exports use a buffered writer and an atomic sibling temporary file.
An early baseline run exhausted the original post-interval checkpoint timeout
after 33 complete, valid measurements; their counters were retained. Remaining
measurements use shorter sessions, with matching native action sequences and
frozen driver snapshots for both binaries. Export buffering and timeout changes
are outside the measured intervals and do not change in-memory event hooks.

## Subsequent Windows VM observation

The user reports low idle CPU on a Windows VM, comparable to Linux, and a
non-blinking caret. No Windows build identity, active GPU profile, quantitative
samples, or matched baseline were supplied. The caret observation is consistent
with the existing VM/software policy, but the active profile is not confirmed.
Record this as qualitative user coverage, separate from the controlled Linux
comparison. Native-GPU Windows and Windows IME/focus/restoration acceptance
remain pending in `docs/KNOWN_ISSUES.md`; no implementation task is reopened by
this clarification of existing behavior and evidence scope.
