# desktop-canvas-crisp-zoom Specification

## Purpose

Defines zoom- and display-DPI-aware equation canvas rasterization so rendered formulas remain sharp across all supported zoom levels and display densities while preserving interactive geometry, bounded memory usage, and responsive zoom interaction.

## Requirements

### Requirement: Physical-pixel-matched equation canvas rasterization
The desktop Equation Canvas SHALL rasterize the equation bitmap at the effective physical pixel density corresponding to the active zoom factor and display scale factor whenever zoom, display scale, or equation content settles, while keeping layout point bounds, hit-testing coordinates, placeholder boxes, and caret positions invariant.

#### Scenario: Zooming out renders crisp downsized glyphs without bilinear aliasing
- **WHEN** the user sets canvas zoom to `1.5x` on a `1.0x` or `2.0x` display and zoom input settles
- **THEN** the equation texture is rasterized to match the target physical pixels per point rather than downscaling a fixed `8.0 px/pt` texture
- **AND** hit-testing, caret positions, and selection rectangles remain aligned with the painted formula

#### Scenario: Zooming in on HiDPI displays renders sharp glyphs beyond baseline density
- **WHEN** the user zooms to `4.0x` on a `2.0x` HiDPI display and zoom input settles
- **THEN** the rasterizer scales above the legacy `1.0` (`8.0 px/pt`) ceiling up to the safe texture and pixel budget
- **AND** painted formula bounds align to physical pixels without half-pixel interpolation blur

### Requirement: Responsive debounced zoom transitions across all zoom controls
Changing canvas zoom via either `Ctrl + Wheel` over the canvas or the footer zoom control (or changing display DPI) SHALL keep the existing texture displayed at the new logical size during continuous interaction and schedule a 1:1 re-rasterization once the zoom change settles, without blocking or dropping immediate re-renders on equation edits.

#### Scenario: Rapid zoom gestures stay interactive while settling to crisp pixels
- **WHEN** the user scrolls `Ctrl + Wheel` or drags the footer zoom control across multiple zoom steps
- **THEN** the canvas scales the current equation texture immediately for visual continuity
- **AND** once the zoom settles, a single re-rasterization updates the texture to match the final zoom and display DPI without continuous idle wakeups afterward

#### Scenario: Equation edits remain synchronous regardless of pending zoom settle
- **WHEN** the user edits the equation while a zoom settle timer is pending
- **THEN** the edit triggers immediate re-rasterization at the current target physical density and clears the stale zoom timer

### Requirement: Bounded texture dimensions and pixel budgets
Equation canvas rasterization SHALL clamp requested raster scale against the backend's maximum texture side and total pixel budget so wide or deeply nested equations at high zoom and HiDPI never exceed renderer limits or allocate unbounded memory.

#### Scenario: Oversized formula at maximum zoom clamps safely within texture bounds
- **WHEN** a very wide equation is viewed at `4.0x` zoom on a `3.0x` display scale
- **THEN** the target raster scale is clamped so neither texture width/height exceeds the active backend's texture limit nor total pixels exceed the raster pixel budget
- **AND** the canvas scales the bounded texture cleanly to the full logical equation size without panicking or failing to display

### Requirement: Measurable CPU, GPU memory, RAM, and interaction latency comparison
The change SHALL provide reproducible release-mode benchmarks—including native mouse and keyboard input replay on the desktop window—comparing baseline and updated behavior across CPU render/paint time, input-to-display and zoom-settle latency, GPU texture upload and retained texture bytes, and process resident memory.

#### Scenario: Comparative benchmark reports before/after metrics across zoom and DPI matrix
- **WHEN** the opt-in release benchmark is executed for both baseline and updated behavior
- **THEN** it outputs structured measurements covering CPU time (`rasterize` / `UI` / software paint), GPU texture upload bytes and retained texture bytes, and process `VmRSS` / `VmHWM` across small, medium, and large equations

#### Scenario: Native mouse and keyboard benchmark measures real zoom and typing latency
- **WHEN** the native benchmark drives the production desktop window with real `Ctrl + Wheel` scroll bursts, footer zoom adjustments, and keyboard formula typing at low and high zoom (`1.5x` and `4.0x`) across `wgpu` and `software` renderers
- **THEN** it records median and p95 input-to-frame delay, zoom-to-crisp-settle latency, typing latency under high zoom, CPU core usage, memory footprint, and zero residual idle wakeups after zoom settles
