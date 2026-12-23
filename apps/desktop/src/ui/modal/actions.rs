//! Uniform modal action rows and borderless focus-follows-accent action buttons.

use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Color32, Vec2};

/// Internal padding applied to action buttons inside modal button rows.
pub(crate) const MODAL_BUTTON_PADDING: Vec2 = Vec2::new(16.0, 6.0);

/// Minimum width of a modal action button.
pub(crate) const MODAL_BUTTON_MIN_WIDTH: f32 = 80.0;

/// Horizontal gap between modal action buttons.
pub(crate) const MODAL_BUTTON_GAP: f32 = theme::SPACE_LG;

/// Vertical gap between a modal heading and its body.
pub(crate) const MODAL_HEADING_SPACING: f32 = theme::SPACE_LG;

/// Vertical gap between modal content and its action row.
pub(crate) const MODAL_ACTIONS_TOP_SPACE: f32 = 18.0;

/// Borderless dialog action colors shared with the notice footer.
#[derive(Debug, PartialEq)]
pub(crate) struct DialogButtonColors {
    /// Button background.
    pub(crate) fill: Color32,
    /// Text and icon tint.
    pub(crate) foreground: Color32,
}

impl DialogButtonColors {
    /// Keeps pointer hover neutral until the action is focused or pressed.
    pub(crate) fn resolve(
        tokens: ThemeTokens,
        enabled: bool,
        focused: bool,
        hovered: bool,
        pressed: bool,
    ) -> Self {
        let (fill, foreground) = if !enabled {
            (tokens.control_disabled_bg, tokens.text_disabled)
        } else if pressed || (focused && hovered) {
            (tokens.selected_hover_bg, tokens.selected_fg)
        } else if focused {
            (tokens.selected_bg, tokens.selected_fg)
        } else if hovered {
            (tokens.control_hover_bg, tokens.text_primary)
        } else {
            (tokens.control_bg, tokens.text_primary)
        };
        Self { fill, foreground }
    }
}

/// Accounts for the vertical spacing egui already added after the preceding widget.
pub(crate) fn add_vertical_gap(ui: &mut egui::Ui, gap: f32) {
    ui.add_space(gap - ui.spacing().item_spacing.y);
}

/// Renders a borderless modal action button sized to its label (at least [`MODAL_BUTTON_MIN_WIDTH`]).
pub(crate) fn action_button(ui: &mut egui::Ui, tokens: ThemeTokens, label: &str) -> egui::Response {
    let enabled = ui.is_enabled();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let width = (galley.size().x + MODAL_BUTTON_PADDING.x * 2.0).max(MODAL_BUTTON_MIN_WIDTH);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, theme::BUTTON_HEIGHT), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let DialogButtonColors { fill, foreground } = DialogButtonColors::resolve(
            tokens,
            enabled,
            response.has_focus(),
            response.hovered(),
            response.is_pointer_button_down_on(),
        );
        ui.painter()
            .rect_filled(rect, theme::CONTROL_CORNER_RADIUS, fill);
        let text_pos = rect.center() - galley.size() * 0.5;
        ui.painter().galley(text_pos, galley, foreground);
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Renders a fixed-height modal action button row with [`MODAL_BUTTON_PADDING`].
pub(crate) fn button_row(
    ui: &mut egui::Ui,
    width: f32,
    layout: egui::Layout,
    add_buttons: impl FnOnce(&mut egui::Ui),
) {
    ui.allocate_ui_with_layout(Vec2::new(width, theme::BUTTON_HEIGHT), layout, |ui| {
        ui.spacing_mut().button_padding = MODAL_BUTTON_PADDING;
        ui.spacing_mut().item_spacing.x = MODAL_BUTTON_GAP;
        add_buttons(ui);
    });
}

/// Renders a horizontally centered modal action button row sized to fit all `labels`.
pub(crate) fn centered_button_row(
    ui: &mut egui::Ui,
    labels: &[&str],
    add_buttons: impl FnOnce(&mut egui::Ui),
) {
    let button_font = egui::TextStyle::Button.resolve(ui.style());
    let gaps = labels.len().saturating_sub(1) as f32 * MODAL_BUTTON_GAP;
    let labels_width: f32 = labels
        .iter()
        .map(|label| {
            let text_width = ui.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(
                        (*label).to_owned(),
                        button_font.clone(),
                        egui::Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
            });
            (text_width + MODAL_BUTTON_PADDING.x * 2.0).max(MODAL_BUTTON_MIN_WIDTH)
        })
        .sum();
    let row_width = labels_width + gaps;
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - row_width) * 0.5).max(0.0));
        button_row(
            ui,
            row_width,
            egui::Layout::left_to_right(egui::Align::Center),
            add_buttons,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_button_colors_follow_focus_and_keep_hover_neutral() {
        for dark_mode in [false, true] {
            for seed in [None, Some([40, 120, 200])] {
                let tokens = ThemeTokens::for_mode_with_accent(dark_mode, seed);
                let colors = |enabled, focused, hovered, pressed| {
                    let colors =
                        DialogButtonColors::resolve(tokens, enabled, focused, hovered, pressed);
                    (colors.fill, colors.foreground)
                };
                assert_eq!(
                    colors(true, false, false, false),
                    (tokens.control_bg, tokens.text_primary)
                );
                assert_eq!(
                    colors(true, false, true, false),
                    (tokens.control_hover_bg, tokens.text_primary)
                );
                assert_eq!(
                    colors(true, true, false, false),
                    (tokens.selected_bg, tokens.selected_fg)
                );
                assert_eq!(
                    colors(true, true, true, false),
                    (tokens.selected_hover_bg, tokens.selected_fg)
                );
                assert_eq!(
                    colors(true, false, false, true),
                    (tokens.selected_hover_bg, tokens.selected_fg)
                );
                assert_eq!(
                    colors(false, true, true, true),
                    (tokens.control_disabled_bg, tokens.text_disabled)
                );
            }
        }
    }

    #[test]
    fn action_button_is_borderless_wide_enough_and_tinted_when_focused() {
        let tokens = ThemeTokens::for_mode(false);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(egui::Theme::Light);
        let run = |ctx: &egui::Context| {
            let mut measured = (egui::Id::NULL, Vec2::ZERO);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let response = action_button(ui, tokens, "OK");
                measured = (response.id, response.rect.size());
            });
            output.textures_delta.clear();
            (output, measured.0, measured.1)
        };
        let (idle, button_id, size) = run(&ctx);
        assert!(size.x >= MODAL_BUTTON_MIN_WIDTH);
        assert_eq!(size.y, theme::BUTTON_HEIGHT);
        assert!(idle.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect) if rect.fill == tokens.control_bg
                && rect.stroke == egui::Stroke::NONE
        )));
        ctx.memory_mut(|memory| memory.request_focus(button_id));
        let (focused, _, _) = run(&ctx);
        assert!(focused.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect) if rect.fill == tokens.selected_bg
                && rect.stroke == egui::Stroke::NONE
        )));
    }
}
