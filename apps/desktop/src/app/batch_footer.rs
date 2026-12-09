//! Fixed batch options, conversion actions, and explicitly labeled run feedback.

use super::App;
use crate::{batch, theme, ui};
use eframe::egui::{self, Vec2};
use std::sync::atomic::Ordering;

impl App {
    /// Draw batch-only options and the current run action in the fixed shell footer.
    pub(super) fn draw_batch_footer(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        ui.add_enabled_ui(
            !self.busy && self.pending.is_none() && self.matrix_dialog.is_none()
                && self.shortcut_conflict.is_none() && self.batch_details.is_none(),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().interact_size.y = theme::BUTTON_HEIGHT;
                    ui.add_enabled_ui(!self.batch_run.running, |ui| {
                        ui.label("Target");
                        let before_target = self.batch_target;
                        egui::ComboBox::from_id_salt("batch-target")
                            .width(150.0)
                            .selected_text(batch::TARGETS[self.batch_target].1)
                            .popup_style(tokens.combo_popup_style())
                            .show_ui(ui, |ui| {
                                for (index, (_, label)) in batch::TARGETS.iter().enumerate() {
                                    let selected = self.batch_target == index;
                                    ui::widgets::with_selectable_style(ui, tokens, selected, |ui| {
                                        ui.selectable_value(&mut self.batch_target, index, *label)
                                    });
                                }
                            });
                        if self.batch_target != before_target {
                            self.persisted.batch_target = self.batch_target;
                            self.settings_dirty = true;
                        }
                        ui.add_space(theme::SPACE_MD);
                        ui.label("Size");
                        let previous = self.batch_font_pt;
                        let mut fixed = previous.is_some();
                        egui::ComboBox::from_id_salt("batch-font-mode")
                            .width(65.0)
                            .selected_text(if fixed { "Fixed" } else { "Auto" })
                            .popup_style(tokens.combo_popup_style())
                            .show_ui(ui, |ui| {
                                for (choice, label) in [(false, "Auto"), (true, "Fixed")] {
                                    ui::widgets::with_selectable_style(ui, tokens, fixed == choice, |ui| {
                                        ui.selectable_value(&mut fixed, choice, label)
                                    });
                                }
                            });
                        if fixed {
                            ui.add(egui::DragValue::new(&mut self.batch_fixed_font_pt)
                                .range(4.0..=72.0).speed(0.5).suffix(" pt"));
                        }
                        self.batch_font_pt = fixed.then_some(self.batch_fixed_font_pt);
                        if previous != self.batch_font_pt {
                            self.persisted.batch_font_pt = self.batch_font_pt;
                            self.settings_dirty = true;
                        }
                        ui.add_space(theme::SPACE_MD);
                        if ui::widgets::accent_checkbox(ui, tokens, &mut self.batch_overwrite, false, "Overwrite originals")
                            .on_hover_text("Replace each selected input document. Otherwise, save converted copies beside the source files or folder.")
                            .changed() {
                            self.persisted.batch_overwrite = self.batch_overwrite;
                            self.settings_dirty = true;
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.batch_run.running {
                            let stopping = self.batch_run.stop.load(Ordering::Relaxed);
                            if ui.add_enabled(!stopping, egui::Button::new(if stopping { "Stopping…" } else { "Stop" })
                                .min_size(Vec2::new(112.0, theme::BUTTON_HEIGHT))).clicked() {
                                self.stop_batch();
                            }
                        } else {
                            let selected = self.selected_batch_count();
                            if ui::widgets::icon_primary_button(ui, &mut self.ui_icons, tokens, selected > 0,
                                "arrows-left-right", &format!("Convert {selected} files")).clicked() {
                                self.start_batch();
                            }
                        }
                    });
                });
            },
        );
    }
}
