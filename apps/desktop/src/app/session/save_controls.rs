//! Office save button and standalone split button with its format picker.

use super::{App, StandaloneSaveFormat, TextKey};
use crate::{theme, ui::widgets};
use eframe::egui::{self, class::HasClasses as _};

impl App {
    /// Renders the Save action in the footer and records clicks for post-widget handling.
    pub(in crate::app) fn draw_save_button(&mut self, ui: &mut egui::Ui) {
        let enabled = self.is_save_button_enabled();
        let tokens = self.theme_tokens(ui);
        let primary = if self.session.is_some() {
            widgets::primary_button(ui, tokens, enabled, self.tr(TextKey::SessionSaveReturn))
                .on_hover_text(self.tr(TextKey::SessionSaveReturnTooltip))
        } else {
            let (label, tooltip) = match self.persisted.save_format {
                StandaloneSaveFormat::Png => {
                    (TextKey::SessionSavePng, TextKey::SessionSavePngTooltip)
                }
                StandaloneSaveFormat::Emf => {
                    (TextKey::SessionSaveEmf, TextKey::SessionSaveEmfTooltip)
                }
                StandaloneSaveFormat::Mathml => (
                    TextKey::SessionSaveMathml,
                    TextKey::SessionSaveMathmlTooltip,
                ),
            };
            let label = self.tr(label);
            let menu_label = self.tr(TextKey::SessionSaveFormatTooltip);
            let (primary, menu) = widgets::primary_split_button(
                ui,
                &mut self.ui_icons,
                tokens,
                enabled,
                label,
                menu_label,
            );
            if menu.clicked() {
                if self.save_format_menu_open {
                    self.dismiss_save_format_menu();
                } else {
                    self.dismiss_pin_navigation();
                    self.save_format_menu_open = true;
                    self.keyboard_handled = true;
                }
            }
            if self.save_format_menu_open {
                self.draw_save_format_menu(ui, &menu, tokens);
            }
            primary.on_hover_text(self.tr(tooltip))
        };
        if primary.clicked() {
            self.save_clicked = true;
        }
    }

    /// Closes the format menu and consumes Escape before other editor handlers run.
    pub(in crate::app) fn sync_save_format_menu(&mut self, ui: &egui::Ui) {
        if self.save_format_menu_open
            && (ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                || self.tab != 0
                || self.session.is_some()
                || !ui.is_enabled()
                || !self.is_save_button_enabled()
                || self.has_pin_removal_confirmation())
        {
            self.dismiss_save_format_menu();
            ui.ctx().request_repaint();
        }
    }

    /// Closes the format menu and restores the last editor focus.
    pub(super) fn dismiss_save_format_menu(&mut self) {
        if std::mem::take(&mut self.save_format_menu_open) {
            self.pending_focus_restore = Some(self.active_editor_focus);
        }
    }

    fn is_save_button_enabled(&self) -> bool {
        self.can_save() && !self.draft_dirty && self.command_input.is_none()
    }

    fn draw_save_format_menu(
        &mut self,
        ui: &egui::Ui,
        menu: &egui::Response,
        tokens: theme::ThemeTokens,
    ) {
        let popup = egui::Area::new(egui::Id::unique("standalone-save-format-popup"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(menu.rect.right_top() - egui::vec2(0.0, 6.0))
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .show(ui, |ui| {
                        ui.set_width(120.0);
                        let mut next_format = None;
                        for (format, key) in [
                            (StandaloneSaveFormat::Png, TextKey::SessionSaveFormatPng),
                            (StandaloneSaveFormat::Emf, TextKey::SessionSaveFormatEmf),
                            (
                                StandaloneSaveFormat::Mathml,
                                TextKey::SessionSaveFormatMathml,
                            ),
                        ] {
                            let selected = self.persisted.save_format == format;
                            let row = widgets::with_selectable_style(ui, tokens, selected, |ui| {
                                let mut option = egui::Button::selectable(selected, self.tr(key))
                                    .corner_radius(theme::CONTROL_CORNER_RADIUS);
                                // Keep the selected state accessible and use theme colors for hover.
                                option.set_class(egui::Button::CLASS_SELECTED, false);
                                ui.add_sized(
                                    [ui.available_width(), theme::COMPACT_BUTTON_HEIGHT],
                                    option,
                                )
                            });
                            if row.clicked() {
                                next_format = Some(format);
                            }
                        }
                        next_format
                    })
                    .inner
            });
        if let Some(format) = popup.inner {
            if self.persisted.save_format != format {
                self.persisted.save_format = format;
                self.settings_dirty = true;
            }
            self.dismiss_save_format_menu();
            ui.ctx().request_repaint();
        } else if popup.response.clicked_elsewhere()
            && !ui.input(|input| {
                input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| menu.rect.contains(pos))
            })
            && !menu.clicked()
        {
            self.dismiss_save_format_menu();
            ui.ctx().request_repaint();
        }
    }
}
