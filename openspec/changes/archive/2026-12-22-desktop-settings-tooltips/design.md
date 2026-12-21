# Design

## Context

See [proposal.md](./proposal.md) for motivation. In `apps/desktop/src/app/settings_ui.rs`, `draw_binary_choice_card`, the `Appearance` card, and the `App background` card currently render option controls without `.on_hover_text(...)` or `.on_disabled_hover_text(...)`. In `apps/desktop/src/app/shortcuts_ui.rs`, only the clear (`×`) button and row labels/icons carry hover text; `Reset to defaults`, the category filter `ComboBox`, the search `TextEdit`, and the shortcut recording buttons do not.

The desktop theme (`apps/desktop/src/theme.rs`) already configures `style.interaction.tooltip_delay = 0.2` (0.8s under software rendering) and `show_tooltips_only_when_still = false`, so standard `egui::Response::on_hover_text` and `on_disabled_hover_text` inherit consistent tooltip timing and styling.

## Goals / Non-Goals

**Goals:**
- Attach concise, distinct tooltips to every interactive option control in Settings (`settings_ui.rs` and `shortcuts_ui.rs`).
- Show tooltips on disabled controls as well (`on_disabled_hover_text`) where controls can be disabled (`Clear`, `Match accent color to background`, opacity sliders without an active image, `Reset to defaults` when already default).
- Keep card headings strictly free of tooltips.
- Group tooltip text definitions cleanly so merging with `desktop-i18n` requires minimal mechanical migration into `locales/`.

**Non-Goals:**
- Changing Settings card layout, spacing, or visual widget styling.
- Modifying persisted settings schema or adding new configuration keys.

## Decisions

1. **Extend `draw_binary_choice_card` to accept `(T, &str, &str)` choices `(value, label, tooltip)`**
   - *Rationale*: Enforces at the type level that every binary option card (`Icon style`, `Symbol notation`, `Startup focus`, `Active region underline`) provides a tooltip per option rather than silently omitting one.
   - *Alternative*: Attaching tooltips ad hoc per card would risk missing options when future cards are added.

2. **Add a small helper `attach_tooltip(response, text)` setting both `on_hover_text` and `on_disabled_hover_text`**
   - *Rationale*: In `egui`, `.on_hover_text(...)` only displays while a widget is enabled; disabled controls (`Reset to defaults` when unchanged, `Match accent color to background` when an image fails to load, `Choose image…` while importing) need `.on_disabled_hover_text(...)` so users still get consistent hover feedback.
   - *Alternative*: Calling both methods inline at every call site adds noise and risks omissions.

3. **Keep `level_drag_value` hover text specific per opacity control**
   - *Rationale*: `Overlay opacity` controls the opacity of the overlay on UI panels and cards, while `Canvas opacity` controls the opacity of the equation canvas and LaTeX source box. Passing distinct tooltip strings into `draw_opacity_slider_row` explains each slider's surface plus drag/type interaction. Also attach disabled hover text when the slider is disabled.

4. **Card headings stay plain `ui.label(...)` with no hover attachment**
   - *Rationale*: Matches the explicit requirement that tooltips appear on option controls, not card titles.

## Risks / Trade-offs

- [Overlap with `desktop-i18n` editing `settings_ui.rs` / `shortcuts_ui.rs`] → Keep tooltip copy cleanly structured and minimal in `settings_ui.rs` and `shortcuts_ui.rs` so integrating `desktop-i18n` simply replaces the string literals with typed `i18n` keys.
- [ComboBox response hover target in egui] → In `egui::ComboBox::show_ui`, attach tooltip to `combo_response.response` (the collapsed selector button) and optionally per dropdown item so hovering the filter control always shows a tooltip without interfering with popup opening.
