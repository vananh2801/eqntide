# Proposal

## Why

A native redraw can discard a pending visual deadline or redraw unchanged pixels. Repeated zoom edits can also stall the UI on synchronous filesystem work.

## What Changes

- Preserve scheduled work across exposures, coalesce redraws and service background work promptly.
- Reuse unchanged rendering work, including software output where safe, and avoid obsolete equation rasterization and texture uploads.
- Move frequent zoom preference I/O off the rendering path while retaining atomic saves and exit ordering.
- Compare release builds and provide frame pacing diagnostics across wgpu, software and Glow.

## Capabilities

### New Capabilities

### Modified Capabilities

- `desktop-software-renderer` gains requirements for exposure handling, interactive frame cost and measurable pacing.

## Impact

Affects Desktop's native runner, shared editor, settings persistence, renderer tests and benchmark guidance. Public APIs, visual appearance and package dependencies stay unchanged.
