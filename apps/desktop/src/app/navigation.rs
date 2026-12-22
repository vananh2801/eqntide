//! Shared secondary-view Back navigation.

use super::App;
use eframe::egui;

impl App {
    /// Returns to the editor and restores the configured startup focus.
    pub(super) fn return_to_editor(&mut self) {
        self.tab = 0;
        self.active_editor_focus = self.startup_focus;
        self.pending_focus_restore = Some(self.startup_focus);
    }

    /// Renders the Back button returning from Batch, Settings, or About tabs to the Editor.
    pub(super) fn draw_back_to_editor_button(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let back_label = self.tr(crate::i18n::TextKey::CommonBack);
        if crate::ui::buttons::back_button(ui, &mut self.ui_icons, tokens, back_label).clicked() {
            self.return_to_editor();
        }
    }
}
