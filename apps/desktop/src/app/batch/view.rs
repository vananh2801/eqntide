//! Batch workspace with a stationary input toolbar and one folder-tree queue.

use crate::app::{
    zone_nav::{VirtualListEdge, ZoneKind},
    App,
};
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
        let card_resp = ui::cards::full_width_card(ui, tokens, |ui| {
            ui.horizontal(|ui| {
                let (add_files_resp, add_folder_resp) = ui
                    .add_enabled_ui(!self.batch.batch_run.running, |ui| {
                        let files_resp = ui::buttons::icon_standard_button(
                            ui,
                            &mut self.palette.ui_icons,
                            tokens,
                            "file",
                            add_files,
                        );
                        if files_resp.clicked() {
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
                        let folder_resp = ui::buttons::icon_standard_button(
                            ui,
                            &mut self.palette.ui_icons,
                            tokens,
                            "folder",
                            add_folder,
                        );
                        if folder_resp.clicked() {
                            let sender = self.tx.clone();
                            std::thread::spawn(move || {
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    let _ = sender.send(crate::Event::Paths(vec![folder]));
                                }
                            });
                        }
                        (files_resp, folder_resp)
                    })
                    .inner;
                let (select_resp, deselect_resp, clear_resp) = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(
                            !self.batch.batch_run.running && !self.batch.batch_entries.is_empty(),
                            |ui| {
                                let clear_resp = ui::buttons::compact_button(
                                    ui,
                                    self.tr(TextKey::BatchClearAll),
                                );
                                if clear_resp.clicked() {
                                    self.clear_batch();
                                }
                                let deselect_resp = ui::buttons::compact_button(
                                    ui,
                                    self.tr(TextKey::BatchDeselectAll),
                                );
                                if deselect_resp.clicked() {
                                    self.select_batch(false);
                                }
                                let select_resp = ui::buttons::compact_button(
                                    ui,
                                    self.tr(TextKey::BatchSelectAll),
                                );
                                if select_resp.clicked() {
                                    self.select_batch(true);
                                }
                                (select_resp, deselect_resp, clear_resp)
                            },
                        )
                        .inner
                    })
                    .inner;
                [
                    add_files_resp,
                    add_folder_resp,
                    select_resp,
                    deselect_resp,
                    clear_resp,
                ]
            })
            .inner
        });
        self.register_zone_rect(ZoneKind::BatchToolbar, card_resp.response.rect);
        for resp in &card_resp.inner {
            self.register_zone_response(ZoneKind::BatchToolbar, resp);
        }
        if self.batch.batch_entries.is_empty() {
            return;
        }
        ui.add_space(theme::SPACE_MD);
        let text_h = ui.text_style_height(&egui::TextStyle::Body);
        let header_h = text_h.max(theme::COMPACT_BUTTON_HEIGHT);
        let row_height = header_h + theme::SPACE_MD;
        let outer_h = ui.available_height().max(0.0);
        let pending_id = ui.make_persistent_id("batch-virtual-focus-pending");
        let scroll_meta_id = ui.make_persistent_id("batch-virtual-scroll-meta");
        let mut pending_target = self
            .take_zone_virtual_scroll(ZoneKind::BatchFileQueue)
            .map(|pending| (pending.row_index, pending.focus_first))
            .or_else(|| ui.data_mut(|data| data.remove_temp::<(usize, bool)>(pending_id)));
        let queue_resp = tokens.group_frame().show(ui, |ui| {
            let inner_h = (outer_h - 2.0 * theme::SPACE_LG).max(0.0);
            ui.set_min_size(Vec2::new(ui.available_width(), inner_h));
            ui.set_max_height(inner_h);
            ui.spacing_mut().item_spacing.y = 0.0;
            let tree = self.cached_batch_tree(ui);
            let total_rows = tree.rows.len();
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt("batch-files-scroll")
                .auto_shrink([false, false]);
            if let Some((target_row, _)) = pending_target {
                if target_row < total_rows {
                    let (prev_offset, prev_viewport_h) = ui
                        .data(|data| data.get_temp::<(f32, f32)>(scroll_meta_id))
                        .unwrap_or((0.0, inner_h));
                    let viewport_h = prev_viewport_h.max(1.0);
                    let max_offset = (total_rows as f32 * row_height - viewport_h).max(0.0);
                    let row_top = target_row as f32 * row_height;
                    let row_bottom = row_top + row_height;
                    if row_bottom > prev_offset + viewport_h {
                        scroll = scroll.vertical_scroll_offset(
                            (row_bottom - viewport_h).clamp(0.0, max_offset),
                        );
                    } else if row_top < prev_offset {
                        scroll = scroll.vertical_scroll_offset(row_top.clamp(0.0, max_offset));
                    }
                }
            }
            let scroll_output = ui::scroll::show_styled_scroll_rows(
                ui,
                tokens,
                scroll,
                row_height,
                total_rows,
                |ui, row_range| {
                    if let Some((target_row, focus_first)) = pending_target {
                        if target_row < total_rows && !row_range.contains(&target_row) {
                            ui::scroll::scroll_to_virtual_row(
                                ui,
                                row_range.start,
                                target_row,
                                row_height,
                            );
                            ui.data_mut(|data| {
                                data.insert_temp(pending_id, (target_row, focus_first))
                            });
                            pending_target = None;
                            ui.ctx().request_repaint();
                        }
                    }
                    let mut first_control = None;
                    let mut last_control = None;
                    for row_idx in row_range.clone() {
                        let guide = Some(&tree.guides[row_idx]);
                        let row_responses = match &tree.rows[row_idx] {
                            batch::TreeRow::Group {
                                key,
                                label,
                                hover_path,
                                depth,
                                collapsed,
                                descendant_indices,
                            } => self.draw_batch_tree_group_row(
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
                            ),
                            batch::TreeRow::File {
                                item_index,
                                label,
                                depth,
                            } => self.draw_batch_file_row(
                                ui,
                                tokens,
                                *item_index,
                                label,
                                *depth,
                                TREE_INDENT,
                                row_height,
                                guide,
                            ),
                        };
                        let mut enabled_responses = Vec::new();
                        for resp in &row_responses {
                            self.register_zone_response(ZoneKind::BatchFileQueue, resp);
                            if resp.enabled() {
                                if first_control.is_none() {
                                    first_control = Some(resp.id);
                                }
                                last_control = Some(resp.id);
                                enabled_responses.push(resp);
                            }
                        }
                        if let Some((target_row, focus_first)) = pending_target {
                            if row_idx == target_row {
                                let chosen = if focus_first {
                                    enabled_responses.first().copied()
                                } else {
                                    enabled_responses.last().copied()
                                };
                                if let Some(target_resp) = chosen {
                                    ui.ctx().memory_mut(|mem| mem.request_focus(target_resp.id));
                                    target_resp.scroll_to_me(None);
                                    ui.ctx().request_repaint();
                                    pending_target = None;
                                } else if focus_first && target_row + 1 < total_rows {
                                    pending_target = Some((target_row + 1, true));
                                } else if !focus_first && target_row > 0 {
                                    ui.data_mut(|data| {
                                        data.insert_temp(pending_id, (target_row - 1, false))
                                    });
                                    pending_target = None;
                                    ui.ctx().request_repaint();
                                } else {
                                    pending_target = None;
                                }
                            }
                        }
                    }
                    self.register_zone_virtual_edge(
                        ZoneKind::BatchFileQueue,
                        VirtualListEdge {
                            row_range,
                            total_rows,
                            first_control,
                            last_control,
                        },
                    );
                },
            );
            ui.data_mut(|data| {
                data.insert_temp(
                    scroll_meta_id,
                    (
                        scroll_output.state.clamped_offset().y,
                        scroll_output.inner_rect.height(),
                    ),
                );
            });
        });
        self.register_zone_rect(ZoneKind::BatchFileQueue, queue_resp.response.rect);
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
