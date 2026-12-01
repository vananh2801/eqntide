# Proposal

## Why

Office sessions supply the font size at the insertion point, which currently also scales the Equation Canvas preview. Users need a stable editing size across Word, PowerPoint, WPS Docs, WPS Slides, and standalone sessions while retaining the intended document output size.

## What Changes

- Render the Equation Canvas using a fixed 12 pt base size independent of the session or footer Font size.
- Keep footer Zoom and Ctrl+Wheel as the controls for canvas magnification, preserving their bounds, persistence, and pointer anchoring.
- Keep Font size responsible for equation output size, including Office insertion and standalone export.
- Align canvas caret, selection, placeholders, and hit testing with the fixed preview size.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-canvas-editing`: Require preview size and interaction geometry to be independent of output font size.

## Impact

Desktop preview rendering in `desktop/src/app/events.rs`, geometry in `desktop/src/app/canvas.rs`, and related desktop tests are affected. Office session font handling and export must retain existing output semantics. No bridge protocol, settings schema, or dependency changes are expected.
