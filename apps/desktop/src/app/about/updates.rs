//! Update availability, download and installation controls.

use crate::app::App;
use crate::{
    i18n::TextKey,
    theme::{self, ThemeTokens},
    ui,
    update::{self, UpdateState},
    version::app_version,
};
use eframe::egui::{self, Vec2};

use std::sync::atomic::Ordering;

impl App {
    /// Renders available update actions.
    pub(super) fn draw_about_updates(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui.strong(self.tr(TextKey::AboutUpdates));
        ui.add_space(theme::SPACE_XS);
        match self.update_state.clone() {
            UpdateState::Idle => {
                if ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckUpdates)).clicked() {
                    self.start_update_check();
                }
            }
            UpdateState::Checking => {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(false, |ui| {
                        ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckUpdates))
                    });
                    ui.label(
                        egui::RichText::new(self.tr(TextKey::AboutChecking))
                            .color(tokens.text_muted),
                    );
                });
            }
            UpdateState::UpToDate => {
                ui.horizontal_wrapped(|ui| {
                    if ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckAgain)).clicked()
                    {
                        self.start_update_check();
                    }
                    ui.label(
                        egui::RichText::new(
                            self.tr_fmt(TextKey::AboutUpToDate, &[("version", app_version())]),
                        )
                        .color(tokens.text_muted),
                    );
                });
            }
            UpdateState::Available(release) => {
                ui.label(
                    egui::RichText::new(self.tr_fmt(
                        TextKey::AboutUpdateAvailable,
                        &[("version", &release.version)],
                    ))
                    .strong()
                    .color(tokens.accent),
                );
                if release.can_self_update()
                    && release.install_mode == update::InstallMode::MacOsPkg
                {
                    ui.label(self.tr(TextKey::AboutMacosNotice));
                }
                if let Some(notice) = &self.update_notice {
                    ui.add_space(theme::SPACE_XS);
                    ui.label(egui::RichText::new(notice).small().color(tokens.text_muted));
                }
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    if release.can_self_update() {
                        if ui::buttons::primary_button_with(ui, tokens, true, |ui| {
                            ui.add(
                                egui::Button::new(
                                    if release.install_mode == update::InstallMode::MacOsPkg {
                                        self.tr(TextKey::AboutDownloadInstaller)
                                    } else {
                                        self.tr(TextKey::AboutUpdateRestart)
                                    },
                                )
                                .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                            )
                        })
                        .clicked()
                        {
                            if self.session.is_some() || self.draft_dirty || self.is_dirty() {
                                self.update_notice = None;
                                self.update_state = UpdateState::ConfirmRestart(release.clone());
                            } else {
                                self.start_update_install(release.clone());
                            }
                        }
                    } else {
                        let button_label = if cfg!(target_os = "windows")
                            && release.download_url != release.release_url
                        {
                            self.tr_fmt(
                                TextKey::AboutDownloadVersion,
                                &[("version", &release.version)],
                            )
                        } else {
                            self.tr_fmt(TextKey::AboutOpenRelease, &[("version", &release.version)])
                        };
                        if ui::buttons::primary_button_with(ui, tokens, true, |ui| {
                            ui.add(
                                egui::Button::new(button_label)
                                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                            )
                        })
                        .clicked()
                            && update::is_trusted_release_url(&release.download_url)
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(release.download_url.clone()));
                        }
                    }
                    if (release.can_self_update() || release.download_url != release.release_url)
                        && ui::buttons::standard_button(ui, self.tr(TextKey::AboutReleaseNotes))
                            .clicked()
                        && update::is_trusted_release_url(&release.release_url)
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(release.release_url.clone()));
                    }
                    if ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckAgain)).clicked()
                    {
                        self.start_update_check();
                    }
                });
                if cfg!(target_os = "windows") && release.can_self_update() {
                    ui.add_space(theme::SPACE_XS);
                    ui.label(
                        egui::RichText::new(self.tr(TextKey::AboutCloseOffice))
                            .small()
                            .color(tokens.text_muted),
                    );
                }
            }
            UpdateState::ConfirmRestart(release) => {
                ui.label(
                    egui::RichText::new(self.tr_fmt(
                        TextKey::AboutUpdateAvailable,
                        &[("version", &release.version)],
                    ))
                    .strong()
                    .color(tokens.accent),
                );
                ui.add_space(theme::SPACE_XS);
                ui.label(
                    egui::RichText::new(self.tr(TextKey::AboutActiveSession))
                        .small()
                        .color(tokens.error_fg),
                );
                if cfg!(target_os = "windows") {
                    ui.add_space(theme::SPACE_XS);
                    ui.label(
                        egui::RichText::new(self.tr(TextKey::AboutCloseOffice))
                            .small()
                            .color(tokens.text_muted),
                    );
                }
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    if ui::buttons::primary_button_with(ui, tokens, true, |ui| {
                        ui.add(
                            egui::Button::new(self.tr(TextKey::AboutProceed))
                                .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                        )
                    })
                    .clicked()
                    {
                        self.start_update_install(release.clone());
                    }
                    if ui::buttons::standard_button(ui, self.tr(TextKey::CommonCancel)).clicked() {
                        self.update_state = UpdateState::Available(release);
                    }
                });
            }
            UpdateState::Downloading { release, progress } => {
                let status_label = match progress.total {
                    Some(total) if total > 0 => {
                        let percent =
                            ((progress.downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0);
                        self.tr_fmt(
                            TextKey::AboutDownloadingProgress,
                            &[
                                ("version", &release.version),
                                ("percent", &format!("{percent:.0}")),
                                ("downloaded", &self.format_byte_size(progress.downloaded)),
                                ("total", &self.format_byte_size(total)),
                            ],
                        )
                    }
                    _ => self.tr_fmt(
                        TextKey::AboutDownloading,
                        &[
                            ("version", &release.version),
                            ("downloaded", &self.format_byte_size(progress.downloaded)),
                        ],
                    ),
                };
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), theme::BUTTON_HEIGHT),
                    egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                    |ui| {
                        ui.label(egui::RichText::new(status_label).color(tokens.text_primary));
                        if ui::buttons::standard_button(ui, self.tr(TextKey::CommonCancel))
                            .clicked()
                        {
                            self.update_cancel.store(true, Ordering::Release);
                        }
                    },
                );
            }
            UpdateState::Verifying(release) => {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(false, |ui| {
                        ui::buttons::standard_button(ui, self.tr(TextKey::AboutVerifying))
                    });
                    ui.label(
                        egui::RichText::new(self.tr_fmt(
                            TextKey::AboutVerifyingChecksum,
                            &[("version", &release.version)],
                        ))
                        .color(tokens.text_muted),
                    );
                });
            }
            UpdateState::Installing(release) => {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(false, |ui| {
                        ui::buttons::standard_button(ui, self.tr(TextKey::AboutInstalling))
                    });
                    ui.label(
                        egui::RichText::new(
                            if release.install_mode == update::InstallMode::MacOsPkg {
                                self.tr_fmt(
                                    TextKey::AboutOpeningInstaller,
                                    &[("version", &release.version)],
                                )
                            } else {
                                self.tr_fmt(
                                    TextKey::AboutInstallingVersion,
                                    &[("version", &release.version)],
                                )
                            },
                        )
                        .color(tokens.text_muted),
                    );
                });
            }
            UpdateState::Error(err) => {
                ui.label(egui::RichText::new(err).small().color(tokens.error_fg));
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    if ui::buttons::standard_button(ui, self.tr(TextKey::CommonRetry)).clicked() {
                        self.start_update_check();
                    }
                    if ui::buttons::standard_button(ui, self.tr(TextKey::AboutOpenReleases))
                        .clicked()
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(update::GITHUB_RELEASES_PAGE_URL));
                    }
                });
            }
        }
        ui.add_space(theme::SPACE_XS);
        let is_busy = matches!(
            self.update_state,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying(_)
                | UpdateState::Installing(_)
        );
        let prerelease_label = self.tr(TextKey::AboutIncludePrerelease);
        if ui
            .add_enabled_ui(!is_busy, |ui| {
                ui::controls::accent_checkbox(
                    ui,
                    tokens,
                    &mut self.persisted.include_prerelease_updates,
                    false,
                    prerelease_label,
                )
            })
            .inner
            .changed()
        {
            self.update_check_seq = self.update_check_seq.wrapping_add(1);
            self.update_state = UpdateState::Idle;
            self.update_notice = None;
            self.settings_dirty = true;
            self.flush_settings();
        }
    }

    fn format_byte_size(&self, bytes: u64) -> String {
        const MIB: f64 = 1024.0 * 1024.0;
        self.tr_fmt(
            TextKey::AboutMegabytes,
            &[("size", &format!("{:.1}", bytes as f64 / MIB))],
        )
    }
}
