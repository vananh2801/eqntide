# Native desktop idle benchmark

The benchmark targets the production desktop runner on KDE Wayland. It requires
Python 3 with the system `dbus` and `gi` modules, access to `/dev/uinput`,
KWin scripting, and `spectacle`. No Python extension or production dependency is
installed. `scripts/benchmarks/native_input.py` uses the Linux uinput ABI from
`linux/uinput.h` and short-lived KWin scripts for window/focus/pointer inspection.

Inspect the current session with:

```bash
python3 scripts/benchmarks/native_input.py
```

The driver verifies pointer coordinates after real relative motion, and its
context manager releases every held key/button and destroys its devices on
success or failure. The smoke check selected the isolated editor's source box,
typed `x+1`, and verified both source and rendered equation in a native screenshot.
Benchmark windows are owned by the harness and can be closed automatically.

Resource measurements normalize CPU to one core (100%). Kernel `write_bytes`
counts disk writes attributed to the process; `wchar` and `syscw` also include
sockets and eventfd and must not be labeled disk writes. Measurements are held
in memory and exported outside measured intervals. Preferences are checked by
content and inode as well as timestamps.

## GPU profiles and caret behavior

Record the selected renderer and active GPU profile separately. With automatic
profile detection, inspect the fresh `desktop_gpu.log` under the application's
local-data `logs` directory. The profile controls animation policy as well as
rendering-related adaptations:

| GPU profile | Focused caret policy |
| --- | --- |
| `Native` | Preserve the active visuals' blink setting and timing; edits reset the phase to visible. |
| `VirtualGpu` / `Software` | Blinking is disabled; the focused caret remains steadily visible without blink-only UI deadlines. |

The VM/software policy predates the idle-work repair and applies to both the
canvas and source text cursor visuals. It also disables UI animation time and
shadows. Renderer overrides such as `--wgpu` do not by themselves select the
`Native` GPU profile. `EQNTIDE_GPU_PROFILE` can override profile detection, so
record its value when set; a profile override does not change the renderer.
The override path returns before the startup profile log is written, so an
absent or older log must not take precedence over that explicit override.

Judge focused idle work against the active policy: intentional blink deadlines
are expected only when blinking is enabled. Focus loss suspends canvas caret
animation, and restoration uses the same profile policy. Check a steady caret
for visibility and input response rather than requiring it to blink. OS expose
events and newly arriving work may still cause presentations of a static frame.

## Platform evidence

The controlled comparison and resource collector documented here run on Linux
KDE Wayland. A user has also reported low idle CPU on a Windows VM, comparable
to Linux, and a non-blinking caret. The active Windows build/profile and matched
measurements were not recorded. The caret observation is consistent with the
existing VM/software policy; the qualitative CPU report does not establish a
Windows before/after improvement or native-GPU/IME/focus acceptance.

Windows needs its own native input/resource collector and checks on both VM
and hardware GPU configurations. Keep OS, build, renderer, adapter, GPU profile,
blink setting, scaling, and evidence source with every result. See the pending
Windows checks in [KNOWN_ISSUES.md](KNOWN_ISSUES.md#windows-validation-pending-for-desktop-idle-work-fixes).

## Repeating the native workload

Build a baseline before behavioral repairs, then copy the executable so later
builds cannot replace it. Both compared builds must use identical release options:

```bash
CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build -p eqntide-desktop --release --locked
mkdir -p target/idle-benchmark
cp target/release/eqntide-desktop target/idle-benchmark/baseline-diagnostics
python3 -u scripts/benchmarks/desktop_idle.py --binary target/idle-benchmark/baseline-diagnostics --output target/idle-benchmark/baseline
```

The default workload covers every category and the empty, hover, editing, focus,
and minimize states. Each state settles for five seconds and is measured for
thirty seconds, repeated three times. `--cases empty,formula,focus-loss,minimized`
selects a representative renderer check; `--renderer software` and `--renderer
glow` select alternative backends. `--no-diagnostics` verifies the final plain
release. Shorter `--seconds`, `--settle`, and `--repetitions` values are smoke
checks and must not be reported as the full benchmark.

A temporary profile isolates preferences, local data, lock and IPC paths while
preserving `XDG_RUNTIME_DIR`. The harness verifies the launched PID, isolated lock
and unchanged original preferences, checks focus/geometry and category selection,
and rejects intervals with pointer, focus, geometry or preference changes.
Screenshots precede measured intervals; resource JSON is exported after them.
`EQNTIDE_IDLE_REPORT` opts into bounded in-memory runner counters and UI state;
the application writes that report atomically only at an explicit checkpoint after an interval or after clean shutdown. The
report includes fixture LaTeX source and should only be enabled for benchmark
profiles. It is disabled in normal sessions.

After the repair, selecting the current category keeps editor focus behavior but
leaves preferences untouched. Real category, zoom, and font edits retain atomic
persistence and drag-release coalescing.

The driver tolerates at most two logical pixels of compositor rounding while
checking the parked pointer. Larger movement invalidates the interval. Retain
invalid samples and rerun their cases until there are three valid repetitions;
never include invalid samples in a median. Complete diagnostic buckets are also
checked for unexpected keyboard/button events after the application exports its
report.

Compare collected directories with:

```bash
python3 scripts/benchmarks/summarize_idle.py --before target/idle-benchmark/baseline --after target/idle-benchmark/candidate --output target/idle-benchmark/comparison
```

The summary keeps invalid samples visible and refuses an incomplete comparison.
If repetitions were rerun, pass their additional directories to `--before` or
`--after`. Native Fcitx5/Lotus checks can use `--cases ime-word,ime-commit`;
the VNI fixture types `tie6ng1` and the harness restores the initial activation state. The installed Lotus Smooth mode produces Unicode commits; nonempty protocol preedit behavior is also covered by regression tests. `--cases scroll` exercises
real wheel input over the overflowing LogicSetsSymbols palette. These are additional native
interaction checks; they do not replace the complete baseline/candidate matrix.


Only one harness may own native input at a time; a per-session advisory lock
rejects a second controller before it can launch a window. Do not run native
smoke checks concurrently with a resource benchmark. After each measured
interval, the harness sends `--idle-report` through the existing isolated
instance IPC channel. With diagnostics explicitly enabled, that request exports
an atomic checkpoint without activating or modifying the editor. This keeps
completed counters available if later cleanup is interrupted. Checkpoint writes
are outside measured intervals and are distinct from normal preferences saves.

On winit 0.30 Wayland, `focus_window` is a no-op and `set_minimized(false)` is
unsupported. The extra `restore` case verifies a diagnostic IPC checkpoint while
hidden, then restores via KWin and captures the current equation. It does not
claim that a bare secondary launch can focus a Wayland window. Native activation
commands and hidden result delivery are also covered by focused Rust tests.

For long diagnostic traces, each repetition can run in a separate process with
`--repetitions 1` and a distinct output directory. Pass all three directories to
the summary command. Keep interrupted runs: completed intervals with full
counter coverage remain usable when a later post-interval export fails. The
driver snapshots its exact source files and hashes in every output directory.
Use those snapshots when replaying an older run after collector changes.

## Active palette wheel regression

The `wheel:fit`, `wheel:left`, `wheel:right`, and `wheel:moving` cases inject real
wheel input **during** resource measurement. The first case uses Fractions; the
others use LogicSetsSymbols at the left edge, right edge, or inside the range.
The moving control alternates directions to keep tiles moving without reaching
an edge. Each active interval is followed by a separate five-second recovery
interval with the pointer stationary.

```bash
python3 -u scripts/benchmarks/desktop_idle.py --binary target/palette-wheel/baseline-instrumented --output target/palette-wheel/baseline-wgpu --cases wheel:fit,wheel:left,wheel:right,wheel:moving --seconds 30 --settle 5 --repetitions 3
```

Repeat with the candidate binary, and with `--renderer software` for the software
backend. `--wheel-hz 20` selects the additional high-rate diagnostic probe; the
normal workload uses one notch at 10 Hz. Start with a short smoke run before the
full matrix. Record diagnostic and plain binaries separately, with identical
release settings. Native comparisons use the same harness files, geometry,
scale, adapter/profile, and input cadence.

Spectacle can disturb Wayland pointer delivery even while the editor remains
active. After each pre-interval capture, the wheel workload moves the pointer one
pixel away and back before starting measurement. A dedicated native wheel
counter verifies delivery against requested cadence; missing events invalidate
the interval rather than being reported as low CPU. Diagnostic palette bounds
and offsets also verify fitting and boundary fixtures. Partial first/last
one-second diagnostic buckets are excluded from rates.

Use `summarize_idle.py --cases wheel:fit,wheel:left,wheel:right,wheel:moving` with
the collected before/after directories. Invalid runs remain in the output and
must be rerun. CPU uses one logical core as 100%; UI passes, paints, wheel counts,
and recovery samples distinguish redundant UI polling from actual rendering.

The complementary native interaction check covers both boundaries, the first
inward notch after blocked scrolling, reaching an edge from inside the range,
tile versus empty-space/indicator hover, a 20 Hz input probe, drag versus click,
and a real keyboard edit in the disposable editor:

```bash
python3 scripts/benchmarks/palette_interaction.py --binary target/release/eqntide-desktop --output target/palette-wheel/interaction-wgpu
```

Use `--renderer software` or `--renderer glow` for other backends. Diagnostic
checkpoints and screenshots are taken outside wheel bursts; this check is
functional evidence rather than the full matched CPU benchmark.

The palette repair cancels outward wheel smoothing through a public raw-input
cancel event when the completed palette layout is clamped. An inward event in
the same input batch remains valid, including later events reversing that inward
motion. Geometry is used only for the immediately preceding UI pass, with
category, scale, viewport, enabled/modal state, layer, pointer, and modifier
checks. Wheel motion started outside the palette is left alone. Both the custom
wgpu/software integration and eframe's Glow hook use the same preparation; no
frame limiter or repaint-deadline change is involved.

## Palette wheel measurements (2026-12-10/11)

The matched Linux KDE Wayland runs use one wheel notch at 10 Hz for 30 seconds,
five seconds of preparation and five seconds of separate recovery, with three
valid repetitions per case. CPU is normalized to one logical core. Both
renderers use 115% scale; wgpu uses the Native profile on AMD Radeon Graphics
(RADV RENOIR, Vulkan, Mesa 26.2.8), and software uses the Software profile.

| Renderer | Case | CPU before | CPU after | UI passes/s before | UI passes/s after |
| --- | --- | ---: | ---: | ---: | ---: |
| wgpu | fit | 98.91% | 4.03% | 3037.66 | 52.00 |
| wgpu | left | 98.78% | 6.52% | 1471.38 | 51.31 |
| wgpu | right | 98.74% | 6.72% | 1452.90 | 52.00 |
| wgpu | moving | 26.54% | 25.59% | 60.03 | 60.03 |
| software | fit | 99.91% | 3.49% | 3121.23 | 49.97 |
| software | left | 99.88% | 6.06% | 1504.48 | 49.93 |
| software | right | 99.92% | 6.02% | 1478.90 | 50.00 |
| software | moving | 48.85% | 45.29% | 57.66 | 60.03 |

Blocked cases reduce CPU by 93–96% and UI pass rate by 96–98%. Useful
scrolling retains approximately 60 UI passes/s. The reduced CPU therefore
does not come from slowing useful interaction. Each valid measured interval records zero
process disk-write bytes. One interrupted baseline software interval was
retained as invalid because pointer/window geometry changed; it is excluded
from medians and replacement runs provide three valid samples.

The [compact results](benchmarks/palette-wheel-2026-12-11.json) retain binary
and harness hashes, valid repetition counts, CPU/UI/paint rates, recovery
results, and the excluded interval. Full local artifacts are under
`target/palette-wheel/`, grouped by baseline, candidate, renderer, and comparison.
The user confirmed the fix works on Windows. This is qualitative validation;
Windows build/profile details and matched CPU measurements were not recorded.
The numerical results above apply to the measured Linux host.


The final native interaction check passes all 11 cases on each of wgpu, software,
and Glow, including immediate reversal and canvas Ctrl+wheel after source editing.
The harness waits for draft/render completion and modifier delivery before the
canvas zoom check. The short 20 Hz fitting probe changes CPU from 98.70% to 6.94%.
With diagnostics disabled, the short fitting/left/right checks change CPU from
98.44/98.65/98.66% to 3.17/5.35/5.53%. These supplementary runs are smoke checks,
not substitutes for the complete matrix. All retain the original preferences.

## Interactive frame pacing

Use matched release binaries, identical display scale, window size, GPU profile,
equation and input timing. Record the active refresh rate and compositor. Run
each case three times, alternating build order. Test the default wgpu path,
wgpu with `EQNTIDE_PRESENT_MODE=vsync`, software and Glow. The existing
`desktop_idle.py` driver accepts `--renderer wgpu`, `--renderer software` and
`--renderer glow`. Set the environment override only for the vsync case.

For an interactive check, start a separate test instance with disposable
settings and `EQNTIDE_IDLE_REPORT` set to an absolute output filename.
Focus the canvas, type twelve x characters and send 48 Ctrl+wheel notches
at 25 ms intervals, reversing every six. Wait for the final sharp texture,
verify the source and zoom, and take a checkpoint with the same binary and
profile using `--idle-report`. Verify received wheel counts match across builds.
Use plain scroll immediately after zoom to check that cancelling residual
smoothing preserves fresh input. Check the zoom percentage and canvas scale
together. Repeat with a long expression, then cover, restore and minimize the
window. Use only synthetic documents because the diagnostic state includes
the equation source.

Analyze each report separately. For example, after recording a wgpu run under
`target/frame-pacing`, run the following command.

```bash
python3 scripts/benchmarks/frame_pacing.py target/frame-pacing/final-wgpu-0.json --renderer wgpu --workload typing-and-zoom
```

Use `--start` and `--end` for half-open ranges of whole seconds. Exclude
partially recorded buckets for steady-state rates. Retain the full report
for total work and input counts. Reject truncated traces or unmatched input
when comparing response times. Compare these measurements separately.

- `ui-work` measures an editor UI pass on every renderer. A layout pass
  may be discarded before painting. This is the common metric for Glow.
- `frame-work` measures the custom runner from input preparation through
  platform output and any painting. It excludes cached exposures and includes
  unchanged UI frames. `paint-present` measures backend calls, including
  exposure handling. These metrics are unavailable for eframe-managed Glow.
- `wheel-to-next-paint` is the time from event delivery to completion of
  the next paint call. Multiple events can share a paint. This is a proxy
  for response time and cannot identify the physical scanout or prove which
  pixels changed. A paint may also be caused by a caret or exposure.
- `over_budget` counts samples longer than one period at 60, 120 and 144 Hz.
  Use actual displays and compositor timestamps to confirm missed refreshes.
  Idle gaps between presentations are intentional.

The editor consumes raw zoom and numeric steps and cancels leftover wheel
smoothing before the next input batch. Canvas zoom uses the previous pass's
hit region when the window, scale, sidebar, layer and editor state allow it.
A changed layout uses current geometry and can request a layout retry to
include the updated footer in the same presentation. Wheel saves start
immediately on a serial worker with one replaceable pending snapshot.
Explicit preference writes and shutdown drain it first. Software exposures
can reuse buffers whose age falls within the run of identical presentations.
