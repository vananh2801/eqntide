# Spec Delta

## ADDED Requirements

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
