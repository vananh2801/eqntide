//! Uniform modal action rows.

use crate::theme;
use eframe::egui::{self, Vec2};

/// Internal padding applied to action buttons inside modal button rows.
pub(crate) const MODAL_BUTTON_PADDING: Vec2 = Vec2::new(14.0, 6.0);

/// Renders a fixed-height modal action button row with [`MODAL_BUTTON_PADDING`].
pub(crate) fn button_row(
    ui: &mut egui::Ui,
    width: f32,
    layout: egui::Layout,
    add_buttons: impl FnOnce(&mut egui::Ui),
) {
    ui.allocate_ui_with_layout(Vec2::new(width, theme::BUTTON_HEIGHT), layout, |ui| {
        ui.spacing_mut().button_padding = MODAL_BUTTON_PADDING;
        add_buttons(ui);
    });
}

/// Renders a horizontally centered modal action button row sized to fit `labels` within `max_width`.
pub(crate) fn centered_button_row(
    ui: &mut egui::Ui,
    labels: &[&str],
    max_width: f32,
    add_buttons: impl FnOnce(&mut egui::Ui),
) {
    let button_font = egui::TextStyle::Button.resolve(ui.style());
    let button_spacing = ui.spacing().item_spacing.x;
    let gaps = labels.len().saturating_sub(1) as f32 * button_spacing;
    let labels_width: f32 = labels
        .iter()
        .map(|label| {
            ui.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(
                        (*label).to_owned(),
                        button_font.clone(),
                        egui::Color32::PLACEHOLDER,
                    )
                    .size()
                    .x
            }) + MODAL_BUTTON_PADDING.x * 2.0
        })
        .sum();
    let row_width = (labels_width + gaps).min(max_width);
    ui.vertical_centered(|ui| {
        button_row(
            ui,
            row_width,
            egui::Layout::left_to_right(egui::Align::Center),
            add_buttons,
        );
    });
}
