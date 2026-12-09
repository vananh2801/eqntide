//! About cards for application information, manual updates, and issue reporting with report-folder controls.

use super::App;
use crate::{
    runtime,
    theme::{self, ThemeTokens},
    ui::{self, icons::UI_ICON_SIZE},
    update::{self, UpdateState},
    version::app_version,
    Event,
};
use eframe::egui::{self, Vec2};

const ABOUT_LOGO_SIZE: f32 = 80.0;

impl App {
    /// Renders full-width application information, updates, and support cards in one scroll area.
    pub(super) fn draw_about_tab(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        self.draw_back_to_editor_button(ui);
        let logo_size =
            ui::svg::physical_size(Vec2::splat(ABOUT_LOGO_SIZE), ui.ctx().pixels_per_point());
        if self
            .logo_texture
            .as_ref()
            .is_none_or(|texture| texture.size() != logo_size)
        {
            let image = ui::svg::rasterize(
                include_bytes!("../../../../assets/brand/logo.svg"),
                logo_size,
            );
            self.logo_texture = Some(ui.ctx().load_texture(
                "eqntide-logo",
                image,
                egui::TextureOptions::LINEAR,
            ));
        }
        let logo_id = self
            .logo_texture
            .as_ref()
            .expect("logo texture is initialized")
            .id();
        ui::scroll::show_styled_scroll_area(
            ui,
            tokens,
            egui::ScrollArea::vertical()
                .id_salt("about-scroll")
                .auto_shrink([false, false]),
            |ui| {
                ui::widgets::full_width_card(ui, tokens, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(ui::svg::SvgImage::new(
                            egui::Image::new((logo_id, Vec2::splat(ABOUT_LOGO_SIZE)))
                                .corner_radius(theme::SURFACE_CORNER_RADIUS),
                            Vec2::splat(ABOUT_LOGO_SIZE),
                            logo_size,
                        ));
                        ui.add_space(theme::SPACE_LG);
                        let title = format!("EqnTide {}", app_version());
                        let desc = env!("CARGO_PKG_DESCRIPTION");
                        let desc = desc.strip_prefix("EqnTide: ").unwrap_or(desc);
                        let avail_w = ui.available_width().max(1.0);
                        let heading_font = egui::TextStyle::Heading.resolve(ui.style());
                        let body_font = egui::TextStyle::Body.resolve(ui.style());
                        let title_h = ui.fonts_mut(|fonts| {
                            fonts
                                .layout(title.clone(), heading_font, tokens.text_primary, avail_w)
                                .size()
                                .y
                        });
                        let desc_h = ui.fonts_mut(|fonts| {
                            fonts
                                .layout(desc.to_owned(), body_font, tokens.text_primary, avail_w)
                                .size()
                                .y
                        });
                        let metadata_height = ui.spacing().interact_size.y.max(UI_ICON_SIZE);
                        let content_h =
                            title_h + desc_h + metadata_height + 2.0 * ui.spacing().item_spacing.y;
                        let top_pad = ((ABOUT_LOGO_SIZE - content_h) * 0.5).max(0.0);
                        ui.vertical(|ui| {
                            ui.add_space(top_pad);
                            ui.heading(title);
                            ui.label(desc);
                            self.draw_about_metadata(ui, tokens);
                        });
                    });
                });
                ui.add_space(theme::SPACE_MD);
                ui::widgets::full_width_card(ui, tokens, |ui| {
                    self.draw_about_updates(ui, tokens);
                });
                ui.add_space(theme::SPACE_MD);
                ui::widgets::full_width_card(ui, tokens, |ui| {
                    ui.strong("Support & error reports");
                    ui.add_space(theme::SPACE_XS);
                    self.draw_about_error_reports(ui, tokens);
                    ui.add_space(theme::SPACE_MD);
                    self.draw_about_support(ui, tokens);
                });
            },
        );
    }

    fn draw_about_metadata(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_LG;
            for (icon, caption, url) in [
                ("user", env!("CARGO_PKG_AUTHORS").to_owned(), None),
                (
                    "license",
                    format!("{} License", env!("CARGO_PKG_LICENSE")),
                    None,
                ),
                (
                    "brand-github",
                    "GitHub".to_owned(),
                    Some(env!("CARGO_PKG_REPOSITORY")),
                ),
            ] {
                let font = egui::TextStyle::Body.resolve(ui.style());
                let text_width = ui.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(caption.clone(), font, tokens.text_primary)
                        .size()
                        .x
                });
                let width = text_width + UI_ICON_SIZE + theme::SPACE_XS;
                ui.allocate_ui_with_layout(
                    Vec2::new(width, UI_ICON_SIZE),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
                        ui.add(self.ui_icons.image(
                            ui.ctx(),
                            icon,
                            UI_ICON_SIZE,
                            tokens.text_muted,
                        ));
                        if let Some(url) = url {
                            ui.hyperlink_to(caption, url);
                        } else {
                            ui.label(caption);
                        }
                    },
                );
            }
        });
    }

    fn draw_about_updates(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui.strong("Updates");
        ui.add_space(theme::SPACE_XS);
        match self.update_state.clone() {
            UpdateState::Idle => {
                if ui::widgets::standard_button(ui, "Check for updates").clicked() {
                    self.start_update_check();
                }
            }
            UpdateState::Checking => {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(false, |ui| {
                        ui::widgets::standard_button(ui, "Check for updates")
                    });
                    ui.label(egui::RichText::new("Checking for updates…").color(tokens.text_muted));
                });
            }
            UpdateState::UpToDate => {
                ui.horizontal_wrapped(|ui| {
                    if ui::widgets::standard_button(ui, "Check again").clicked() {
                        self.start_update_check();
                    }
                    ui.label(
                        egui::RichText::new(format!("EqnTide {} is up to date.", app_version()))
                            .color(tokens.text_muted),
                    );
                });
            }
            UpdateState::Available(release) => {
                ui.label(
                    egui::RichText::new(format!("Update available: v{}", release.version))
                        .strong()
                        .color(tokens.accent),
                );
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    let button_label = if cfg!(target_os = "windows")
                        && release.download_url != release.release_url
                    {
                        format!("Download v{}", release.version)
                    } else {
                        format!("Open release v{}", release.version)
                    };
                    if ui::widgets::primary_button_with(ui, tokens, true, |ui| {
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
                    if release.download_url != release.release_url
                        && ui::widgets::standard_button(ui, "Release notes").clicked()
                        && update::is_trusted_release_url(&release.release_url)
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(release.release_url.clone()));
                    }
                    if ui::widgets::standard_button(ui, "Check again").clicked() {
                        self.start_update_check();
                    }
                });
            }
            UpdateState::Error(err) => {
                ui.label(egui::RichText::new(err).small().color(tokens.error_fg));
                ui.add_space(theme::SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    if ui::widgets::standard_button(ui, "Retry").clicked() {
                        self.start_update_check();
                    }
                    if ui::widgets::standard_button(ui, "Open Releases").clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(update::GITHUB_RELEASES_PAGE_URL));
                    }
                });
            }
        }
    }

    fn draw_about_error_reports(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        let has_custom = self.persisted.error_report_dir.is_some();
        let active_dir = self.persisted.resolved_error_report_dir();
        let path_text = match &active_dir {
            Some(dir_path) if has_custom => dir_path.display().to_string(),
            Some(dir_path) => format!("{} (default)", dir_path.display()),
            None => "Unavailable (default)".to_owned(),
        };
        ui.add(egui::Label::new(egui::RichText::new(path_text).color(tokens.text_muted)).wrap());
        ui.add_space(theme::SPACE_XS);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    active_dir.is_some(),
                    egui::Button::new("Open folder").min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                )
                .clicked()
            {
                if let Some(dir_path) = active_dir.as_deref() {
                    if let Err(err) = std::fs::create_dir_all(dir_path)
                        .map_err(|err| err.to_string())
                        .and_then(|()| runtime::open_folder(dir_path))
                    {
                        self.status = format!("Could not open error reports folder: {err}");
                    }
                }
            }
            if ui::widgets::icon_standard_button(
                ui,
                &mut self.ui_icons,
                tokens,
                "folder-open",
                "Choose folder…",
            )
            .clicked()
            {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        let _ = tx.send(Event::ErrorReportDir(folder));
                    }
                });
            }
            if ui
                .add_enabled(
                    has_custom,
                    egui::Button::new("Reset default")
                        .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                )
                .clicked()
            {
                self.persisted.error_report_dir = None;
                self.settings_dirty = true;
                self.sync_error_report_dir();
                self.flush_settings();
            }
        });
    }

    fn draw_about_support(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        if ui::widgets::icon_standard_button(
            ui,
            &mut self.ui_icons,
            tokens,
            "brand-github",
            "Report an Issue on GitHub",
        )
        .clicked()
        {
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
