# Proposal

## Why

The desktop palette consumes unexpectedly high CPU while the user wheels over a category that fits the viewport or continues wheeling outward at either scroll boundary. CPU falls when wheel input stops; the same interaction is less expensive while tiles actually move, suggesting redundant UI work that existing position-only tests do not detect.

## What Changes

- Establish a repeatable native-input baseline for fitting, moving, and boundary-clamped palettes, measuring the active wheel interval and recovery separately.
- Prevent wheel input that cannot move the palette from driving a rapid sequence of unchanged UI passes, while preserving responsive direction reversal, normal smooth scrolling, drag navigation, and tooltips.
- Use measured repaint causes and UI/paint counters to select the narrowest repair; wheel smoothing, tooltip polling, and skipped presentation are hypotheses rather than confirmed causes.
- Extend regression coverage and the existing native benchmark to validate CPU improvement and input behavior with actual mouse and keyboard events.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-palette-navigation`: Add bounded processing for wheel input that cannot change the horizontal offset, including both boundaries, and immediate responsiveness when input reverses or stops.

## Impact

- Primary implementation surfaces: `apps/desktop/src/app/palette_ribbon.rs`, palette regression tests, and, only if causal evidence requires it, the custom runner's repaint scheduling or palette input delivery.
- Measurement surfaces: `apps/desktop/src/idle_diagnostics.rs`, `apps/desktop/src/wgpu_runner.rs`, `scripts/benchmarks/desktop_idle.py`, `native_input.py`, `idle_metrics.py`, `summarize_idle.py`, and `docs/DESKTOP_IDLE_BENCHMARK.md` as needed.
- Reuse the existing isolated KDE Wayland/uinput benchmark; no new production dependency, version bump, packaging, or release is intended.
- Linux native measurements can be automated with existing tools. Windows and other renderer results must be identified separately and cannot be inferred from Linux evidence.
