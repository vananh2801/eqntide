# Design

## Context

See [proposal.md](proposal.md) for motivation and scope.

Previously, `apps/desktop/src/theme.rs` defined three radius tokens (`RADIUS_CANVAS_OVERLAY = 2`, `RADIUS_CONTROL = 6`, `RADIUS_SURFACE = 8`), and `apps/desktop/src/app/gpu.rs` loaded only `Nunito-Regular.ttf` into `egui::FontFamily::Proportional` plus `JetBrainsMonoNL-Regular.ttf` into `Monospace`, appending `STIXTwoText-Regular.ttf` and `STIXTwoMath-Regular.ttf` as fallbacks. Because `egui 0.37` treats `RichText::strong()` as a color-only change rather than a weight switch, headings, section titles, and strong labels all rendered in `400` Regular weight. Meanwhile, `scripts/assets/palette_svg_builders.py` and `scripts/assets/math_svg_builders.py` continue to convert `Nunito-Bold.ttf` into SVG `<path>` outlines for palette and sidebar icons, and `scripts/packaging/package_native.py` copies `assets/fonts/` (excluding `*.pdf`) into staged packages.

The user has provided static `Nunito-Medium.ttf` (`500`) in `assets/fonts/Nunito/` alongside `Nunito-Regular.ttf`, `Nunito-Bold.ttf`, and `OFL.txt`, capping the runtime UI weight at `Medium` so headings, section titles, and strong labels gain clean weight contrast above `Regular` buttons and body copy.

## Goals / Non-Goals

**Goals:**
- Establish one explicit, concentric 5-tier corner-radius token set in `apps/desktop/src/theme.rs` and route every desktop frame, popup, modal, control, badge, and canvas overlay through those tokens with zero ad-hoc magic numbers.
- Establish a clean 2-weight static Nunito runtime typography system (`Regular` for buttons/body/captions, `Medium` for headings/section titles/strong labels) in `egui`, preserving `Nunito-Bold` for offline Inkscape-generated SVG icons and `JetBrains Mono NL` / `STIX Two` for monospace and math fallbacks.
- Keep `1058 x 570` minimum viewport layout, `210px` sidebar visibility, three-row palette geometry, and `en`/`vi`/`ru` localization free of clipping or overflow.

**Non-Goals:**
- Bundling `Nunito-SemiBold` or heavier UI weights beyond `Medium` (`500`).
- Changing palette or sidebar SVG artwork (`Nunito-Bold` outlines remain unchanged).
- Replacing `JetBrains Mono NL` for the LaTeX source box, `\command` input, or shortcut keycaps, or replacing `STIX Two` for mathematical typesetting.
- Changing spacing tokens (`SPACE_XS..XL`), button heights (`30px` / `24px`), color palettes, or adding user-facing font/radius pickers in Settings.

## Decisions

### 1. Five-tier corner-radius token hierarchy (`theme.rs`)

Define five semantic constants and `CornerRadius` tokens in `apps/desktop/src/theme.rs`:

| Token | Value | Primary surfaces / controls |
| :--- | :--- | :--- |
| `RADIUS_MICRO` / `MICRO_CORNER_RADIUS` | `2px` | Equation canvas placeholder dashed box & selection highlight; custom copy icon stroke in `dialog/ui.rs` |
| `RADIUS_COMPACT` / `COMPACT_CORNER_RADIUS` | `4px` | `egui::Checkbox` box (`accent_checkbox`), `24px` `compact_button`, Batch `24×24` icon hover/focus squares, popup option rows (`dropdown::option`, Pinned Formulas rows & drag highlight, `\command` completion rows), shortcut keycap pill (`shortcuts/view.rs`), caret `Math`/`Text` mode pill (`mode_popup.rs`) |
| `RADIUS_CONTROL` / `CONTROL_CORNER_RADIUS` | `6px` | Global default `widgets.*.corner_radius`, `30px` standard/primary/split/choice buttons, dropdown triggers, `level_drag_value`, text inputs (`Search`, `\command` input box), sidebar category buttons (`34px`), status nav buttons (`28×28`), palette tiles (`46×32`), background thumbnail (`72×48`), Batch row hover background, nested Shortcuts list frames (`panel_bg` inside `8px` card), footer Pin drop target (`30px` button overlay) |
| `RADIUS_SURFACE` / `SURFACE_CORNER_RADIUS` | `8px` | `ThemeTokens::group_frame` cards, `visuals.window_corner_radius`, `visuals.menu_corner_radius`, Equation canvas, **LaTeX source box** (upgraded from `6px` to match sibling Equation canvas), Batch drag-and-drop overlay, anchored popup frames (`Frame::popup`), About `80×80` logo |
| `RADIUS_MODAL` / `MODAL_CORNER_RADIUS` | `10px` | `ui::modal::frame::modal_frame` (`20px`-padded centered modals: Finish, Matrix, Shortcut conflict, Batch details, Pin removal confirm) |

**Rationale & concentric nesting:**
- `Frame::popup` uses `8px` outer radius with `~4px` inner margin; setting inner popup rows to `4px` yields concentric corners (`4 + 4 = 8`) instead of pinched `6px` rows inside an `8px` frame.
- `Shortcuts` cards (`8px`) contain `panel_bg` list frames (`6px`), which in turn contain `4px` compact clear/record controls and `4px` keycap badges (`8 -> 6 -> 4`).
- `accent_checkbox` already opens a scoped `ui.scope` to mutate widget visuals; setting `corner_radius = theme::COMPACT_CORNER_RADIUS` across widget states fixes the overly circular `6px` checkbox on a ~16px square without altering standard button defaults.
- `compact_button` (`24px`) explicitly passes `.corner_radius(theme::COMPACT_CORNER_RADIUS)` so `24px` buttons look crisp beside `30px` (`6px`) buttons.
- **Alternative considered:** A softer macOS-like scale (`3 / 5 / 6 / 10 / 12px`). Rejected because the Zed/Ayu desktop theme explicitly favors crisp technical proportions and `2px` canvas overlays / `8px` cards are already well calibrated to the `4px` spacing grid.

### 2. Static two-weight Nunito font registration in `egui` (`Regular` + `Medium`)

- Keep `assets/fonts/Nunito/` at four files:
  - `Nunito-Regular.ttf`
  - `Nunito-Medium.ttf`
  - `Nunito-Bold.ttf` (offline SVG icon generator only)
  - `OFL.txt`
- Register two proportional families in `apps/desktop/src/app/gpu.rs::register_fonts`:
  - `FontFamily::Proportional` -> `["nunito-regular", ...egui defaults..., "stix-text", "stix-math"]`
  - `FontFamily::Name("ui-medium")` (exposed via `theme::ui_medium_family()`) -> `["nunito-medium", "nunito-regular", ...egui defaults..., "stix-text", "stix-math"]`
  - `FontFamily::Monospace` -> `["jetbrains-mono", ...egui defaults..., "stix-text", "stix-math"]` (unchanged)
- Map `style.text_styles` in `apps/desktop/src/theme.rs`:
  - `TextStyle::Heading` -> `FontId::new(18.0, ui_medium_family())` (`Nunito Medium`)
  - `TextStyle::Button` -> `FontId::proportional(UI_FONT_SIZE)` (`13.0`, `Nunito Regular`)
  - `TextStyle::Body` -> `FontId::proportional(UI_FONT_SIZE)` (`13.0`, `Nunito Regular`)
  - `TextStyle::Small` -> `FontId::proportional(11.5)` (`Nunito Regular`; crisper than `11.0` for stacked Vietnamese diacritics while keeping compact badges and status lines intact)
  - `TextStyle::Monospace` -> `FontId::monospace(UI_FONT_SIZE)` (`13.0`, JetBrains Mono NL)
- Provide two small shared helpers in `apps/desktop/src/theme.rs`:
  - `section_heading_text(text: impl Into<String>) -> egui::RichText`: `13.5px` `ui_medium_family()` for card section titles (`Appearance`, `Language`, `App background`, `Startup focus`, `Icon style`, `Symbol notation`, `Keyboard shortcuts`, `Updates`, `Support & error reports`).
  - `strong_text(text: impl Into<String>) -> egui::RichText`: `13.0px` `ui_medium_family()` for inline emphasized labels (Batch folder group names, Update release title/status emphasis, standalone dialog emphasis labels in `dialog/ui.rs`).

## Risks / Trade-offs

- **[Desktop binary size increase (~132 KB)]** → Embedding `Nunito-Medium.ttf` alongside `Nunito-Regular.ttf` adds ~132 KB to `eqntide-desktop` (small relative to the `1.5 MB` `STIXTwoMath-Regular.ttf` already embedded). Acceptable trade-off for true `Medium` (`500`) headings/strong labels without relying on system fonts.
- **[Minimum-window bounds at `1058 x 570` across `en`/`vi`/`ru`]** → Keeping `TextStyle::Button` on `Nunito Regular` (`13px`) preserves existing `210px` sidebar and `1058x570` footer widths while `Nunito Medium` elevates headings, section titles, and strong labels. Mitigation: verify the full desktop layout/theme test suite (`layout_theme_tests`, `batch_settings_tests`, `dropdown_tests`, `standalone_save_tests`, `palette_tests`) across all locales.
- **[Existing tests asserting old `6px` popup option radius, `6px` LaTeX box, `8px` modal, or `2px` `CANVAS_OVERLAY_CORNER_RADIUS` symbol]** → Mitigation: update unit tests in `theme.rs`, `apps/desktop/src/app/tests/`, `apps/desktop/src/ui/modal/frame.rs`, `apps/desktop/src/app/canvas/mode_popup/tests.rs`, `apps/desktop/src/app/pins/tests.rs`, and `tests/python/test_native_integration.py` alongside the implementation.
