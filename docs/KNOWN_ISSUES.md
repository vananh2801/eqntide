# Known Issues

## Native OMML insertion and editing are disabled in WPS Slides

EqnTide currently supports MathType-compatible picture output in WPS Slides.
Reliable inline OMML insertion and editing on the original slide while preserving
its identity, hyperlinks, and clipboard contents have not been established.
Clipboard-based insertion overwrites the clipboard, and the PPTX import experiment
creates a new slide. A native equation API probe on WPS Slides Linux 12.1.2.29182
caused excessive memory use and WPS was terminated by the Linux OOM killer.

WPS Slides sessions select MathType automatically. The desktop OMML button is
disabled with the tooltip “OMML insertion is not supported in WPS Slides.” The add-in rejects native OMML editing and OMML save results.
LaTeX conversion in WPS Slides uses picture output. Word, WPS Writer,
and standalone desktop editing retain their existing OMML support.


## Native OMML insertion and editing are disabled in PowerPoint

The PowerPoint add-in currently supports MathType-compatible EMF/PNG pictures.
OMML insert/save and native equation editing have produced a VBA “Compile error in
hidden module: EqnTideMacros” on the tested Windows installation. Snapshot
readback and clipboard-based OMML code have been removed from the packaged macro.

PowerPoint sessions select MathType automatically. The desktop OMML button is
disabled with the tooltip “OMML insertion is not supported in PowerPoint.”
The bridge and add-in reject OMML results before modifying the slide. Existing
native OMML equations are left intact when Edit Equation is invoked.

## WPS Writer can hide existing equations after MathType OLE insertion or Toggle TeX

When inserting or replacing a MathType OLE equation in WPS Writer on Linux or
Windows—including **Edit Equation**, single **Toggle TeX** (LaTeX to MathType),
and partial/batch **Toggle TeX**—WPS Writer can temporarily stop displaying
existing MathType equations outside the modified range. The equations remain in
the document (`Equation.DSMT4`) and are not deleted; the issue was not observed
when toggling from MathType to LaTeX.

- **Confirmed root cause (WPS Writer Linux):** Re-inserting WPS Writer's own
  self-exported `WordOpenXML` (with unique `rId`s) via `Range.InsertXML` still
  hides outside equations, and stripping `<v:shapetype id="_x0000_t75">` or
  switching `ObjectID` to a 32-bit identifier in EqnTide's Flat OPC payload does
  not prevent it. The disappearing preview is intrinsic to WPS Writer's
  `Range.InsertXML` OLE/VML render cache rather than EqnTide's XML structure.
- **Mitigation (`addins/wps-docs/scripts/insertion.js`, `latex_to_equation.js`, and `toggle.js`, verified on WPS Writer Linux and Windows):**
  After MathType OLE insertion (`InsertMathTypeEquation`, single
  `ToggleLatex`, and once at the end of `batchLatexToMathType`), `refreshToggleScreen(doc, true)` toggles
  `ActiveWindow.View.ShowFieldCodes` (`!prev` then `prev`) under
  `app.ScreenUpdating = false` (preserving selection range and
  `VerticalPercentScrolled`, falling back to `doc.Fields.Update()` only when
  `View.ShowFieldCodes` is unavailable) when `doc.Fields.Count > 1`, followed by
  `app.ScreenRefresh()`. On Linux WPS benchmarks (254 equations / 7 pages and
  4,338 equations / 169 pages), this restores all hidden equations across all
  pages (~3 ms on 254 equations, ~1.4–2.6 s on 4,338 equations vs. ~8.5 s for
  `doc.Fields.Update()`) without mutating field values (`PAGE`, `SEQ`, `DATE`,
  `TOC`), jumping viewport scroll, or altering `Font.Position` /
  `Equation.DSMT4` editability.
- **Remaining caveats:** On very large multi-thousand-equation documents,
  forcing WPS Writer to re-render all OLE previews still causes a brief (~1.5 s)
  UI pause; on Windows while WPS is maximized, longer main-thread pauses can
  briefly affect Windows taskbar compositing until repaint completes. If an
  equation ever remains hidden on an untested WPS build, saving, closing, and
  reopening the document restores its display.

## Windows validation pending for desktop idle-work fixes

The desktop idle-work fixes change shared wgpu/software and eframe/glow code:
IME platform-output deduplication, repaint scheduling, caret suspension/reset,
background-event delivery, and unchanged-preference persistence. Windows builds
from this source also receive these changes.

The controlled before/after reproduction covers KDE Wayland with Fcitx5 on
Linux. Matched Windows 10 VM (`10.0.19045.6456`, 22H2, 12 vCPU, 125% scale)
measurements and functional checks have now been recorded for release build
`ca84a17e04af93f9078208735ca5fe52ceb9000a2761c19ae0c5f4ffe2661eb1` (commits
`1166905`/`aeedfe3`):

- **VM idle measurements (`Software` profile, 5 s settle + 30 s measure × 3
  valid repetitions):** `empty`, `formula`, `hover`, `focus-loss`, and
  `minimized` all measured `0.000%` median process CPU (of 1 logical core), `0`
  IO write bytes, unchanged `settings.1.18.0.json` SHA-256 and mtime, `0.000`
  UI passes/s, and `0.000` paints/s. A 30 s `formula` probe on `--wgpu` (DX12
  WARP `Microsoft Basic Render Driver`, still `Software` profile) likewise
  measured `0.000%` CPU, `0` IO write bytes, `0.000` UI passes/s, and `0.000`
  paints/s; `--glow` is unsupported on this VM (OpenGL < 2.0).
- **VM functional checks:** Confirmed steady-caret visibility (`Software`
  profile, `blink = false`) and immediate canvas typing, focus loss/restoration,
  minimize/restore displaying the current equation, IPC single-instance
  activation from both unfocused and minimized states, atomic preference writes
  on real category edits with zero writes on re-clicking the active category,
  and Vietnamese input via active `EVKey64` VNI (`\text{tie6ng1}` ->
  `\text{tiếng}`) and Win32 Unicode commit (`x\text{ Bước 1 đến 2}`) with
  diacritic deletion and `Ctrl+Z`/`Ctrl+Y` undo/redo in source and canvas.

**Remaining native hardware-GPU Windows follow-up (still pending a physical GPU host):**

- Run a matched hardware-GPU Windows (`Native` profile) before/after comparison
  across hardware `wgpu`, `--software`, and `--glow` (where OpenGL 2.0+ is
  available) using 5 s settling, 30 s measurement, and 3 repetitions per case,
  verifying blinking caret deadlines under `Native` profile and cursor
  positioning across live DPI changes.
- Verify Windows built-in Vietnamese TSF preedit IME (`vi-VN` Telex/VNI
  composition/commit/cancel), which was not installed on the `en-US` test VM.
- Build and run the mandatory workspace verification commands natively on a
  Windows host when validating hardware-GPU behavior.

The existing uinput/KWin benchmark is Linux-only; see
[DESKTOP_IDLE_BENCHMARK.md](DESKTOP_IDLE_BENCHMARK.md#windows-10-vm-idle-and-functional-verification-2027-01-02)
for the recorded Windows 10 VM evidence and the
[Linux comparison evidence](../openspec/changes/archive/2026-12-10-reduce-desktop-idle-work/benchmark.md).

## Windows Virtual Machines (Software Rendering / Basic Render Driver)

- **Automatic CPU 2D software renderer fallback on GPU-less VMs:**
  - **Environment:** Windows guest virtual machines (and headless/software Linux setups) without GPU passthrough or 3D acceleration, where `wgpu` resolves to a software/CPU adapter such as `Microsoft Basic Render Driver` (DirectX 12 WARP) or `llvmpipe`/`lavapipe`.
  - **Resolution:** EqnTide probes `wgpu` adapters at startup and automatically routes software/CPU adapters to a CPU 2D rasterizer (`hdrshot-egui-backend` / `egui_software_backend` + `softbuffer`) instead of DX12 WARP, eliminating shader/swapchain overhead during hovering and typing without artificial input throttling. You can override backend selection with `--software` / `EQNTIDE_RENDERER=software` or `--wgpu` / `EQNTIDE_RENDERER=wgpu` (and `--vsync` / `EQNTIDE_PRESENT_MODE=vsync` when running hardware `wgpu`).
  - **Remaining caveat:** Window dragging/compositing performance still depends on the guest OS compositor (DWM) and VM display driver bandwidth.

- **Expected VM/software caret policy:** `VirtualGpu` and `Software` GPU
  profiles disable caret blinking, UI animation time, and shadows to reduce
  redraw work. A focused caret remains steadily visible. This policy predates
  the idle-work repair and is separate from renderer selection: `--wgpu` alone
  does not enable blinking. Check any `EQNTIDE_GPU_PROFILE` override first, or
  inspect the fresh `desktop_gpu.log` for automatic detection; running in a VM
  does not establish which profile was selected. See
  [DESKTOP_IDLE_BENCHMARK.md](DESKTOP_IDLE_BENCHMARK.md#gpu-profiles-and-caret-behavior)
  for profile-aware test expectations.

## XML behavior retained intentionally

- A CRLF produced by numeric XML entities (`&#13;&#10;`) is not normalized to
  LF by the XML parser, matching the W3C XML 1.0 rule for character references.


## Office mutation recovery and native limits

The Office and WPS add-in mutation hardening has been verified with automated
mock/package suites and live native acceptance across all six target
environments; see [OFFICE_ADDIN_NATIVE_TESTS.md](OFFICE_ADDIN_NATIVE_TESTS.md)
for the recorded builds and evidence. Unsupported or unverifiable presentation
groups, linked shapes, actions, animation, and advanced text effects are
declined before destructive replacement. Multiline bulleted text and unsupported
underline styles are also declined.

If a host prevents verified restoration, conversion stops and identifies the
uncertain target. WPS retains one detached recovery snapshot for 15 minutes;
native Word/PowerPoint attempt a UTF-8 recovery export and show its path. Save
a separate inspection copy and retain any recovery output until the source is
recovered, as host restrictions can still prevent export or restoration on
untested builds.

Case-sensitive presentation metadata and exact UTF-8/single-item request budgets
remain separate follow-ups. Reproduction probes and acceptance criteria are in
[OFFICE_ADDIN_FOLLOWUPS.md](OFFICE_ADDIN_FOLLOWUPS.md).

## WPS Presentation 12.1 linked-picture API limitation

EqnTide checks `shape.Type` (`msoLinkedPicture` / `msoLinkedOLEObject`) and `shape.LinkFormat.SourceFullName` before reading equation metadata so linked shapes are declined prior to mutation whenever the host exposes link identity. However, on tested WPS Presentation `12.1.0.29681` (Windows) and `12.1.2.29182` (Linux), WPS Presentation reports external linked pictures (`<a:blip r:link="..."/>`, including pictures linked via WPS's own `Shapes.AddPicture(path, -1, 0)`) with `Type = 13`, `LinkFormat.SourceFullName = ""`, and `LinkFormat.AutoUpdate = null`, making them indistinguishable from embedded pictures through the host JS/COM API. Avoid tagging externally linked pictures with `EQNTIDE_*` tags in WPS Presentation. (Microsoft PowerPoint 16.0 exposes `msoLinkedPicture` and declines linked pictures before mutation as expected.)

## WPS Presentation JS API does not expose `WindowBeforeDoubleClick`

Unlike WPS Writer (`libjswpsapi`), WPS Presentation's JavaScript Add-in bridge (`libjswppapi` on WPS `12.1`) exposes `WindowSelectionChange` but does not expose `WindowBeforeDoubleClick` (confirmed on both Linux `12.1.2.29182` and Windows `12.1.0.29681`). EqnTide does not emulate double-click via `WindowSelectionChange` and does not automatically switch Ribbon focus to `TabEqnTide` on selection; edit equations in WPS Presentation using the **Edit Equation** Ribbon button (or **Toggle LaTeX**).

## Microsoft PowerPoint LTSC 2408 does not emit `WindowBeforeDoubleClick` for Normal View pictures

`EqnTide.ppam` registers `Application.WindowBeforeDoubleClick` via `EqnTideEvents.cls` and defers `EditEquationMacro` through a one-shot Win32 `SetTimer`/`KillTimer` callback for EqnTide-tagged pictures only. Live testing on Microsoft PowerPoint LTSC 2408 (`16.0.17932.21216`, 64-bit) confirmed that the `WithEvents` sink binds and compiles cleanly (firing `WindowSelectionChange` in Normal View and `WindowBeforeDoubleClick` in Slide Sorter view), and that `HandleWindowBeforeDoubleClick` + `SetTimer` opens EqnTide cleanly on `EqnTide`-tagged pictures while skipping ordinary pictures, textboxes, groups, OMML, and OLE shapes. However, PowerPoint LTSC 2408 itself does not dispatch the COM `Application.WindowBeforeDoubleClick` event when double-clicking pictures or shapes in Normal View (`ViewType = 9`) or Slide View (`ViewType = 1`). On PowerPoint builds affected by this host behavior, use the **Edit Equation** Ribbon button (or **Toggle LaTeX**). Double-click-to-edit works natively in Microsoft Word and WPS Writer (Linux and Windows).
