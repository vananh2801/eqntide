# Proposal

## Why

In the desktop **Settings** tab, hovering over individual option buttons and controls (such as `Light` / `Dark`, `Math` / `Outline`, `Solid` / `Image`, `Textbook` / `AMS`, `Equation canvas` / `LaTeX source`, `Off` / `On`, and Keyboard Shortcuts controls) currently displays no tooltip. Adding concise, informative hover tooltips to every option control—while keeping card headings tooltip-free—makes each preference self-documenting without cluttering the Settings layout.

## What Changes

- Attach descriptive hover tooltips to every interactive option control inside every card of the **Settings** tab (`Appearance`, `Icon style`, `App background`, `Symbol notation`, `Startup focus`, `Active region underline`, and `Keyboard Shortcuts`), including disabled states via disabled-hover tooltips where applicable.
- Keep Settings card headings (`Appearance`, `Icon style`, `App background`, `Symbol notation`, `Startup focus`, `Active region underline`, `Keyboard Shortcuts`) free of tooltips.
- Refine the `Overlay opacity` and `Canvas opacity` control tooltips so each explains what surface it affects in addition to drag/type interaction.
- Centralize Settings tooltip copy in a clean lookup/helper structure so it integrates smoothly with the desktop localization (`desktop-i18n`) system without duplicating string definitions.

## Capabilities

### New Capabilities
- `desktop-settings-tooltips`: Hover tooltips on every interactive option control in the desktop Settings view (excluding section titles), covering both enabled and disabled states without causing idle repaints or unintended preference writes.

### Modified Capabilities
<!-- No existing capability requirements are altered; this adds hover tooltip behavior on top of existing Settings controls. -->

## Impact

- Affected files: `apps/desktop/src/app/settings_ui.rs`, `apps/desktop/src/app/shortcuts_ui.rs`, and desktop Settings UI tests under `apps/desktop/src/app/tests/`.
- No persisted settings schema changes, no new dependencies, and no impact on `eqntide` core, `eqntide-bridge`, CLI, or Office/WPS add-ins.
