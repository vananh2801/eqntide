# Spec Delta

## ADDED Requirements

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
