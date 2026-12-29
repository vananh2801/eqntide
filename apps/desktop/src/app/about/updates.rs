//! Update availability, download and installation controls.

use crate::app::{zone_nav::ZoneKind, App};
use crate::status::StatusMessage;
use crate::update::UpdateCheckOutcome;
use crate::{
    i18n::TextKey,
    theme::{self, ThemeTokens},
    ui,
    update::{self, UpdateState},
    version::app_version,
};
use eframe::egui::{self, Vec2};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

impl App {
    /// Renders available update actions.
    pub(super) fn draw_about_updates(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui.label(theme::section_heading_text(self.tr(TextKey::AboutUpdates)));
        ui.add_space(theme::SPACE_XS);
        match self.updates.update_state.clone() {
            UpdateState::Idle => {
                let check_resp =
                    ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckUpdates));
                self.register_zone_response(ZoneKind::AboutContent, &check_resp);
                if check_resp.clicked() {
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
                    let check_resp =
                        ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckAgain));
                    self.register_zone_response(ZoneKind::AboutContent, &check_resp);
                    if check_resp.clicked() {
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
                    theme::strong_text(self.tr_fmt(
                        TextKey::AboutUpdateAvailable,
                        &[("version", &release.version)],
                    ))
                    .color(tokens.accent),
                );
                if let Some(notice) = &self.updates.update_notice {
                    ui.add_space(theme::SPACE_XS);
                    ui.label(egui::RichText::new(notice).small().color(tokens.text_muted));
                }
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    if release.can_self_update() {
                        let update_resp = ui::buttons::primary_button(
                            ui,
                            tokens,
                            true,
                            self.tr(TextKey::AboutUpdateRestart),
                        );
                        self.register_zone_response(ZoneKind::AboutContent, &update_resp);
                        if update_resp.clicked() {
                            if self.office.session.is_some()
                                || self.source.draft_dirty
                                || self.is_dirty()
                            {
                                self.updates.update_notice = None;
                                self.updates.update_state =
                                    UpdateState::ConfirmRestart(release.clone());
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
                        let open_resp =
                            ui::buttons::primary_button(ui, tokens, true, &button_label);
                        self.register_zone_response(ZoneKind::AboutContent, &open_resp);
                        if open_resp.clicked()
                            && update::is_trusted_release_url(&release.download_url)
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(release.download_url.clone()));
                        }
                    }
                    if release.can_self_update() || release.download_url != release.release_url {
                        let notes_resp =
                            ui::buttons::standard_button(ui, self.tr(TextKey::AboutReleaseNotes));
                        self.register_zone_response(ZoneKind::AboutContent, &notes_resp);
                        if notes_resp.clicked()
                            && update::is_trusted_release_url(&release.release_url)
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(release.release_url.clone()));
                        }
                    }
                    let check_resp =
                        ui::buttons::standard_button(ui, self.tr(TextKey::AboutCheckAgain));
                    self.register_zone_response(ZoneKind::AboutContent, &check_resp);
                    if check_resp.clicked() {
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
                    theme::strong_text(self.tr_fmt(
                        TextKey::AboutUpdateAvailable,
                        &[("version", &release.version)],
                    ))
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
                    let proceed_resp = ui::buttons::primary_button(
                        ui,
                        tokens,
                        true,
                        self.tr(TextKey::AboutProceed),
                    );
                    self.register_zone_response(ZoneKind::AboutContent, &proceed_resp);
                    if proceed_resp.clicked() {
                        self.start_update_install(release.clone());
                    }
                    let cancel_resp =
                        ui::buttons::standard_button(ui, self.tr(TextKey::CommonCancel));
                    self.register_zone_response(ZoneKind::AboutContent, &cancel_resp);
                    if cancel_resp.clicked() {
                        self.updates.update_state = UpdateState::Available(release);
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
                        let cancel_resp =
                            ui::buttons::standard_button(ui, self.tr(TextKey::CommonCancel));
                        self.register_zone_response(ZoneKind::AboutContent, &cancel_resp);
                        if cancel_resp.clicked() {
                            self.updates.update_cancel.store(true, Ordering::Release);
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
                        egui::RichText::new(self.tr_fmt(
                            TextKey::AboutInstallingVersion,
                            &[("version", &release.version)],
                        ))
                        .color(tokens.text_muted),
                    );
                });
            }
            UpdateState::Error(err) => {
                ui.label(
                    egui::RichText::new(err.localized(self.persisted.language))
                        .small()
                        .color(tokens.error_fg),
                );
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    let retry_resp =
                        ui::buttons::standard_button(ui, self.tr(TextKey::CommonRetry));
                    self.register_zone_response(ZoneKind::AboutContent, &retry_resp);
                    if retry_resp.clicked() {
                        self.start_update_check();
                    }
                    let releases_resp =
                        ui::buttons::standard_button(ui, self.tr(TextKey::AboutOpenReleases));
                    self.register_zone_response(ZoneKind::AboutContent, &releases_resp);
                    if releases_resp.clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(update::GITHUB_RELEASES_PAGE_URL));
                    }
                });
            }
        }
        ui.add_space(theme::SPACE_XS);
        let is_busy = matches!(
            self.updates.update_state,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying(_)
                | UpdateState::Installing(_)
        );
        let prerelease_label = self.tr(TextKey::AboutIncludePrerelease);
        let prerelease_resp = ui
            .add_enabled_ui(!is_busy, |ui| {
                ui::controls::accent_checkbox(
                    ui,
                    tokens,
                    &mut self.persisted.include_prerelease_updates,
                    false,
                    prerelease_label,
                )
            })
            .inner;
        self.register_zone_response(ZoneKind::AboutContent, &prerelease_resp);
        if prerelease_resp.changed() {
            self.updates.update_check_seq = self.updates.update_check_seq.wrapping_add(1);
            self.updates.update_state = UpdateState::Idle;
            self.updates.update_notice = None;
            self.preferences.settings_dirty = true;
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

impl App {
    /// Applies the latest release check result.
    pub(in crate::app) fn handle_update_check(
        &mut self,
        seq: u64,
        result: Result<UpdateCheckOutcome, StatusMessage>,
    ) {
        if seq == self.updates.update_check_seq {
            self.updates.update_notice = None;
            self.updates.update_state = match result {
                Ok(UpdateCheckOutcome::UpToDate) => UpdateState::UpToDate,
                Ok(UpdateCheckOutcome::Available(release)) => UpdateState::Available(release),
                Err(err) => UpdateState::Error(err),
            };
        }
    }

    /// Updates the active download progress.
    pub(in crate::app) fn handle_update_progress(
        &mut self,
        seq: u64,
        progress: update::UpdateProgress,
    ) {
        if seq == self.updates.update_check_seq {
            if let UpdateState::Downloading { release, .. } = &self.updates.update_state {
                self.updates.update_state = UpdateState::Downloading {
                    release: release.clone(),
                    progress,
                };
            }
        }
    }

    /// Marks the current downloaded package as verifying.
    pub(in crate::app) fn handle_update_verifying(&mut self, seq: u64) {
        if seq == self.updates.update_check_seq {
            if let UpdateState::Downloading { release, .. } = &self.updates.update_state {
                self.updates.update_state = UpdateState::Verifying(release.clone());
            }
        }
    }

    /// Marks the verified package as installing.
    pub(in crate::app) fn handle_update_installing(&mut self, seq: u64) {
        if seq == self.updates.update_check_seq {
            let active_release = match &self.updates.update_state {
                UpdateState::Downloading { release, .. } | UpdateState::Verifying(release) => {
                    Some(release.clone())
                }
                _ => None,
            };
            if let Some(release) = active_release {
                self.updates.update_state = UpdateState::Installing(release);
            }
        }
    }

    /// Completes the active installation and handles restart.
    pub(in crate::app) fn handle_update_finished(
        &mut self,
        seq: u64,
        result: Result<update::UpdateInstallOutcome, StatusMessage>,
        ctx: &egui::Context,
    ) {
        if seq == self.updates.update_check_seq {
            let active_release = match &self.updates.update_state {
                UpdateState::Downloading { release, .. }
                | UpdateState::Verifying(release)
                | UpdateState::Installing(release) => Some(release.clone()),
                _ => None,
            };
            match result {
                Ok(update::UpdateInstallOutcome::Cancelled) => {
                    self.updates.update_notice = Some(self.tr(TextKey::UpdateCancelled).into());
                    if let Some(release) = active_release {
                        self.updates.update_state = UpdateState::Available(release);
                    } else {
                        self.updates.update_state = UpdateState::Idle;
                    }
                }
                Ok(update::UpdateInstallOutcome::ReadyToRestart(maybe_exe)) => {
                    self.perform_update_restart(ctx, maybe_exe);
                }
                Err(err) => {
                    self.updates.update_notice = None;
                    self.updates.update_state = UpdateState::Error(err);
                }
            }
        }
    }

    /// Starts a manual GitHub Release check off-thread unless one is already in flight.
    pub(in crate::app) fn start_update_check(&mut self) {
        if matches!(
            self.updates.update_state,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying(_)
                | UpdateState::Installing(_)
        ) {
            return;
        }
        self.updates.update_check_seq = self.updates.update_check_seq.wrapping_add(1);
        self.updates.update_notice = None;
        self.updates.update_state = UpdateState::Checking;
        update::spawn_update_check(
            self.tx.clone(),
            self.updates.update_check_seq,
            self.persisted.include_prerelease_updates,
        );
    }

    /// Starts downloading, verifying, and installing `release` on a background thread.
    pub(super) fn start_update_install(&mut self, release: update::UpdateRelease) {
        if matches!(
            self.updates.update_state,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Verifying(_)
                | UpdateState::Installing(_)
        ) {
            return;
        }
        self.updates.update_check_seq = self.updates.update_check_seq.wrapping_add(1);
        self.updates.update_notice = None;
        self.updates.update_cancel = std::sync::Arc::new(AtomicBool::new(false));
        self.updates.update_state = UpdateState::Downloading {
            release: release.clone(),
            progress: update::UpdateProgress {
                downloaded: 0,
                total: None,
            },
        };
        update::spawn_update_download_and_install(
            self.tx.clone(),
            self.updates.update_check_seq,
            release,
            self.updates.update_cancel.clone(),
        );
    }

    /// Drops the single-instance lock, spawns `maybe_exe` on Linux, and exits cleanly.
    pub(in crate::app) fn perform_update_restart(
        &mut self,
        ctx: &egui::Context,
        maybe_exe: Option<PathBuf>,
    ) {
        self.flush_settings();
        self.office.bridge.take();
        self._instance.take();
        if let Some(exe_path) = maybe_exe {
            if let Err(err) = std::process::Command::new(&exe_path).spawn() {
                self.updates.update_state = UpdateState::Error(StatusMessage::with_detail(
                    TextKey::UpdateRestartFailed,
                    "err",
                    err,
                ));
                return;
            }
        }
        self.office.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
