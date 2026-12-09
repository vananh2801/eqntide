# Design

## Context

See `proposal.md` for motivation and the canvas delta spec for observable behavior. A design is warranted because transition detection, focus restoration, asynchronous rendering, popup placement, and repaint scheduling must agree before implementation.

`App::is_caret_in_text()` already identifies the effective text mode from an `mtext` caret node. `canvas/painting.rs` computes the caret rectangle in viewport coordinates and paints the two caret colors. Keyboard handling can run early in `shell.rs` or later in canvas drawing, guarded by `keyboard_handled`; pointer navigation runs in canvas drawing. The command popup uses a foreground area anchored below the caret and takes text input focus. Theme tokens provide 13 DIP UI text, 4/8 DIP spacing, and an 8 DIP surface radius.

## Goals / Non-Goals

**Goals:** Keep feedback synchronized with the mode actually used for typing, preserve editor focus and hit testing, and keep rendering bounded to the visible canvas with a finite repaint lifetime.

**Non-Goals:** Change text-boundary navigation, caret colors, command buffering, saved documents, persisted preferences, or system IME candidate window placement. No new user setting or dependency is required.

## Decisions

### Use one transient canvas state and the existing mode predicate

Keep the last observed mode, notification start time, transition caret/revision, and captured popup rectangle in the canvas subsystem, with only the minimum shared state on `App`. Do not store notification data in the editor document or undo history. Put cohesive notification helpers in a normal canvas submodule to avoid enlarging the main painter unnecessarily.

Observe the final mode after input processing for the frame, including the early shell keyboard path, late canvas keyboard path, and pointer navigation. Comparing the effective mode rather than individual key handlers also covers Enter, deletion, undo, redo, and palette edits without duplicating transition logic. Coalesce transitions processed in a single rendered frame to the resulting mode; there is never a queue.

On the first eligible observation, record the mode silently. While focus is absent, editing is disabled, command entry is open, or the editor view is inactive, clear both the notification and observation baseline. Equation/session replacement also clears them. This prevents stale feedback when returning to the canvas. Handle application-window focus explicitly as well as widget focus; leaving the editor view must reset state even when canvas drawing is skipped.

An alternative is firing notifications in every navigation handler. That risks missing pointer or history actions and seeing different behavior between the two keyboard paths. Frame-level mode observation is simpler and shares the exact predicate used by caret coloring.

### Use deterministic UI time and bounded repaint requests

Use the UI clock so tests can advance time without sleeping. Notification opacity follows three phases: linear fade-in during 0..80 ms, full opacity during 80..780 ms, and linear fade-out during 780..900 ms. Expire it at 900 ms. A new transition replaces the mode and start time, restarting the same phases. Same-mode movement and typing change neither the popup position nor its timer.

Request animation repaints during the fades and schedule the next deadline during the hold. Stop notification-specific repaint requests when the state expires or is cleared. Keep the timer independent of caret blinking and do not reset it for scroll, zoom, theme changes, or unavailable geometry. If valid geometry returns before expiry and the transition caret and equation revision are unchanged, capture the initial position and render the remaining lifetime. Otherwise suppress this notification rather than anchoring it to a later caret; expired feedback never replays.

Always-visible labels were considered during exploration; the user selected automatic hiding to reduce obstruction.

### Paint a passive overlay in logical UI dimensions

Measure the label with the existing proportional UI font at 13 DIP. Add 8 DIP left/right and 4 DIP top/bottom padding. Use the existing 8 DIP surface radius, a solid neutral theme surface distinct from the canvas, `text_primary`, no stroke, and a subtle shadow based on existing popup styling. Apply fade opacity to the complete popup, including its shadow. Preserve theme contrast instead of relying on the mode-specific caret color.

Use a clipped overlay painter without allocating a clickable widget or scrollable space. The popup must neither take focus nor block canvas hit testing. Equation zoom affects the initial caret anchor only; popup typography, padding, gap, and shadow remain in logical UI units and honor display DPI normally. Keep existing caret color feedback alongside the label.

### Capture the transition position once with explicit edge handling

At each mode change, capture the popup rectangle from the same current screen-space caret geometry as caret painting, independently of blink visibility. Keep that rectangle unchanged for the rest of the notification. For its initial placement:

```text
popup_center_x = caret_center_x
popup_top      = caret_bottom + 8 DIP
```

Clamp horizontally to the actual canvas content viewport, excluding scrollbars. If there is insufficient room below, try 8 DIP above the caret; if neither fits, clamp vertically within the viewport. Clip the shadow and body to that viewport. If the viewport is smaller than the popup, clip rather than enlarging it or overlapping neighboring panels. Suppress painting for an offscreen caret or missing/stale render geometry; never use the existing generic caret fallback as a notification anchor.

Initial placement must use geometry for the equation revision at the transition. A pending background render must not produce a popup at an unrelated position. Once captured, the rectangle remains valid across later same-mode edits: keep its screen coordinates fixed during caret movement, typing, scrolling, or zoom changes. Continue clipping to the current viewport. A new mode change discards the old rectangle and captures a new position.

Strictly keeping a below-caret position at every edge would clip the message unnecessarily. Centering and below-caret placement are defaults; the viewport fallback prioritizes readability near boundaries.

### Give command entry and IME preedit priority

Discard the notification as soon as command entry opens, and establish a silent baseline when canvas focus returns. For in-canvas IME preedit, avoid its painted bounds when selecting the initial below/above placement; suppress notification painting if no unobstructed placement fits. If preedit later overlaps a captured rectangle, suppress painting without moving that rectangle. Do not change IME output geometry or intercept composition input.

## Risks / Trade-offs

- Early keyboard handling or asynchronous rendering could show the right label at an old anchor. Mitigation: observe after input and require current caret geometry; test both shell and canvas input paths.
- An overlay could accidentally absorb pointer events or expand scrolling. Mitigation: use painting only and verify click-through and unchanged content extents.
- Transparent canvas/image backgrounds could reduce contrast. Mitigation: use a solid theme surface and validate Light/Dark with low canvas opacity.
- Fast repeated transitions restart the fade and can briefly reduce opacity. Mitigation: keep the 80 ms entry animation short, replace a single label, and avoid queued notifications.
- Bottom-edge fallback relaxes the preferred below-caret placement. Mitigation: use it only when the normal position does not fit and keep the popup inside the canvas.

## Migration Plan

No migration or saved-state changes are needed. Ship with the desktop UI after targeted behavioral checks, visual verification, and the repository's required workspace checks. Rollback removes the transient notification state and painter; existing caret feedback remains intact.
