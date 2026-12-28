//! Finish dialog actions and layout.

use crate::{app::App, i18n::TextKey, ui::modal};
use eframe::egui;
use std::sync::atomic::Ordering;

const FINISH_MIN_INNER_WIDTH: f32 = 240.0;

impl App {
    /// Renders unsaved-changes / active-batch confirmation modals or auto-cancels untouched sessions.
    pub(in crate::app) fn draw_dialogs(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("finish-equation-dialog");
        if self.is_tikz_saving() || (self.office.pending.is_some() && self.is_tikz_stopping()) {
            modal::clear_focus_state(ctx, modal_id);
            return;
        }
        // An Office session alone is not an unsaved change. Cancel an
        // untouched session before closing/switching so its add-in wait ends
        // without replacing the equation in the document.
        if self.office.pending.is_some() && !self.is_dirty() && !self.batch.batch_run.running {
            modal::clear_focus_state(ctx, modal_id);
            if !self.office.busy {
                self.finish_session(false);
            }
            return;
        }
        if self.office.pending.is_none() {
            modal::clear_focus_state(ctx, modal_id);
            return;
        }

        let Some(input) = modal::ModalInput::begin(ctx, modal_id, !self.office.busy) else {
            self.office.pending = None;

            self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
            return;
        };

        let tokens = self.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
        let default_outer_width =
            FINISH_MIN_INNER_WIDTH + f32::from(modal::MODAL_INNER_MARGIN) * 2.0;
        let mut action = None;
        let mut tab_ids = Vec::new();
        let mut button_ids = Vec::new();
        let mut default_id = None;

        let response = modal::centered_modal(ctx, modal_id, default_outer_width).show(ctx, |ui| {
            ui.set_min_width(FINISH_MIN_INNER_WIDTH);
            if self.batch.batch_run.running {
                ui.set_max_width(320.0);
            }
            ui.vertical_centered(|ui| {
                ui.heading(self.tr(
                    if self.office.is_tikz || (self.tikz.is_dirty() && !self.is_equation_dirty()) {
                        TextKey::TikzFinishTitle
                    } else {
                        TextKey::SessionFinishTitle
                    },
                ));
            });
            if self.batch.batch_run.running {
                modal::add_vertical_gap(ui, modal::MODAL_HEADING_SPACING);
                ui.label(self.tr(TextKey::SessionBatchActive));
                modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
                let stop_resp =
                    modal::action_button(ui, tokens, self.tr(TextKey::SessionStopBatch));
                tab_ids.push(stop_resp.id);
                button_ids.push(stop_resp.id);
                default_id = Some(stop_resp.id);
                if stop_resp.clicked() {
                    self.batch.batch_run.stop.store(true, Ordering::Relaxed);
                }
            }
            modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
            let actions_enabled = !self.office.busy && !self.batch.batch_run.running;
            let opacity = ui.opacity();
            ui.add_enabled_ui(actions_enabled, |ui| {
                // Disabled buttons already use muted tokens.
                ui.set_opacity(opacity);
                modal::centered_button_row(
                    ui,
                    &[
                        self.tr(TextKey::CommonSave),
                        self.tr(TextKey::SessionDiscard),
                        self.tr(TextKey::CommonCancel),
                    ],
                    |ui| {
                        let save_resp =
                            modal::action_button(ui, tokens, self.tr(TextKey::CommonSave));
                        let discard_resp =
                            modal::action_button(ui, tokens, self.tr(TextKey::SessionDiscard));
                        let cancel_resp =
                            modal::action_button(ui, tokens, self.tr(TextKey::CommonCancel));

                        if actions_enabled {
                            tab_ids.extend([save_resp.id, discard_resp.id, cancel_resp.id]);
                            button_ids.extend([save_resp.id, discard_resp.id, cancel_resp.id]);
                            default_id.get_or_insert(save_resp.id);
                        }

                        if save_resp.clicked() {
                            action = Some(FinishAction::Save);
                        } else if discard_resp.clicked() {
                            action = Some(FinishAction::Discard);
                        } else if cancel_resp.clicked() {
                            action = Some(FinishAction::Cancel);
                        }
                    },
                );
            });
        });

        match action {
            Some(FinishAction::Save) => self.finish_session(true),
            Some(FinishAction::Discard) => self.finish_session(false),
            Some(FinishAction::Cancel) => {
                self.office.pending = None;
                self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
            }
            None => {}
        }

        if self.office.pending.is_none() {
            modal::clear_focus_state(ctx, modal_id);
        } else {
            let next_state = modal::ModalFocusState {
                layer_id: Some(response.response.layer_id),
                tab_ids,
                button_ids,
                default_id,
            };
            input.store(next_state);
        }
    }
}

/// User-selected outcome from the `Finish current equation` confirmation modal.
enum FinishAction {
    Save,
    Discard,
    Cancel,
}
