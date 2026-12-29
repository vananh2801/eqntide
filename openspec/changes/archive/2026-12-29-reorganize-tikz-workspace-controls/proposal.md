## Why

The TikZ footer mixes editor tools with render settings and places Preview far from Save. Grouping controls by the pane they affect makes the next action easier to find.

## What Changes

- Move Template to the code header and zoom controls to the preview header.
- Use a single percentage control with the main editor’s 10 percentage point steps from 20% to 400% and click to reset to 100%.
- Keep engine and DPI values on the left without duplicate labels, followed by image width in Office sessions.
- Place Preview or Stop immediately beside the rightmost Save action.
- Keep the desktop and its background tools free of visible console windows on Windows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-tikz-editor` — pane headers, zoom interactions and footer grouping.

## Impact

Desktop TikZ UI, localized tooltips, layout and interaction tests. Existing Office sizing, export formats, compilation and settings formats stay unchanged.
