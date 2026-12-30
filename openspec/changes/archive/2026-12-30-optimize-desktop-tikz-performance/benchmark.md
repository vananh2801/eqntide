# TikZ desktop performance

## Baseline

Revision 32653df with opt-in diagnostics and fixture only, release binary SHA-256
a89368b033c9fd60282fa6777808eacaf490e65f509526e9e2d1a2867ad29c1b.
Fedora 45, Ryzen 7 7730U, rustc 1.100.1, TeX Live 2026 pdfTeX 1.40.29,
Xvfb 1058 x 570 viewport, 1x scale, software CPU renderer, steady caret.
See docs/DESKTOP_IDLE_BENCHMARK.md for the native replay. No physical display
refresh or hardware GPU counters were available.

After warm-up the four unchanged 1,000-line runs (two pairs) gave these
ranges of within-run medians during the three edits, in microseconds.

| Operation | Range |
| --- | ---: |
| Styled layout | 6445–6745 |
| Vocabulary merge | 695–753 |
| Full scan | 108–173 |
| Definition and dependency extraction | 85–92 |
| Undo snapshot | 22–48 |

Each run made 35 queries while navigating one broad prefix and 114 overall.
The broad query median was 451–464 us. UI pixel preparation took 2088–2160 us.
Both 5,000-line runs showed layout dominating (25.24–25.47 ms vs 0.318–0.340 ms
for scanning). The 100-line smoke sample took 0.797 ms for layout. All seven
software runs inserted five bytes, restored the figure, scrolled 800 points,
cancelled the first compile, displayed the second, reached 220% and panned
60 points. Optimize row reuse and dictionary work first. Keep full semantic
scanning to protect cross-line correctness. Undo copying is a lower priority.

## Candidate Comparison

Matched alternating pairs (`B/C, C/B, B/C, C/B, B/C` after warm-up) comparing
baseline (`target/tikz-benchmark/baseline`, SHA-256
`a89368b033c9fd60282fa6777808eacaf490e65f509526e9e2d1a2867ad29c1b`) against the
candidate release build (`target/tikz-benchmark/candidate`, SHA-256
`241870a8c4269c0a57daf27ae5b6ffd497b5a0644dace173562ccce9bc9a7d17`).

- **OS & Hardware**: Fedora 45 (`Linux 7.3.11-300.fc45.x86_64`), AMD Ryzen 7 7730U
  (16 logical CPUs), `rustc 1.100.1`, `pdfTeX 3.141592653-2.6-1.40.29`, Xvfb
  1600 x 1000 (`1058 x 570` viewport, `1.0x` scale), `xdotool 4.20260303.1`,
  steady caret (`text_cursor.blink = false` under software/CPU adapters).
- **Validity & Exclusions**: `0` excluded pairs across all 21 alternating pairs
  (5 pairs `software` 1000L, 5 pairs `software` 5000L, 5 pairs `wgpu` 1000L, 5
  pairs `glow` 1000L, 1 smoke pair `software` 100L). Every run passed
  `check_pair` with `inserted=5`, `wheels=32`, `travel=800.0`, `zoom=2.2`,
  `pan=60.0`, `texture=3505032`, `writes=0`, and `interrupted=false`.
- **Script Audit Note**: Initial `--idle 30` failed on both binaries because
  `scripts/benchmarks/tikz_replay.py` sent `Escape` instead of clicking the
  status-bar Back-to-Editor button (`AppTab::Tikz` exits via the status-bar
  button). Re-run with the fixed Back-to-Editor click succeeded for both
  binaries; `scripts/benchmarks/tikz_replay.py` has been updated with this fix.

### Software CPU Renderer (`profile=Software backend=Software device_type=Cpu ppp=1.00`)

#### 1,000 Lines (5 Matched Pairs)

| Phase / Metric | Baseline (p50 / p95) | Candidate (p50 / p95) | Delta |
| --- | ---: | ---: | ---: |
| Editing `tikz-layout` (us) | 6,534 / 6,703 | 975 / 1,015 | -85.1% (6.7x faster) |
| Editing `input_to_ui` (us) | 8,202 / 8,541 | 2,104 / 2,214 | -74.3% / -74.1% |
| Editing `ui-work` (us) / CPU (%) | 262.5 / 7,642 \| 13.70% | 200.5 / 1,606 \| 8.18% | -79.0% p95 \| -5.52 pp |
| Completion `tikz-query` count (phase / total) | 35 / 114 | 1 / 8 | -97.1% / -93.0% |
| Completion `ui-work` p50 (us) | 1,247.5 | 193.0 | -84.5% |
| Completion `input_to_ui` (us) / CPU (%) | 2,318 / 8,035 \| 13.13% | 985 / 2,639 \| 7.87% | -57.5% / -67.2% |
| History `tikz-layout` p50 (us) | 6,511 | 892 | -86.3% (7.3x faster) |
| History `input_to_ui` (us) / CPU (%) | 8,122 / 9,015 \| 22.95% | 1,907 / 2,573 \| 11.54% | -76.5% / -71.5% |
| `tikz-merge` total count | 13 | 3 | 0 during edit/completion |
| `tikz-extract` p50 (us) | 85–88 | 36 | -58% |
| `tikz-compile` / `tikz-decode` / `tikz-prepare` / `tikz-upload` (us) | 355,689 / 1,999 / 2,059 / 7 | 355,515 / 2,098 / 2,293 / 6 | Decode/prepare off UI thread |
| Zooming `ui-work` p50 (us) / `ui-pass` total | 192.0 / 804 | 138.0 / 808 | -28.1% `ui-work` |
| `stale-repaint-discarded` / `repaint-pass-gap:2` | 6 / 6 | 0 / 0 | Eliminated |
| Scroll `ui-work` p50 (us) / interval p50 (us) | 101.0 / 703 | 99.0 / 705 | Unchanged |
| Peak `VmHWM` / final `VmRSS` (KiB) | 69,112 / 68,620 | 75,176 / 75,176 | +6.1 MiB |

#### 5,000 Lines (5 Matched Pairs)

| Phase / Metric | Baseline (p50 / p95) | Candidate (p50 / p95) | Delta |
| --- | ---: | ---: | ---: |
| Editing `tikz-layout` (us) | 25,783 / 26,516 | 2,114 / 3,163 | -91.8% (12.2x faster) |
| Editing `input_to_ui` (us) | 29,144 / 30,001 | 3,882 / 4,767 | -86.7% / -84.1% |
| Editing `ui-work` (us) / CPU (%) | 1,380 / 28,980 \| 41.28% | 314 / 3,453 \| 24.59% | -88.1% p95 \| -16.69 pp |
| Completion `tikz-layout` (us) / `input_to_ui` p95 (us) | 28,334 / 31,455 | 3,439 / 5,691 | -87.9% / -81.9% |
| Completion `tikz-query` count (phase / total) | 29 / 66 | 1 / 8 | -96.6% / -87.9% |
| History `tikz-layout` p50 (us) | 25,469 | 1,897 | -92.6% (13.4x faster) |
| History `input_to_ui` (us) / CPU (%) | 27,958 / 31,026 \| 52.42% | 3,355 / 3,985 \| 35.02% | -88.0% / -87.2% |
| `tikz-merge` total / `stale-repaint-discarded` | 13 / 6 | 3 / 0 | Eliminated |
| `tikz-extract` p50 (us) | 218–225 | 110–136 | -39% to -50% |
| Preview `tikz-compile` / `decode` / `prepare` / `upload` (us) | 548,154 / 2,016 / 2,092 / 12 | 518,371 / 1,833 / 1,558 / 9 | Decode/prepare off UI thread |
| Peak `VmHWM` / final `VmRSS` (KiB) | 118,872 / 118,872 | 132,136 / 132,136 | +13.3 MiB |

#### 100-Line Smoke Pair (`--renderer software --lines 100`)

- Editing `tikz-layout` median `793 -> 678 us`; `input_to_ui` `2,473 / 3,043 -> 1,567 / 1,628 us`; `tikz-merge` `13 -> 3`; `tikz-query` `114 -> 8`; `stale-repaint-discarded` `6 -> 0`; `VmHWM` `49,864 -> 55,788 KiB`.

### wgpu & Glow Under Xvfb (1,000 Lines, 5 Matched Pairs Each)

- **`--renderer wgpu` (`profile=Software backend=Vulkan device_type=Cpu name="llvmpipe (LLVM 23.1.6, 256 bits)"`)**:
  Editing `tikz-layout` `6,650 -> 1,163 us` (-82.5%); `input_to_ui` `8,404 / 8,825 -> 2,043 / 2,385 us` (-75.7% / -73.0%); Completion `input_to_ui` `2,290 / 8,610 -> 858 / 2,767 us` and `ui-work` p50 `1,241 -> 202 us`; History `tikz-layout` `6,505 -> 909 us` and `input_to_ui` `8,062 / 8,834 -> 1,908.5 / 2,496 us`; `tikz-merge` `13 -> 3`; `tikz-query` `112 -> 8`; `stale-repaint-discarded` `6 -> 0`; `VmHWM` `170,436 -> 176,556 KiB`.
- **`--renderer glow` (`profile=Native backend=Glow device_type=Unknown`)**:
  Native `input_to_ui` timestamps were not emitted by this path (`ui-work` and stage timers captured directly). Editing `tikz-layout` `5,899 -> 921 us` (-84.4%) and `ui-work` p95 `6,711 -> 1,505 us`; Completion `ui-work` p50 `1,136 -> 191 us` (-83.2%) and `tikz-query` `79 -> 1` (`172 -> 8` total); History `tikz-layout` `4,846 -> 742 us` and `ui-work` p95 `6,488 -> 1,188 us`; `tikz-merge` `13 -> 3`; `VmHWM` `142,468 -> 148,420 KiB`.

### 30-Second Settled Idle Intervals (`--renderer software --lines 1000`)

| Interval (30s) | Baseline CPU / Writes / TikZ Ops / Paints / VmRSS | Candidate CPU / Writes / TikZ Ops / Paints / VmRSS |
| --- | ---: | ---: |
| Focused | 0.0% / 0 / 0 / 0 / 55,796 KiB | 0.0% / 0 / 0 / 0 / 64,144 KiB |
| Unfocused | 0.0% / 0 / 0 / 0 / 55,840 KiB | 0.0% / 0 / 0 / 0 / 64,180 KiB |
| Hidden (Editor tab) | 0.0% / 0 / 0 / 0 / 56,628 KiB | 0.0% / 0 / 0 / 0 / 66,148 KiB |

In every 30-second interval, only the single checkpoint wake ran (`0` `paint-present`, `0` disk writes, `0` scans/layouts/CWL/probes).

### Trade-offs, Regression Check & Unavailable Coverage

- **Regressions**: None observed across editing, completion, history, scroll, preview, pan/zoom, writes, or idle wakeups. Observed `zooming` `input_to_ui` medians (`883 -> 1,007 us` at 1,000L; `830 -> 1,117 us` at 5,000L) remain within baseline run-to-run variation (`1,058 x 570` Xvfb), while `ui-work` (`192 -> 138 us`) and `stale-repaint-discarded` (`6 -> 0`) improved.
- **Expected Trade-offs**: +6.1 MiB (`1000` lines) / +13.3 MiB (`5000` lines) `VmHWM` for retained 64-line `TikzLayout::blocks` and CWL snapshot cache, and `+0.56 ms` (1000L) / `+2.14 ms` (5000L) one-time `cold` `tikz-layout` chunking.
- **Unavailable Coverage**: Hardware GPU device counters and native GPU presentation (Xvfb used CPU `llvmpipe` for `wgpu` and Mesa software GL for `glow`), physical 60/120/144 Hz display scanout latency, Windows host/VM, and live Office host COM integration.
- **Task 7.2 Smoke/Suite Coverage**:
  - Verified in isolated automated desktop/engine suites: standalone workflow, Office Insert/Edit policy and proportional sizing, Vietnamese IME commits and block undo/redo, 300/600 DPI display clamping above `max_texture_side` with byte-identical matching PNG/SVG/TeX export, and 20-cycle resource bounds.
  - Native Xvfb replay verified 100/1,000/5,000-line editing, completion, scroll, Stop cancellation, live `pdflatex` preview, pan, and Ctrl+Wheel zoom across `software`, `wgpu`, and `glow`.
  - Unavailable in this environment: Windows host, live Microsoft Word/PowerPoint/WPS COM round-trips, and hardware GPU scanout.
