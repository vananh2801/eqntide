//! Formula removal confirmation using the shared desktop modal presentation.

use super::App;
use crate::i18n::TextKey;
use crate::{
    theme::{self, ThemeTokens},
    ui::{modal, widgets},
};
use eframe::egui;

const MIN_INNER_WIDTH: f32 = 260.0;

impl App {
    /// Reports whether a pinned formula is waiting for removal approval.
    pub(in crate::app) fn has_pin_removal_confirmation(&self) -> bool {
        self.pins.removal.is_some()
    }

    /// Confirms removal with the same frame, backdrop and keyboard controls as session closing.
    pub(in crate::app) fn draw_pin_removal_dialog(&mut self, context: &egui::Context) {
        let modal_id = egui::Id::unique("remove-pinned-formula-dialog");
        let Some((index, _)) = &self.pins.removal else {
            modal::clear_focus_state(context, modal_id);
            return;
        };
        let slot = (index + 1) % 10;
        if self.pending.is_some() || self.tab != 0 {
            self.pins.removal = None;
            modal::clear_focus_state(context, modal_id);
            return;
        }
        let previous = modal::read_focus_state(context, modal_id);
        if modal::handle_escape(context, previous.as_ref(), true) {
            self.pins.removal = None;
            modal::clear_focus_state(context, modal_id);
            self.pending_focus_restore = Some(self.pin_focus_target());
            return;
        }
        modal::apply_focus_navigation(context, previous.as_ref());
        let tokens = ThemeTokens::for_mode_with_background_and_accent(
            context.theme() == egui::Theme::Dark,
            self.is_image_background_active(),
            self.background_opacity,
            self.active_accent_seed(),
        );
        let frame = modal::modal_frame(&context.style_of(context.theme()));
        let outer_width = MIN_INNER_WIDTH + f32::from(modal::MODAL_INNER_MARGIN) * 2.0;
        let mut remove = false;
        let mut cancel = false;
        let mut remove_id = egui::Id::NULL;
        let mut cancel_id = egui::Id::NULL;
        let response = egui::Modal::new(modal_id)
            .frame(frame)
            .area(egui::Modal::default_area(modal_id).default_width(outer_width))
            .show(context, |ui| {
                ui.set_min_width(MIN_INNER_WIDTH);
                ui.vertical_centered(|ui| {
                    ui.heading(
                        self.tr_fmt(TextKey::PinsRemoveConfirm, &[("slot", &slot.to_string())]),
                    );
                });
                ui.add_space(theme::SPACE_LG);
                let font = egui::TextStyle::Button.resolve(ui.style());
                let actions_width = [
                    self.tr(TextKey::CommonRemove),
                    self.tr(TextKey::CommonCancel),
                ]
                .iter()
                .map(|label| {
                    ui.fonts_mut(|fonts| {
                        fonts
                            .layout_no_wrap(
                                (*label).into(),
                                font.clone(),
                                egui::Color32::PLACEHOLDER,
                            )
                            .size()
                            .x
                    }) + modal::MODAL_BUTTON_PADDING.x * 2.0
                })
                .sum::<f32>()
                    + ui.spacing().item_spacing.x;
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - actions_width) * 0.5).max(0.0));
                    modal::button_row(
                        ui,
                        actions_width,
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let remove_response = widgets::primary_button(
                                ui,
                                tokens,
                                true,
                                self.tr(TextKey::CommonRemove),
                            );
                            let cancel_response =
                                widgets::standard_button(ui, self.tr(TextKey::CommonCancel));
                            remove_id = remove_response.id;
                            cancel_id = cancel_response.id;
                            remove = remove_response.clicked();
                            cancel = cancel_response.clicked();
                        },
                    );
                });
            });
        if cancel {
            self.pins.removal = None;
        } else if remove {
            self.confirm_pin_removal();
        }
        if self.pins.removal.is_none() {
            modal::clear_focus_state(context, modal_id);
            self.pins.needs_scroll = true;
            self.pending_focus_restore = Some(self.pin_focus_target());
        } else {
            modal::store_focus_state(
                context,
                modal_id,
                previous.is_none(),
                modal::ModalFocusState {
                    layer_id: Some(response.response.layer_id),
                    tab_ids: vec![remove_id, cancel_id],
                    button_ids: vec![remove_id, cancel_id],
                    default_id: Some(remove_id),
                },
            );
        }
    }
}
