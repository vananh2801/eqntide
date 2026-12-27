# Spec Delta

## ADDED Requirements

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
