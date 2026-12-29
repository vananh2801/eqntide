//! Background image selection and opacity controls.

use crate::{
    app::{zone_nav::ZoneKind, App},
    i18n::TextKey,
    theme::{self, ThemeTokens},
    ui,
};
use crate::{
    perf::tooltip::attach_tooltip,
    settings::{self, BackgroundMode},
};
use eframe::egui;
use eframe::egui::{Color32, Vec2};

/// Width of the opacity drag control.
const OPACITY_CONTROL_WIDTH: f32 = 220.0;

impl App {
    /// Shows background controls and preview.
    pub(super) fn draw_app_background_card(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui::cards::full_width_card(ui, tokens, |ui| {
            let is_dark = ui.visuals().dark_mode;
            ui.label(theme::section_heading_text(
                self.tr(TextKey::SettingsBackgroundTitle),
            ));
            ui.add_space(theme::SPACE_XS);
            ui.horizontal(|ui| {
                for (choice, label, tooltip) in [
                    (
                        BackgroundMode::Solid,
                        self.tr(TextKey::SettingsBackgroundSolid),
                        self.tr(TextKey::SettingsBackgroundSolidTooltip),
                    ),
                    (
                        BackgroundMode::Image,
                        self.tr(TextKey::SettingsBackgroundImage),
                        self.tr(TextKey::SettingsBackgroundImageTooltip),
                    ),
                ] {
                    let selected = self.persisted.background_mode == choice;
                    let (response, changed) =
                        ui::controls::choice_button(ui, tokens, selected, label, tooltip);
                    self.register_zone_response(ZoneKind::SettingsContent, &response);
                    if changed {
                        match choice {
                            BackgroundMode::Solid => {
                                self.persisted.background_mode = BackgroundMode::Solid;
                                self.preferences.settings_dirty = true;
                                self.sync_accent_style(ui.ctx());
                            }
                            BackgroundMode::Image => {
                                if self.persisted.background_image.is_some() {
                                    self.persisted.background_mode = BackgroundMode::Image;
                                    self.preferences.settings_dirty = true;
                                    if self.background.background_texture.is_none() {
                                        self.background.background_load_pending = true;
                                    }
                                    self.sync_accent_style(ui.ctx());
                                } else if !self.background.background_importing {
                                    self.spawn_background_picker();
                                }
                            }
                        }
                    }
                }
            });
            if let Some(err) = &self.background.background_error {
                ui.add_space(theme::SPACE_XS);
                ui.label(
                    egui::RichText::new(err.localized(self.persisted.language))
                        .small()
                        .color(tokens.error_fg),
                );
            }
            if self.persisted.background_mode == BackgroundMode::Image {
                ui.add_space(theme::SPACE_XS);
                let has_bg_setting = self.persisted.background_image.is_some()
                    || self.background.background_texture.is_some();
                let thumb_size = Vec2::new(72.0, 48.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_size_before_wrap().x, thumb_size.y),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        self.draw_background_thumbnail(ui, tokens, is_dark, thumb_size);
                        let choose_image_label = self.tr(TextKey::SettingsBackgroundChooseImage);
                        let choose_resp = ui
                            .add_enabled_ui(!self.background.background_importing, |ui| {
                                attach_tooltip(
                                    ui::buttons::icon_standard_button(
                                        ui,
                                        &mut self.palette.ui_icons,
                                        tokens,
                                        "folder-open",
                                        choose_image_label,
                                    ),
                                    self.tr(TextKey::SettingsBackgroundChooseImageTooltip),
                                )
                            })
                            .inner;
                        self.register_zone_response(ZoneKind::SettingsContent, &choose_resp);
                        if choose_resp.clicked() {
                            self.spawn_background_picker();
                        }
                        let clear_resp = attach_tooltip(
                            ui.add_enabled(
                                has_bg_setting || self.background.background_importing,
                                egui::Button::new(self.tr(TextKey::SettingsBackgroundClear))
                                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                            ),
                            self.tr(TextKey::SettingsBackgroundClearTooltip),
                        );
                        ui::focus::paint_response_focus_ring(
                            ui,
                            &clear_resp,
                            theme::CONTROL_CORNER_RADIUS,
                            tokens,
                            false,
                        );
                        self.register_zone_response(ZoneKind::SettingsContent, &clear_resp);
                        if clear_resp.clicked() {
                            self.clear_background_image();
                            self.sync_accent_style(ui.ctx());
                        }
                    },
                );
                let has_active_image_bg = self.is_image_background_active();
                let tokens = self.theme_tokens(ui);
                if self.background.background_error.is_none()
                    && self.persisted.background_image.is_some()
                    && self.background.background_texture.is_none()
                    && !self.background.background_importing
                {
                    ui.add_space(theme::SPACE_XS);
                    ui.label(
                        egui::RichText::new(self.tr(TextKey::SettingsBackgroundMissing))
                            .small()
                            .color(tokens.error_fg),
                    );
                }
                ui.add_space(theme::SPACE_XS);
                let accent_resp = ui
                    .add_enabled_ui(has_active_image_bg, |ui| {
                        let accent_label = self.tr(TextKey::SettingsBackgroundMatchAccent);
                        let accent_checkbox = ui::controls::accent_checkbox(
                            ui,
                            tokens,
                            &mut self.persisted.background_accent_enabled,
                            false,
                            accent_label,
                        );
                        attach_tooltip(
                            accent_checkbox,
                            self.tr(TextKey::SettingsBackgroundMatchAccentTooltip),
                        )
                    })
                    .inner;
                self.register_zone_response(ZoneKind::SettingsContent, &accent_resp);
                if accent_resp.changed() {
                    self.preferences.settings_dirty = true;
                    self.sync_accent_style(ui.ctx());
                }
                let tokens = self.theme_tokens(ui);
                let overlay_label = self.tr(TextKey::SettingsBackgroundOverlayOpacity);
                let canvas_label = self.tr(TextKey::SettingsBackgroundCanvasOpacity);
                let opacity_label_width =
                    measure_opacity_label_width(ui, [overlay_label, canvas_label]);
                ui.add_space(theme::SPACE_XS);
                let overlay_ctrl = draw_opacity_slider_row(
                    ui,
                    tokens,
                    has_active_image_bg,
                    opacity_label_width,
                    overlay_label,
                    self.tr(TextKey::SettingsBackgroundOverlayOpacityTooltip),
                    &mut self.persisted.background_opacity,
                    settings::BACKGROUND_OPACITY_RANGE,
                );
                self.register_zone_control(
                    ZoneKind::SettingsContent,
                    overlay_ctrl.focus_id,
                    overlay_ctrl.response.enabled(),
                );
                if self.take_zone_scroll_target(overlay_ctrl.focus_id) {
                    overlay_ctrl.response.scroll_to_me(None);
                }
                if overlay_ctrl.changed {
                    self.preferences.settings_dirty = true;
                }
                ui.add_space(theme::SPACE_XS);
                let canvas_ctrl = draw_opacity_slider_row(
                    ui,
                    tokens,
                    has_active_image_bg,
                    opacity_label_width,
                    canvas_label,
                    self.tr(TextKey::SettingsBackgroundCanvasOpacityTooltip),
                    &mut self.persisted.canvas_opacity,
                    settings::CANVAS_OPACITY_RANGE,
                );
                self.register_zone_control(
                    ZoneKind::SettingsContent,
                    canvas_ctrl.focus_id,
                    canvas_ctrl.response.enabled(),
                );
                if self.take_zone_scroll_target(canvas_ctrl.focus_id) {
                    canvas_ctrl.response.scroll_to_me(None);
                }
                if canvas_ctrl.changed {
                    self.preferences.settings_dirty = true;
                }
            }
        });
    }

    fn draw_background_thumbnail(
        &self,
        ui: &mut egui::Ui,
        tokens: ThemeTokens,
        is_dark: bool,
        thumb_size: Vec2,
    ) {
        let (thumb_rect, _) = ui.allocate_exact_size(thumb_size, egui::Sense::hover());
        if !ui.is_rect_visible(thumb_rect) {
            return;
        }
        ui.painter().rect_filled(
            thumb_rect,
            theme::CONTROL_CORNER_RADIUS,
            tokens.control_disabled_bg,
        );
        if let Some(tex) = &self.background.background_texture {
            let (origin, span) =
                crate::ui::wallpaper::cover_crop(thumb_rect.size(), tex.size_vec2());
            let uv = egui::Rect::from_min_size(origin, span);
            let thumb_tint = if self.persisted.background_mode == BackgroundMode::Image {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(140)
            };
            egui::Image::from_texture((tex.id(), thumb_rect.size()))
                .uv(uv)
                .tint(thumb_tint)
                .corner_radius(theme::CONTROL_CORNER_RADIUS)
                .paint_at(ui, thumb_rect);
            if self.persisted.background_mode == BackgroundMode::Image {
                let scrim =
                    ThemeTokens::background_scrim(is_dark, self.persisted.background_opacity);
                if scrim.a() > 0 {
                    ui.painter()
                        .rect_filled(thumb_rect, theme::CONTROL_CORNER_RADIUS, scrim);
                }
            }
        }
    }
}

fn measure_opacity_label_width(ui: &egui::Ui, labels: [&str; 2]) -> f32 {
    let font_id = egui::TextStyle::Body.resolve(ui.style());
    let measured = labels
        .into_iter()
        .map(|label| {
            ui.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(label.to_owned(), font_id.clone(), Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    (measured.ceil() + theme::SPACE_MD).max(140.0)
}

#[allow(clippy::too_many_arguments)]
fn draw_opacity_slider_row(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    enabled: bool,
    label_width: f32,
    label: &str,
    tooltip: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> ui::controls::NumericControlOutput {
    ui.add_enabled_ui(enabled, |ui| {
        ui::controls::without_double_dimming(ui, enabled, |ui| {
            let label_color = if enabled {
                tokens.text_muted
            } else {
                tokens.text_disabled
            };
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_size_before_wrap().x, theme::BUTTON_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(label_width, theme::BUTTON_HEIGHT),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(egui::RichText::new(label).color(label_color));
                        },
                    );
                    let speed = f64::from((*range.end() - *range.start()) / OPACITY_CONTROL_WIDTH);
                    ui::controls::level_drag_value(
                        ui,
                        tokens,
                        label,
                        speed,
                        100.0,
                        None,
                        range.clone(),
                        value,
                        tooltip,
                        |ui, current, drag_speed| {
                            ui.add(
                                egui::DragValue::from_get_set(|next| {
                                    if let Some(next) = next {
                                        *current = ((next * 100.0).round() / 100.0) as f32;
                                    }
                                    f64::from(*current)
                                })
                                .range(range)
                                .min_size(Vec2::new(OPACITY_CONTROL_WIDTH, theme::BUTTON_HEIGHT))
                                .speed(drag_speed)
                                .custom_formatter(|val, _| format!("{:.0}%", (val * 100.0).round()))
                                .custom_parser(|text| {
                                    text.trim()
                                        .trim_end_matches('%')
                                        .trim()
                                        .parse::<f64>()
                                        .ok()
                                        .map(|pct| pct / 100.0)
                                }),
                            )
                        },
                    )
                },
            )
            .inner
        })
    })
    .inner
}
