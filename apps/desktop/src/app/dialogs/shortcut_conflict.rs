//! Shortcut conflict dialog actions and layout.

use crate::shortcuts::{self, ShortcutConflict};
use crate::{
    app::App,
    i18n::TextKey,
    theme,
    ui::{buttons, modal},
};
use eframe::egui;

const CONFLICT_MIN_INNER_WIDTH: f32 = 340.0;

impl App {
    /// Renders the modal dialog for resolving a shortcut collision with a system or palette binding.
    pub(in crate::app) fn draw_shortcut_conflict_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("shortcut-conflict-dialog");
        let Some(dialog) = self.shortcut_conflict.take() else {
            modal::clear_focus_state(ctx, modal_id);
            return;
        };
        if self.pending.is_some() || self.tab != 2 {
            modal::clear_focus_state(ctx, modal_id);
            return;
        }

        let Some(input) = modal::ModalInput::begin(ctx, modal_id, true) else {
            ctx.request_repaint();
            return;
        };

        let tokens = self.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
        let default_outer_width =
            CONFLICT_MIN_INNER_WIDTH + f32::from(modal::MODAL_INNER_MARGIN) * 2.0;
        let mut chosen_action = None;
        let mut tab_ids = Vec::new();
        let mut button_ids = Vec::new();
        let mut default_id = None;

        let response = modal::centered_modal(ctx, modal_id, default_outer_width).show(ctx, |ui| {
            ui.set_min_width(CONFLICT_MIN_INNER_WIDTH);
            ui.set_max_width(420.0);
            let heading = match dialog.conflict {
                ShortcutConflict::System(_) => self.tr(TextKey::ShortcutsReservedTitle),
                ShortcutConflict::Palette(_) => self.tr(TextKey::ShortcutsConflictTitle),
            };
            ui.vertical_centered(|ui| {
                ui.heading(heading);
            });
            ui.add_space(theme::SPACE_MD);

            let target_label = crate::i18n::palette_item_label(
                self.language,
                shortcuts::palette_label(dialog.target_source),
            );
            match dialog.conflict {
                ShortcutConflict::System(system_action) => {
                    let command = shortcuts::SYSTEM_SHORTCUTS
                        .iter()
                        .find(|entry| entry.label == system_action)
                        .map_or(system_action, |entry| self.tr(entry.text_key));
                    ui.label(self.tr_fmt(
                        TextKey::ShortcutsReservedMessage,
                        &[
                            ("chord", &dialog.attempted_chord.to_string()),
                            ("command", command),
                        ],
                    ));
                }
                ShortcutConflict::Palette(existing_source) => {
                    let existing_label = crate::i18n::palette_item_label(
                        self.language,
                        shortcuts::palette_label(existing_source),
                    );
                    ui.label(self.tr_fmt(
                        TextKey::ShortcutsAssignedMessage,
                        &[
                            ("chord", &dialog.attempted_chord.to_string()),
                            ("label", existing_label),
                            ("source", existing_source),
                        ],
                    ));
                    if let Some(previous_chord) = dialog.target_previous {
                        ui.add_space(theme::SPACE_XS);
                        ui.label(
                            egui::RichText::new(self.tr_fmt(
                                TextKey::ShortcutsReplaceSwapHint,
                                &[
                                    ("chord", &dialog.attempted_chord.to_string()),
                                    ("label", existing_label),
                                    ("other_chord", &previous_chord.to_string()),
                                    ("other_label", target_label),
                                    ("target_label", existing_label),
                                ],
                            ))
                            .small()
                            .color(tokens.text_muted),
                        );
                    }
                }
            }

            ui.add_space(theme::SPACE_LG);
            let available_width = ui.available_width();
            modal::button_row(
                ui,
                available_width,
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| match dialog.conflict {
                    ShortcutConflict::System(_) => {
                        let cancel_resp = buttons::primary_button(
                            ui,
                            tokens,
                            true,
                            self.tr(TextKey::CommonCancel),
                        );
                        let cancel_id = cancel_resp.id;
                        tab_ids.push(cancel_id);
                        button_ids.push(cancel_id);
                        default_id = Some(cancel_id);
                        if cancel_resp.clicked() {
                            chosen_action = Some(ConflictAction::Cancel);
                        }
                    }
                    ShortcutConflict::Palette(existing_source) => {
                        let cancel_resp =
                            buttons::standard_button(ui, self.tr(TextKey::CommonCancel));
                        let replace_resp = buttons::primary_button(
                            ui,
                            tokens,
                            true,
                            self.tr(TextKey::ShortcutsReplace),
                        );
                        let swap_id = if dialog.target_previous.is_some() {
                            let swap_resp =
                                buttons::standard_button(ui, self.tr(TextKey::ShortcutsSwap));
                            if swap_resp.clicked() {
                                chosen_action = Some(ConflictAction::Swap(existing_source));
                            }
                            Some(swap_resp.id)
                        } else {
                            None
                        };
                        if replace_resp.clicked() {
                            chosen_action = Some(ConflictAction::Replace);
                        } else if cancel_resp.clicked() {
                            chosen_action = Some(ConflictAction::Cancel);
                        }
                        if let Some(id) = swap_id {
                            tab_ids.push(id);
                            button_ids.push(id);
                        }
                        tab_ids.extend([replace_resp.id, cancel_resp.id]);
                        button_ids.extend([replace_resp.id, cancel_resp.id]);
                        default_id = Some(replace_resp.id);
                    }
                },
            );
        });

        match chosen_action {
            Some(ConflictAction::Cancel) => {
                modal::clear_focus_state(ctx, modal_id);
                ctx.request_repaint();
            }
            Some(ConflictAction::Replace) => {
                self.shortcuts
                    .replace_binding(dialog.target_source, dialog.attempted_chord);
                self.sync_shortcut_overrides();
                modal::clear_focus_state(ctx, modal_id);
                ctx.request_repaint();
            }
            Some(ConflictAction::Swap(existing_source)) => {
                self.shortcuts
                    .swap_bindings(dialog.target_source, existing_source);
                self.sync_shortcut_overrides();
                modal::clear_focus_state(ctx, modal_id);
                ctx.request_repaint();
            }
            None => {
                let next_state = modal::ModalFocusState {
                    layer_id: Some(response.response.layer_id),
                    tab_ids,
                    button_ids,
                    default_id,
                };
                input.store(next_state);
                self.shortcut_conflict = Some(dialog);
            }
        }
    }
}
/// User-selected outcome from the `Shortcut conflict` modal.
enum ConflictAction {
    Cancel,
    Replace,
    Swap(&'static str),
}
