//! Error report location and issue reporting actions.

use crate::app::{zone_nav::ZoneKind, App};
use crate::{
    i18n::TextKey,
    runtime,
    theme::{self, ThemeTokens},
    ui, update,
    version::app_version,
    Event,
};
use eframe::egui::{self, Vec2};
use std::path::PathBuf;

impl App {
    /// Renders error report directory controls.
    pub(super) fn draw_about_error_reports(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        let has_custom = self.persisted.error_report_dir.is_some();
        let active_dir = self.persisted.resolved_error_report_dir();
        let path_text = match &active_dir {
            Some(dir_path) if has_custom => dir_path.display().to_string(),
            Some(dir_path) => self.tr_fmt(
                TextKey::AboutDefaultDirectory,
                &[("path", &dir_path.display().to_string())],
            ),
            None => self.tr(TextKey::AboutUnavailableDirectory).to_owned(),
        };
        ui.add(egui::Label::new(egui::RichText::new(path_text).color(tokens.text_muted)).wrap());
        ui.add_space(theme::SPACE_XS);
        ui.horizontal_wrapped(|ui| {
            let open_resp = ui.add_enabled(
                active_dir.is_some(),
                egui::Button::new(self.tr(TextKey::CommonOpenFolder))
                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
            );
            ui::focus::paint_response_focus_ring(
                ui,
                &open_resp,
                theme::CONTROL_CORNER_RADIUS,
                tokens,
                false,
            );
            self.register_zone_response(ZoneKind::AboutContent, &open_resp);
            if open_resp.clicked() {
                if let Some(dir_path) = active_dir.as_deref() {
                    if let Err(err) = std::fs::create_dir_all(dir_path)
                        .map_err(|err| err.to_string())
                        .and_then(|()| runtime::open_folder(dir_path))
                    {
                        self.status = crate::status::StatusMessage::with_detail(
                            TextKey::AboutOpenDirectoryError,
                            "err",
                            err,
                        );
                    }
                }
            }
            let button_label = self.tr(TextKey::AboutChooseFolder);
            let choose_resp = ui::buttons::icon_standard_button(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                "folder-open",
                button_label,
            );
            self.register_zone_response(ZoneKind::AboutContent, &choose_resp);
            if choose_resp.clicked() {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        let _ = tx.send(Event::ErrorReportDir(folder));
                    }
                });
            }
            let reset_resp = ui.add_enabled(
                has_custom,
                egui::Button::new(self.tr(TextKey::AboutResetDefault))
                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
            );
            ui::focus::paint_response_focus_ring(
                ui,
                &reset_resp,
                theme::CONTROL_CORNER_RADIUS,
                tokens,
                false,
            );
            self.register_zone_response(ZoneKind::AboutContent, &reset_resp);
            if reset_resp.clicked() {
                self.persisted.error_report_dir = None;
                self.preferences.settings_dirty = true;
                self.sync_error_report_dir();
                self.flush_settings();
            }
        });
    }

    /// Opens the localized issue form.
    pub(super) fn draw_about_support(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        let button_label = self.tr(TextKey::AboutReportIssue);
        let issue_resp = ui::buttons::icon_standard_button(
            ui,
            &mut self.palette.ui_icons,
            tokens,
            "brand-github",
            button_label,
        );
        self.register_zone_response(ZoneKind::AboutContent, &issue_resp);
        if issue_resp.clicked() {
            let issue_url = update::build_github_issue_url(
                app_version(),
                std::env::consts::OS,
                std::env::consts::ARCH,
            );
            if update::is_trusted_release_url(&issue_url) {
                ui.ctx().open_url(egui::OpenUrl::new_tab(issue_url));
            }
        }
    }
}

impl App {
    /// Updates the destination for diagnostic reports.
    pub(in crate::app) fn handle_error_report_dir(&mut self, path: PathBuf) {
        self.persisted.error_report_dir = path
            .to_str()
            .and_then(crate::settings::sanitize_error_report_dir);
        self.preferences.settings_dirty = true;
        self.sync_error_report_dir();
        self.flush_settings();
    }
}
