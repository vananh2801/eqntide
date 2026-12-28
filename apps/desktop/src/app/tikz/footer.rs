//! Shell footer controls and the standalone split Save menu.

use crate::{
    app::App,
    i18n::{self, TextKey},
    perf::{tooltip::attach_hover_text, wheel::absorb_popup_wheel},
    settings::{TikzSaveFormat, TIKZ_DPI_CHOICES, TIKZ_ZOOM_RANGE},
    theme, ui,
};
use eframe::egui;
use eqntide::tikz::TikzEngine;

const POINTS_PER_CM: f32 = 72.0 / 2.54;
const ENGINES: [(TikzEngine, &str); 3] = [
    (TikzEngine::Pdflatex, "pdfLaTeX"),
    (TikzEngine::Xelatex, "XeLaTeX"),
    (TikzEngine::Lualatex, "LuaLaTeX"),
];

impl App {
    /// Draws render controls, explicit Preview or Stop, and a right-aligned Save.
    pub(in crate::app) fn draw_tikz_footer(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        let interactive = !self.has_blocking_modal() && !self.office.allow_close;
        let compiling = self.tikz.job.is_some();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().interact_size.y = theme::BUTTON_HEIGHT;
            ui.spacing_mut().item_spacing.x = theme::SPACE_MD;
            ui.add_enabled_ui(interactive && !self.is_tikz_saving(), |ui| {
                self.draw_tikz_options(ui, tokens);
                ui::layout::section_separator(ui, tokens);
                let label = self.tr(TextKey::TikzTemplate);
                let template_response = ui::buttons::icon_standard_button(
                    ui,
                    &mut self.palette.ui_icons,
                    tokens,
                    "template",
                    label,
                );
                if attach_hover_text(template_response, self.tr(TextKey::TikzTemplateTooltip))
                    .clicked()
                {
                    self.open_tikz_template_modal();
                }
            });
            let preview_tooltip = self.tr(TextKey::TikzPreviewTooltip);
            if let Some(job) = &self.tikz.job {
                let is_stopping = job.is_stopping();
                let stop_response = ui
                    .add_enabled_ui(
                        !is_stopping && (interactive || self.is_tikz_saving()),
                        |ui| {
                            ui::buttons::standard_button(
                                ui,
                                self.tr(if is_stopping {
                                    TextKey::TikzStopping
                                } else {
                                    TextKey::TikzStop
                                }),
                            )
                        },
                    )
                    .inner;
                if attach_hover_text(stop_response, self.tr(TextKey::TikzStopTooltip)).clicked() {
                    job.cancel();
                }
            } else {
                let label = self.tr(TextKey::TikzPreview);
                let preview_response = ui
                    .add_enabled_ui(
                        interactive && !self.tikz.source.code.trim().is_empty(),
                        |ui| {
                            ui::buttons::icon_standard_button(
                                ui,
                                &mut self.palette.ui_icons,
                                tokens,
                                "eye",
                                label,
                            )
                        },
                    )
                    .inner;
                if attach_hover_text(preview_response, preview_tooltip).clicked() {
                    self.tikz.preview_clicked = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_tikz_save_button(
                    ui,
                    tokens,
                    interactive
                        && !compiling
                        && !self.batch.batch_run.running
                        && !self.tikz.source.code.trim().is_empty(),
                );
            });
        });
    }

    fn draw_tikz_options(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
            ui.label(self.tr(TextKey::TikzEngine));
            let before = self.tikz.source.engine;
            let engine = match before {
                TikzEngine::Pdflatex => ENGINES[0].1,
                TikzEngine::Xelatex => ENGINES[1].1,
                TikzEngine::Lualatex => ENGINES[2].1,
            };
            ui::dropdown::Selector::new(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                "tikz-engine",
                111.0,
                engine,
            )
            .show(egui::RectAlign::TOP_START, |ui| {
                for (choice, label) in ENGINES {
                    ui::dropdown::select_value(
                        ui,
                        tokens,
                        &mut self.tikz.source.engine,
                        choice,
                        label,
                    );
                }
            });
            if before != self.tikz.source.engine {
                self.persisted.tikz_engine = self.tikz.source.engine;
                self.preferences.settings_dirty = true;
            }

            ui.add_space(theme::SPACE_SM);
            ui.label(self.tr(TextKey::TikzDpi));
            let language = self.persisted.language;
            let dpi_label = |dpi: u32| {
                i18n::format_text(
                    language,
                    TextKey::TikzDpiValue,
                    &[("dpi", &dpi.to_string())],
                )
            };
            let before = self.tikz.source.dpi;
            ui::dropdown::Selector::new(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                "tikz-dpi",
                91.0,
                &dpi_label(before),
            )
            .show(egui::RectAlign::TOP_START, |ui| {
                for choice in TIKZ_DPI_CHOICES {
                    ui::dropdown::select_value(
                        ui,
                        tokens,
                        &mut self.tikz.source.dpi,
                        choice,
                        &dpi_label(choice),
                    );
                }
            });
            if before != self.tikz.source.dpi {
                self.persisted.tikz_dpi = self.tikz.source.dpi;
                self.preferences.settings_dirty = true;
            }

            ui.add_space(theme::SPACE_SM);
            ui.label(self.tr(TextKey::ShellZoom));
            let tooltip = self.tr(TextKey::ShellAdjustTooltip);
            let (response, wheel_changed) = ui::controls::level_drag_value(
                ui,
                tokens,
                "tikz-zoom",
                0.01,
                Some(20.0),
                TIKZ_ZOOM_RANGE,
                &mut self.persisted.tikz_zoom,
                tooltip,
                |ui, zoom, speed| {
                    ui.add(
                        egui::DragValue::new(zoom)
                            .range(TIKZ_ZOOM_RANGE)
                            .min_size(egui::vec2(76.0, theme::BUTTON_HEIGHT))
                            .speed(speed)
                            .custom_formatter(|value, _| format!("{:.0}%", value * 100.0))
                            .custom_parser(|text| {
                                text.trim()
                                    .trim_end_matches('%')
                                    .parse::<f64>()
                                    .ok()
                                    .map(|value| value / 100.0)
                            }),
                    )
                },
            );
            if response.changed() || wheel_changed {
                if wheel_changed {
                    self.save_wheel_zoom();
                } else {
                    self.preferences.settings_dirty = true;
                }
            }
            if self.office.is_tikz {
                self.draw_tikz_width(ui, tokens);
            }
        });
    }

    fn draw_tikz_width(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        ui.add_space(theme::SPACE_SM);
        ui.label(self.tr(TextKey::TikzImageWidth));
        let width = self.tikz.width_pt.or_else(|| {
            self.tikz
                .matching_preview()
                .map(|preview| preview.size_pt.x)
        });
        let mut cm = width.unwrap_or_default() / POINTS_PER_CM;
        let range = 0.01..=100.0_f32.max(cm);
        let (response, wheel_changed) = ui::controls::level_drag_value(
            ui,
            tokens,
            "tikz-width",
            0.01,
            Some(10.0),
            range.clone(),
            &mut cm,
            self.tr(TextKey::ShellAdjustTooltip),
            |ui, value, speed| {
                ui.add(
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(speed)
                        .clamp_existing_to_range(false)
                        .min_size(egui::vec2(80.0, theme::BUTTON_HEIGHT))
                        .custom_formatter(|number, _| {
                            if number <= 0.0 {
                                "Auto".into()
                            } else {
                                format!("{number:.2} cm")
                            }
                        })
                        .custom_parser(|text| {
                            text.trim()
                                .trim_end_matches("cm")
                                .trim()
                                .replace(',', ".")
                                .parse()
                                .ok()
                        }),
                )
            },
        );
        if (response.changed() || wheel_changed) && cm.is_finite() && cm > 0.0 {
            self.tikz.width_pt = Some(cm * POINTS_PER_CM);
        }
    }

    fn draw_tikz_save_button(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        enabled: bool,
    ) {
        let primary = if self.office.is_tikz {
            let label = self.tr(TextKey::SessionSaveReturn);
            let response = ui::buttons::icon_primary_button(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                enabled,
                "arrow-forward-up",
                label,
            );
            attach_hover_text(response, self.tr(TextKey::SessionSaveReturnTooltip))
        } else {
            let label = self.tr(self.persisted.tikz_save_format.save_label());
            let menu_label = self.tr(TextKey::SessionSaveFormatTooltip);
            let (primary, menu) = ui::buttons::primary_split_button(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                enabled,
                label,
                menu_label,
                self.tikz.save_menu_open,
            );
            if menu.clicked() {
                self.tikz.save_menu_open = !self.tikz.save_menu_open;
            }
            if self.tikz.save_menu_open {
                self.draw_tikz_save_menu(ui, tokens, &menu);
            }
            attach_hover_text(primary, self.tr(TextKey::TikzSaveTooltip))
        };
        if primary.clicked() {
            self.tikz.save_clicked = true;
        }
    }

    fn draw_tikz_save_menu(
        &mut self,
        ui: &egui::Ui,
        tokens: theme::ThemeTokens,
        menu: &egui::Response,
    ) {
        let popup = ui::popup::anchored_area(
            egui::Id::unique("tikz-save-format-popup"),
            menu.rect.right_top() - egui::vec2(0.0, theme::SPACE_SM),
            egui::Align2::RIGHT_BOTTOM,
        )
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_width(154.0);
                    [
                        TikzSaveFormat::Png,
                        TikzSaveFormat::Svg,
                        TikzSaveFormat::Tex,
                    ]
                    .into_iter()
                    .find(|format| {
                        ui::dropdown::option(
                            ui,
                            tokens,
                            self.persisted.tikz_save_format == *format,
                            self.tr(format.save_label()),
                        )
                        .clicked()
                    })
                })
                .inner
        });
        absorb_popup_wheel(&popup.response);
        if let Some(format) = popup.inner {
            self.select_tikz_save_format(format);
        } else if popup.response.clicked_elsewhere() && !menu.clicked() {
            self.tikz.save_menu_open = false;
        }
    }
}
