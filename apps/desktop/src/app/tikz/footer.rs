//! Shell footer controls and the standalone split Save menu.

use super::state::SplitDragState;
use crate::{
    app::{zone_nav::ZoneKind, App, AppTab},
    i18n::{self, TextKey},
    perf::{tooltip::attach_hover_text, wheel::absorb_popup_wheel},
    settings::{self, TikzSaveFormat, TIKZ_DPI_CHOICES},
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
    /// Draws render controls and a right-aligned Save action.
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
                self.register_zone_response(ZoneKind::Footer, &save_primary);
                if let Some(menu_resp) = save_menu {
                    self.register_zone_response(ZoneKind::Footer, &menu_resp);
                }
            });
        });
    }

    /// Discards an interrupted drag without changing preferences.
    pub(in crate::app) fn cancel_tikz_split_drag(&mut self, ctx: &egui::Context) {
        if let Some(drag) = self.tikz.split_drag.take() {
            ctx.stop_dragging();
            if self.navigation.tab == AppTab::Tikz {
                drag.restore_focus(ctx);
            }
            ctx.request_repaint();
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

            ui.add_space(theme::SPACE_SM);
            ui::layout::vertical_separator(ui, tokens);
            ui.add_space(theme::SPACE_SM);
            let scale_ctrl = self.draw_tikz_column_scale(ui, tokens);
            self.register_zone_numeric(ZoneKind::Footer, &scale_ctrl);
            if self.office.is_tikz {
                let width_ctrl = self.draw_tikz_width(ui, tokens);
                self.register_zone_numeric(ZoneKind::Footer, &width_ctrl);
            }
        });
    }

    fn draw_tikz_column_scale(
        &mut self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
    ) -> ui::controls::NumericControlOutput {
        ui.label(self.tr(TextKey::TikzColumnScale));
        let enabled =
            ui.is_enabled() && self.tikz_controls_enabled() && ui.input(|input| input.focused);
        let escape = self.tikz.split_drag.is_some()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if !enabled || escape {
            self.cancel_tikz_split_drag(ui.ctx());
        }
        let focus_before_drag = ui.memory(|memory| memory.focused());
        let mut ratio = self
            .tikz
            .split_drag
            .as_ref()
            .map_or(self.persisted.tikz_split_ratio, |drag| drag.preview_ratio);
        let scale_ctrl = ui::controls::level_drag_value(
            ui,
            tokens,
            "tikz-split-ratio",
            0.005,
            20.0,
            Some(20.0),
            settings::TIKZ_SPLIT_RATIO_RANGE,
            &mut ratio,
            self.tr(TextKey::TikzColumnScaleTooltip),
            |ui, value, speed| {
                let drag_id = ui.next_auto_id();
                // Clicking away commits text after the editor loses focus.
                let editing = ui.memory(|memory| memory.has_focus(drag_id))
                    || ui
                        .ctx()
                        .read_response(drag_id)
                        .is_some_and(|response| response.lost_focus());
                let dragging = !editing && ui.ctx().is_being_dragged(drag_id);
                let response = ui.add(
                    egui::DragValue::from_get_set(|next| {
                        if let Some(next) = next {
                            *value = snap_ratio(next as f32, if editing { 100.0 } else { 20.0 });
                        }
                        f64::from(*value)
                    })
                    .range(settings::TIKZ_SPLIT_RATIO_RANGE)
                    .speed(speed)
                    .update_while_editing(false)
                    .min_size(egui::vec2(
                        ui::controls::NUMERIC_CONTROL_WIDTH,
                        theme::BUTTON_HEIGHT,
                    ))
                    .custom_formatter(move |number, _| {
                        if dragging {
                            String::new()
                        } else {
                            format_column_scale(number)
                        }
                    })
                    .custom_parser(parse_column_scale),
                );
                // DragValue formats its button before applying the current pointer delta.
                if dragging {
                    ui.painter().text(
                        response.rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format_column_scale(f64::from(*value)),
                        ui.style().drag_value_text_style.resolve(ui.style()),
                        ui.style().interact(&response).text_color(),
                    );
                }
                response
            },
        );
        if !enabled || escape {
            return scale_ctrl;
        }
        let response = &scale_ctrl.response;
        let primary = egui::PointerButton::Primary;
        // The press can precede egui's drag threshold by several frames.
        let focus_key = response.id.with("press-focus");
        if response.is_pointer_button_down_on() && ui.input(|input| input.pointer.primary_pressed())
        {
            ui.data_mut(|data| data.insert_temp(focus_key, focus_before_drag));
        }

        if response.drag_started_by(primary) && !response.has_focus() {
            self.dismiss_tikz_completion();
            self.tikz.split_drag = Some(SplitDragState {
                start_ratio: self.persisted.tikz_split_ratio,
                preview_ratio: ratio,
                covered_focus: ui
                    .data(|data| data.get_temp(focus_key))
                    .unwrap_or(focus_before_drag),
            });
        }
        if let Some(mut drag) = self.tikz.split_drag.take() {
            if response.drag_stopped() || ui.input(|input| input.pointer.primary_released()) {
                drag.restore_focus(ui.ctx());
                if (drag.preview_ratio - drag.start_ratio).abs() > f32::EPSILON {
                    self.persisted.tikz_split_ratio = drag.preview_ratio;
                    self.preferences.settings_dirty = true;
                }
                ui.ctx().request_repaint();
            } else if !ui.input(|input| input.pointer.primary_down()) {
                ui.ctx().stop_dragging();
                drag.restore_focus(ui.ctx());
                ui.ctx().request_repaint();
            } else {
                if response.dragged_by(primary) {
                    drag.preview_ratio = ratio;
                }
                self.tikz.split_drag = Some(drag);
            }
        } else if scale_ctrl.changed && !response.dragged() && !response.drag_stopped() {
            self.dismiss_tikz_completion();
            let next = snap_ratio(ratio, 100.0);
            if (next - self.persisted.tikz_split_ratio).abs() > f32::EPSILON {
                self.persisted.tikz_split_ratio = next;
                self.save_wheel_zoom();
                ui.ctx().request_repaint();
            }
        }
        scale_ctrl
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

fn snap_ratio(ratio: f32, steps: f32) -> f32 {
    let range = settings::TIKZ_SPLIT_RATIO_RANGE;
    ((ratio * steps).round() / steps).clamp(*range.start(), *range.end())
}

fn format_column_scale(number: f64) -> String {
    let left = (number * 100.0).round().clamp(20.0, 80.0) as u32;
    format!("{left}/{}", 100 - left)
}

fn parse_column_scale(text: &str) -> Option<f64> {
    let percent = text
        .split('/')
        .next()?
        .trim()
        .trim_end_matches('%')
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()?;
    percent
        .is_finite()
        .then(|| percent.clamp(20.0, 80.0).round() / 100.0)
}
