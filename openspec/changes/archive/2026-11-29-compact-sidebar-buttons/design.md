# Design

## Context

See [proposal.md](proposal.md) for motivation. Currently, `desktop/src/app/shell.rs` fixes the left sidebar panel (`app-sidebar`) at `174.0` DIP wide with `12.0` DIP (`SPACE_LG`) horizontal margins, leaving `150.0` DIP inner width. Inside `draw_sidebar()`, the 2-column category grid stretches across the available width (`72.0` DIP per tile with `6.0` DIP gap) and uses `SIDEBAR_BUTTON_HEIGHT = 42.0` and `SIDEBAR_CATEGORY_ICON_SIZE = 22.0` so seven rows (`330.0` DIP) fill nearly the entire vertical space above `sidebar-batch` (`120.0` DIP). Meanwhile, `desktop/src/theme.rs` defines `SIDEBAR_TAB_HEIGHT = 34.0` for `Batch DOCX`, `Settings`, and `About`, whereas standard action buttons (`BUTTON_HEIGHT`) across the footer, settings, batch, and modals use `30.0` DIP.

## Goals / Non-Goals

**Goals:**
- Reduce sidebar category tiles to `58x34` DIP with `20x20` Tabler icons inside a `146.0` DIP sidebar panel, gaining `28px` of horizontal space for the palette ribbon and Equation Canvas.
- Align the three bottom sidebar navigation tabs with `BUTTON_HEIGHT` (`30.0` DIP) and shrink `sidebar-batch` accordingly (`108.0` DIP).
- Keep all 14 category tiles and 3 navigation tabs unclipped and vertically non-scrolling at the `1056x560` minimum window size.

**Non-Goals:**
- Changing footer control dimensions (`56px` panel, `30px` buttons), palette tile dimensions (`46x32`), or modal/settings/batch button padding.
- Redesigning category groupings, icons, or adding a vertical scrollbar to the sidebar.

## Decisions

1. **Sidebar width `146.0` DIP -> `58x34` category tiles (`20px` icons)**:
   - *Rationale*: With `SPACE_LG` (`12.0`) horizontal margins, `146.0 - 24.0 = 122.0` inner width. Subtracting `SIDEBAR_GAP` (`6.0`) leaves `116.0 / 2 = 58.0` DIP per tile. At `SIDEBAR_CATEGORY_ICON_SIZE = 20.0`, dual-icon categories (`Fractions & Radicals`, `Accents & Bars`, `Greek Letters`) span `40.0` DIP plus `4.0 * 2` button padding (`48.0` DIP), fitting comfortably inside `58.0` DIP without clipping while keeping `7.0` DIP top/bottom padding inside `34.0` DIP height.
   - *Alternatives considered*: Keeping `174.0` width and shrinking tiles to `58x34` would leave dead horizontal margin on the right; shrinking further to `~132.0` width (`50x32` tiles) would crowd the `"Batch DOCX"` label (`16px` icon + gap + text + padding ~`112px`) inside `108px` inner width.

2. **Sidebar navigation tab height `30.0` DIP (`BUTTON_HEIGHT`) and `sidebar-batch` height `108.0` DIP**:
   - *Rationale*: Unifying `SIDEBAR_TAB_HEIGHT` to `30.0` (`theme::BUTTON_HEIGHT`) removes the ad-hoc `34px` tier so navigation tabs match footer and secondary-view controls. Three `30.0` buttons with two `6.0` (`SPACE_SM`) vertical gaps and `6.0` top margin total `108.0` DIP, matching the exact height formula previously yielding `120.0` DIP. With 7 category rows at `34.0` (`274.0` DIP), `456.0 - 274.0 - 108.0 = 74.0` DIP of open vertical space naturally separates the category grid from the navigation tabs.
   - *Alternatives considered*: Retaining `SIDEBAR_TAB_HEIGHT = 34.0` was rejected because the user wanted the three bottom navigation buttons reduced to `30px` alongside the category tiles.

3. **Test updates for exact-coordinate assertions**:
   - *Rationale*: `desktop/src/app/tests/canvas_input_tests.rs` locates sidebar vs. palette rects using literal `174.0` and `42.0` checks, while `desktop/src/app/tests/layout_theme_tests.rs` reads `SIDEBAR_CATEGORY_ICON_SIZE` and `theme::SIDEBAR_TAB_HEIGHT` directly. Updating `canvas_input_tests.rs` to reference shared sidebar constants (or the updated `146.0` / `34.0` values) prevents future constant drift.

## Risks / Trade-offs

- **Tight `"Batch DOCX"` horizontal fit at narrower widths** -> `122.0` DIP inner width gives ~`10px` spare room around `16px` icon + `"Batch DOCX"` text at `13px` UI font with `10px` horizontal button padding; automated layout tests at `1056x560` across DPIs (`1.0`, `1.25`, `1.5`, `2.0`) will verify no text truncation or clipping occurs.
- **Smaller category hit targets (`72x42` -> `58x34`)** -> `58x34` remains larger than the adjacent `46x32` palette tiles and provides ample mouse pointer hit area.
