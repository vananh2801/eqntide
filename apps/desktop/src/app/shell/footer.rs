//! Editor output format, zoom and session actions.

use crate::settings::DocumentTarget;
use crate::{app::App, i18n::TextKey, settings, theme, ui};
use eframe::egui::{self, Vec2};
use std::time::Instant;
/// Width of a numeric footer control.
const FOOTER_NUMERIC_CONTROL_WIDTH: f32 = 76.0;
/// Height shared by the footer controls.
const FOOTER_CONTROL_HEIGHT: f32 = theme::BUTTON_HEIGHT;

impl App {
    /// Renders the editor footer with output, zoom, pin, and save controls.
    pub(super) fn draw_editor_footer(&mut self, ui: &mut egui::Ui) {
        let tokens = self.theme_tokens(ui);
        ui.add_enabled_ui(
            !self.office.busy
                && self.office.pending.is_none()
                && self.matrix_dialog.is_none()
                && self.shortcut_ui.shortcut_conflict.is_none()
                && self.batch.batch_details.is_none(),
            |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_MD;
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let color = ui.visuals().widgets.inactive.fg_stroke.color;
                    let caption =
                        |text: &str| egui::RichText::new(text).font(font.clone()).color(color);
                    for (choice, label) in [
                        (DocumentTarget::Mathtype, self.tr(TextKey::ShellMathtype)),
                        (DocumentTarget::Omml, self.tr(TextKey::ShellOmml)),
                    ] {
                        let selected = self.target() == choice;
                        let enabled =
                            choice != DocumentTarget::Omml || self.omml_disabled_reason().is_none();
                        let resp = ui
                            .add_enabled_ui(enabled, |ui| {
                                ui::controls::with_selectable_style(ui, tokens, selected, |ui| {
                                    ui::buttons::standard_button(ui, label)
                                })
                            })
                            .inner;
                        if let Some(reason) = self.omml_disabled_reason().filter(|_| !enabled) {
                            resp.clone().on_disabled_hover_text(reason);
                        }
                        if resp.clicked() {
                            if !selected {
                                self.office.output_overrides.target = None;
                                self.persisted.target = choice;
                                self.preferences.settings_dirty = true;
                                self.sync_bridge_target();
                            }
                            self.navigation.pending_focus_restore =
                                Some(self.navigation.active_editor_focus);
                        }
                    }
                    ui::layout::section_separator(ui, tokens);
                    ui.label(caption(self.tr(TextKey::ShellFontSize)));
                    let adjust_tooltip = self.tr(TextKey::ShellAdjustTooltip);
                    let point_suffix = self.tr(TextKey::CommonPointSuffix);
                    let mut font_pt = self.font_pt();
                    let (font_resp, font_wheel_changed) = ui::controls::level_drag_value(
                        ui,
                        tokens,
                        "footer-font-size",
                        f64::from(4.0 / FOOTER_NUMERIC_CONTROL_WIDTH),
                        Some(1.0),
                        settings::FONT_PT_RANGE,
                        &mut font_pt,
                        adjust_tooltip,
                        |ui, font_pt, speed| {
                            ui.add(
                                egui::DragValue::from_get_set(|value| {
                                    if let Some(value) = value {
                                        *font_pt = value.round() as f32;
                                    }
                                    f64::from(*font_pt)
                                })
                                .range(settings::FONT_PT_RANGE)
                                .min_size(Vec2::new(
                                    FOOTER_NUMERIC_CONTROL_WIDTH,
                                    FOOTER_CONTROL_HEIGHT,
                                ))
                                .speed(speed)
                                .max_decimals(1)
                                .suffix(point_suffix),
                            )
                        },
                    );
                    if font_resp.changed() || font_wheel_changed {
                        self.canvas_render.render_key += 1;
                        self.set_output_font_size(font_pt);
                    }
                    if font_resp.drag_stopped() && !font_resp.has_focus() {
                        self.navigation.pending_focus_restore =
                            Some(self.navigation.active_editor_focus);
                    }
                    ui.label(caption(self.tr(TextKey::ShellZoom)));
                    let (zoom_resp, zoom_wheel_changed) = ui::controls::level_drag_value(
                        ui,
                        tokens,
                        "footer-zoom",
                        f64::from(1.0 / FOOTER_NUMERIC_CONTROL_WIDTH),
                        Some(10.0),
                        settings::ZOOM_RANGE,
                        &mut self.persisted.zoom,
                        adjust_tooltip,
                        |ui, zoom, speed| {
                            ui.add(
                                egui::DragValue::from_get_set(|value| {
                                    if let Some(value) = value {
                                        *zoom = ((value * 10.0).round() / 10.0) as f32;
                                    }
                                    f64::from(*zoom)
                                })
                                .range(settings::ZOOM_RANGE)
                                .min_size(Vec2::new(
                                    FOOTER_NUMERIC_CONTROL_WIDTH,
                                    FOOTER_CONTROL_HEIGHT,
                                ))
                                .speed(speed)
                                .custom_formatter(|value, _| {
                                    format!("{:.0}%", (value * 100.0).round())
                                })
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
                    if zoom_resp.changed() || zoom_wheel_changed {
                        if zoom_wheel_changed {
                            self.save_wheel_zoom();
                        } else {
                            self.preferences.settings_dirty = true;
                        }
                        self.schedule_zoom_reraster(ui.ctx(), Instant::now());
                    }
                    if crate::perf::diagnostics::enabled() {
                        let rect = zoom_resp.rect;
                        self.navigation.footer_zoom_rect =
                            Some([rect.left(), rect.top(), rect.right(), rect.bottom()]);
                    }
                    if zoom_resp.drag_stopped() && !zoom_resp.has_focus() {
                        self.navigation.pending_focus_restore =
                            Some(self.navigation.active_editor_focus);
                    }
                    ui::layout::section_separator(ui, tokens);
                    let source_pins = self.is_source_pin_context()
                        || ui.memory(|memory| memory.has_focus(egui::Id::unique("latex-source")));
                    ui.add_enabled_ui(!self.source.draft_dirty || source_pins, |ui| {
                        ui.allocate_ui(
                            Vec2::new(crate::app::pins::PIN_BUTTON_WIDTH, FOOTER_CONTROL_HEIGHT),
                            |ui| self.draw_pin_toolbar(ui),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.draw_save_button(ui);
                    });
                });
            },
        );
    }
}
