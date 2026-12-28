# Proposal

## Why

WPS Docs loses access to TikZ commands when the user changes text wrapping and moves a picture. This occurs both for a reopened Word diagram and for a diagram created in WPS.

## What Changes

- Recognize selected floating TikZ pictures in both Edit commands, double-click and Toggle.
- Keep wrapping and position through floating picture and editable source conversions. Protect the anchor text and neighboring pictures.
- Retain inline insertion and paragraph alignment.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `office-tikz-integration` gains placement requirements for WPS Writer.

## Impact

WPS Writer JavaScript, packaged script checks and host regression tests. The bridge contract and other hosts stay unchanged.
