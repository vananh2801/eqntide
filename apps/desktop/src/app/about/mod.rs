//! About cards for application information, manual updates, and issue reporting with report-folder controls.

mod diagnostics;
mod updates;

use crate::app::{zone_nav::ZoneKind, App};
use crate::{
    i18n::TextKey,
    theme::{self, ThemeTokens},
    ui::{self, icons::UI_ICON_SIZE},
    version::app_version,
};
use eframe::egui::{self, Vec2};

const LICENSE_TEXT: &str = concat!(
    include_str!("../../../../../NOTICE"),
    "\n",
    include_str!("../../../../../LICENSE"),
    "\n",
    include_str!("../../../../../LICENSE-MIT"),
);
const ABOUT_LOGO_SIZE: f32 = 80.0;

impl App {
    /// Renders full-width application information, updates, and support cards in one scroll area.
    pub(super) fn draw_about_tab(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        self.draw_tab_back_header(ui, ZoneKind::AboutContent);
        let logo_size =
            ui::svg::physical_size(Vec2::splat(ABOUT_LOGO_SIZE), ui.ctx().pixels_per_point());
        if self
            .updates
            .logo_texture
            .as_ref()
            .is_none_or(|texture| texture.size() != logo_size)
        {
            let image = ui::svg::rasterize(
                include_bytes!("../../../../../assets/brand/logo.svg"),
                logo_size,
            );
            self.updates.logo_texture = Some(ui.ctx().load_texture(
                "eqntide-logo",
                image,
                egui::TextureOptions::LINEAR,
            ));
        }
        let logo_id = self
            .updates
            .logo_texture
            .as_ref()
            .expect("logo texture is initialized")
            .id();
        let scroll_output = ui::scroll::show_styled_scroll_area(
            ui,
            tokens,
            egui::ScrollArea::vertical()
                .id_salt("about-scroll")
                .auto_shrink([false, false]),
            |ui| {
                ui::cards::full_width_card(ui, tokens, |ui| {
                    let license_id = ui.make_persistent_id("about-license");
                    ui.horizontal(|ui| {
                        ui.add(ui::svg::SvgImage::new(
                            egui::Image::new((logo_id, Vec2::splat(ABOUT_LOGO_SIZE)))
                                .corner_radius(theme::SURFACE_CORNER_RADIUS),
                            Vec2::splat(ABOUT_LOGO_SIZE),
                            logo_size,
                        ));
                        ui.add_space(theme::SPACE_LG);
                        let title = self.tr_fmt(TextKey::AboutTitle, &[("version", app_version())]);
                        let desc = self.tr(TextKey::AboutDescription);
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
                            self.draw_about_metadata(ui, tokens, license_id);
                        });
                    });
                    if ui.data(|data| data.get_temp::<bool>(license_id).unwrap_or_default()) {
                        ui.separator();
                        ui.label(LICENSE_TEXT);
                    }
                });
                ui.add_space(theme::SPACE_MD);
                ui::cards::full_width_card(ui, tokens, |ui| {
                    self.draw_about_updates(ui, tokens);
                });
                ui.add_space(theme::SPACE_MD);
                ui::cards::full_width_card(ui, tokens, |ui| {
                    ui.label(theme::section_heading_text(self.tr(TextKey::AboutSupport)));
                    ui.add_space(theme::SPACE_XS);
                    self.draw_about_error_reports(ui, tokens);
                    ui.add_space(theme::SPACE_MD);
                    self.draw_about_support(ui, tokens);
                });
            },
        );
        self.register_zone_rect(ZoneKind::AboutContent, scroll_output.inner_rect);
    }

    fn draw_about_metadata(
        &mut self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
        license_id: egui::Id,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_LG;
            for (icon, caption, url) in [
                ("user", env!("CARGO_PKG_AUTHORS").to_owned(), None),
                (
                    "license",
                    self.tr_fmt(
                        TextKey::AboutLicense,
                        &[("license", env!("CARGO_PKG_LICENSE"))],
                    ),
                    None,
                ),
                (
                    "brand-github",
                    self.tr(TextKey::AboutGithub).to_owned(),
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
                        ui.add(self.palette.ui_icons.image(
                            ui.ctx(),
                            icon,
                            UI_ICON_SIZE,
                            tokens.text_muted,
                        ));
                        if icon == "user" {
                            ui.label(caption);
                        } else {
                            let link_resp = if let Some(url) = url {
                                ui.hyperlink_to(caption, url)
                            } else {
                                let response = ui.link(caption);
                                if response.clicked() {
                                    ui.data_mut(|data| {
                                        let open = data.get_temp_mut_or_default::<bool>(license_id);
                                        *open = !*open;
                                    });
                                }
                                response
                            };
                            ui::focus::paint_response_focus_ring(
                                ui,
                                &link_resp,
                                theme::COMPACT_CORNER_RADIUS,
                                tokens,
                                false,
                            );
                            self.register_zone_response(ZoneKind::AboutContent, &link_resp);
                        }
                    },
                );
            }
        });
    }
}
