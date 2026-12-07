# Proposal

## Why

On Windows, starting EqnTide from WPS can leave keyboard input in WPS while the editor appears behind it. Launching EqnTide from the installer can similarly leave Explorer in front.

## What Changes

- Bring the editor forward for Insert and Edit in WPS Writer and Presentation, whether EqnTide is starting or already open.
- Give the desktop window focus when the user selects Launch EqnTide on the installer's finish page.

## Capabilities

### New Capabilities

- `desktop-window-activation` covers keyboard focus when the user opens EqnTide from WPS or the installer.

### Modified Capabilities

## Impact

The change affects the desktop window’s first frame. Windows acceptance checks cover the WPS add-ins and the installer finish page.
