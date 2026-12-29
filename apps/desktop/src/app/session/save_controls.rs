//! Office save button and standalone split button with its format picker.

use super::{App, StandaloneSaveFormat, TextKey};
use crate::app::{zone_nav::ZoneKind, AppTab};
use crate::{
    perf::wheel::absorb_popup_wheel,
    theme,
    ui::{buttons, dropdown},
};
use eframe::egui;

fn standalone_save_popup_id() -> egui::Id {
    egui::Id::unique("standalone-save-format-popup")
}

impl App {
    /// Renders the Save action in the footer and records clicks for post-widget handling.
    pub(in crate::app) fn draw_save_button(&mut self, ui: &mut egui::Ui) {
        let enabled = self.is_save_button_enabled();
        let tokens = self.theme_tokens(ui);
        let primary = if self.office.session.is_some() {
            let primary =
                buttons::primary_button(ui, tokens, enabled, self.tr(TextKey::SessionSaveReturn))
                    .on_hover_text(self.tr(TextKey::SessionSaveReturnTooltip));
            self.register_zone_response(ZoneKind::Footer, &primary);
            primary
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
            let (primary, menu) = buttons::primary_split_button(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                enabled,
                label,
                menu_label,
                self.office.save_format_menu_open,
            );
            self.register_zone_response(ZoneKind::Footer, &primary);
            self.register_zone_response(ZoneKind::Footer, &menu);
            let popup_id = standalone_save_popup_id();
            if menu.clicked() {
                if self.office.save_format_menu_open {
                    dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
                    self.dismiss_save_format_menu();
                } else {
                    self.dismiss_pin_navigation();
                    self.office.save_format_menu_open = true;
                    self.navigation.keyboard_handled = true;
                    dropdown::begin_menu_popup_open(ui.ctx(), popup_id, &menu);
                }
            }
            if self.office.save_format_menu_open {
                self.draw_save_format_menu(ui, &menu, tokens);
            } else {
                dropdown::sync_closed_menu_popup(ui.ctx(), popup_id, menu.id);
            }
            primary.on_hover_text(self.tr(tooltip))
        };
        if primary.clicked() {
            self.office.save_clicked = true;
        }
    }

    /// Closes the format menu and consumes Escape before other editor handlers run.
    pub(in crate::app) fn sync_save_format_menu(&mut self, ui: &egui::Ui) {
        if !self.office.save_format_menu_open {
            return;
        }
        let invalid = self.navigation.tab != AppTab::Editor
            || self.office.session.is_some()
            || !ui.is_enabled()
            || !self.is_save_button_enabled()
            || self.has_pin_removal_confirmation();
        let escape_consumed =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if escape_consumed || invalid {
            let popup_id = standalone_save_popup_id();
            let keyboard_trigger = if escape_consumed && !invalid {
                dropdown::take_keyboard_menu_trigger(ui.ctx(), popup_id)
            } else {
                dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
                None
            };
            if let Some(menu_id) = keyboard_trigger {
                self.office.save_format_menu_open = false;
                self.navigation.pending_focus_restore = None;
                ui.memory_mut(|mem| {
                    mem.move_focus(egui::FocusDirection::None);
                    mem.request_focus(menu_id);
                });
                self.mark_keyboard_focus_visible(ui.ctx());
            } else {
                self.dismiss_save_format_menu();
            }
            ui.ctx().request_repaint();
        }
    }

    /// Closes the format menu and restores the last editor focus.
    pub(super) fn dismiss_save_format_menu(&mut self) {
        if std::mem::take(&mut self.office.save_format_menu_open) {
            self.navigation.pending_focus_restore = Some(self.navigation.active_editor_focus);
        }
    }

    fn is_save_button_enabled(&self) -> bool {
        self.can_save()
            && !self.office.is_tikz
            && !self.source.draft_dirty
            && self.canvas_input.command_input.is_none()
    }

    fn draw_save_format_menu(
        &mut self,
        ui: &egui::Ui,
        menu: &egui::Response,
        tokens: theme::ThemeTokens,
    ) {
        let popup_id = standalone_save_popup_id();
        dropdown::prepare_open_menu_popup(ui.ctx(), popup_id, menu.id);
        let popup = crate::ui::popup::anchored_area(
            popup_id,
            menu.rect.right_top() - egui::vec2(0.0, theme::SPACE_SM),
            egui::Align2::RIGHT_BOTTOM,
        )
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_width(120.0);
                    dropdown::collect_menu_popup_options(ui, popup_id, |ui| {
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
                            let row = dropdown::option(ui, tokens, selected, self.tr(key));
                            if row.clicked() {
                                let pointer_clicked = row.clicked_by(egui::PointerButton::Primary);
                                next_format = Some((format, pointer_clicked));
                            }
                        }
                        next_format
                    })
                })
                .inner
        });
        absorb_popup_wheel(&popup.response);
        dropdown::finish_open_menu_popup(ui.ctx(), popup_id, menu.id);
        if let Some((format, pointer_clicked)) = popup.inner {
            if self.persisted.save_format != format {
                self.persisted.save_format = format;
                self.preferences.settings_dirty = true;
            }
            dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
            if pointer_clicked {
                self.dismiss_save_format_menu();
            } else {
                dropdown::consume_activation_keys(ui.ctx());
                self.office.save_format_menu_open = false;
                self.navigation.pending_focus_restore = None;
                menu.request_focus();
                self.mark_keyboard_focus_visible(ui.ctx());
            }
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
            dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
            self.dismiss_save_format_menu();
            ui.ctx().request_repaint();
        }
    }
}
