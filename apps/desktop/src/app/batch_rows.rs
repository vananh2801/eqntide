//! Virtualized batch row chrome, folder selection, and output actions.

use super::App;
use crate::{
    batch, runtime,
    theme::{self, ThemeTokens},
    ui::{self, icons::UI_ICON_SIZE},
};
use eframe::egui::{self, Rect, Stroke, Vec2};
use std::path::Path;

impl App {
    /// Paint divider lines and folder-tree guide connectors behind a batch queue row.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_batch_row_chrome(
        ui: &egui::Ui,
        tokens: ThemeTokens,
        rect: Rect,
        depth: usize,
        indent_step: f32,
        guide: Option<&batch::TreeGuide>,
        branch_end_offset: f32,
        is_group: bool,
        has_expanded_children: bool,
    ) {
        let painter = ui.painter();
        let tree_stroke = Stroke::new(1.25, tokens.border_hover);
        let divider_stroke = Stroke::new(1.0, tokens.border.gamma_multiply(0.85));

        let divider_left = if guide.is_some() {
            let content_depth = if is_group { depth + 1 } else { depth };
            rect.left() + content_depth as f32 * indent_step + theme::COMPACT_BUTTON_HEIGHT
        } else {
            rect.left()
        };
        painter.hline(divider_left..=rect.right(), rect.bottom(), divider_stroke);

        if let Some(guide) = guide {
            for (ancestor_depth, &continues) in guide.ancestor_continues.iter().enumerate() {
                if continues {
                    let x = rect.left() + ancestor_depth as f32 * indent_step + 10.0;
                    painter.vline(x, rect.y_range(), tree_stroke);
                }
            }
            if depth > 0 {
                let parent_x = rect.left() + (depth - 1) as f32 * indent_step + 10.0;
                let mid_y = rect.center().y;
                let v_end = if guide.is_last_sibling {
                    mid_y
                } else {
                    rect.bottom()
                };
                painter.vline(parent_x, rect.top()..=v_end, tree_stroke);
                painter.hline(
                    parent_x..=(parent_x + branch_end_offset),
                    mid_y,
                    tree_stroke,
                );
            }
        }

        if has_expanded_children {
            let trunk_x = rect.left() + depth as f32 * indent_step + 10.0;
            let trunk_start =
                (rect.center().y + theme::COMPACT_BUTTON_HEIGHT * 0.5).min(rect.bottom());
            painter.vline(trunk_x, trunk_start..=rect.bottom(), tree_stroke);
        }
    }

    /// Renders a collapsible directory row in the batch folder tree with aggregate selection.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_batch_tree_group_row(
        &mut self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
        key: &str,
        label: &str,
        hover_path: Option<&str>,
        depth: usize,
        collapsed: bool,
        descendant_indices: &[usize],
        indent_step: f32,
        row_height: f32,
        guide: Option<&batch::TreeGuide>,
    ) {
        let total_desc = descendant_indices.len();
        let selected_desc = descendant_indices
            .iter()
            .filter(|&&idx| self.batch_entries[idx].state.selected)
            .count();
        let mut all_checked = total_desc > 0 && selected_desc == total_desc;
        let partial = selected_desc > 0 && selected_desc < total_desc;
        let folder_icon = self
            .ui_icons
            .image(ui.ctx(), "folder", UI_ICON_SIZE, tokens.text_muted);

        let resp = ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), row_height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let indent = depth as f32 * indent_step;
                if indent > 0.0 {
                    ui.add_space(indent);
                }
                let toggle_label = if collapsed { "+" } else { "-" };
                if ui::widgets::compact_button(ui, toggle_label).clicked() {
                    if collapsed {
                        self.batch_collapsed_dirs.remove(key);
                    } else {
                        self.batch_collapsed_dirs.insert(key.to_owned());
                    }
                }
                ui.add_enabled_ui(!self.batch_run.running, |ui| {
                    if ui::widgets::accent_checkbox(ui, tokens, &mut all_checked, partial, "")
                        .changed()
                    {
                        let target = all_checked;
                        for &idx in descendant_indices {
                            self.batch_entries[idx].state.selected = target;
                        }
                    }
                });
                ui.add(folder_icon);
                let group_output_dir = hover_path.and_then(|source_dir| {
                    descendant_indices.iter().find_map(|&idx| {
                        let out = self.batch_entries[idx].state.last_output.as_ref()?;
                        let root_out = out.root_output_dir.as_deref()?;
                        let source_root = self.batch_entries[idx].item.source_root.as_deref()?;
                        let rel = Path::new(source_dir)
                            .strip_prefix(source_root)
                            .unwrap_or(Path::new(""));
                        Some(if rel.as_os_str().is_empty() {
                            root_out.to_path_buf()
                        } else {
                            root_out.join(rel)
                        })
                    })
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(dir_path) = group_output_dir.as_deref() {
                        self.draw_batch_output_action(ui, tokens, dir_path);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let lbl = ui
                            .add(egui::Label::new(egui::RichText::new(label).strong()).truncate());
                        if let Some(hover) = hover_path {
                            lbl.on_hover_text(hover);
                        }
                    });
                });
            },
        );
        Self::paint_batch_row_chrome(
            ui,
            tokens,
            resp.response.rect,
            depth,
            indent_step,
            guide,
            11.0,
            true,
            !collapsed && !descendant_indices.is_empty(),
        );
    }

    /// Renders a single `.docx` item row in the folder tree.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_batch_file_row(
        &mut self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
        idx: usize,
        display_str: &str,
        depth: usize,
        indent_step: f32,
        row_height: f32,
        guide: Option<&batch::TreeGuide>,
    ) {
        let full_path = self.batch_entries[idx].item.input.display().to_string();
        let outcome = self.batch_entries[idx].outcome.clone();
        let mut checked = self.batch_entries[idx].state.selected;
        let output_meta = self.batch_entries[idx].state.last_output.clone();

        let resp = ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), row_height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let indent = depth as f32 * indent_step;
                if indent > 0.0 {
                    ui.add_space(indent);
                }
                if depth > 0 {
                    // Align file checkboxes and labels past the parent folder's collapse toggle.
                    ui.add_space(theme::COMPACT_BUTTON_HEIGHT);
                }
                ui.add_enabled_ui(!self.batch_run.running, |ui| {
                    if ui::widgets::accent_checkbox(ui, tokens, &mut checked, false, "").changed() {
                        self.batch_entries[idx].state.selected = checked;
                    }
                });
                if depth > 0 {
                    let file_icon =
                        self.ui_icons
                            .image(ui.ctx(), "file", UI_ICON_SIZE, tokens.text_muted);
                    ui.add(file_icon);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(out) = output_meta.as_ref() {
                        if out.root_output_dir.is_none() {
                            self.draw_batch_output_action(ui, tokens, &out.file_dir);
                        }
                    }
                    if outcome.has_details() {
                        let details = ui::widgets::compact_button(ui, "Details");
                        if details.clicked() {
                            self.batch_details = Some((idx, details.id));
                        }
                    }
                    let status_color = if outcome.has_errors() {
                        tokens.error_fg
                    } else {
                        tokens.text_muted
                    };
                    ui.add_sized(
                        Vec2::new(138.0, theme::COMPACT_BUTTON_HEIGHT),
                        egui::Label::new(
                            egui::RichText::new(outcome.label())
                                .small()
                                .color(status_color),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let name_color = if checked {
                            tokens.text_primary
                        } else {
                            tokens.text_disabled
                        };
                        ui.add(
                            egui::Label::new(egui::RichText::new(display_str).color(name_color))
                                .truncate(),
                        )
                        .on_hover_text(&full_path);
                    });
                });
            },
        );
        Self::paint_batch_row_chrome(
            ui,
            tokens,
            resp.response.rect,
            depth,
            indent_step,
            guide,
            30.0,
            false,
            false,
        );
    }

    /// Draw the compact output action with its shared theme-aware folder icon.
    fn draw_batch_output_action(
        &mut self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
        directory: &Path,
    ) {
        let icon = self.ui_icons.image(
            ui.ctx(),
            "folder-open",
            UI_ICON_SIZE,
            tokens.icon_tint(false, ui.is_enabled()),
        );
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(theme::SPACE_MD, 3.0);
                ui.add(
                    egui::Button::new((icon, "Open folder"))
                        .min_size(Vec2::new(0.0, theme::COMPACT_BUTTON_HEIGHT)),
                )
            })
            .inner
            .on_hover_text(directory.display().to_string());
        if response.clicked() {
            if let Err(error) = runtime::open_folder(directory) {
                self.status = error;
            }
        }
    }
}
