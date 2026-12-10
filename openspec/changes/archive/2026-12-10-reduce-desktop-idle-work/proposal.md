# Proposal

## Why

The desktop editor can consume approximately one CPU core while apparently idle. Live sampling also showed that disk writes and CPU activity must be investigated separately: unchanged-settings intervals had zero disk writes, whereas category changes coincided with writes, so the original report does not yet establish continuous idle disk writes or a single root cause.

## What Changes

- Establish a repeatable native mouse/keyboard benchmark on the affected KDE Wayland session, with verified UI states, isolated settings, and matched release builds before and after the fix.
- Measure per-thread CPU, physical-write accounting, settings replacements, UI passes, actual paint/present activity, and repaint causes without continuous diagnostic file writes.
- Remove unnecessary idle wakeups and rendering only after attributing them to measured causes; preserve responsive input, profile-specific caret behavior, IME, and window restoration, including the existing steady caret in `VirtualGpu`/`Software` profiles.
- Require idle intervals with no pending work to leave preferences unchanged and perform no recurring application file writes.
- Add focused regression coverage and retain reproducible comparison results.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-software-renderer`: Extend native event-loop behavior to bounded idle work, fulfilled repaint requests, inactive windows, and repeatable native resource measurements while retaining immediate input handling.
- `desktop-settings-persistence`: Explicitly require unchanged idle states and passive hover to leave preferences untouched, while retaining immediate atomic persistence for actual preference changes.

## Impact

Implementation areas include the shared wgpu/software runner, canvas focus/caret handling, native IME/platform output, and settings change detection. The native benchmark exercises the production runner on KDE Wayland; the existing eframe/X11 icon capture harness does not establish equivalent coverage. Production dependencies, renderer defaults, and the existing VM/software animation policy remain unchanged.

The controlled before/after evidence covers Linux. A subsequent user report describes low idle CPU on a Windows VM and a non-blinking caret, without a recorded build, GPU profile, or matched measurements. This is qualitative VM coverage. Shared regression checks do not establish Windows build or GUI acceptance, and Linux measurements are not Windows measurements. Native-GPU Windows and IME/focus/restoration verification remain follow-ups in `docs/KNOWN_ISSUES.md`.
