//! Batch workspace with a stationary input toolbar and one folder-tree queue.

use crate::app::App;
use crate::i18n::TextKey;
use crate::{batch, theme, ui};
use eframe::egui::{self, Vec2};
use std::{collections::HashSet, sync::Arc};

/// Horizontal indentation per nested folder level in the batch tree.
const TREE_INDENT: f32 = 24.0;

impl App {
    /// Draw input additions and a full-height queue, leaving actions in the shell footer.
    pub(super) fn draw_batch_contents(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let add_files = self.tr(TextKey::BatchAddFiles);
        let add_folder = self.tr(TextKey::BatchAddFolder);
        ui::cards::full_width_card(ui, tokens, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.batch.batch_run.running, |ui| {
                    if ui::buttons::icon_standard_button(
                        ui,
                        &mut self.palette.ui_icons,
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
                        &mut self.palette.ui_icons,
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
                        !self.batch.batch_run.running && !self.batch.batch_entries.is_empty(),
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
        if self.batch.batch_entries.is_empty() {
            return;
        }
        ui.add_space(theme::SPACE_MD);
        let text_h = ui.text_style_height(&egui::TextStyle::Body);
        let header_h = text_h.max(theme::COMPACT_BUTTON_HEIGHT);
        let row_height = header_h + theme::SPACE_MD;
        let outer_h = ui.available_height().max(0.0);
        tokens.group_frame().show(ui, |ui| {
            let inner_h = (outer_h - 2.0 * theme::SPACE_LG).max(0.0);
            ui.set_min_size(Vec2::new(ui.available_width(), inner_h));
            ui.set_max_height(inner_h);
            ui.spacing_mut().item_spacing.y = 0.0;
            let scroll = egui::ScrollArea::vertical()
                .id_salt("batch-files-scroll")
                .auto_shrink([false, false]);
            let tree = self.cached_batch_tree(ui);
            ui::scroll::show_styled_scroll_rows(
                ui,
                tokens,
                scroll,
                row_height,
                tree.rows.len(),
                |ui, row_range| {
                    for row_idx in row_range {
                        let guide = Some(&tree.guides[row_idx]);
                        match &tree.rows[row_idx] {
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

    /// Reuses the flattened folder tree and guides until queue items or collapsed paths change.
    fn cached_batch_tree(&self, ui: &egui::Ui) -> Arc<BatchTreeCache> {
        let cache_id = ui.make_persistent_id("batch-tree-cache");
        if let Some(cached) = ui.data(|data| data.get_temp::<Arc<BatchTreeCache>>(cache_id)) {
            if cached.matches(&self.batch.batch_entries, &self.batch.batch_collapsed_dirs) {
                return cached;
            }
        }
        crate::perf::diagnostics::count("batch-tree-build");
        let rows = batch::build_tree_rows(
            self.batch.batch_entries.iter().map(|entry| &entry.item),
            &self.batch.batch_collapsed_dirs,
        );
        let guides = batch::compute_tree_guides(&rows);
        let cache = Arc::new(BatchTreeCache {
            items: self
                .batch
                .batch_entries
                .iter()
                .map(|entry| entry.item.clone())
                .collect(),
            collapsed: self.batch.batch_collapsed_dirs.clone(),
            rows,
            guides,
        });
        ui.data_mut(|data| data.insert_temp(cache_id, Arc::clone(&cache)));
        cache
    }
}

struct BatchTreeCache {
    items: Vec<batch::BatchItem>,
    collapsed: HashSet<String>,
    rows: Vec<batch::TreeRow>,
    guides: Vec<batch::TreeGuide>,
}

impl BatchTreeCache {
    fn matches(&self, entries: &[batch::BatchEntry], collapsed: &HashSet<String>) -> bool {
        self.items.len() == entries.len()
            && self.collapsed == *collapsed
            && self
                .items
                .iter()
                .zip(entries.iter())
                .all(|(cached_item, entry)| *cached_item == entry.item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn batch_tree_cache_reuses_rows_until_items_or_collapsed_dirs_change() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut app = App::from_parts(None, crate::EventSender::new(sender), receiver, vec![]);
        let root = PathBuf::from("/tmp/batch-root");
        app.push_batch_item(batch::BatchItem::from_folder(
            root.join("a.docx"),
            root.clone(),
        ));
        app.push_batch_item(batch::BatchItem::from_folder(
            root.join("sub").join("b.docx"),
            root.clone(),
        ));

        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let initial = app.cached_batch_tree(ui);
            assert!(Arc::ptr_eq(&initial, &app.cached_batch_tree(ui)));

            // Selection and outcome changes must not force a tree rebuild.
            app.batch.batch_entries[0].state.selected = false;
            app.batch.batch_entries[0].outcome = batch::BatchOutcome::Waiting;
            assert!(Arc::ptr_eq(&initial, &app.cached_batch_tree(ui)));

            // Collapsing a folder invalidates the cache.
            let root_key = format!("root:{}", root.display());
            app.batch.batch_collapsed_dirs.insert(root_key);
            let collapsed = app.cached_batch_tree(ui);
            assert!(!Arc::ptr_eq(&initial, &collapsed));
            assert_eq!(collapsed.rows.len(), 1);
            assert!(Arc::ptr_eq(&collapsed, &app.cached_batch_tree(ui)));

            // Adding a new file invalidates the cache.
            app.push_batch_item(batch::BatchItem::file(PathBuf::from("/tmp/solo.docx")));
            let expanded = app.cached_batch_tree(ui);
            assert!(!Arc::ptr_eq(&collapsed, &expanded));
            assert!(expanded.rows.len() > collapsed.rows.len());
        })
        .textures_delta
        .clear();
    }
}
