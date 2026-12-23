# Design

## Context

The four selectors use egui combo boxes. Save uses a split button and a separate popup anchored above its right edge. Matrix depends on the selector response ID for keyboard handling. Settings attaches tooltips to the response and options.

## Goals / Non-Goals

Share caret rendering, sizing and popup spacing across modules. Keep selection, focus and Save actions in their current owners. Leave navigation, tree disclosure and other icon consumers alone.

## Decisions

- Embed `caret-down.svg` and `caret-up.svg` from `assets/icons/sources/tabler/` with `include_str!` in `tabler_icon_source` in `apps/desktop/src/ui/icons.rs`. Reuse the DPI-aware cache and tint the filled artwork with the control foreground. A shared helper selects the asset from the list direction.
- Add both names to `DESKTOP_ICONS` in `scripts/assets/render_icons.py` so the SVG checker parses each file. Update the expected count in `tests/python/test_icons.py` from 32 to 34 and retain the exact filename comparison. Listing them only as test exceptions would bypass XML validation.
- Describe both outline and filled Tabler artwork in `NOTICE`. The carets are desktop-only assets. Keep the four Ribbon icons, generated PNGs and Ribbon manifest unchanged.
- Use a common selector wrapper for the four fields. Reserve the trailing button-height square inside the existing width, reuse Save's leading button padding and theme spacing, and retain a single interactive response. Reusing the entire split button would add a second action and divider.
- Use egui popup state and stable IDs for selectors. Use the existing Save menu flag for the split action. Separate click flags could drift after Escape or an outside click. Choose the caret from the rendered popup position. Keep lists above or below their trigger and scroll long lists inside the available space.
- Prefer an upward anchor for Batch and retain Save's right alignment. Use the theme's 6px spacing token. An icon override alone cannot control the popup gap. Where needed, use an anchored egui popup with scrolling, existing selectable styles and keyboard support.

## Risks / Trade-offs

- Long translated labels could overlap the icon. Reserve the icon area before laying out text and test the narrow Size field and minimum window.
- Changing popup plumbing could let Escape close Matrix or disturb editor focus. Exercise dismissal with the host still active and check focus restoration.
- Existing icon-based tests locate Save by chevron. Update those lookups locally and retain the chevron checks for folders and pins.

## Migration Plan

Ship the supplied assets and UI changes together. Revert the UI and registration together if needed. No stored settings require migration.
