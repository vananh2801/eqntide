# Proposal

## Why

When editing complex or nested equations on the desktop Equation Canvas, vertical caret height alone can be subtle when adjacent slots share similar heights. Providing an optional MathType-style horizontal underline along the bottom edge of the active insertion region lets users clearly see both the vertical and horizontal extent of the slot or row they are typing into.

## What Changes

- Add an optional `Active region underline` setting (`Off` by default / `On`) in Settings directly beneath `Startup focus`, using the same two-button selector style and persisted across restarts in `settings.json`.
- When enabled, paint a MathType-style horizontal line segment along the bottom edge of the active insertion region, joined to the bottom of the vertical caret bar, matching the active caret color (`pal.caret` / `pal.text_caret`) and blink state without altering idle CPU wake behavior.
- Scope the horizontal bar cleanly:
  - Follow the active insertion region resolved for the caret (so `<mtext>` inside a row spans the enclosing row rather than just the text token, and non-empty `<msqrt>` spans only the radicand children without the radical sign).
  - Clamp horizontally to include the caret's `x` position so vertical and horizontal bars always connect cleanly (`└` / `┴` / `┘`).
  - Omit the horizontal bar inside empty placeholders (`□`) and whenever an active selection exists (`selection_span().is_some()`).

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-canvas-editing`: Add optional MathType-style horizontal underline along the bottom edge of the active insertion region when enabled.
- `desktop-settings-persistence`: Add persisted `caret_underline` preference (`false` by default) and Settings UI control after `Startup focus`.

## Impact

- Settings schema and UI in `apps/desktop/src/settings/mod.rs`, `apps/desktop/src/app/mod.rs`, and `apps/desktop/src/app/settings_ui.rs`.
- Caret geometry and canvas painting in `apps/desktop/src/app/canvas/geometry.rs` and `apps/desktop/src/app/canvas/painting.rs`.
- Tests in `apps/desktop/src/settings/tests.rs`, `apps/desktop/src/app/tests/batch_settings_tests/preferences_cases.rs`, and `apps/desktop/src/app/tests/canvas_input_tests/caret_cases.rs`.
