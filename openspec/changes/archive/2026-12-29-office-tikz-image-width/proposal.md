## Why

Users need predictable Office image sizes after insertion and editing, including when documents contain tables or stretched pictures.

## What Changes

- Add an Office-only Image Width control after Zoom in the TikZ footer.
- Initialize it from the selected picture or one third of the page text width.
- Return proportional dimensions based on the newly rendered picture.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-tikz-editor` — session-local output width.
- `office-tikz-integration` — initial width and proportional placement.

## Impact

Desktop, bridge session open/status, Word and PowerPoint VBA, WPS Writer and Slides add-ins. Existing clients can omit the width.
