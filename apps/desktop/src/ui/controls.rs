//! Selectable styles, checkboxes and level controls.

use super::scroll;
use crate::perf::{tooltip::attach_tooltip, wheel::absorb_wheel_step};
use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Rect, Stroke};
use std::ops::RangeInclusive;

/// Width of numeric controls in the editor footer and preview header.
pub(crate) const NUMERIC_CONTROL_WIDTH: f32 = 76.0;

/// Output returned by numeric controls supporting two-mode keyboard adjust and edit interaction.
pub(crate) struct NumericControlOutput {
    /// Underlying `DragValue` widget response.
    pub(crate) response: egui::Response,
    /// Outer focusable ID registered in keyboard zone navigation (Mode A).
    pub(crate) focus_id: egui::Id,
    /// Whether the numeric value changed via drag, typing, wheel, arrows, or `Esc` revert.
    pub(crate) changed: bool,
    /// Whether hover mouse-wheel stepping changed the value this frame.
    pub(crate) wheel_changed: bool,
}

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
) -> NumericControlOutput {
    let steps = scroll::ZOOM_STEPS_PER_UNIT;
    level_drag_value(
        ui,
        tokens,
        id_salt,
        f64::from(1.0 / NUMERIC_CONTROL_WIDTH),
        steps,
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

/// Renders a Krita-style left-filled `DragValue` with two-mode keyboard adjust/edit handling
/// and optional hover mouse-wheel stepping.
#[allow(clippy::too_many_arguments)]
pub(crate) fn level_drag_value(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    id_salt: &str,
    speed: f64,
    key_steps_per_unit: f64,
    wheel_steps_per_unit: Option<f64>,
    range: RangeInclusive<f32>,
    value: &mut f32,
    hover_text: &str,
    add_drag: impl FnOnce(&mut egui::Ui, &mut f32, f64) -> egui::Response,
) -> NumericControlOutput {
    two_mode_drag_value(
        ui,
        tokens,
        id_salt,
        speed,
        key_steps_per_unit,
        wheel_steps_per_unit,
        range,
        value,
        Some(hover_text),
        true,
        add_drag,
    )
}

/// Renders a standard `DragValue` with two-mode keyboard adjust/edit handling and optional wheel stepping.
#[allow(clippy::too_many_arguments)]
pub(crate) fn numeric_drag_value(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    id_salt: &str,
    key_steps_per_unit: f64,
    wheel_steps_per_unit: Option<f64>,
    range: RangeInclusive<f32>,
    value: &mut f32,
    hover_text: Option<&str>,
    add_drag: impl FnOnce(&mut egui::Ui, &mut f32) -> egui::Response,
) -> NumericControlOutput {
    two_mode_drag_value(
        ui,
        tokens,
        id_salt,
        0.0,
        key_steps_per_unit,
        wheel_steps_per_unit,
        range,
        value,
        hover_text,
        false,
        |ui, current, _| add_drag(ui, current),
    )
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

#[allow(clippy::too_many_arguments)]
fn two_mode_drag_value(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    id_salt: &str,
    speed: f64,
    key_steps_per_unit: f64,
    wheel_steps_per_unit: Option<f64>,
    range: RangeInclusive<f32>,
    value: &mut f32,
    hover_text: Option<&str>,
    paint_level_fill: bool,
    add_drag: impl FnOnce(&mut egui::Ui, &mut f32, f64) -> egui::Response,
) -> NumericControlOutput {
    let enabled = ui.is_enabled();
    ui.push_id(id_salt, |ui| {
        without_double_dimming(ui, enabled, |_| {});
        ui.style_mut().explanation_tooltips = false;
        let ctx = ui.ctx().clone();
        let focus_id = ui.scope_id().with("numeric-focus");
        let meta_id = ui.scope_id().with("level-meta");
        let manual_edit_id = ui.scope_id().with("numeric-manual-edit");
        let drag_id = ui.next_auto_id();

        let pre_edit_value = *value;
        let mut arrow_changed = false;
        let mut wheel_changed = false;
        let mut reverted = false;
        let focus_has = enabled && ui.memory(|mem| mem.has_focus(focus_id));
        let drag_has_focus = enabled && ui.memory(|mem| mem.has_focus(drag_id));
        let saved_manual_value = ctx.data(|data| data.get_temp::<f32>(manual_edit_id));

        if !enabled {
            if saved_manual_value.is_some() {
                ctx.data_mut(|data| data.remove::<f32>(manual_edit_id));
                super::focus::set_numeric_manual_edit_id(&ctx, None);
            }
        } else if focus_has && !drag_has_focus {
            ui.memory_mut(|mem| {
                mem.set_focus_lock_filter(
                    focus_id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        tab: false,
                        escape: false,
                    },
                );
            });
            let (up, right, down, left) = ui.input_mut(|input| {
                (
                    input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                    input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
                    input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                    input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                )
            });
            let arrow_steps = (up + right) as i32 - (down + left) as i32;
            if arrow_steps != 0 {
                let previous = *value;
                *value = scroll::step_snapped_value(
                    *value,
                    arrow_steps,
                    key_steps_per_unit,
                    range.clone(),
                );
                arrow_changed = *value != previous;
                ui.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
            }
            if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                ctx.data_mut(|data| data.insert_temp(manual_edit_id, *value));
                super::focus::set_numeric_manual_edit_id(&ctx, Some(drag_id));
                ui.memory_mut(|mem| {
                    mem.request_focus(drag_id);
                    mem.set_focus_lock_filter(
                        drag_id,
                        egui::EventFilter {
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            tab: true,
                            escape: true,
                        },
                    );
                });
                ctx.request_repaint();
            }
        }

        let mut escape_target_value = None;
        let mut enter_pressed_in_manual = false;
        if enabled && (drag_has_focus || saved_manual_value.is_some()) {
            let escape_pressed = ui.input(|input| {
                input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::Escape,
                            pressed: true,
                            modifiers,
                            ..
                        } if modifiers.is_none()
                    )
                })
            });
            if escape_pressed {
                escape_target_value = Some(saved_manual_value.unwrap_or(pre_edit_value));
                ui.memory_mut(|mem| {
                    mem.request_focus(focus_id);
                    mem.move_focus(egui::FocusDirection::None);
                });
                ctx.request_repaint();
            } else if drag_has_focus {
                enter_pressed_in_manual = ui.input(|input| {
                    input.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::Key {
                                key: egui::Key::Enter,
                                pressed: true,
                                modifiers,
                                ..
                            } if modifiers.is_none()
                        )
                    })
                });
                if !enter_pressed_in_manual {
                    // Trap Tab and stray directional focus changes on the initial manual-edit frame
                    // before set_focus_lock_filter takes effect at the next begin_pass.
                    let _ = ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                            || input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)
                    });
                    ui.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
                }
            }
        }

        if enabled
            && !drag_has_focus
            && escape_target_value.is_none()
            && !super::focus::is_numeric_manual_edit_active(&ctx)
        {
            if let Some(steps_per_unit) = wheel_steps_per_unit {
                if let Some(widget_rect) = ctx.data(|data| data.get_temp::<Rect>(meta_id)) {
                    if ui.rect_contains_pointer(widget_rect) {
                        let wheel_y: f32 = ctx.input(|input| {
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
                            absorb_wheel_step(&ctx);
                        }
                    }
                }
            }
        }

        let level_slots = if paint_level_fill {
            let track_idx = ui.painter().add(egui::Shape::Noop);
            let fill_idx = ui.painter().add(egui::Shape::Noop);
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
            Some((track_idx, fill_idx))
        } else {
            None
        };

        let raw_drag_resp = add_drag(ui, value, speed);
        let drag_resp = if let Some(tooltip) = hover_text {
            attach_tooltip(raw_drag_resp, tooltip)
        } else {
            raw_drag_resp
        };
        let rect = drag_resp.rect;

        if let Some(saved_value) = escape_target_value {
            ui.input_mut(|input| {
                let _ = input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            });
            *value = saved_value;
            reverted = *value != pre_edit_value;
            ctx.data_mut(|data| data.remove::<f32>(manual_edit_id));
            super::focus::set_numeric_manual_edit_id(&ctx, None);
            super::focus::set_keyboard_focus_visible(&ctx, true);
            ctx.request_repaint();
        } else if enabled && (enter_pressed_in_manual || drag_resp.lost_focus()) {
            ctx.data_mut(|data| data.remove::<f32>(manual_edit_id));
            super::focus::set_numeric_manual_edit_id(&ctx, None);
            if enter_pressed_in_manual {
                ui.input_mut(|input| {
                    let _ = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                });
                ui.memory_mut(|mem| mem.request_focus(focus_id));
                ctx.request_repaint();
            }
        } else if enabled && drag_resp.has_focus() {
            if saved_manual_value.is_none() {
                ctx.data_mut(|data| data.insert_temp(manual_edit_id, pre_edit_value));
            }
            // Re-apply after add_drag because TextEdit::show resets escape: false.
            ui.memory_mut(|mem| {
                mem.set_focus_lock_filter(
                    drag_id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        tab: true,
                        escape: true,
                    },
                );
            });
            super::focus::set_numeric_manual_edit_id(&ctx, Some(drag_id));
        } else if saved_manual_value.is_some() {
            ctx.data_mut(|data| data.remove::<f32>(manual_edit_id));
            super::focus::set_numeric_manual_edit_id(&ctx, None);
        }

        if let Some((track_idx, fill_idx)) = level_slots {
            paint_level_bar(
                ui,
                tokens,
                enabled,
                drag_resp.hovered(),
                rect,
                *value,
                range,
                track_idx,
                fill_idx,
            );
        }

        ui.interact(rect, focus_id, egui::Sense::focusable_noninteractive());
        ctx.data_mut(|data| data.insert_temp(meta_id, rect));

        if enabled
            && super::focus::is_keyboard_focus_visible(&ctx)
            && (ui.memory(|mem| mem.has_focus(focus_id)) || drag_resp.has_focus())
        {
            super::focus::paint_focus_ring(ui, rect, theme::CONTROL_CORNER_RADIUS, tokens, false);
        }

        let changed = drag_resp.changed() || wheel_changed || arrow_changed || reverted;
        NumericControlOutput {
            response: drag_resp,
            focus_id,
            changed,
            wheel_changed,
        }
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
fn paint_level_bar(
    ui: &egui::Ui,
    tokens: ThemeTokens,
    enabled: bool,
    response_hovered: bool,
    rect: Rect,
    value: f32,
    range: RangeInclusive<f32>,
    track_idx: egui::layers::ShapeIdx,
    fill_idx: egui::layers::ShapeIdx,
) {
    let hovered = enabled && response_hovered;
    let fraction = if *range.end() > *range.start() {
        ((value - *range.start()) / (*range.end() - *range.start())).clamp(0.0, 1.0)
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_press(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn has_focus_ring(output: &egui::FullOutput, rect: Rect, color: egui::Color32) -> bool {
        output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => {
                shape.stroke.width >= 2.0
                    && shape.stroke.color == color
                    && shape.rect.intersects(rect)
            }
            _ => false,
        })
    }

    struct HarnessState {
        level_val: f32,
        plain_val: f32,
        level_ctrl_id: egui::Id,
        level_drag_id: egui::Id,
        plain_ctrl_id: egui::Id,
        level_rect: Rect,
        plain_rect: Rect,
        last_level_changed: bool,
        last_plain_changed: bool,
    }

    fn run_harness_frame(
        ctx: &egui::Context,
        tokens: ThemeTokens,
        state: &mut HarnessState,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320.0, 120.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                ui.horizontal(|ui| {
                    let level_out = level_drag_value(
                        ui,
                        tokens,
                        "test-level",
                        0.1,
                        1.0,
                        Some(1.0),
                        6.0..=72.0,
                        &mut state.level_val,
                        "Adjust",
                        |ui, current, speed| {
                            ui.add(egui::DragValue::new(current).range(6.0..=72.0).speed(speed))
                        },
                    );
                    state.level_ctrl_id = level_out.focus_id;
                    state.level_drag_id = level_out.response.id;
                    state.level_rect = level_out.response.rect;
                    state.last_level_changed = level_out.changed;

                    let plain_out = numeric_drag_value(
                        ui,
                        tokens,
                        "test-plain",
                        1.0,
                        None,
                        4.0..=72.0,
                        &mut state.plain_val,
                        None,
                        |ui, current| {
                            ui.add(egui::DragValue::new(current).range(4.0..=72.0).speed(0.5))
                        },
                    );
                    state.plain_ctrl_id = plain_out.focus_id;
                    state.plain_rect = plain_out.response.rect;
                    state.last_plain_changed = plain_out.changed;
                });
            },
        );
        output.textures_delta.clear();
        output
    }

    #[test]
    fn two_mode_level_and_numeric_controls_support_adjust_commit_and_escape_revert() {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let tokens = ThemeTokens::for_mode(false);
        crate::ui::focus::set_frame_tokens(&ctx, tokens);
        crate::ui::focus::set_keyboard_focus_visible(&ctx, true);

        let mut state = HarnessState {
            level_val: 12.0,
            plain_val: 14.0,
            level_ctrl_id: egui::Id::NULL,
            level_drag_id: egui::Id::NULL,
            plain_ctrl_id: egui::Id::NULL,
            level_rect: Rect::NOTHING,
            plain_rect: Rect::NOTHING,
            last_level_changed: false,
            last_plain_changed: false,
        };

        // Initial render has no focus ring and no manual edit active.
        let idle = run_harness_frame(&ctx, tokens, &mut state, vec![]);
        assert!(!has_focus_ring(&idle, state.level_rect, tokens.accent));
        assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));

        // Mode A on level control: focus_id focused (NOT drag_id), focus ring visible, arrows step.
        ctx.memory_mut(|mem| mem.request_focus(state.level_ctrl_id));
        let mode_a = run_harness_frame(&ctx, tokens, &mut state, vec![]);
        assert!(ctx.memory(|mem| mem.has_focus(state.level_ctrl_id)));
        assert!(!ctx.memory(|mem| mem.has_focus(state.level_drag_id)));
        assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
        assert!(has_focus_ring(&mode_a, state.level_rect, tokens.accent));

        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        );
        assert_eq!(state.level_val, 13.0);
        assert!(state.last_level_changed);
        assert!(ctx.memory(|mem| mem.has_focus(state.level_ctrl_id)));

        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        );
        assert_eq!(state.level_val, 14.0);
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::ArrowDown, egui::Modifiers::NONE)],
        );
        assert_eq!(state.level_val, 13.0);
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::ArrowLeft, egui::Modifiers::NONE)],
        );
        assert_eq!(state.level_val, 12.0);
        assert!(ctx.memory(|mem| mem.has_focus(state.level_ctrl_id)));

        // Enter transitions to Mode B (drag_id focused); immediate Escape reverts and returns to Mode A.
        let entered_manual = run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(entered_manual.viewport_output[&egui::ViewportId::ROOT]
            .repaint_delay
            .is_zero());
        assert!(ctx.memory(|mem| mem.has_focus(state.level_drag_id)));
        assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
        let escaped_immediate = run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(escaped_immediate.viewport_output[&egui::ViewportId::ROOT]
            .repaint_delay
            .is_zero());
        assert_eq!(state.level_val, 12.0);
        assert!(!state.last_level_changed);
        assert!(ctx.memory(|mem| mem.has_focus(state.level_ctrl_id)));
        assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
        assert!(has_focus_ring(
            &escaped_immediate,
            state.level_rect,
            tokens.accent
        ));

        // Enter -> type "28" -> Escape reverts back to 12.0 and signals changed=true so callers sync.
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(ctx.memory(|mem| mem.has_focus(state.level_drag_id)));
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![egui::Event::Text("28".into())],
        );
        assert_eq!(state.level_val, 28.0);
        // Tab is trapped while editing in Mode B.
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Tab, egui::Modifiers::NONE)],
        );
        assert!(ctx.memory(|mem| mem.has_focus(state.level_drag_id)));
        let escaped_typed = run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(escaped_typed.viewport_output[&egui::ViewportId::ROOT]
            .repaint_delay
            .is_zero());
        assert_eq!(state.level_val, 12.0);
        assert!(state.last_level_changed);
        assert!(ctx.memory(|mem| mem.has_focus(state.level_ctrl_id)));
        assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
        assert!(has_focus_ring(
            &escaped_typed,
            state.level_rect,
            tokens.accent
        ));

        // Enter -> type "36" -> Enter commits 36.0 and returns focus to Mode A (focus_id).
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![egui::Event::Text("36".into())],
        );
        let committed = run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(committed.viewport_output[&egui::ViewportId::ROOT]
            .repaint_delay
            .is_zero());
        assert_eq!(state.level_val, 36.0);
        assert!(ctx.memory(|mem| mem.has_focus(state.level_ctrl_id)));
        assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
        assert!(has_focus_ring(&committed, state.level_rect, tokens.accent));

        // Plain numeric_drag_value supports the same Mode A / Mode B contract without wheel stepping.
        ctx.memory_mut(|mem| mem.request_focus(state.plain_ctrl_id));
        let plain_a = run_harness_frame(&ctx, tokens, &mut state, vec![]);
        assert!(has_focus_ring(&plain_a, state.plain_rect, tokens.accent));
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        );
        assert_eq!(state.plain_val, 15.0);
        assert!(state.last_plain_changed);
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![egui::Event::Text("42".into())],
        );
        assert_eq!(state.plain_val, 42.0);
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert_eq!(state.plain_val, 15.0);
        assert!(state.last_plain_changed);
        assert!(ctx.memory(|mem| mem.has_focus(state.plain_ctrl_id)));

        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![egui::Event::Text("22".into())],
        );
        run_harness_frame(
            &ctx,
            tokens,
            &mut state,
            vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(state.plain_val, 22.0);
        assert!(ctx.memory(|mem| mem.has_focus(state.plain_ctrl_id)));
    }
}
