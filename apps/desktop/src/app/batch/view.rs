//! Batch workspace with a stationary input toolbar and one folder-tree queue.

use crate::app::App;
use crate::i18n::TextKey;
use crate::{batch, theme, ui};
use eframe::egui::{self, Vec2};

impl App {
    /// Draw input additions and a full-height queue, leaving actions in the shell footer.
    pub(super) fn draw_batch_contents(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let add_files = self.tr(TextKey::BatchAddFiles);
        let add_folder = self.tr(TextKey::BatchAddFolder);
        ui::cards::full_width_card(ui, tokens, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.batch_run.running, |ui| {
                    if ui::buttons::icon_standard_button(
                        ui,
                        &mut self.ui_icons,
                        tokens,
                        "file",
                        add_files,
                    )
                    .clicked()
                    {
                        let sender = self.tx.clone();
                        let filter = self.tr(TextKey::BatchWordDocuments);
                        std::thread::spawn(move || {
                            if let Some(paths) = rfd::FileDialog::new()
                                .add_filter(filter, &["docx"])
                                .pick_files()
                            {
                                let _ = sender.send(crate::Event::Paths(paths));
                            }
                        });
                    }
                    if ui::buttons::icon_standard_button(
                        ui,
                        &mut self.ui_icons,
                        tokens,
                        "folder",
                        add_folder,
                    )
                    .clicked()
                    {
                        let sender = self.tx.clone();
                        std::thread::spawn(move || {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                let _ = sender.send(crate::Event::Paths(vec![folder]));
                            }
                        });
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(
                        !self.batch_run.running && !self.batch_entries.is_empty(),
                        |ui| {
                            if ui::buttons::compact_button(ui, self.tr(TextKey::BatchClearAll))
                                .clicked()
                            {
                                self.clear_batch();
                            }
                            if ui::buttons::compact_button(ui, self.tr(TextKey::BatchDeselectAll))
                                .clicked()
                            {
                                self.select_batch(false);
                            }
                            if ui::buttons::compact_button(ui, self.tr(TextKey::BatchSelectAll))
                                .clicked()
                            {
                                self.select_batch(true);
                            }
                        },
                    );
                });
            });
        });
        if self.batch_entries.is_empty() {
            return;
        }
        ui.add_space(theme::SPACE_MD);
        let text_h = ui.text_style_height(&egui::TextStyle::Body);
        let header_h = text_h.max(theme::COMPACT_BUTTON_HEIGHT);
        let row_height = header_h + theme::SPACE_MD;
        let outer_h = ui.available_height().max(0.0);
        const TREE_INDENT: f32 = 24.0;
        tokens.group_frame().show(ui, |ui| {
            let inner_h = (outer_h - 2.0 * theme::SPACE_LG).max(0.0);
            ui.set_min_size(Vec2::new(ui.available_width(), inner_h));
            ui.set_max_height(inner_h);
            ui.spacing_mut().item_spacing.y = 0.0;
            let scroll = egui::ScrollArea::vertical()
                .id_salt("batch-files-scroll")
                .auto_shrink([false, false]);
            let tree_rows = batch::build_tree_rows(
                self.batch_entries.iter().map(|entry| &entry.item),
                &self.batch_collapsed_dirs,
            );
            let guides = batch::compute_tree_guides(&tree_rows);
            ui::scroll::show_styled_scroll_rows(
                ui,
                tokens,
                scroll,
                row_height,
                tree_rows.len(),
                |ui, row_range| {
                    for row_idx in row_range {
                        let guide = Some(&guides[row_idx]);
                        match &tree_rows[row_idx] {
                            batch::TreeRow::Group {
                                key,
                                label,
                                hover_path,
                                depth,
                                collapsed,
                                descendant_indices,
                            } => {
                                self.draw_batch_tree_group_row(
                                    ui,
                                    tokens,
                                    key,
                                    label,
                                    hover_path.as_deref(),
                                    *depth,
                                    *collapsed,
                                    descendant_indices,
                                    TREE_INDENT,
                                    row_height,
                                    guide,
                                );
                            }
                            batch::TreeRow::File {
                                item_index,
                                label,
                                depth,
                            } => {
                                self.draw_batch_file_row(
                                    ui,
                                    tokens,
                                    *item_index,
                                    label,
                                    *depth,
                                    TREE_INDENT,
                                    row_height,
                                    guide,
                                );
                            }
                        }
                    }
                },
            );
        });
    }
}
