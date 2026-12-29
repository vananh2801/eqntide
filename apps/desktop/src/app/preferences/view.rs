//! Settings tab composition and editor choices.

use crate::app::{zone_nav::ZoneKind, App};
use crate::settings::{IconStyle, StartupFocus};
use crate::{i18n::TextKey, theme, ui};
use eframe::egui;

impl App {
    /// Renders the Settings tab covering appearance, app background, startup focus, and shortcuts.
    pub(in crate::app) fn draw_settings_tab(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let back_resp = self.draw_back_to_editor_button(ui);
        self.register_zone_rect(ZoneKind::SettingsContent, back_resp.rect);
        self.register_zone_response(ZoneKind::SettingsContent, &back_resp);
        let scroll_output = ui::scroll::show_styled_scroll_area(
            ui,
            tokens,
            egui::ScrollArea::vertical()
                .id_salt("settings-scroll")
                .auto_shrink([false, false]),
            |ui| {
                self.draw_appearance_cards(ui, tokens);
                ui.add_space(theme::SPACE_MD);
                let (icon_resps, icon_changed) = ui::cards::draw_binary_choice_card(
                    ui,
                    tokens,
                    self.tr(TextKey::SettingsIconStyleTitle),
                    [
                        (
                            IconStyle::Math,
                            self.tr(TextKey::SettingsIconStyleMath),
                            self.tr(TextKey::SettingsIconStyleMathTooltip),
                        ),
                        (
                            IconStyle::Outline,
                            self.tr(TextKey::SettingsIconStyleOutline),
                            self.tr(TextKey::SettingsIconStyleOutlineTooltip),
                        ),
                    ],
                    &mut self.persisted.icon_style,
                );
                for response in &icon_resps {
                    self.register_zone_response(ZoneKind::SettingsContent, response);
                }
                if icon_changed {
                    self.apply_icon_style();
                }
                ui.add_space(theme::SPACE_MD);
                self.draw_app_background_card(ui, tokens);
                let tokens = self.theme_tokens(ui);
                ui.add_space(theme::SPACE_MD);
                let (notation_resps, notation_changed) = ui::cards::draw_binary_choice_card(
                    ui,
                    tokens,
                    self.tr(TextKey::SettingsSymbolNotationTitle),
                    [
                        (
                            eqntide::SymbolNotation::Textbook,
                            self.tr(TextKey::SettingsSymbolNotationTextbook),
                            self.tr(TextKey::SettingsSymbolNotationTextbookTooltip),
                        ),
                        (
                            eqntide::SymbolNotation::Ams,
                            self.tr(TextKey::SettingsSymbolNotationAms),
                            self.tr(TextKey::SettingsSymbolNotationAmsTooltip),
                        ),
                    ],
                    &mut self.persisted.symbol_notation,
                );
                for response in &notation_resps {
                    self.register_zone_response(ZoneKind::SettingsContent, response);
                }
                if notation_changed {
                    self.apply_symbol_notation();
                }
                ui.add_space(theme::SPACE_MD);
                let (focus_resps, focus_changed) = ui::cards::draw_binary_choice_card(
                    ui,
                    tokens,
                    self.tr(TextKey::SettingsStartupFocusTitle),
                    [
                        (
                            StartupFocus::Canvas,
                            self.tr(TextKey::SettingsStartupFocusCanvas),
                            self.tr(TextKey::SettingsStartupFocusCanvasTooltip),
                        ),
                        (
                            StartupFocus::Latex,
                            self.tr(TextKey::SettingsStartupFocusLatex),
                            self.tr(TextKey::SettingsStartupFocusLatexTooltip),
                        ),
                    ],
                    &mut self.persisted.startup_focus,
                );
                for response in &focus_resps {
                    self.register_zone_response(ZoneKind::SettingsContent, response);
                }
                if focus_changed {
                    self.preferences.settings_dirty = true;
                }
                ui.add_space(theme::SPACE_MD);
                let (underline_resps, underline_changed) = ui::cards::draw_binary_choice_card(
                    ui,
                    tokens,
                    self.tr(TextKey::SettingsUnderlineTitle),
                    [
                        (
                            false,
                            self.tr(TextKey::SettingsUnderlineOff),
                            self.tr(TextKey::SettingsUnderlineOffTooltip),
                        ),
                        (
                            true,
                            self.tr(TextKey::SettingsUnderlineOn),
                            self.tr(TextKey::SettingsUnderlineOnTooltip),
                        ),
                    ],
                    &mut self.persisted.caret_underline,
                );
                for response in &underline_resps {
                    self.register_zone_response(ZoneKind::SettingsContent, response);
                }
                if underline_changed {
                    self.preferences.settings_dirty = true;
                }
                ui.add_space(theme::SPACE_MD);
                self.draw_keyboard_shortcuts_card(ui, tokens);
            },
        );
        self.register_zone_rect(ZoneKind::SettingsContent, scroll_output.inner_rect);
    }
}
