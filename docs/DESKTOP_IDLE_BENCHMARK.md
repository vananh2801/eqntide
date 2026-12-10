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
