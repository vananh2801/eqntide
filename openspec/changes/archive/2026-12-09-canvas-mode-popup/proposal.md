# Proposal

## Why

The Equation Canvas distinguishes Text and Math input by caret color, but the colors are not always easy to tell apart. A brief, readable label at the caret will make mode transitions explicit while keeping the formula unobstructed during normal typing.

## What Changes

- Show a non-interactive `Text` or `Math` popup when the focused, enabled canvas changes input mode.
- Center the popup horizontally below the caret with an 8 DIP gap, using the existing UI font, spacing, surface radius, and Light/Dark color roles.
- Fade in over 80 ms, remain fully visible for 700 ms, then fade out over 120 ms. A subsequent mode change replaces the label and restarts its lifetime; movement within the same mode does not retrigger it.
- Keep the popup fixed at the mode-transition position until it expires or the mode changes again, handle viewport edges, and suppress the popup when canvas focus is lost or command entry takes priority.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-canvas-editing`: Add transient caret-anchored input-mode feedback on Text/Math transitions.

## Impact

- Desktop canvas painting and transient UI state in `apps/desktop/src/app/`, reusing the existing `is_caret_in_text()` mode predicate and caret geometry.
- Theme tokens and canvas input/rendering tests where needed; existing caret color feedback remains available.
- No new dependencies, persistent settings, document format changes, or editor-core API changes. Release packaging is outside this change.
