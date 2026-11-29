# Design

## Context

See `proposal.md` for motivation and scope. Two codebase constraints shape the implementation:

1. **How `egui::ScrollArea` paints scrollbars vs. inner content**: In `egui 0.37.0`, when `ScrollStyle::foreground_color` is `true`, `ScrollArea` paints the scrollbar track using `ui.visuals().extreme_bg_color` and the handle using `ui.visuals().widgets.{inactive,hovered,active}.fg_stroke.color` on the outer `ui` at `Prepared::end()`. However, `ScrollArea::begin()` constructs `content_ui` as a child of that outer `ui`, inheriting its `Style` and `Visuals`. Mutating `widgets.{inactive,hovered,active}.fg_stroke.color` globally in `ThemeTokens::apply_style_with_accent()` or leaving them mutated inside `ScrollArea::show()` would recolor button, label, and checkbox text/icons across the app.
2. **Implicit `ScrollArea` ID collisions across tabs**: `draw_settings_tab()` and `draw_about_tab()` both invoke `egui::ScrollArea::vertical()` directly on the central panel `Ui` without `.id_salt(...)`, so `egui` resolves both to the same persistent `Id` (`"scroll_area"`). Both `ScrollArea::State` (`show_scroll`, `offset`) and the bar-visibility animation (`id.with("v")`) leak from **Settings** to **About** across **Settings** -> **Back** -> **About**. `draw_batch_tab()` also omits `.id_salt(...)`.

## Goals / Non-Goals

**Goals:**
- Share a single scrollbar style definition (`6.0px` bar width, `10.0px` inner margin, and `CanvasPalette` scrollbar color tokens: `scroll_inactive`, `scroll_hover` (derived from `accent`, darker toward `extreme_bg` in Dark mode and lighter toward `extreme_bg` in Light mode), `scroll_active` = `scroll_hover`, `scroll_track` = `extreme_bg`) across `CanvasPalette` and general `ThemeTokens`-styled UI scroll areas.
- Wrap `ScrollArea` rendering with scoped `Visuals` isolation so the outer `ui` paints canvas-matched interactive scrollbars while inner `content_ui` restores the surrounding theme's widget `Visuals` (including adaptive background accent overrides).
- Give every tab/list `ScrollArea` an explicit unique `id_salt`.

**Non-Goals:**
- Changing palette ribbon behavior (remains `ScrollBarVisibility::AlwaysHidden` with horizontal overflow fades).
- Introducing per-surface custom scrollbar track colors or translucency overrides (kept aligned with `CanvasPalette` for now).
- Resetting a tab's own remembered scroll offset when revisiting the same tab.

## Decisions

### 1. Shared scrollbar color/geometry tokens in `theme.rs`
- Extract/expose a small shared scrollbar token helper or reuse `CanvasPalette`'s scrollbar derivation (`scroll_inactive`, `scroll_hover`, `scroll_active`, `scroll_track`) so `ThemeTokens` and `CanvasPalette` derive identical scrollbar colors for a given `(dark_mode, accent_seed)` without duplicating blend formulas.
- Standardize `SCROLLBAR_WIDTH` in `theme.rs` to `6.0` (matching `EDITOR_SCROLLBAR_WIDTH`, or unifying both to `6.0`) and `bar_inner_margin` to `CONTENT_SCROLLBAR_GAP` (`10.0`) on `ScrollStyle::solid()`.
- *Alternative considered*: Putting `scroll_inactive` / `accent` directly into global `ThemeTokens::apply_style_with_accent()` widget `fg_stroke`s. Rejected because `widgets.{inactive,hovered,active}.fg_stroke` controls text/icon foreground strokes for every widget in `egui`, not just scrollbars.

### 2. Scoped `ScrollArea` wrapper helper in `ui/scroll.rs`
- Add a helper in `desktop/src/ui/scroll.rs` (e.g., wrapping `ScrollArea::show`, `show_rows`, or `show_viewport` via `with_canvas_scrollbar_style(ui, tokens, ...)` or `show_styled_scroll_area(...)`) that:
  1. Snapshots `outer_visuals = ui.visuals().clone()` inside a `ui.scope(|ui| ...)`.
  2. Applies `bar_width = 6.0`, `bar_inner_margin = 10.0`, and scrollbar colors (`inactive` / `hovered` / `active` `fg_stroke.color` + `extreme_bg_color`) to `ui`.
  3. Inside the `ScrollArea` content closure, restores `*ui.visuals_mut() = outer_visuals;` before invoking the caller's content callback (safe even for nested `ScrollArea`s such as `palette-shortcuts-scroll` inside `settings-scroll`, because each inner `ScrollArea` applies its own inner scope).
- *Alternative considered*: Re-implementing custom scrollbar painting instead of `egui::ScrollArea`'s built-in bar renderer. Rejected because `egui::ScrollArea` already handles hit-testing, drag tracking, smooth clamping, wheel routing, and `show_rows` virtualization.

### 3. Explicit `id_salt` on every `ScrollArea`
- Set `.id_salt("settings-scroll")` in `draw_settings_tab()`, `.id_salt("about-scroll")` in `draw_about_tab()`, and `.id_salt("batch-files-scroll")` in `draw_batch_tab()` (while preserving existing `"formula-scroll"`, `"latex-scroll"`, `"palette-shortcuts-scroll"`, and `"canvas-command-suggestions"`).
- *Alternative considered*: Wrapping each tab closure in `ui.push_id(...)`. Explicit `.id_salt(...)` on each `ScrollArea` is self-documenting and consistent with `canvas.rs`, `shortcuts_ui.rs`, and `keyboard.rs`.

## Risks / Trade-offs

- **Existing test expectations** -> `theme::tests::apply_style_configures_radii_cursor_borderless_chrome_and_zero_hover_expansion` and `layout_theme_tests::settings_and_about_scrollbars_keep_their_geometry_on_hover_and_drag` currently assert `8.0px` thickness and `tokens.text_primary` handle color; updating them alongside the new hover color assertions locks in the new behavior.
- **Same-tab resize edge case** -> If a user opens **About** in a very short window (causing About's own `show_scroll` to become `true`), navigates away, enlarges the window, and returns to **About**, `About`'s own persisted `State` would still animate out once. Accepted as low-impact per user preference to isolate by `id_salt` only.
