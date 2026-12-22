//! Settings tab composition and editor choices.

use crate::settings::{IconStyle, StartupFocus};
use crate::{app::App, i18n::TextKey, theme, ui};
use eframe::egui;

impl App {
    /// Renders the Settings tab covering appearance, app background, startup focus, and shortcuts.
    pub(in crate::app) fn draw_settings_tab(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        self.draw_back_to_editor_button(ui);
        ui::scroll::show_styled_scroll_area(
            ui,
            tokens,
            egui::ScrollArea::vertical()
                .id_salt("settings-scroll")
                .auto_shrink([false, false]),
            |ui| {
                self.draw_appearance_cards(ui, tokens);
                ui.add_space(theme::SPACE_MD);
                if ui::cards::draw_binary_choice_card(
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
                    &mut self.icon_style,
                ) {
                    self.apply_icon_style();
                }
                ui.add_space(theme::SPACE_MD);
                self.draw_app_background_card(ui, tokens);
                let tokens = self.theme_tokens(ui);
                ui.add_space(theme::SPACE_MD);
                if ui::cards::draw_binary_choice_card(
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
                    &mut self.symbol_notation,
                ) {
                    self.apply_symbol_notation();
                }
                ui.add_space(theme::SPACE_MD);
                if ui::cards::draw_binary_choice_card(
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
                    &mut self.startup_focus,
                ) {
                    self.persisted.startup_focus = self.startup_focus;
                    self.settings_dirty = true;
                }
                ui.add_space(theme::SPACE_MD);
                if ui::cards::draw_binary_choice_card(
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
                    &mut self.caret_underline,
                ) {
                    self.persisted.caret_underline = self.caret_underline;
                    self.settings_dirty = true;
                }
                ui.add_space(theme::SPACE_MD);
                self.draw_keyboard_shortcuts_card(ui, tokens);
            },
        );
    }
}
