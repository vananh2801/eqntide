//! Selectable styles, checkboxes and level controls.

use super::scroll;
use crate::perf::{tooltip::attach_tooltip, wheel::absorb_wheel_step};
use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Rect, Stroke};
use std::ops::RangeInclusive;

/// Width of numeric controls in the editor footer and preview header.
pub(crate) const NUMERIC_CONTROL_WIDTH: f32 = 76.0;

/// Applies tinted-accent selection styling around a selectable option widget.
pub(crate) fn with_selectable_style<R>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    selected: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        if selected {
            let visuals = ui.visuals_mut();
            visuals.selection.bg_fill = tokens.selected_bg;
            visuals.selection.stroke = Stroke::new(1.0, tokens.selected_fg);

            let widgets = &mut visuals.widgets;
            widgets.inactive.bg_fill = tokens.selected_bg;
            widgets.inactive.weak_bg_fill = tokens.selected_bg;
            widgets.inactive.bg_stroke = Stroke::NONE;
            widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.selected_fg);

            widgets.hovered.bg_fill = tokens.selected_hover_bg;
            widgets.hovered.weak_bg_fill = tokens.selected_hover_bg;
            widgets.hovered.bg_stroke = Stroke::NONE;
            widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.selected_fg);

            widgets.active.bg_fill = tokens.selected_hover_bg;
            widgets.active.weak_bg_fill = tokens.selected_hover_bg;
            widgets.active.bg_stroke = Stroke::NONE;
            widgets.active.fg_stroke = Stroke::new(1.0, tokens.selected_fg);
        }
        add_contents(ui)
    })
    .inner
}

/// Applies a `1px` accent border around idle/hovered controls when `active` is true.
pub(crate) fn with_accent_border<R>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    active: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        if active {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.accent);
            widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.accent);
        }
        add_contents(ui)
    })
    .inner
}

/// Keeps custom-painted disabled controls crisp by resetting painter opacity to `1.0` when `!enabled`.
pub(crate) fn without_double_dimming<R>(
    ui: &mut egui::Ui,
    enabled: bool,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    if !enabled {
        ui.set_opacity(1.0);
    }
    add_contents(ui)
}

/// Renders a checkbox whose checked or indeterminate box uses the active theme accent while keeping the label neutral.
pub(crate) fn accent_checkbox(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    checked: &mut bool,
    indeterminate: bool,
    label: &str,
) -> egui::Response {
    let enabled = ui.is_enabled();
    let label_color = if enabled {
        tokens.text_primary
    } else {
        tokens.text_disabled
    };
    let is_marked = *checked || indeterminate;
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for widget_visuals in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            widget_visuals.corner_radius = theme::COMPACT_CORNER_RADIUS;
        }
        if !enabled {
            without_double_dimming(ui, enabled, |ui| {
                let widgets = &mut ui.visuals_mut().widgets;
                let border_color = if is_marked {
                    tokens.disabled_accent()
                } else {
                    tokens.border
                };
                for widget_visuals in [
                    &mut widgets.noninteractive,
                    &mut widgets.inactive,
                    &mut widgets.hovered,
                    &mut widgets.active,
                ] {
                    widget_visuals.bg_fill = tokens.control_disabled_bg;
                    widget_visuals.weak_bg_fill = tokens.control_disabled_bg;
                    widget_visuals.bg_stroke = Stroke::new(1.0, border_color);
                    widget_visuals.fg_stroke = Stroke::new(1.5, border_color);
                }
            });
        } else if is_marked {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.bg_fill = tokens.selected_bg;
            widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.selected_border);
            widgets.inactive.fg_stroke = Stroke::new(1.5, tokens.selected_fg);

            widgets.hovered.bg_fill = tokens.selected_hover_bg;
            widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.selected_border);
            widgets.hovered.fg_stroke = Stroke::new(1.5, tokens.selected_fg);

            widgets.active.bg_fill = tokens.selected_hover_bg;
            widgets.active.bg_stroke = Stroke::new(1.0, tokens.selected_border);
            widgets.active.fg_stroke = Stroke::new(1.5, tokens.selected_fg);
        } else {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border);
            widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.border_hover);
            widgets.active.bg_stroke = Stroke::new(1.0, tokens.accent);
        }
        let checkbox = if label.is_empty() {
            egui::Checkbox::without_text(checked)
        } else {
            egui::Checkbox::new(checked, egui::RichText::new(label).color(label_color))
        };
        let response = ui.add(checkbox.indeterminate(indeterminate));
        super::focus::paint_response_focus_ring(
            ui,
            &response,
            theme::COMPACT_CORNER_RADIUS,
            tokens,
            false,
        );
        response
    })
    .inner
}

/// Draws the percentage control shared by the equation and TikZ previews.
pub(crate) fn zoom_control(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    id_salt: &str,
    range: RangeInclusive<f32>,
    zoom: &mut f32,
    tooltip: &str,
) -> (egui::Response, bool) {
    let steps = scroll::ZOOM_STEPS_PER_UNIT;
    level_drag_value(
        ui,
        tokens,
        id_salt,
        f64::from(1.0 / NUMERIC_CONTROL_WIDTH),
        Some(steps),
        range.clone(),
        zoom,
        tooltip,
        |ui, zoom, speed| {
            ui.add(
                egui::DragValue::from_get_set(|value| {
                    if let Some(value) = value {
                        *zoom = ((value * steps).round() / steps) as f32;
                    }
                    f64::from(*zoom)
                })
                .range(range.clone())
                .min_size(egui::vec2(NUMERIC_CONTROL_WIDTH, theme::BUTTON_HEIGHT))
                .speed(speed)
                .custom_formatter(|value, _| format!("{:.0}%", (value * 100.0).round()))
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
}

/// Renders a Krita-style left-filled `DragValue` with optional hover mouse-wheel stepping.
#[allow(clippy::too_many_arguments)]
pub(crate) fn level_drag_value(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    id_salt: &str,
    speed: f64,
    wheel_steps_per_unit: Option<f64>,
    range: RangeInclusive<f32>,
    value: &mut f32,
    hover_text: &str,
    add_drag: impl FnOnce(&mut egui::Ui, &mut f32, f64) -> egui::Response,
) -> (egui::Response, bool) {
    let enabled = ui.is_enabled();
    let mut wheel_changed = false;
    let mut arrow_changed = false;
    let response = ui
        .push_id(id_salt, |ui| {
            without_double_dimming(ui, enabled, |_| {});
            ui.style_mut().explanation_tooltips = false;
            let meta_id = ui.scope_id().with("level-meta");
            if enabled {
                if let Some(steps_per_unit) = wheel_steps_per_unit {
                    if let Some((widget_id, widget_rect)) = ui
                        .ctx()
                        .data(|data| data.get_temp::<(egui::Id, Rect)>(meta_id))
                    {
                        let editing_text = ui.memory(|mem| mem.has_focus(widget_id));
                        if editing_text {
                            let up = ui.input_mut(|input| {
                                input.count_and_consume_key(
                                    egui::Modifiers::NONE,
                                    egui::Key::ArrowUp,
                                )
                            });
                            let down = ui.input_mut(|input| {
                                input.count_and_consume_key(
                                    egui::Modifiers::NONE,
                                    egui::Key::ArrowDown,
                                )
                            });
                            let arrow_steps = up as i32 - down as i32;
                            if arrow_steps != 0 {
                                let previous = *value;
                                *value = scroll::step_snapped_value(
                                    *value,
                                    arrow_steps,
                                    steps_per_unit,
                                    range.clone(),
                                );
                                arrow_changed = *value != previous;
                                ui.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
                            }
                        }
                        if !editing_text && ui.rect_contains_pointer(widget_rect) {
                            let wheel_y: f32 = ui.ctx().input(|input| {
                                input
                                    .raw
                                    .events
                                    .iter()
                                    .filter_map(|event| match event {
                                        egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                                        _ => None,
                                    })
                                    .sum()
                            });
                            if wheel_y.abs() > f32::EPSILON {
                                let previous = *value;
                                *value = scroll::step_snapped_wheel_delta(
                                    *value,
                                    wheel_y,
                                    steps_per_unit,
                                    range.clone(),
                                );
                                wheel_changed = *value != previous;
                                absorb_wheel_step(ui.ctx());
                            }
                        }
                    }
                }
            }

            let track_idx = ui.painter().add(egui::Shape::Noop);
            let fill_idx = ui.painter().add(egui::Shape::Noop);
            {
                let visuals = ui.visuals_mut();
                let widgets = &mut visuals.widgets;
                widgets.noninteractive.bg_fill = egui::Color32::TRANSPARENT;
                widgets.noninteractive.weak_bg_fill = egui::Color32::TRANSPARENT;
                widgets.noninteractive.fg_stroke.color = tokens.text_disabled;
                widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
                widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                widgets.hovered.bg_fill = egui::Color32::TRANSPARENT;
                widgets.hovered.weak_bg_fill = egui::Color32::TRANSPARENT;
                widgets.active.bg_fill = egui::Color32::TRANSPARENT;
                widgets.active.weak_bg_fill = egui::Color32::TRANSPARENT;
                visuals.extreme_bg_color = tokens.control_bg;
            }

            let drag_resp = attach_tooltip(add_drag(ui, value, speed), hover_text);
            let rect = drag_resp.rect;
            let hovered = enabled && drag_resp.hovered();
            let fraction = if *range.end() > *range.start() {
                ((*value - *range.start()) / (*range.end() - *range.start())).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track_fill = if !enabled {
                tokens.control_disabled_bg
            } else if hovered {
                tokens.control_hover_bg
            } else {
                tokens.control_bg
            };
            ui.painter().set(
                track_idx,
                egui::Shape::rect_filled(rect, theme::CONTROL_CORNER_RADIUS, track_fill),
            );
            let fill_width = rect.width() * fraction;
            if fill_width > 0.5 {
                let fill_shape = egui::Shape::rect_filled(
                    rect,
                    theme::CONTROL_CORNER_RADIUS,
                    tokens.soft_accent_fill(hovered, enabled),
                );
                if fraction >= 0.999 {
                    ui.painter().set(fill_idx, fill_shape);
                } else {
                    let mut fill_clip = ui.clip_rect();
                    fill_clip.max.x = fill_clip.max.x.min(rect.left() + fill_width);
                    ui.painter()
                        .with_clip_rect(fill_clip)
                        .set(fill_idx, fill_shape);
                }
            }
            ui.ctx()
                .data_mut(|data| data.insert_temp(meta_id, (drag_resp.id, rect)));
            super::focus::paint_response_focus_ring(
                ui,
                &drag_resp,
                theme::CONTROL_CORNER_RADIUS,
                tokens,
                false,
            );
            drag_resp
        })
        .inner;
    (response, wheel_changed || arrow_changed)
}

/// Renders a selectable option button and reports `(response, selection_changed)`.
pub(crate) fn choice_button(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    selected: bool,
    label: &str,
    tooltip: &str,
) -> (egui::Response, bool) {
    let response = with_selectable_style(ui, tokens, selected, |ui| {
        attach_tooltip(super::buttons::standard_button(ui, label), tooltip)
    });
    let changed = response.clicked() && !selected;
    (response, changed)
}
