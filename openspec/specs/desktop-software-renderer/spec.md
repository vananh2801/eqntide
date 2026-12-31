# desktop-software-renderer Specification

## Purpose

Defines automatic graphics-adapter selection, direct CPU 2D software rendering fallback for GPU-less and virtualized environments, and responsive input/repaint scheduling for the native desktop editor.

## Requirements

### Requirement: Automatic software renderer selection for CPU-only adapters
The desktop application SHALL inspect available graphics adapters (or explicit `--software` / `--wgpu` / `--glow` flags and `EQNTIDE_RENDERER` overrides) at startup and SHALL select the direct CPU 2D software rendering backend whenever no hardware-accelerated `wgpu` adapter is available or the selected adapter reports `DeviceType::Cpu` (such as Windows `Microsoft Basic Render Driver` / WARP or Linux `llvmpipe`/`lavapipe`), unless an explicit override forces `wgpu` or `glow`.

#### Scenario: Windows VM without GPU acceleration routes to CPU software backend
- **WHEN** `eqntide-desktop` starts on Windows without an explicit renderer override and `wgpu` only exposes `Microsoft Basic Render Driver` (`DeviceType::Cpu`)
- **THEN** the application MUST initialize the CPU 2D software renderer instead of creating a DX12 WARP swapchain

#### Scenario: Hardware GPU or explicit override uses hardware-accelerated backend
- **WHEN** `eqntide-desktop` detects a hardware GPU adapter (`DiscreteGpu`, `IntegratedGpu`, or hardware-backed `VirtualGpu`) or receives `--wgpu` / `EQNTIDE_RENDERER=wgpu`
- **THEN** the application MUST use the `wgpu` renderer configured with low-latency presentation (`AutoNoVsync` unless overridden, `desired_maximum_frame_latency = Some(1)`)

#### Scenario: Explicit software override forces CPU 2D renderer
- **WHEN** `eqntide-desktop` is launched with `--software` or `EQNTIDE_RENDERER=software`
- **THEN** the application MUST launch using the CPU 2D software renderer regardless of host GPU hardware

### Requirement: Direct CPU 2D framebuffer rendering preserves desktop parity
The CPU 2D software backend SHALL rasterize `egui` tessellated primitives and texture updates directly into an in-memory pixel buffer and present via native 2D window surface blitting (`softbuffer`) while preserving `#![forbid(unsafe_code)]`, HiDPI `pixels_per_point` scaling, AccessKit tree updates, IME input, equation canvas rendering, and window resize/occlusion handling.

#### Scenario: Window resize and DPI scaling update software surface cleanly
- **WHEN** the window is resized or its scale factor changes while running on the CPU software renderer
- **THEN** the backing pixel buffer MUST resize to match non-zero physical surface dimensions and render crisp UI at the current `pixels_per_point` without crashing on zero-sized or minimized states

#### Scenario: Idle and unchanged frames skip redundant CPU rasterization
- **WHEN** no `egui` shapes, texture deltas, surface dimensions, scale factor, or clear color have changed (including window-drag `Moved` events and redundant OS exposes)
- **THEN** the runner MUST skip re-tessellating and re-rasterizing the UI until an input or state change occurs

### Requirement: Responsive unthrottled input and repaint scheduling
The desktop event loop SHALL process pointer motion, hover transitions, keyboard typing, scrolling, and `egui` multi-pass `RequestRepaint` events without artificial settle delays or frame-rate caps that freeze hover feedback or delay typing responses.

#### Scenario: Hovering and typing schedule immediate UI updates without artificial settle delays
- **WHEN** the user moves the pointer across palette/sidebar controls or types in the equation canvas or LaTeX source box
- **THEN** the runner MUST deliver events and process `RequestRepaint` without imposing `HOVER_SETTLE_DELAY` or `frame_cap` delays

### Requirement: Dependency policy compliance gate with fallback removal of ineffective throttling
Any newly introduced software-rendering crates SHALL pass `cargo deny --all-features --workspace --locked check advisories licenses bans sources` across all configured workspace targets without weakening `deny.toml` rules; if compliance fails during implementation, the software-backend integration SHALL be aborted and the ineffective VM throttling workarounds SHALL still be removed cleanly.

#### Scenario: Dependency audit passes before retaining software backend
- **WHEN** `hdrshot-egui-backend` and `softbuffer` are added to `apps/desktop/Cargo.toml` and resolved in `Cargo.lock`
- **THEN** `cargo deny --all-features --workspace --locked check advisories licenses bans sources` MUST exit zero with no unapproved licenses, wildcard versions, or unignored `unmaintained`/`unsound` advisories

### Requirement: Bounded native desktop idle work
The desktop application SHALL wait for input, pending work, or an intentional visual deadline when idle. Focused caret blinking SHALL remain functional without a continuous redraw loop when enabled by the active visuals and GPU profile. The existing `VirtualGpu` and `Software` policy SHALL retain a steadily visible focused caret with blinking disabled. A repaint request already fulfilled by later UI work SHALL NOT perpetuate redundant redraws.

#### Scenario: Empty focused canvas settles to intentional caret updates
- **WHEN** an empty canvas has focus, caret blinking is enabled, and input, startup tasks, animations, and tooltip transitions have settled
- **THEN** ongoing UI updates occur only for intentional caret transitions or newly arriving work, without continuous UI passes or presentations between those transitions

#### Scenario: GPU profile with blinking disabled retains a steady caret
- **WHEN** the active `VirtualGpu` or `Software` profile disables blinking and the canvas is focused with no pending work or visual transitions
- **THEN** the caret remains steadily visible without scheduling blink-only UI updates
- **AND** typing, pointer input, and background delivery remain responsive under that profile's existing animation policy

#### Scenario: Hover settles after feedback is displayed
- **WHEN** the pointer remains stationary over a sidebar item or palette tile after hover feedback and tooltip transitions finish
- **THEN** the application returns to bounded idle work without losing hover feedback or continuously redrawing the unchanged control

#### Scenario: Editing and category switching return to idle
- **WHEN** the user types a formula or changes a palette category and the resulting parse, render, layout, and visual transitions finish
- **THEN** the application returns to waiting for input, pending work, or the next intentional visual deadline

#### Scenario: Fulfilled repaint requests do not restart rendering
- **WHEN** an outstanding repaint request has already been fulfilled by subsequent UI work
- **THEN** receiving that stale request does not start an unnecessary sequence of UI updates or presentations

### Requirement: Inactive native windows suspend visual-only work
The desktop application SHALL suspend caret animation when its window loses focus and suspend visual-only rendering while minimized or reported occluded. Background work and window activation SHALL remain serviceable, and restoring focus or visibility SHALL promptly refresh the current UI.

#### Scenario: Focus loss stops caret-only wakeups
- **WHEN** the editor window loses focus and has no pending background work or other visual transitions
- **THEN** caret blinking does not continue waking the UI and returning focus restores the active profile's caret behavior, resetting the blink phase when blinking is enabled and retaining a steady visible caret when disabled

#### Scenario: Minimized window still processes activation and background completion
- **WHEN** a minimized or reported-occluded editor receives a background completion or activation request
- **THEN** it processes the event without a continuous hidden rendering loop and displays current state promptly when restored

### Requirement: Reproducible native idle resource verification
Desktop resource verification SHALL exercise the production native event loop with real mouse/keyboard input, verify UI states, isolate user settings, and compare matched before/after release builds. Results SHALL distinguish CPU per core, actual file writes, preference changes, UI passes, presentations, and interrupted samples. Reports SHALL separate qualitative observations from controlled measurements.

#### Scenario: Repeatable automated native benchmark
- **WHEN** the desktop idle benchmark runs on a supported interactive session
- **THEN** it repeats the same recorded input sequence and settled measurement intervals for both builds, records environment and UI-state evidence, and excludes samples disturbed by unrelated input or failed state transitions
- **AND** the report identifies OS, build, renderer, adapter, GPU profile, blink policy, and evidence source for each configuration

#### Scenario: Windows VM observation stays distinct from measured acceptance
- **WHEN** a user reports low idle CPU on a Windows VM without a recorded build/profile and matched resource samples
- **THEN** the report is retained as qualitative Windows VM coverage without assigning Linux measurements or a measured before/after reduction to Windows
- **AND** native-GPU Windows, IME, focus, and restoration checks remain explicitly unverified until exercised on the corresponding configuration

#### Scenario: Diagnostic activity does not masquerade as idle disk writes
- **WHEN** a settled idle interval is measured with diagnostics enabled
- **THEN** measurements are buffered until the interval ends and reports distinguish application file writes from IPC wakeups and report export writes

#### Scenario: Idle optimization preserves interactive behavior
- **WHEN** the user types, moves across controls, scrolls, composes text through an IME, or restores the editor after idle
- **THEN** input and visual feedback remain responsive without artificial settle delays or a frame-rate cap introduced to conceal unnecessary idle activity

### Requirement: Native redraws preserve pending work
Desktop SHALL restore exposed pixels while retaining pending visual deadlines and delivering queued edits, activation and background events. Duplicate notifications for a pending redraw SHALL share a delivery when the window can receive it.

#### Scenario: An exposure precedes a timer
- **WHEN** the OS exposes unchanged content before a scheduled caret transition or zoom settle
- **THEN** the current picture is recoverable and the transition still occurs without further input

#### Scenario: Work arrives during redraw
- **WHEN** input or a background completion arrives before an outstanding redraw is delivered
- **THEN** the next UI reflects the latest work and required layout follow-ups remain available

### Requirement: Responsive interactive rendering
The editor SHALL avoid repeated work on unchanged equation pixels and allow zoom feedback to proceed during routine settings writes across wgpu, software and Glow.

#### Scenario: Rapid zoom followed by close
- **WHEN** a sequence of canvas zoom changes is followed by a normal exit
- **THEN** visual updates can proceed while earlier saves complete and the final zoom is persisted atomically before shutdown

#### Scenario: Repeated exposure with intact software pixels
- **WHEN** an unchanged software frame needs presentation and the surface still contains the last complete image
- **THEN** the image is reused without rasterizing the full scene again

#### Scenario: Edits supersede a pending zoom refresh
- **WHEN** a keyboard edit and a zoom refresh are due in the same UI pass
- **THEN** the edited equation is rendered at current density without first uploading the obsolete zoom result

### Requirement: Frame pacing evidence
Desktop release benchmarks SHALL distinguish UI activity, rendering work, presentation attempts and idle work and allow comparison with the frame budgets for 60, 120 and 144 Hz.

#### Scenario: Comparing renderers
- **WHEN** a developer evaluates an input sequence
- **THEN** results identify the workload and backend, report available latency percentiles and explicitly distinguish unmeasured display behavior

### Requirement: Comparable active scrolling measurements
Release comparisons SHALL distinguish active scrolling, blocked input and recovery for the palette and dropdowns. Reports SHALL separate process CPU, GPU activity where observable, UI work, rendering and input response by environment and renderer. Resource savings SHALL preserve input delivery, travel and responsiveness.

#### Scenario: Matched comparisons on Linux and a Windows 10 VM
- **WHEN** baseline and candidate builds replay the same native wheel sequence on each environment
- **THEN** each report identifies the actual renderer and adapter, scale, window size, workload, valid repetitions and process CPU normalized to one logical core
- **AND** the report compares travel, received input, frame intervals and available response percentiles within each matched pair
- **AND** GPU measurements identify their source and scope, with missing counters explicitly marked unavailable

#### Scenario: Distinguishing movement from recovery
- **WHEN** a run includes motion, repeated wheel input toward a blocked edge and a stationary pointer after input stops
- **THEN** the report separates those intervals and excludes interrupted or unmatched runs from comparisons
- **AND** it reports CPU change against the active baseline independently for each primary workload without treating lost input or shorter travel as savings

### Requirement: Correct presentation during localized scrolling
When scrolling changes only part of a view, the desktop SHALL avoid rebuilding unchanged equation imagery solely due to scrolling. Displayed pixels SHALL agree with a full redraw, including overlays and newly exposed areas.

#### Scenario: Scrolling over an unchanged equation
- **WHEN** the user scrolls the palette with a settled equation at constant zoom, scale and theme
- **THEN** scrolling alone causes no fresh equation rasterization or equation texture upload
- **AND** the equation, tile edges, indicators and hover feedback remain visually correct

#### Scenario: Concurrent changes during scrolling
- **WHEN** a popup closes, a caret changes, a background result arrives or the window is exposed, resized or moved between scales during motion
- **THEN** the next displayed result accounts for all changed areas without stale pixels, missing content or obscured controls
- **AND** pending visual updates and input continue without an artificial delay or frame cap

#### Scenario: Display-aware wheel animation
- **WHEN** the native renderer can compute intermediate wheel animation states faster than the current display can present them
- **THEN** it may schedule the same pass's animation follow-up using that display's refresh interval, including time already spent rendering
- **AND** new wheel events, pointer changes, edits, earlier timers and background work can still wake it immediately
- **AND** missing refresh information preserves immediate repaint delivery
