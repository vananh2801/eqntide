//! Formula removal confirmation using the shared desktop modal presentation.

use super::App;
use crate::app::AppTab;
use crate::i18n::TextKey;
use crate::ui::modal;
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
        if self.office.pending.is_some() || self.navigation.tab != AppTab::Editor {
            self.pins.removal = None;
            modal::clear_focus_state(context, modal_id);
            return;
        }
        let Some(input) = modal::ModalInput::begin(context, modal_id, true) else {
            self.pins.removal = None;

            self.navigation.pending_focus_restore = Some(self.pin_focus_target());
            return;
        };
        let tokens = self.theme_tokens_for_mode(context.theme() == egui::Theme::Dark);
        let outer_width = MIN_INNER_WIDTH + f32::from(modal::MODAL_INNER_MARGIN) * 2.0;
        let mut remove = false;
        let mut cancel = false;
        let mut remove_id = egui::Id::NULL;
        let mut cancel_id = egui::Id::NULL;
        let response = modal::centered_modal(context, modal_id, outer_width).show(context, |ui| {
            ui.set_min_width(MIN_INNER_WIDTH);
            ui.vertical_centered(|ui| {
                ui.heading(self.tr_fmt(TextKey::PinsRemoveConfirm, &[("slot", &slot.to_string())]));
            });
            modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
            modal::centered_button_row(
                ui,
                &[
                    self.tr(TextKey::CommonRemove),
                    self.tr(TextKey::CommonCancel),
                ],
                |ui| {
                    let remove_response =
                        modal::action_button(ui, tokens, self.tr(TextKey::CommonRemove));
                    let cancel_response =
                        modal::action_button(ui, tokens, self.tr(TextKey::CommonCancel));
                    remove_id = remove_response.id;
                    cancel_id = cancel_response.id;
                    remove = remove_response.clicked();
                    cancel = cancel_response.clicked();
                },
            );
        });
        if cancel {
            self.pins.removal = None;
        } else if remove {
            self.confirm_pin_removal();
        }
        if self.pins.removal.is_none() {
            modal::clear_focus_state(context, modal_id);
            self.pins.needs_scroll = true;
            self.navigation.pending_focus_restore = Some(self.pin_focus_target());
        } else {
            input.store(modal::ModalFocusState {
                layer_id: Some(response.response.layer_id),
                tab_ids: vec![remove_id, cancel_id],
                button_ids: vec![remove_id, cancel_id],
                default_id: Some(remove_id),
            });
        }
    }
}
