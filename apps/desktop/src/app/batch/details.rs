//! Bounded batch outcome details with modal keyboard navigation and focus restoration.

use crate::app::App;
use crate::i18n::TextKey;
use crate::{
    batch::BatchOutcome,
    perf::tooltip::attach_hover_text_with,
    runtime, theme,
    ui::{modal, scroll},
};
use eframe::egui;

impl App {
    /// Show complete document feedback without letting long diagnostics expand queue rows.
    pub(in crate::app) fn draw_batch_details(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("batch-outcome-details");
        let Some((index, return_id)) = self.batch.batch_details else {
            modal::clear_focus_state(ctx, modal_id);
            return;
        };
        let Some(entry) = self.batch.batch_entries.get(index) else {
            self.batch.batch_details = None;
            modal::clear_focus_state(ctx, modal_id);
            return;
        };
        let input = modal::ModalInput::before_deferred_close(ctx, modal_id);
        let source = entry.item.input.display().to_string();
        let outcome = entry.outcome.clone();
        let mut close = input.escape;
        let mut close_id = None;
        let mut button_ids = Vec::new();
        let width = (ctx.content_rect().width() - 80.0).clamp(240.0, 580.0);
        let height = (ctx.content_rect().height() - 180.0).clamp(80.0, 300.0);
        let response = modal::centered_modal(ctx, modal_id, width).show(ctx, |ui| {
            ui.set_width(width);
            let tokens = self.theme_tokens(ui);
            ui.heading(self.tr(TextKey::BatchDetailsTitle));
            modal::add_vertical_gap(ui, modal::MODAL_HEADING_SPACING);
            scroll::show_styled_scroll_area(
                ui,
                tokens,
                egui::ScrollArea::vertical()
                    .id_salt("batch-details-scroll")
                    .max_height(height),
                |ui| {
                    ui.set_max_width(
                        width - theme::CONTENT_SCROLLBAR_GAP - theme::EDITOR_SCROLLBAR_WIDTH,
                    );
                    ui.add(
                        egui::Label::new(
                            self.tr_fmt(TextKey::BatchDetailsSource, &[("source", &source)]),
                        )
                        .wrap(),
                    );
                    ui.label(outcome.localized_label(self.persisted.language));
                    match &outcome {
                        BatchOutcome::Completed {
                            counts,
                            output_path,
                        } => {
                            ui.add(
                                egui::Label::new(self.tr_fmt(
                                    TextKey::BatchDetailsCounts,
                                    &[
                                        ("found", &counts[0].to_string()),
                                        ("converted", &counts[1].to_string()),
                                        ("skipped", &counts[2].to_string()),
                                        ("errors", &counts[3].to_string()),
                                    ],
                                ))
                                .wrap(),
                            );
                            ui.add(
                                egui::Label::new(self.tr_fmt(
                                    TextKey::BatchDetailsOutput,
                                    &[("path", &output_path.display().to_string())],
                                ))
                                .wrap(),
                            );
                            if counts[3] > 0 {
                                ui.add(
                                    egui::Label::new(self.tr(TextKey::BatchDetailsErrorReport))
                                        .wrap(),
                                );
                            }
                        }
                        BatchOutcome::Failed(_) => {
                            if let Some(error) = outcome.localized_error(self.persisted.language) {
                                ui.add(egui::Label::new(error).wrap());
                            }
                        }
                        _ => {}
                    }
                },
            );
            modal::add_vertical_gap(ui, modal::MODAL_ACTIONS_TOP_SPACE);
            let row_width = ui.available_width();
            modal::button_row(
                ui,
                row_width,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if let BatchOutcome::Completed { output_path, .. } = &outcome {
                        if let Some(directory) = output_path
                            .parent()
                            .filter(|path| !path.as_os_str().is_empty())
                        {
                            let button = attach_hover_text_with(
                                modal::action_button(
                                    ui,
                                    tokens,
                                    self.tr(TextKey::CommonOpenFolder),
                                ),
                                || directory.display().to_string(),
                            );
                            button_ids.push(button.id);
                            if button.clicked() {
                                if let Err(error) = runtime::open_folder(directory) {
                                    self.status = error.into();
                                }
                            }
                        }
                    }
                    let button = modal::action_button(ui, tokens, self.tr(TextKey::CommonClose));
                    close_id = Some(button.id);
                    button_ids.push(button.id);
                    close |= button.clicked();
                },
            );
        });
        if close || response.should_close() {
            self.batch.batch_details = None;
            modal::clear_focus_state(ctx, modal_id);
            ctx.memory_mut(|memory| memory.request_focus(return_id));
        } else {
            input.store(modal::ModalFocusState {
                layer_id: Some(response.response.layer_id),
                tab_ids: button_ids.clone(),
                button_ids,
                default_id: close_id,
            });
        }
    }
}
