//! Card containers shared by desktop views and standalone notices.

use crate::theme::{self, ThemeTokens};
use eframe::egui;

/// Renders a full-width borderless card frame using [`ThemeTokens::group_frame`].
pub(crate) fn full_width_card<R>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    tokens.group_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        add_contents(ui)
    })
}

/// Draws a pair of choices and reports a selection change.
pub(crate) fn draw_binary_choice_card<T: Copy + Eq>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    title: &str,
    choices: [(T, &str, &str); 2],
    current: &mut T,
) -> bool {
    let mut changed = false;
    full_width_card(ui, tokens, |ui| {
        ui.label(egui::RichText::new(title).strong());
        ui.add_space(theme::SPACE_XS);
        ui.horizontal(|ui| {
            for (choice, label, tooltip) in choices {
                let selected = *current == choice;
                if super::controls::choice_button(ui, tokens, selected, label, tooltip) {
                    *current = choice;
                    changed = true;
                }
            }
        });
    });
    changed
}
