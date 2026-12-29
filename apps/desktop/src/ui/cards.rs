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

/// Draws a pair of choices and reports `(button_responses, selection_changed)`.
pub(crate) fn draw_binary_choice_card<T: Copy + Eq>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    title: &str,
    choices: [(T, &str, &str); 2],
    current: &mut T,
) -> ([egui::Response; 2], bool) {
    let mut changed = false;
    let responses = full_width_card(ui, tokens, |ui| {
        ui.label(theme::section_heading_text(title));
        ui.add_space(theme::SPACE_XS);
        ui.horizontal(|ui| {
            choices.map(|(choice, label, tooltip)| {
                let selected = *current == choice;
                let (response, clicked_new) =
                    super::controls::choice_button(ui, tokens, selected, label, tooltip);
                if clicked_new {
                    *current = choice;
                    changed = true;
                }
                response
            })
        })
        .inner
    })
    .inner;
    (responses, changed)
}
