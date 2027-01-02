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

The controlled before/after idle comparison runs on Linux KDE Wayland. Matched
Windows 10 VM idle measurements (`Software` profile at 125% scale) and native
Windows 10 functional checks (focus/steady caret, minimize/restore, IPC
activation, preference persistence, and `EVKey64` / Unicode Vietnamese input
with deletion and undo/redo) are recorded below; a Windows before/after
regression pair on a physical hardware-GPU host and Windows built-in Vietnamese
TSF preedit IME checks remain pending.

Keep OS, build, renderer, adapter, GPU profile, blink setting, scaling, and
evidence source with every result. See the remaining hardware-GPU Windows
follow-up in
[KNOWN_ISSUES.md](KNOWN_ISSUES.md#windows-validation-pending-for-desktop-idle-work-fixes).

### Windows 10 VM idle and functional verification (2027-01-02)

- **Environment:** `Microsoft Windows 10 Home Single Language` `10.0.19045`
  (Build `19045.6456`, `22H2`), `AMD Ryzen 7 7730U` guest with `12` logical
  processors, `1920 × 1080` at `125%` scale (`120` DPI, `1058.4 × 570.4` logical
  viewport), `Red Hat VirtIO GPU DOD controller` (driver `100.103.104.30200`).
- **Binary:** Release `eqntide-desktop.exe` (`1.18.0`, commits
  `1166905`/`aeedfe3`, SHA-256
  `ca84a17e04af93f9078208735ca5fe52ceb9000a2761c19ae0c5f4ffe2661eb1`).
- **Renderer probes (`desktop_gpu.log`):**
  - Default (auto) and `--software`: `profile=Software backend=Software
    device_type=Cpu ppp=1.25` (auto-routed away from DX12 WARP; steady caret
    policy with `blink = false`, animations and shadows disabled).
  - `--wgpu`: `profile=Software backend=Dx12 device_type=Cpu name="Microsoft
    Basic Render Driver" driver="10.0.19041.5794" driver_info="" ppp=1.25`
    (DX12 WARP software adapter; still `Software` profile / steady caret).
  - `--glow`: Unsupported on this VM — fails cleanly at startup with
    `egui_glow: OpenGL: egui_glow requires opengl 2.0+.` in `desktop_error.log`.
- **Isolation:** User `%APPDATA%\eqntide\EqnTide\config` was backed up before
  each run and restored with SHA-256 parity afterward; test runs used a clean
  `settings.1.18.0.json` and `EQNTIDE_IDLE_REPORT` checkpoints outside measured
  intervals.

**Matched idle benchmark (default `Software` renderer, 5 s settle + 30 s measure × 3 valid repetitions):**

| Case | Valid reps | Median CPU % (1 logical core) | Median IO write bytes (`GetProcessIoCounters`) | `settings.1.18.0.json` (SHA-256 & mtime) | Median UI passes/s | Median paints/s |
| --- | :---: | ---: | ---: | --- | ---: | ---: |
| `empty` | 3/3 | 0.000% | 0 | Unchanged (3/3) | 0.000 | 0.000 |
| `formula` (`\frac{x+1}{2}`) | 3/3 | 0.000% | 0 | Unchanged (3/3) | 0.000 | 0.000 |
| `hover` (palette tile) | 3/3 | 0.000% | 0 | Unchanged (3/3) | 0.000 | 0.000 |
| `focus-loss` (Notepad fg) | 3/3 | 0.000% | 0 | Unchanged (3/3) | 0.000 | 0.000 |
| `minimized` (`SW_MINIMIZE`) | 3/3 | 0.000% | 0 | Unchanged (3/3) | 0.000 | 0.000 |

All 15 intervals passed pointer, foreground/minimize, geometry, formula, and
zero-unexpected-input validation (`0` CPU ticks across 30 s, guest timer
resolution ~0.052 percentage points; `0` UI passes and `0` paints across all 29
complete diagnostic seconds per interval). A single 5 s settle + 30 s probe on
`--wgpu` (`Dx12` WARP, `formula`) likewise recorded `0.000%` CPU, `0` IO write
bytes, `0.000` UI passes/s, and `0.000` paints/s.

**Native Windows 10 VM functional checks (default `Software` renderer, 125% scale):**

- **Focus loss/restoration & steady caret:** Switching to Notepad updated
  `focused = false`; refocusing restored `focused = true` with a steady visible
  caret and immediate canvas typing (`x+1`).
- **Minimize & restore:** Minimizing (`IsIconic = true`) and restoring displayed
  the active equation (`\frac{x+1}{2}` after 30 s minimized idle; `x^2+y^2=1`
  with `draft_dirty = false` in the functional check) immediately.
- **IPC single-instance activation:** Launching a secondary `eqntide-desktop.exe`
  while unfocused (behind Notepad) or minimized exited cleanly (`exitCode = 0`),
  preserved the single primary PID, restored the minimized window, and brought
  EqnTide to the foreground.
- **Preference persistence:** Switching `Fractions` -> `Scripts` and `Scripts`
  -> `Fractions` flushed and updated `settings.1.18.0.json` atomically
  (`preference-flush` delta `= 1`, SHA-256 changed); re-clicking the active
  category (`Scripts` × 3) left SHA-256 and mtime unchanged (`preference-flush`
  delta `= 0`).
- **Vietnamese input / IME + Undo/Redo:** The VM only has the `en-US`
  (`0409:00000409`) Windows keyboard layout installed (no Windows built-in
  Vietnamese TSF preedit IME `vi-VN`), while `EVKey64` (`Type=1` VNI,
  `UseIME=0`) is active. Real keystrokes `\text{tie6ng1}` were intercepted by
  `EVKey64` and committed cleanly as `\text{tiếng}`; `SendInput(KEYEVENTF_UNICODE)`
  committed `x\text{ Bước 1 đến 2}` (`draft_dirty = false`, crisp canvas/source
  rendering), Backspace cleanly deleted Vietnamese diacritic characters
  (`x\text{ Bước 1}`), and `Ctrl+Z` / `Ctrl+Y` undid and redid cleanly in both
  the source box and canvas (`a+b` -> `a+` -> `a+b` -> `a+`). Windows built-in
  Vietnamese TSF preedit composition and physical hardware-GPU (`Native`
  profile) Windows validation remain pending.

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

## Active palette and dropdown replay

Use two locked release builds with the same instrumentation, compiler, flags and display configuration. Keep the original executable before applying optimizations. Run on a quiet host. Record the commit, OS, compositor, refresh configuration and VM configuration alongside the reports. Do not run the two builds concurrently.

### Linux

Use a dedicated empty X11 or rootful Xwayland session with XTEST, a private session bus, python-xlib and psutil. The script drives the session pointer. It refuses an occupied display and stops on focus loss. Each process gets temporary configuration and data directories. Use an output directory dedicated to each experiment.

```sh
python3 scripts/benchmarks/scroll_replay.py /path/to/before results --renderer vsync --events-per-step 2 --gpu /sys/class/drm/card1/device/gpu_busy_percent
python3 scripts/benchmarks/scroll_replay.py /path/to/after results --renderer vsync --events-per-step 2 --gpu /sys/class/drm/card1/device/gpu_busy_percent
```

The example uses the observed pair of nonzero inputs per XTEST wheel step on the private Xwayland server. Determine the ratio with a short calibration and freeze it for both builds. The default is one event per step. Confirm the GPU device against the adapter log first. AMD's sysfs value measures utilization across the device, including the compositor. Omit the flag if unavailable. Use `--renderer software`, `--renderer glow` or `--renderer wgpu` for separate runs. Glow exposes UI timing only. Discard truncated intervals even when CPU appears low.

The default cases alternate within Logic, Sets & Symbols and the Keyboard Shortcuts category selector. Repeat with `--cases palette-fit,palette-start,palette-end,dropdown-start,dropdown-end` at `--hz 10` and `--hz 20`. Each case uses 30 seconds and three repetitions. Recovery excludes the first second after input, allowing the last movement to settle. Compare cumulative travel and accepted input as well as p95 UI time, wheel-to-paint time, frame intervals and process CPU per logical core. Inspect raw traces for changes to the category, list location and viewport. A stationary window with zero received motion cannot establish savings.

### Windows 10 VM

Use an interactive desktop with EqnTide closed. Copy the two instrumented executables as `before.exe` and `after.exe` beside `scroll_replay.ps1` in a writable folder. The script uses the current guest desktop and moves its pointer. Leave the window unobscured and let it retain focus. Run from a fresh PowerShell process in that directory.

```powershell
powershell.exe -NoProfile -File .\scroll_replay.ps1 -Seconds 5 -Repetitions 1
powershell.exe -NoProfile -File .\scroll_replay.ps1
```

If the VM disables local scripts by default, review the benchmark script and verify it matches your checkout. For that trusted copy only, run `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scroll_replay.ps1 -Seconds 5 -Repetitions 1` as a normal user. This option applies only to the new PowerShell process. Leave machine and user policies unchanged. If Group Policy blocks the script, use an administrator-approved test environment.

Verify the smoke report first. The process uses temporary settings with both diagnostic environment variables set. The test reads the normal GPU log for backend identification. The guest sampler divides process CPU seconds by elapsed wall seconds and multiplies by 100. It validates foreground ownership and wheel counts and stores JSON and raw traces in a timestamped folder. Check cumulative travel and motion direction in the traces before accepting results. The GPU field is null unless separate GPU evidence is provided. Record guest process GPU engine utilization only where the driver exposes it. Keep host-wide measurements separate. Never substitute Linux timings for unmeasured guest results.

### Scrolling implementation notes

The prepared palette layout is shared across category visits. The three-row column positions are ordered horizontally, so two binary searches select intersecting tiles with one extra column at either side. Skipping the same number of widget IDs keeps trailing actions stable. Full enumeration remains available for accessibility and keyboard focus. The shortcut table retains one result and compares the exact shortcut map along with the query, category and language. This covers settings reloads without a separate revision counter.

After vertical lists process input, an unused outward delta at a boundary schedules one cancellation before fresh input. This applies to Settings, the shortcuts table, command suggestions and pinned formulas through the shared vertical scroll helpers. Pin dragging and keyboard-driven reveal use separate programmatic scroll commands. The Save format menu has no scroll range. It consumes wheel input without changing format.

The Linux measurements below use the instrumented baseline at `6ef9188` and a development candidate. Both were locked release builds with LTO off and 16 codegen units. The session used private KWin and Xwayland at 1400 × 850, a 1058 × 570 client at scale 1, AMD RADV Renoir, Mesa 26.3.2 and Vulkan VSync. This is an explicit benchmark setting. Renderer defaults are unchanged.

| Build | SHA-256 |
| --- | --- |
| Instrumented baseline | `e930758c5f714bb2efe6e8219df803b6c72cf02319eb335a4b05d6b1f66dc8bf` |
| Development candidate | `2c1da06e7ebd921c4e6e1bbec17c50038ec4033951f4876d657953762ae3e8b0` |

In three 30-second runs at 10 steps/s, both builds received all 600 nonzero wheel events per run. Median palette layout builds fell from 1,804 to zero during movement. At the initial offset near 400 points, prepared buttons fell from 84 to 47. Median full searches behind the menu fell from 1,799 to zero. Neither workload required a fresh equation upload. Some runs overlapped compilation or test suites. Median process CPU changed from 14.6% to 21.2% for the palette and 13.7% to 10.3% for the menu. The overlap and variability make these runs unsuitable for performance acceptance.

For the shorter paired replay use distinct binary names and alternate their order on the same display.

```sh
python3 scripts/benchmarks/scroll_replay.py /path/to/before paired --compare /path/to/after --renderer vsync --seconds 8 --settle 2 --events-per-step 2 --gpu /sys/class/drm/card1/device/gpu_busy_percent
```

Medians across three paired eight-second runs, with 80 injected steps and 160 received events in each run, are shown below. CPU is percent of one logical core. GPU is the mean whole-device busy percentage sampled once per step, then aggregated by median across runs. Travel is cumulative absolute offset in logical points. UI and wheel-to-paint values are medians of per-run p95 times in milliseconds.

| Case | CPU | Device GPU | Travel | UI | Wheel to next paint |
| --- | --- | --- | --- | --- | --- |
| Palette, baseline | 13.00 | 8.15 | 5706 | 0.670 | 16.97 |
| Palette, candidate | 11.13 | 8.01 | 5708 | 0.509 | 17.09 |
| Dropdown, baseline | 12.25 | 8.35 | 5219 | 0.877 | 16.84 |
| Dropdown, candidate | 10.75 | 8.48 | 5219 | 0.603 | 17.21 |

These estimates suggest 14% and 12% lower CPU respectively, short of the 30% goal. The first pair overlapped the end of workspace verification and one candidate palette run travelled only 5341 points. Treat the numbers as exploratory. Device activity changed in both directions. They do not establish an application GPU gain. Median p95 paint intervals were 17.63 to 17.62 ms for the palette and 17.59 to 17.64 ms for the menu. UI times fit within the arithmetic 16.67, 8.33 and 6.94 ms budgets, while presentation on the virtual display cannot verify physical 60, 120 or 144 Hz delivery.

### Linux boundary and renderer probes

Single three-second blocked runs used wgpu with a stationary pointer. All four had zero travel. The last column counts paints in the sampled recovery second after settling. The palette returned to caret blinking and the menu became idle.

| Target | Steps/s | Received wheel events | UI passes | Paints | Recovery paints |
| --- | ---: | ---: | ---: | ---: | ---: |
| Palette start | 10 | 60 | 96 | 7 | 2 |
| Palette end | 20 | 120 | 180 | 7 | 2 |
| Menu end | 10 | 60 | 120 | 1 | 0 |
| Menu start | 20 | 120 | 240 | 1 | 0 |

Separate four-second movement probes used 40 steps and received 80 events each. These are single development runs on the virtual display. The first wgpu menu run received only 76 events within the measurement window and was rejected and repeated. Geometry, software raster and total paint including presentation are p95 milliseconds. The paint time includes raster time, so the columns cannot be added. Dashes indicate unavailable measurements.

| Renderer and target | Travel | CPU % | Device GPU % | UI passes | Paints | UI ms | Geometry ms | Raster ms | Paint ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| wgpu palette | 2861 | 90.25 | 48.58 | 4047 | 2148 | 0.426 | 0.260 | — | 1.003 |
| wgpu menu | 2603 | 94.25 | 50.98 | 3943 | 3943 | 0.448 | 0.110 | — | 0.390 |
| Software palette | 2862 | 87.75 | — | 1618 | 1286 | 0.388 | 0.149 | 2.327 | 2.459 |
| Software menu | 2603 | 80.25 | — | 2542 | 2542 | 0.420 | 0.088 | 0.857 | 0.983 |
| Glow palette | 2857 | 11.25 | — | 242 | — | 0.548 | — | — | — |
| Glow menu | 2601 | 9.25 | — | 242 | — | 0.649 | — | — | — |

Travel was similar across renderers. The wgpu probes used no explicit VSync and sampled whole-device GPU activity. No equation rasterization or equation or atlas upload was recorded during movement. In the wgpu menu trace 3,942 passes requested immediate updates from egui input processing. The virtual display permitted almost 1,000 paints per second. Optimizing individual passes alone leaves substantial CPU load in this configuration. The existing `--vsync` option can be tested separately. No refresh cap was added.

A local software prototype rendered the same 120 synthetic frames through two instances of the software backend. It clipped drawing to the upper 335 logical points of a retained buffer and fell back to full redraw for texture changes, popup boundaries, resize, scale and background changes. Two deliberately corrupted buffers simulated unknown age and failed presentation. Frames included a moving grid, blinking caret, tooltip and translucent popup. Three runs had zero pixel differences and median render totals of 273 ms full versus 224 ms clipped. This excludes damage discovery, buffer transfer and actual presentation. A fixed clip cannot cover arbitrary editor changes, shadows or real swapchain recovery. Keep full redraw until end-to-end savings and pixel parity are demonstrated in the application.

### Windows 10 VM smoke replay (2026-12-27)

The guest reported Windows 10 build 19045, 12 logical processors, a 1058.4 × 570.4 logical viewport at 125% scale and `profile=Software backend=Software device_type=Cpu` for both executables. The foreground and window checks passed. Each five-second run received 50 of 50 steps at 10 Hz, 25 in each direction, with no trace truncation. Both executable hashes matched their reports. The trace window starts at the first measured wheel event after setup. Travel sums absolute changes in the visible offset within that window. Timing columns are p95 milliseconds.

| Case | CPU % of one logical processor | Travel | UI | Software raster | Paint including presentation | Paints |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Palette before | 100.07 | 1626.5 | 2.28 | 11.67 | 16.45 | 324 |
| Palette after | 100.13 | 1628.1 | 2.18 | 11.95 | 15.74 | 349 |
| Dropdown before | 100.32 | 1619.1 | 2.58 | 8.52 | 12.40 | 522 |
| Dropdown after | 100.19 | 1620.9 | 2.06 | 8.25 | 11.57 | 462 |

One busy logical processor corresponds to roughly 8.3% of total guest CPU capacity. CPU usage remained essentially unchanged. Rasterization dominated UI time. The guest did not provide a GPU utilization sample. These single runs validate the replay procedure only. Repeat with three 30-second trials per case for a performance comparison.

### Windows 10 VM full replay before display-aware animation

Three 30-second runs per build and target on the same 12-vCPU guest received all 300 steps each, with equal counts in each direction and no truncated traces. All 12 reports identified software rendering. The medians below use the same windows and normalization as the smoke replay. Paints/s counts application presentations, not frames observed on the physical screen.

| Case | CPU % of one logical processor | Travel | UI p95 ms | Software raster p95 ms | Paint p95 ms | Paints/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Palette before | 100.02 | 9747.5 | 2.11 | 11.38 | 15.05 | 73.5 |
| Palette after | 99.94 | 9745.2 | 1.68 | 11.23 | 14.97 | 76.2 |
| Dropdown before | 100.04 | 9757.0 | 2.60 | 8.20 | 11.78 | 91.0 |
| Dropdown after | 99.91 | 9754.5 | 2.00 | 8.15 | 11.64 | 97.1 |

This comparison covers layout, filtering and wheel isolation only. UI time fell but the renderer used the available CPU to draw additional frames. Neither workload met the CPU goal. These measurements cannot establish results on native Windows or with the subsequent scheduling change.

### Display-aware scroll animation

The native wgpu and software runners now use the current display period to schedule the next animation sample for an active wheel-only pass. Time already spent on UI and presentation counts toward that interval. An expensive frame therefore incurs no additional wait. New native input, edits, earlier deadlines, exposure and background events can still wake the runner. With a missing or implausibly low refresh rate the original scheduling is retained. The opt-in trace records monitor queries as `scroll-refresh-millihertz`. Glow continues to use eframe scheduling.

The scheduler tests cover 60, 120 and 144 Hz, including refresh changes, missing data and frames slower than the display. A 10 Hz wheel stream can produce more than 60 application paints/s on a 60 Hz monitor because fresh input starts a frame immediately. Hardware VSync, wheel sensitivity and renderer selection are unchanged. Physical high-refresh displays and VRR behavior require separate verification.

Three alternating pairs per target used the private 59.90 Hz Xwayland display, AMD Vulkan without explicit VSync, 1058 × 570 at scale 1, four active seconds at 10 Hz and two seconds of recovery. Each run received all 80 nonzero wheel events. The reference includes the earlier layout and input improvements. The test candidate precedes the extraction of the scroll-only predicate and addition of monitor diagnostics. The binary SHA-256 values were `7bc9244edbbdaa638718e959a9885e3f25e65981011d14701bec83d79d493e45` and `59003268eb67d6962d33fe79053fb9667c21c981fdb3b93265379144606b0b29`.

| Median | CPU % of one logical processor | Device GPU % | Travel | Paints | p95 paint interval ms | p95 wheel to paint ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Palette before | 90.50 | 34.80 | 2860.0 | 2513 | 3.84 | 1.68 |
| Palette after | 12.25 | 7.95 | 2856.9 | 280 | 17.75 | 1.44 |
| Dropdown before | 94.25 | 53.83 | 2602.7 | 4177 | 1.14 | 0.85 |
| Dropdown after | 11.75 | 7.00 | 2599.5 | 280 | 17.72 | 1.43 |

CPU fell 86.5% and 87.5% in this specific unpaced environment. Travel differed by under 0.15%. Menu p95 wheel-to-paint increased about 0.58 ms. This measures the first submitted paint after input processing, excluding display scanout. Recovery retained two caret paints per second on the palette and zero on the menu. GPU readings are whole-device busy percentages sampled at each step. The short comparisons do not predict gains on compositors already pacing frames.

Single software runs on the same display used 28.4% CPU for the palette and 17.2% for the menu over five seconds, with 100/100 received events each. A matched software comparison on the guest is still needed.

A final four-second Linux check with explicit VSync received 80 events per case and used 11.5% of one logical core in both. P95 wheel-to-paint was 16.95 ms for the palette and 17.53 ms for the dropdown. This is a single functional check, separate from the unpaced comparison.

### Windows 10 VM display-aware animation

The same Windows guest reported 64 Hz to winit. The reference was the previous optimized software build (`106f74bfcf669b5e601c9cab82c8658b3b5c0ba0fe2ca09878bd8b09781c5d47`). The candidate was `d13a5844e54f02d117bf62a07d114df3578fa613cffb923a27fd235653cc662e`. These are process CPU readings from inside the guest. GPU utilization was unavailable. The original third candidate palette run recorded 300 native events but only 299 nonzero wheel moves. Two native events arrived 191 microseconds apart. The cause remains unconfirmed. The entire incomplete round was excluded and repeated with unchanged executables.

All four replacement runs received 300 alternating steps each, without trace truncation. Across three complete rounds, all 3,600 steps were verified at 125% scale. The table uses medians from three dropdown pairs and two palette pairs because host verification overlapped the first palette pair. Neither build presented extra frames during the four-second recovery sample starting one second after input stopped.

| Case | CPU % of one logical processor | Travel | Paints/s | p95 paint interval ms | p95 wheel to paint ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Palette before | 99.79 | 9724.3 | 67.5 | 21.13 | 21.64 |
| Palette after | 45.54 | 9678.1 | 60.9 | 23.31 | 17.77 |
| Dropdown before | 100.00 | 9755.2 | 99.4 | 15.14 | 15.01 |
| Dropdown after | 27.90 | 9752.2 | 61.9 | 20.24 | 15.63 |

Relative reductions in median CPU exceeded the 30% goal at 54.4% for the palette and 72.1% for the dropdown. Including the first palette pair yields 99.84% to 46.14% CPU, a 53.8% decrease. In the table, cumulative travel fell 0.48% and 0.03% respectively. Dropdown p95 wheel-to-paint increased 0.62 ms. These results do not establish exact motion parity or performance on native Windows.

### Boundary regression checks

The UI tests feed raw egui input through the wheel preprocessor. Repeated outward steps at the top of Settings, Palette Shortcuts, both equation and LaTeX suggestion lists, and Pinned Formulas settle by the next input pass. The shortcut list keeps the parent Settings position. The pin picker still reveals the last row on Arrow Up from the first. Separate tests exercise pin drag auto-scroll, suggestion navigation and outer scrolling. A dropdown regression test drags the scrollbar while wheel motion is active, dismisses and reopens the popup and checks that the selection is unchanged. Trackpad start, motion and end events after leaving a menu match a fresh context, including Ctrl and Command modifiers. These are simulated events.

Use the Windows replay with `-Boundaries -Seconds 3 -Repetitions 3` for both ends of each overflowing control. Keep the idle intervals around each sample. The end trace contains the earlier start sample as well. Analyze only the last 30 wheel steps and the subsequent recovery for each file. Reject truncated traces even when native input counters agree.

The Linux baseline used the pre-optimization code with a larger diagnostic buffer (32,768 samples/s, binary SHA-256 `d707a11eefd7a98076ac880df98ac8bfbe4015cb3e6a7484213c2a8445970ea6`). The earlier 2,048-sample buffer overflowed during blocked dropdown motion. The final candidate used the ordinary benchmark fixture. Each side ran three trials per target in private Xwayland with Vulkan VSync, a 1058 × 570 viewport and a stationary pointer. All 30 runs recorded 60 nonzero wheel events over three seconds and zero travel. Values are medians. Some runs overlapped workspace testing, so use the pass counts to assess repeated work.

| Target | UI passes before → after | Paints before → after | CPU % of one logical processor before → after |
| --- | ---: | ---: | ---: |
| Palette start | 96 → 96 | 7 → 7 | 4.0 → 3.3 |
| Palette end | 96 → 96 | 7 → 7 | 4.3 → 3.3 |
| Palette fits | 96 → 96 | 6 → 6 | 2.7 → 3.0 |
| Dropdown start | 3743 → 120 | 1 → 1 | 91.0 → 4.0 |
| Dropdown end | 4468 → 120 | 1 → 1 | 91.0 → 3.3 |

The main change at dropdown boundaries was avoiding repeated UI work between wheel events. Paint count alone missed the problem. During the sampled recovery second both builds returned to two caret paints on the palette and zero paints on the dropdown.

The Windows 10 VM repeated the boundary protocol with software rendering at 125% scale and a 1058.4 × 570.4 logical viewport. The reference executable used the larger trace buffer (SHA-256 `690b9ef95ba77987f18b62ad5aaa009a1e12015f9c643bdfb9c78b86afcb5ded`). The candidate was the display-aware build above. Exclude the two earlier incomplete sessions with truncated reference traces. In the replacement session each target, direction and build completed three trials. All 24 trials recorded the expected 30 wheel steps in the expected direction, with zero travel and no truncation. Each trial had one paint during the three seconds of input and zero UI passes or paints during four seconds of recovery after settling.

| Target | Median UI passes before → after | Guest CPU % of one logical processor before → after |
| --- | ---: | ---: |
| Palette start | 90 → 90 | 0.52 → 0.52 |
| Palette end | 90 → 90 | 0.52 → 0.52 |
| Dropdown start | 2951 → 120 | 99.96 → <1 |
| Dropdown end | 2948 → 120 | 100.25 → <1 |

The guest process timer reported zero CPU ticks at the median for blocked dropdown input in the candidate. Its resolution over three seconds is about 0.52 percentage points, so this does not imply zero CPU work. The VM does not provide an application GPU measurement. The blocked results must be kept separate from the active scrolling measurements.

### Software dirty rectangles during active scrolling

The desktop painter restores the background and blends only changed 64 × 64
pixel tiles, then gives softbuffer one enclosing rectangle. A backend may
still copy more pixels. Unknown buffer contents, resize, scale or background
changes and texture updates require a complete composite. Frame scheduling,
wheel input and the GPU renderer are unchanged.

Linux, isolated KWin/Xwayland, software renderer, 1058 × 570 pixels. Three
paired runs per target with alternating build order, six seconds at 10 Hz,
two wheel events per step. Both builds used the display-aware scheduler.
CPU is process time as a percentage of one logical processor. Times in ms
are medians of per-run P95 values.

| Target | CPU before → after | Raster | Paint through present | Frame interval | Wheel to present |
| --- | ---: | ---: | ---: | ---: | ---: |
| Palette | 28.50 → 24.67 | 3.01 → 2.67 | 3.28 → 2.77 | 17.84 → 17.92 | 4.10 → 3.54 |
| Dropdown | 17.00 → 13.33 | 1.36 → 0.81 | 1.59 → 0.93 | 17.74 → 18.19 | 2.35 → 1.77 |

Both builds received 120 events and produced 420 paints per trial. Median
travel differed by less than 0.2% for each target. All 420 candidate paints
reported software damage per trial. The median enclosing rectangle covered
18.4% of the window for the palette and 10.9% for the dropdown. The small
increase in P95 intervals accompanies lower input latency. Virtual display
timings cannot establish physical monitor smoothness or GPU load.

### Keyboard shortcut assignment list

Use `--cases shortcuts-moving` with the Python replay or `-Shortcuts` with
the PowerShell replay. Both require builds that record `shortcuts-view`.
The pointer targets the right-hand assignment list in Settings. After six
warm-up wheel steps, input reverses once per second to cross preview page
boundaries. Confirm that the inner list moves in both directions.

Linux software renderer, same virtual display as above, two pairs in
opposite build order. Each trial ran six seconds at 10 Hz with 120 received
wheel events. Both builds had dirty rectangles. The candidate uses the same
4 px row spacing for layout and painting, and reuses overlapping preview pages.

| Metric | Before | After |
| --- | ---: | ---: |
| Preview atlas uploads per trial | 141–148 | 1 |
| CPU (% of one logical processor) | 38.08 | 26.17 |
| P95 wheel to present (ms) | 8.48 | 3.78 |
| P95 frame interval (ms) | 23.24 | 18.56 |
| Paints per trial | 419–420 | 420 |

Median travel differed by 0.31%. No trial repeated catalog filtering during
motion. A longer one-way scroll will load additional pages.

Windows 10 VM, software renderer at 125% scale, one eight-second pair at
10 Hz. Each build received 80 events without trace truncation. Travel was
3107 → 3115 logical pixels. Paints per second rose from 46.6 to 60.6,
P95 frame interval fell from 48.10 to 22.72 ms, and P95 wheel to present
fell from 39.13 to 17.98 ms. Guest process CPU fell from 63.3% to 45.9%
of one logical processor. This single pair does not measure host CPU,
physical display cadence or native Windows performance.

### Opaque tile compositing

Same Linux software replay, six seconds at 10 Hz, 120 events per trial.
The reference already had shortcut preview pages and dirty rectangles.
Exclude trials coincident with the guest benchmark or compilation. The table
uses one isolated pair for shortcut assignments and two opposite-order pairs
for the other targets, before the tooltip change. Every run had 420 paints.

| Target | CPU (% of one logical processor) | P95 frame interval (ms) | P95 wheel to present (ms) |
| --- | ---: | ---: | ---: |
| Assignments | 26.50 → 21.83 | 18.52 → 18.36 | 3.86 → 3.15 |
| Palette | 24.83 → 24.58 | 18.10 → 18.18 | 3.60 → 3.53 |
| Dropdown | 13.00 → 11.75 | 17.95 → 17.95 | 1.95 → 2.09 |

The Windows 10 VM assignment trial (one pair, 80 events per build at 125%
scale) overlapped a host replay. Guest paint rate increased from 56.1 to
60.4 per second and P95 wheel to present fell from 22.97 to 17.44 ms. Treat
these as preliminary observations given the shared load.

A separate assignment pair with opaque tiles in both builds isolated the
tooltip guard. The number of repaint requests from egui's tooltip delay
fell from 16,694 to 2,113. These requests coalesce. Both runs painted 420
times. P95 wheel to present went from 3.32 to 2.87 ms and P95 interval from
18.51 to 18.92 ms. Do not interpret the request count as a CPU reduction.

Final Linux assignment comparison with both changes versus the preview-page
build, two isolated pairs in opposite order. CPU fell from 27.0% to 21.5%
of one logical processor and P95 wheel to present from 4.06 to 3.39 ms.
P95 frame interval went from 18.61 to 18.70 ms. All trials received 120
events, painted 420 times in six seconds and had no paints during recovery.
Median travel differed by less than 0.03%.

## TikZ desktop replay

On Linux with Xvfb, xvfb-run, xauth, xdotool, xmessage, a local TeX distribution
and a PNG converter, run from the repository root.

~~~bash
cargo build --release --locked -p eqntide-desktop
dbus-run-session -- python3 scripts/benchmarks/tikz_replay.py target/release/eqntide-desktop --renderer software --lines 1000
~~~

The driver starts a private X server and temporary configuration, loads a
1,000-entry CWL dictionary, types and accepts a command, restores the buffer,
scrolls, cancels a job, compiles with local TeX, zooms and drags the result.
Use 100, 1000 or 5000 lines and software, wgpu or glow. Add
`--idle 30` for three settled intervals. Each interval's end checkpoint can
wake the desktop once. This X11 fixture produces two wheel events per detent.
Keep the display and device mapping fixed for each pair.

The JSON output gives time samples as [count, median, p95] in microseconds,
CPU as percent of one core, process memory in KiB and disk writes in bytes.
Input latency ends at the next TikZ UI sample. Intervals include input gaps.
Glow lacks native runner event timestamps. Neither measurement gives display
latency. Compare the actual GPU log and use `check_pair` to reject mismatched
runs. Alternate baseline and candidate order after warm-up. Keep unavailable
device counters, interrupted runs and real hardware results separate.

## Linux KDE Wayland idle comparison (2026-12-10)

Matched comparison on KDE Wayland (AMD Radeon RADV RENOIR, Vulkan, Mesa 26.2.8,
scale 1.15, baseline `37cee8caf8b4250e80d1f524a5579755ca8b42e1`, 20 cases × 3
repetitions = 60 valid 30-second intervals after 5-second settling):

- **Focused idle CPU medians**: dropped from **98.15–99.54%** to **0.72–0.92%**
  of one logical core (empty canvas: **99.54% → 0.72%**, ~6.22% → 0.045% of
  total capacity on a 16-logical-CPU host).
- **UI pass rates**: dropped from **1,889–3,372/s** to **1.59–1.66/s** in
  focused states after suppressing redundant empty-preedit IME cursor-area
  refreshes and filtering stale repaint generations; focus-loss and minimized
  intervals recorded zero UI passes.
- **Disk I/O**: zero kernel `write_bytes`, zero preference flushes, and
  unchanged preferences fingerprints across all 120 measured intervals.
- **Backend & interaction coverage**: 12 valid intervals each on `software`,
  `glow`, and diagnostics-disabled `wgpu`, plus Fcitx5/Lotus VNI input, wheel
  scroll, undo/redo, and minimized-edit restoration probes. Full raw summary
  artifacts from `2026-12-10-reduce-desktop-idle-work` remain preserved in Git
  history at tag `v1.18.0`.
