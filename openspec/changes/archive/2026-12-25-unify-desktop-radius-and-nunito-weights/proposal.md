# Proposal

## Why

The desktop equation editor currently mixes inconsistent corner radii across neighboring and nested widgets (such as an `8px` Equation canvas paired with a `6px` LaTeX source box, `8px` floating modals sharing the same radius as a tiny `Math`/`Text` caret pill, and `6px` checkboxes appearing nearly circular) and relies on single-weight `Nunito-Regular` whose lack of a `Medium` weight leaves `ui.strong()` and `ui.heading()` without real typographic weight hierarchy. Unifying the corner-radius system into a crisp 5-tier scale and registering static **Nunito Medium** (`500`) alongside **Nunito Regular** (`400`) for headings, section titles, and strong labels (while keeping `Nunito-Bold` for generated palette/sidebar icons) makes the desktop interface visually coherent and gives headings and emphasized labels clear weight contrast above buttons and body copy without widening controls or disturbing existing window proportions.

## What Changes

- **5-tier technical corner-radius system**: Replace the ad-hoc two-tier (`6px` / `8px`) plus `2px` overlay scheme with five semantic tiers (`2px` micro, `4px` compact/nested, `6px` standard control, `8px` surface/card/popup, `10px` modal) applied consistently with concentric nesting across the desktop app:
  - Harmonize the **LaTeX source box** with the **Equation canvas** at `8px` (`SURFACE`).
  - Elevate centered **Modals** (`20px` inner padding) to `10px` (`MODAL`).
  - Tighten small/compact elements—checkboxes (`accent_checkbox`), `24px` compact buttons, `24×24` Batch icon hover squares, popup list items (concentric inside `8px` popups), shortcut keycap badges, and the caret `Math`/`Text` mode pill—to `4px` (`COMPACT`).
  - Retain `6px` (`CONTROL`) for `28–34px` standard controls, triggers, inputs, palette tiles, sidebar rows, thumbnails, Batch row hover, footer Pin drop target, and inner Shortcuts list frames, and `2px` (`MICRO`) for Equation canvas placeholders, selection highlights, and custom copy icon strokes.
- **Two-weight static Nunito UI typography (`Regular` + `Medium`)**:
  - Keep `assets/fonts/Nunito/` curated to `Nunito-Regular.ttf`, `Nunito-Medium.ttf`, `Nunito-Bold.ttf` (offline SVG generator only), and `OFL.txt`.
  - Register `Nunito-Regular` (`FontFamily::Proportional` for Button / Body / Small) and `Nunito-Medium` (`ui-medium` for Heading, card section headings, and inline strong labels) as distinct `egui` font families with shared `STIXTwoText-Regular` and `STIXTwoMath-Regular` fallbacks while keeping `JetBrainsMonoNL-Regular` for Monospace.
  - Route card section headings, dialog headings, and emphasized labels (such as Batch folder names) through shared Medium helpers (`theme::section_heading_text`, `theme::strong_text`) so typographic hierarchy relies on real `500` weight rather than color-only `.strong()` styling.
  - Update `NOTICE` and `tests/python/test_native_integration.py` to credit/verify `Nunito-Regular.ttf`, `Nunito-Medium.ttf`, `Nunito-Bold.ttf`, and `OFL.txt`.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-ui-theme`: Replace the two-tier (`6px`/`8px`) corner-radius rule and popup/Batch/modal radius assertions with the 5-tier technical corner-radius scale (`2px`/`4px`/`6px`/`8px`/`10px`), and specify the Nunito two-weight UI typography hierarchy (`Regular` for buttons/body/captions, `Medium` for headings/section titles/strong labels) with STIX fallbacks and JetBrains Mono NL monospace.

## Impact

- **Fonts & packaging**: `assets/fonts/Nunito/` (`Nunito-Regular.ttf`, `Nunito-Medium.ttf`, `Nunito-Bold.ttf`, `OFL.txt`), `NOTICE`, and `tests/python/test_native_integration.py`.
- **Desktop theme & UI**: `apps/desktop/src/theme.rs`, `apps/desktop/src/app/gpu.rs`, `apps/desktop/src/ui/` (`buttons.rs`, `cards.rs`, `controls.rs`, `dropdown.rs`, `modal/frame.rs`), `apps/desktop/src/app/` (`canvas/painting.rs`, `canvas/mode_popup.rs`, `keyboard/completion.rs`, `pins/popup.rs`, `preferences/shortcuts/view.rs`, `batch/rows.rs`, `about/mod.rs`, `about/updates.rs`), `apps/desktop/src/dialog/ui.rs`, and associated desktop layout/theme tests.
