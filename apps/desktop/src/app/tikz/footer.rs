//! Shell footer controls and the standalone split Save menu.

use crate::{
    app::{zone_nav::ZoneKind, App},
    i18n::{self, TextKey},
    perf::{tooltip::attach_hover_text, wheel::absorb_popup_wheel},
    settings::{TikzSaveFormat, TIKZ_DPI_CHOICES},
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
            ui.add_enabled_ui(self.tikz_controls_enabled(), |ui| {
                self.draw_tikz_options(ui, tokens);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (save_primary, save_menu) = self.draw_tikz_save_button(
                    ui,
                    tokens,
                    interactive
                        && !compiling
                        && !self.batch.batch_run.running
                        && !self.tikz.source.code.trim().is_empty(),
                );
                let preview_resp = self.draw_tikz_preview_action(ui, tokens, interactive);
                self.register_zone_response(ZoneKind::Footer, &preview_resp);
                self.register_zone_response(ZoneKind::Footer, &save_primary);
                if let Some(menu_resp) = save_menu {
                    self.register_zone_response(ZoneKind::Footer, &menu_resp);
                }
            });
        });
    }

    fn draw_tikz_preview_action(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        interactive: bool,
    ) -> egui::Response {
        let preview_tooltip = self.tr(TextKey::TikzPreviewTooltip);
        if let Some(job) = &self.tikz.job {
            let is_stopping = job.is_stopping();
            let stop_response = attach_hover_text(
                ui.add_enabled_ui(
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
                .inner,
                self.tr(TextKey::TikzStopTooltip),
            );
            if stop_response.clicked() {
                job.cancel();
            }
            stop_response
        } else {
            let label = self.tr(TextKey::TikzPreview);
            let preview_response = attach_hover_text(
                ui.add_enabled_ui(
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
                .inner,
                preview_tooltip,
            );
            if preview_response.clicked() {
                self.tikz.preview_clicked = true;
            }
            preview_response
        }
    }

    fn draw_tikz_options(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_SM;
            let before = self.tikz.source.engine;
            let engine = match before {
                TikzEngine::Pdflatex => ENGINES[0].1,
                TikzEngine::Xelatex => ENGINES[1].1,
                TikzEngine::Lualatex => ENGINES[2].1,
            };
            let engine_response = attach_hover_text(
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
                }),
                self.tr(TextKey::TikzEngine),
            );
            self.register_zone_response(ZoneKind::Footer, &engine_response);
            if before != self.tikz.source.engine {
                self.persisted.tikz_engine = self.tikz.source.engine;
                self.preferences.settings_dirty = true;
            }

            let language = self.persisted.language;
            let dpi_label = |dpi: u32| {
                i18n::format_text(
                    language,
                    TextKey::TikzDpiValue,
                    &[("dpi", &dpi.to_string())],
                )
            };
            let before = self.tikz.source.dpi;
            let dpi_response = attach_hover_text(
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
                }),
                self.tr(TextKey::TikzDpi),
            );
            self.register_zone_response(ZoneKind::Footer, &dpi_response);
            if before != self.tikz.source.dpi {
                self.persisted.tikz_dpi = self.tikz.source.dpi;
                self.preferences.settings_dirty = true;
            }

            if self.office.is_tikz {
                let width_ctrl = self.draw_tikz_width(ui, tokens);
                self.register_zone_control(
                    ZoneKind::Footer,
                    width_ctrl.focus_id,
                    width_ctrl.response.enabled(),
                );
                if self.take_zone_scroll_target(width_ctrl.focus_id) {
                    width_ctrl.response.scroll_to_me(None);
                }
            }
        });
    }

    fn draw_tikz_width(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
    ) -> ui::controls::NumericControlOutput {
        ui.add_space(theme::SPACE_SM);
        ui.label(self.tr(TextKey::TikzImageWidth));
        let width = self.tikz.width_pt.or_else(|| {
            self.tikz
                .matching_preview()
                .map(|preview| preview.size_pt.x)
        });
        let mut cm = width.unwrap_or_default() / POINTS_PER_CM;
        let range = 0.01..=100.0_f32.max(cm);
        let width_ctrl = ui::controls::level_drag_value(
            ui,
            tokens,
            "tikz-width",
            0.01,
            10.0,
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
        if width_ctrl.changed && cm.is_finite() {
            self.tikz.width_pt = (cm > 0.0).then_some(cm * POINTS_PER_CM);
        }
        width_ctrl
    }

    fn draw_tikz_save_button(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        enabled: bool,
    ) -> (egui::Response, Option<egui::Response>) {
        let (primary, menu) = if self.office.is_tikz {
            let label = self.tr(TextKey::SessionSaveReturn);
            let response = ui::buttons::icon_primary_button(
                ui,
                &mut self.palette.ui_icons,
                tokens,
                enabled,
                "arrow-forward-up",
                label,
            );
            (
                attach_hover_text(response, self.tr(TextKey::SessionSaveReturnTooltip)),
                None,
            )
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
            let popup_id = super::export::tikz_save_popup_id();
            if menu.clicked() {
                self.tikz.save_menu_open = !self.tikz.save_menu_open;
                if self.tikz.save_menu_open {
                    ui::dropdown::begin_menu_popup_open(ui.ctx(), popup_id, &menu);
                } else {
                    ui::dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
                }
            }
            if self.tikz.save_menu_open {
                self.draw_tikz_save_menu(ui, tokens, &menu);
            } else {
                ui::dropdown::sync_closed_menu_popup(ui.ctx(), popup_id, menu.id);
            }
            (
                attach_hover_text(primary, self.tr(TextKey::TikzSaveTooltip)),
                Some(menu),
            )
        };
        if primary.clicked() {
            self.tikz.save_clicked = true;
        }
        (primary, menu)
    }

    fn draw_tikz_save_menu(
        &mut self,
        ui: &egui::Ui,
        tokens: theme::ThemeTokens,
        menu: &egui::Response,
    ) {
        let popup_id = super::export::tikz_save_popup_id();
        ui::dropdown::prepare_open_menu_popup(ui.ctx(), popup_id, menu.id);
        let popup = ui::popup::anchored_area(
            popup_id,
            menu.rect.right_top() - egui::vec2(0.0, theme::SPACE_SM),
            egui::Align2::RIGHT_BOTTOM,
        )
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_width(154.0);
                    ui::dropdown::collect_menu_popup_options(ui, popup_id, |ui| {
                        let mut selection = None;
                        for format in [
                            TikzSaveFormat::Png,
                            TikzSaveFormat::Svg,
                            TikzSaveFormat::Tex,
                        ] {
                            let row = ui::dropdown::option(
                                ui,
                                tokens,
                                self.persisted.tikz_save_format == format,
                                self.tr(format.save_label()),
                            );
                            if row.clicked() {
                                let pointer_clicked = row.clicked_by(egui::PointerButton::Primary);
                                selection = Some((format, pointer_clicked));
                            }
                        }
                        selection
                    })
                })
                .inner
        });
        absorb_popup_wheel(&popup.response);
        ui::dropdown::finish_open_menu_popup(ui.ctx(), popup_id, menu.id);
        if let Some((format, pointer_clicked)) = popup.inner {
            self.select_tikz_save_format(format);
            ui::dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
            if !pointer_clicked {
                ui::dropdown::consume_activation_keys(ui.ctx());
                menu.request_focus();
                self.mark_keyboard_focus_visible(ui.ctx());
            }
            ui.ctx().request_repaint();
        } else if popup.response.clicked_elsewhere() && !menu.clicked() {
            self.tikz.save_menu_open = false;
            ui::dropdown::clear_menu_popup_state(ui.ctx(), popup_id);
            ui.ctx().request_repaint();
        }
    }
}
