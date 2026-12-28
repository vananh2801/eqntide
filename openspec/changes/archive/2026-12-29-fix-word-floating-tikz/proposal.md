# Proposal

## Why

In Word on Windows 10, switching an inserted TikZ picture to Square wrapping and dragging it leaves the source tag intact but breaks Edit, double-click and Toggle. Word now reports a floating shape, and the add-in searches only inline pictures.

## What Changes

- Recognize explicitly selected floating TikZ pictures in Word and keep their placement when editing.
- Toggle between a floating picture and editable source at the same anchor, preserving the body text.
- Keep inline insertion, paragraph alignment and ordinary picture handling intact.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `office-tikz-integration` gains Word placement and selection requirements for floating TikZ images.

## Impact

Changes the Word VBA module, packaged template and regression tests. Uses the existing bridge and metadata format. Other hosts are unchanged.
