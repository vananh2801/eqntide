//! Theme and language choices with immediate window updates.

use crate::{
    app::{zone_nav::ZoneKind, App},
    i18n::TextKey,
    theme::{self, ThemeTokens},
    ui,
};
use eframe::egui;

impl App {
    /// Draws theme and language cards.
    pub(super) fn draw_appearance_cards(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui::cards::full_width_card(ui, tokens, |ui| {
            ui.label(theme::section_heading_text(
                self.tr(TextKey::SettingsAppearanceTitle),
            ));
            ui.add_space(theme::SPACE_XS);
            let is_dark = ui.visuals().dark_mode;
            ui.horizontal(|ui| {
                for (choice, label, tooltip) in [
                    (
                        egui::Theme::Light,
                        self.tr(TextKey::SettingsAppearanceLight),
                        self.tr(TextKey::SettingsAppearanceLightTooltip),
                    ),
                    (
                        egui::Theme::Dark,
                        self.tr(TextKey::SettingsAppearanceDark),
                        self.tr(TextKey::SettingsAppearanceDarkTooltip),
                    ),
                ] {
                    let selected = (choice == egui::Theme::Dark) == is_dark;
                    let (response, changed) =
                        ui::controls::choice_button(ui, tokens, selected, label, tooltip);
                    self.register_zone_response(ZoneKind::SettingsContent, &response);
                    if changed {
                        self.apply_theme(ui.ctx(), choice);
                    }
                }
            });
        });
        ui.add_space(theme::SPACE_MD);
        ui::cards::full_width_card(ui, tokens, |ui| {
            ui.label(theme::section_heading_text(
                self.tr(TextKey::SettingsLanguageTitle),
            ));
            ui.add_space(theme::SPACE_XS);
            ui.horizontal_wrapped(|ui| {
                for &lang in crate::i18n::Language::ALL {
                    let selected = self.persisted.language == lang;
                    let (response, changed) = ui::controls::choice_button(
                        ui,
                        tokens,
                        selected,
                        lang.native_name(),
                        &self.tr_fmt(
                            TextKey::SettingsLanguageOptionTooltip,
                            &[("language", lang.native_name())],
                        ),
                    );
                    self.register_zone_response(ZoneKind::SettingsContent, &response);
                    if changed {
                        self.apply_language(ui.ctx(), lang);
                    }
                }
            });
        });
    }
}
