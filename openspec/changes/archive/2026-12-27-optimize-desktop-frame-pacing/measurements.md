# Desktop frame pacing measurements

Baseline commit `228bc96`, locked release builds with `CARGO_PROFILE_RELEASE_LTO=off` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`. The canvas microbenchmark covers 72 equation, profile, zoom and DPI combinations and 18 zoom sweeps. Native replay uses separate binaries and isolated profiles.

## Scope and method

The locked Linux release binaries use the same build options and dependencies.
Their SHA-256 hashes identify the tested executables.

| Build | SHA-256 |
| --- | --- |
| Original | `23676e3ff1bd73742a8225ba2bd3445b4f561369014cfe67fcbf043b686fd829` |
| Updated | `af072003dea4dc9583fa983f07a300f4718ba3f208744f648975bc5a0cd6f19f` |

The opt-in `canvas_zoom_benchmark` verified identical dimensions, texture
bytes and upload totals across both release builds. Every ten-step sweep
went from 1.5x to 2.5x with exactly one equation texture upload at settle.
These synthetic runs verify work and output size. They bypass native
event delivery and omit the real settings file.

For native measurements, a private KWin virtual session hosted a rootful
1400 × 850 Xwayland server at scale 1.0. Each process had new configuration
and data directories. GPU logs identified AMD Radeon Graphics (RADV RENOIR),
Mesa 26.3.2 and Vulkan for both wgpu modes. Software used a steady caret.
Glow reported the Native profile. Diagnostics were enabled on both builds.

After startup the test selected the editor window, positioned the pointer at
client coordinates (400, 230), typed twelve x characters 45 ms apart, paused
500 ms and sent 48 Ctrl+wheel notches 25 ms apart, reversing every six.
The script released Ctrl, allowed the UI to settle and exported an explicit
diagnostic checkpoint. Early setup attempts with missing input and intermediate
development builds are excluded. Each reported configuration uses three runs.
The original runs were retained and the final candidate was replayed separately.

UI passes and paint calls include startup and recovery through the checkpoint.
CPU covers the input sequence including the initial 250 ms pointer pause and
200 ms recovery. It uses process user and system ticks divided by elapsed
time, with one logical core equal to 100%. Values are medians across processes.
Timing values are the median of each run's nearest-rank p95 in milliseconds.
See [the measurement guide](../../../../docs/DESKTOP_IDLE_BENCHMARK.md#interactive-frame-pacing)
for counter definitions.

## Native results

Each cell shows original → updated. RSS is resident memory in MiB at the
end of input recovery. Paint counts refer to backend calls. Glow manages
presentation inside eframe and exposes only the shared UI counters here.

| Renderer | CPU/core (%) | UI passes | Paint calls | RSS (MiB) |
| --- | ---: | ---: | ---: | ---: |
| wgpu default | 43.57 → 8.971 | 3453 → 247 | 117 → 69 | 99.281 → 98.355 |
| wgpu VSync | 15.918 → 9.65 | 899 → 248 | 97 → 69 | 98.934 → 98.32 |
| Software | 42.893 → 9.627 | 3413 → 242 | 111 → 63 | 44.695 → 44.746 |
| Glow | 7.614 → 7.263 | 141 → 133 | n/a → n/a | 103.492 → 104.164 |

| Renderer | Wheel to next paint (ms) | Key to equation raster (ms) | Updated UI pass (ms) | Updated runner work (ms) |
| --- | ---: | ---: | ---: | ---: |
| wgpu default | 1.382 → 2.417 | 1.29 → 1.357 | 0.686 | 1.975 |
| wgpu VSync | 17.326 → 2.395 | 1.282 → 1.506 | 0.734 | 2.027 |
| Software | 1.858 → 3.112 | 1.274 → 1.402 | 0.722 | 2.493 |
| Glow | n/a → n/a | n/a → n/a | 0.599 | n/a |

Each run ended at 200% with the expected twelve characters and 48 preference
flushes. Both custom runners received 96 native wheel notifications for 48
injected notches. No trace was truncated. The key metric pairs the twelve
character presses with the corresponding equation render completions.

The default GPU and software paths traded a longer wait for the first paint
for fewer UI passes and fewer paint calls. The previous first paint could
show a stale zoom percentage. The single-pass regression test checks that
the updated canvas and footer agree. VSync reduced the delay to the next
paint substantially on this virtual display. Keep the existing default
until tests on physical monitors support a change.

The 60, 120 and 144 Hz budgets are arithmetic comparisons. The runner
measures application work including frames that skip painting. Neither
these times nor the virtual display establish physical refresh cadence,
input-to-photon latency or a long-term memory bound. Windows, macOS and
physical high-refresh displays were outside this Linux run.
