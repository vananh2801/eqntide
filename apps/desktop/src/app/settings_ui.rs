//! Settings tab, preferences persistence, and appearance controls.

use super::App;
use crate::{
    i18n::TextKey,
    settings::{self, BackgroundMode, IconStyle, Settings, StartupFocus, ThemeMode},
    theme::{self, ThemeTokens},
    ui,
};
use eframe::egui::{self, Color32, Vec2};

const OPACITY_CONTROL_WIDTH: f32 = 220.0;

/// Attaches descriptive hover text in both enabled and disabled states.
pub(super) fn attach_tooltip(response: egui::Response, tooltip: &str) -> egui::Response {
    response
        .on_hover_text(tooltip)
        .on_disabled_hover_text(tooltip)
}

impl App {
    /// Applies sanitized settings to in-memory app state and updates theme/accent styles when `egui_ctx` is provided.
    pub(super) fn apply_settings(&mut self, settings: Settings, egui_ctx: Option<&egui::Context>) {
        let settings = settings.sanitized();
        self.language = settings.language;
        self.warning_cache = None;
        self.zoom = settings.zoom;
        self.font_pt = settings.font_pt;
        self.saved_font = settings.font_pt;
        self.latex_font_pt = settings.latex_font_pt;
        self.target = settings.target.clone();
        self.saved_mode = settings.target.clone();
        self.category = settings.category.clone();
        self.batch_target = settings.batch_target;
        self.batch_font_pt = settings.batch_font_pt;
        self.batch_fixed_font_pt = settings.batch_font_pt.unwrap_or(settings::DEFAULT_FONT_PT);
        self.batch_overwrite = settings.batch_overwrite;
        self.background_mode = settings.background_mode;
        self.background_image = settings.background_image.clone();
        self.background_opacity = settings.background_opacity;
        self.canvas_opacity = settings.canvas_opacity;
        self.background_accent_enabled = settings.background_accent_enabled;
        self.background_accent = settings.background_accent;
        self.background_texture = None;
        self.software_bg = None;
        self.background_load_pending = self.background_image.is_some();
        self.background_error = None;
        self.startup_focus = settings.startup_focus;
        self.icon_style = settings.icon_style;
        self.symbol_notation = settings.symbol_notation;
        self.ui_icons.set_sidebar_style(self.icon_style);
        self.render_key += 1;
        self.pins.clear_previews();
        self.palette_atlas = None;
        self.previous_palette_atlas = None;
        self.caret_underline = settings.caret_underline;
        self.active_editor_focus = settings.startup_focus;
        self.pending_focus_restore = Some(settings.startup_focus);
        self.shortcuts = crate::shortcuts::ShortcutMap::from_overrides(&settings.palette_shortcuts);
        self.shortcut_capture = None;
        self.shortcut_capture_error = None;
        self.shortcut_conflict = None;
        self.persisted = settings;
        self.settings_dirty = false;
        self.sync_error_report_dir();
        self.sync_ui_language();
        if let Some(ctx) = egui_ctx {
            self.sync_window_title(ctx);
            ctx.set_theme(self.persisted.theme.to_egui());
            sync_window_theme(ctx, self.persisted.theme);
            self.sync_accent_style(ctx);
        }
    }

    /// Synchronizes the active language only when an explicit target is configured.
    pub(super) fn sync_ui_language(&self) {
        let language_code = self.persisted.language.code();
        let result = match &self.ui_language_sync_target {
            None => return,
            Some(super::UiLanguageSyncTarget::User) => {
                eqntide_bridge::sync_ui_language(language_code)
            }
            #[cfg(test)]
            Some(super::UiLanguageSyncTarget::Directories { data_dir, wps_dirs }) => {
                eqntide_bridge::sync_ui_language_in(data_dir, wps_dirs, language_code)
            }
        };
        if let Err(error) = result {
            eprintln!("Could not synchronize UI language: {error}");
        }
    }

    /// Persists dirty settings atomically to `settings_path` if configured.
    pub(super) fn flush_settings(&mut self) {
        if !self.settings_dirty {
            return;
        }
        self.settings_dirty = false;
        self.sync_ui_language();
        let Some(path) = self.settings_path.as_deref() else {
            return;
        };
        crate::idle_diagnostics::count("preference-flush");
        let to_save = self.persisted.clone().sanitized();
        if let Err(err) = to_save.save_to_path(path) {
            eprintln!(
                "{}",
                self.tr_fmt(
                    TextKey::SettingsSaveError,
                    &[
                        ("path", &path.display().to_string()),
                        ("err", &err.to_string())
                    ]
                )
            );
        }
    }

    /// Renders the Settings tab covering appearance, app background, startup focus, and shortcuts.
    pub(super) fn draw_settings_tab(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        self.draw_back_to_editor_button(ui);
        ui::scroll::show_styled_scroll_area(
            ui,
            tokens,
            egui::ScrollArea::vertical()
                .id_salt("settings-scroll")
                .auto_shrink([false, false]),
            |ui| {
                ui::widgets::full_width_card(ui, tokens, |ui| {
                    ui.label(
                        egui::RichText::new(self.tr(TextKey::SettingsAppearanceTitle)).strong(),
                    );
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
                            if ui::widgets::with_selectable_style(ui, tokens, selected, |ui| {
                                attach_tooltip(ui::widgets::standard_button(ui, label), tooltip)
                            })
                            .clicked()
                                && !selected
                            {
                                ui.ctx().set_theme(choice);
                                self.persisted.theme = ThemeMode::from_egui_theme(choice);
                                sync_window_theme(ui.ctx(), self.persisted.theme);
                                self.settings_dirty = true;
                            }
                        }
                    });
                });
                ui.add_space(theme::SPACE_MD);
                ui::widgets::full_width_card(ui, tokens, |ui| {
                    ui.label(egui::RichText::new(self.tr(TextKey::SettingsLanguageTitle)).strong());
                    ui.add_space(theme::SPACE_XS);
                    ui.horizontal_wrapped(|ui| {
                        for &lang in crate::i18n::Language::ALL {
                            let selected = self.language == lang;
                            if ui::widgets::with_selectable_style(ui, tokens, selected, |ui| {
                                attach_tooltip(
                                    ui::widgets::standard_button(ui, lang.native_name()),
                                    &self.tr_fmt(
                                        TextKey::SettingsLanguageOptionTooltip,
                                        &[("language", lang.native_name())],
                                    ),
                                )
                            })
                            .clicked()
                                && !selected
                            {
                                self.language = lang;
                                self.persisted.language = lang;
                                self.settings_dirty = true;
                                self.warning_cache = None;
                                self.sync_window_title(ui.ctx());
                            }
                        }
                    });
                });
                ui.add_space(theme::SPACE_MD);
                if draw_binary_choice_card(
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
                    self.persisted.icon_style = self.icon_style;
                    self.settings_dirty = true;
                    self.ui_icons.set_sidebar_style(self.icon_style);
                    self.palette_atlas = None;
                    self.previous_palette_atlas = None;
                }
                ui.add_space(theme::SPACE_MD);
                self.draw_app_background_card(ui, tokens);
                let tokens = self.theme_tokens(ui);
                ui.add_space(theme::SPACE_MD);
                if draw_binary_choice_card(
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
                    self.persisted.symbol_notation = self.symbol_notation;
                    self.settings_dirty = true;
                    self.render_key += 1;
                    self.pins.clear_previews();
                    self.palette_atlas = None;
                    self.previous_palette_atlas = None;
                }
                ui.add_space(theme::SPACE_MD);
                if draw_binary_choice_card(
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
                if draw_binary_choice_card(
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

    fn draw_app_background_card(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        ui::widgets::full_width_card(ui, tokens, |ui| {
            let is_dark = ui.visuals().dark_mode;
            ui.label(egui::RichText::new(self.tr(TextKey::SettingsBackgroundTitle)).strong());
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
                    let selected = self.background_mode == choice;
                    if ui::widgets::with_selectable_style(ui, tokens, selected, |ui| {
                        attach_tooltip(ui::widgets::standard_button(ui, label), tooltip)
                    })
                    .clicked()
                        && !selected
                    {
                        match choice {
                            BackgroundMode::Solid => {
                                self.background_mode = BackgroundMode::Solid;
                                self.persisted.background_mode = BackgroundMode::Solid;
                                self.settings_dirty = true;
                                self.sync_accent_style(ui.ctx());
                            }
                            BackgroundMode::Image => {
                                if self.background_image.is_some() {
                                    self.background_mode = BackgroundMode::Image;
                                    self.persisted.background_mode = BackgroundMode::Image;
                                    self.settings_dirty = true;
                                    if self.background_texture.is_none() {
                                        self.background_load_pending = true;
                                    }
                                    self.sync_accent_style(ui.ctx());
                                } else if !self.background_importing {
                                    self.spawn_background_picker();
                                }
                            }
                        }
                    }
                }
            });
            if let Some(err) = &self.background_error {
                ui.add_space(theme::SPACE_XS);
                ui.label(egui::RichText::new(err).small().color(tokens.error_fg));
            }
            if self.background_mode == BackgroundMode::Image {
                ui.add_space(theme::SPACE_XS);
                let has_bg_setting =
                    self.background_image.is_some() || self.background_texture.is_some();
                let thumb_size = Vec2::new(72.0, 48.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_size_before_wrap().x, thumb_size.y),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        self.draw_background_thumbnail(ui, tokens, is_dark, thumb_size);
                        let choose_image_label = self.tr(TextKey::SettingsBackgroundChooseImage);
                        if ui
                            .add_enabled_ui(!self.background_importing, |ui| {
                                attach_tooltip(
                                    ui::widgets::icon_standard_button(
                                        ui,
                                        &mut self.ui_icons,
                                        tokens,
                                        "folder-open",
                                        choose_image_label,
                                    ),
                                    self.tr(TextKey::SettingsBackgroundChooseImageTooltip),
                                )
                            })
                            .inner
                            .clicked()
                        {
                            self.spawn_background_picker();
                        }
                        if attach_tooltip(
                            ui.add_enabled(
                                has_bg_setting || self.background_importing,
                                egui::Button::new(self.tr(TextKey::SettingsBackgroundClear))
                                    .min_size(Vec2::new(0.0, theme::BUTTON_HEIGHT)),
                            ),
                            self.tr(TextKey::SettingsBackgroundClearTooltip),
                        )
                        .clicked()
                        {
                            self.clear_background_image();
                            self.sync_accent_style(ui.ctx());
                        }
                    },
                );
                let has_active_image_bg = self.is_image_background_active();
                let tokens = self.theme_tokens(ui);
                if self.background_error.is_none()
                    && self.background_image.is_some()
                    && self.background_texture.is_none()
                    && !self.background_importing
                {
                    ui.add_space(theme::SPACE_XS);
                    ui.label(
                        egui::RichText::new(self.tr(TextKey::SettingsBackgroundMissing))
                            .small()
                            .color(tokens.error_fg),
                    );
                }
                ui.add_space(theme::SPACE_XS);
                ui.add_enabled_ui(has_active_image_bg, |ui| {
                    let accent_label = self.tr(TextKey::SettingsBackgroundMatchAccent);
                    let accent_checkbox = ui::widgets::accent_checkbox(
                        ui,
                        tokens,
                        &mut self.background_accent_enabled,
                        false,
                        accent_label,
                    );
                    if attach_tooltip(
                        accent_checkbox,
                        self.tr(TextKey::SettingsBackgroundMatchAccentTooltip),
                    )
                    .changed()
                    {
                        self.persisted.background_accent_enabled = self.background_accent_enabled;
                        self.settings_dirty = true;
                        self.sync_accent_style(ui.ctx());
                    }
                });
                let tokens = self.theme_tokens(ui);
                let overlay_label = self.tr(TextKey::SettingsBackgroundOverlayOpacity);
                let canvas_label = self.tr(TextKey::SettingsBackgroundCanvasOpacity);
                let opacity_label_width =
                    measure_opacity_label_width(ui, [overlay_label, canvas_label]);
                ui.add_space(theme::SPACE_XS);
                if draw_opacity_slider_row(
                    ui,
                    tokens,
                    has_active_image_bg,
                    opacity_label_width,
                    overlay_label,
                    self.tr(TextKey::SettingsBackgroundOverlayOpacityTooltip),
                    &mut self.background_opacity,
                    settings::BACKGROUND_OPACITY_RANGE,
                ) {
                    self.persisted.background_opacity = self.background_opacity;
                    self.settings_dirty = true;
                }
                ui.add_space(theme::SPACE_XS);
                if draw_opacity_slider_row(
                    ui,
                    tokens,
                    has_active_image_bg,
                    opacity_label_width,
                    canvas_label,
                    self.tr(TextKey::SettingsBackgroundCanvasOpacityTooltip),
                    &mut self.canvas_opacity,
                    settings::CANVAS_OPACITY_RANGE,
                ) {
                    self.persisted.canvas_opacity = self.canvas_opacity;
                    self.settings_dirty = true;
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
        if let Some(tex) = &self.background_texture {
            let (dest, uv) = Self::background_image_layout(thumb_rect, tex.size_vec2());
            let thumb_tint = if self.background_mode == BackgroundMode::Image {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(140)
            };
            egui::Image::from_texture((tex.id(), dest.size()))
                .uv(uv)
                .tint(thumb_tint)
                .corner_radius(theme::CONTROL_CORNER_RADIUS)
                .paint_at(ui, dest);
            if self.background_mode == BackgroundMode::Image {
                let scrim = ThemeTokens::background_scrim(is_dark, self.background_opacity);
                if scrim.a() > 0 {
                    ui.painter()
                        .rect_filled(thumb_rect, theme::CONTROL_CORNER_RADIUS, scrim);
                }
            }
        }
    }
}

fn draw_binary_choice_card<T: Copy + Eq>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    title: &str,
    choices: [(T, &str, &str); 2],
    current: &mut T,
) -> bool {
    let mut changed = false;
    ui::widgets::full_width_card(ui, tokens, |ui| {
        ui.label(egui::RichText::new(title).strong());
        ui.add_space(theme::SPACE_XS);
        ui.horizontal(|ui| {
            for (choice, label, tooltip) in choices {
                let selected = *current == choice;
                if ui::widgets::with_selectable_style(ui, tokens, selected, |ui| {
                    attach_tooltip(ui::widgets::standard_button(ui, label), tooltip)
                })
                .clicked()
                    && !selected
                {
                    *current = choice;
                    changed = true;
                }
            }
        });
    });
    changed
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
) -> bool {
    let mut changed = false;
    ui.add_enabled_ui(enabled, |ui| {
        ui::widgets::without_double_dimming(ui, enabled, |ui| {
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
                    let (drag_resp, wheel_changed) = ui::widgets::level_drag_value(
                        ui,
                        tokens,
                        label,
                        speed,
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
                    );
                    changed = attach_tooltip(drag_resp, tooltip).changed() || wheel_changed;
                },
            );
        });
    });
    changed
}

fn sync_window_theme(ctx: &egui::Context, theme_mode: ThemeMode) {
    // Emit SetTheme explicitly on startup and Settings switches so idle frames emit nothing.
    ctx.options_mut(|options| options.sync_window_theme = false);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(
        theme_mode.to_system_theme(),
    ));
}
