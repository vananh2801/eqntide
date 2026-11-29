//! Shared mouse-wheel, scroll-chaining suppression, styled scroll-area, and snapped stepping helpers.

use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Vec2};
use std::ops::{Range, RangeInclusive};

/// Clears `smooth_scroll_delta.y` so inner controls or scroll boxes do not chain to outer scroll areas.
pub(crate) fn suppress_scroll_delta_y(ctx: &egui::Context) {
    ctx.input_mut(|input| {
        input.smooth_scroll_delta.y = 0.0;
    });
}

/// Renders `scroll_area` with canvas-matched scrollbar styling while preserving inner widget visuals.
pub(crate) fn show_styled_scroll_area<Out>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    scroll_area: egui::ScrollArea,
    add_contents: impl FnOnce(&mut egui::Ui) -> Out,
) -> egui::scroll_area::ScrollAreaOutput<Out> {
    let inner_visuals = ui.visuals().clone();
    ui.scope(|ui| {
        theme::apply_scrollbar_spacing(ui.spacing_mut());
        tokens.scrollbar_colors().apply_to_visuals(ui.visuals_mut());
        scroll_area.show(ui, |ui| {
            *ui.visuals_mut() = inner_visuals;
            add_contents(ui)
        })
    })
    .inner
}

/// Renders a row-virtualized `scroll_area` with canvas-matched scrollbar styling while preserving inner widget visuals.
pub(crate) fn show_styled_scroll_rows<Out>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    scroll_area: egui::ScrollArea,
    row_height_sans_spacing: f32,
    total_rows: usize,
    mut add_contents: impl FnMut(&mut egui::Ui, Range<usize>) -> Out,
) -> egui::scroll_area::ScrollAreaOutput<Out> {
    let inner_visuals = ui.visuals().clone();
    ui.scope(|ui| {
        theme::apply_scrollbar_spacing(ui.spacing_mut());
        tokens.scrollbar_colors().apply_to_visuals(ui.visuals_mut());
        scroll_area.show_rows(ui, row_height_sans_spacing, total_rows, |ui, row_range| {
            *ui.visuals_mut() = inner_visuals.clone();
            add_contents(ui, row_range)
        })
    })
    .inner
}

/// Applies discrete `steps` to `current`, snapping to `steps_per_unit` within `range`.
pub(crate) fn step_snapped_value(
    current: f32,
    steps: i32,
    steps_per_unit: f64,
    range: RangeInclusive<f32>,
) -> f32 {
    let step = 1.0 / steps_per_unit;
    let next = f64::from(current) + f64::from(steps) * step;
    let snapped = ((next * steps_per_unit).round() / steps_per_unit) as f32;
    snapped.clamp(*range.start(), *range.end())
}

/// Applies a raw vertical mouse-wheel `delta_y` step (sign-based) snapped to `steps_per_unit`.
pub(crate) fn step_snapped_wheel_delta(
    current: f32,
    wheel_y: f32,
    steps_per_unit: f64,
    range: RangeInclusive<f32>,
) -> f32 {
    let step = 1.0 / steps_per_unit;
    let next = f64::from(current) + f64::from(wheel_y.signum()) * step;
    let snapped = ((next * steps_per_unit).round() / steps_per_unit) as f32;
    snapped.clamp(*range.start(), *range.end())
}

/// Consumes `Ctrl/Cmd+Wheel` scroll events and returns signed discrete step counts.
pub(crate) fn ctrl_wheel_steps(ui: &egui::Ui, accum_id: egui::Id) -> i32 {
    const POINT_STEP_THRESHOLD: f32 = 16.0;
    let (has_ctrl_wheel, discrete_steps, point_delta) = ui.ctx().input(|input| {
        let frame_ctrl = input.modifiers.ctrl || input.modifiers.command;
        let mut has_ctrl_wheel = false;
        let mut discrete_steps = 0_i32;
        let mut point_delta = 0.0_f32;
        for event in &input.raw.events {
            if let egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } = event
            {
                let ctrl_held = frame_ctrl || modifiers.ctrl || modifiers.command;
                if ctrl_held && delta.y.abs() > f32::EPSILON {
                    has_ctrl_wheel = true;
                    match unit {
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                            discrete_steps += delta.y.signum() as i32;
                        }
                        egui::MouseWheelUnit::Point => {
                            point_delta += delta.y;
                        }
                    }
                }
            }
        }
        (has_ctrl_wheel, discrete_steps, point_delta)
    });
    if !has_ctrl_wheel {
        return 0;
    }
    ui.ctx().input_mut(|input| {
        input.smooth_scroll_delta = Vec2::ZERO;
    });
    let mut accum = ui
        .ctx()
        .data_mut(|data| data.get_temp::<f32>(accum_id))
        .unwrap_or(0.0);
    if discrete_steps != 0 {
        accum = 0.0;
    }
    if point_delta.abs() > f32::EPSILON {
        if accum * point_delta < 0.0 {
            accum = 0.0;
        }
        accum += point_delta;
    }
    let point_steps = (accum / POINT_STEP_THRESHOLD).trunc() as i32;
    if point_steps != 0 {
        accum -= point_steps as f32 * POINT_STEP_THRESHOLD;
    }
    ui.ctx().data_mut(|data| data.insert_temp(accum_id, accum));
    discrete_steps + point_steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Rect};

    #[test]
    fn styled_scroll_area_applies_canvas_scrollbar_colors_without_recoloring_inner_widgets() {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            let tokens = ThemeTokens::for_mode(dark);
            let scroll_colors = tokens.scrollbar_colors();
            let mut inner_fg = None;
            let mut inner_hovered_fg = None;
            let mut outer_fg_after = None;
            let mut output = egui::FullOutput::default();
            let mut time = 0.0_f64;

            for _ in 0..4 {
                time += 0.25;
                output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 120.0))),
                        time: Some(time),
                        ..Default::default()
                    },
                    |ui| {
                        show_styled_scroll_area(
                            ui,
                            tokens,
                            egui::ScrollArea::vertical()
                                .id_salt("test-styled-scroll")
                                .auto_shrink([false, false]),
                            |ui| {
                                inner_fg = Some(ui.visuals().widgets.inactive.fg_stroke.color);
                                inner_hovered_fg =
                                    Some(ui.visuals().widgets.hovered.fg_stroke.color);
                                for idx in 0..12 {
                                    let _ = ui.button(format!("Item {idx}"));
                                }
                            },
                        );
                        outer_fg_after = Some(ui.visuals().widgets.inactive.fg_stroke.color);
                    },
                );
                output.textures_delta.clear();
            }

            assert_eq!(inner_fg, Some(tokens.text_primary));
            assert_eq!(inner_hovered_fg, Some(tokens.text_primary));
            assert_eq!(outer_fg_after, Some(tokens.text_primary));

            let handle_rects: Vec<Rect> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape)
                        if shape.fill == scroll_colors.inactive
                            && (shape.rect.width() - theme::EDITOR_SCROLLBAR_WIDTH).abs() < 0.5 =>
                    {
                        Some(shape.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(handle_rects.len(), 1);
            let handle_center = handle_rects[0].center();

            time += 0.25;
            let mut hovered = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 120.0))),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(handle_center)],
                    ..Default::default()
                },
                |ui| {
                    show_styled_scroll_area(
                        ui,
                        tokens,
                        egui::ScrollArea::vertical()
                            .id_salt("test-styled-scroll")
                            .auto_shrink([false, false]),
                        |ui| {
                            for idx in 0..12 {
                                let _ = ui.button(format!("Item {idx}"));
                            }
                        },
                    );
                },
            );
            hovered.textures_delta.clear();
            assert!(hovered.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(shape)
                    if shape.fill == scroll_colors.hover
                        && (shape.rect.width() - theme::EDITOR_SCROLLBAR_WIDTH).abs() < 0.5
            )));

            // Verify show_styled_scroll_rows also keeps inner visuals and renders the 6px track.
            let mut row_inner_fg = None;
            let mut rows_out = egui::FullOutput::default();
            for _ in 0..4 {
                time += 0.25;
                rows_out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 120.0))),
                        time: Some(time),
                        events: vec![egui::Event::PointerMoved(Pos2::ZERO)],
                        ..Default::default()
                    },
                    |ui| {
                        show_styled_scroll_rows(
                            ui,
                            tokens,
                            egui::ScrollArea::vertical()
                                .id_salt("test-styled-scroll-rows")
                                .auto_shrink([false, false]),
                            24.0,
                            20,
                            |ui, row_range| {
                                row_inner_fg = Some(ui.visuals().widgets.inactive.fg_stroke.color);
                                for idx in row_range {
                                    ui.label(format!("Row {idx}"));
                                }
                            },
                        );
                    },
                );
                rows_out.textures_delta.clear();
            }
            assert_eq!(row_inner_fg, Some(tokens.text_primary));
            assert!(rows_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(shape)
                    if shape.fill == scroll_colors.inactive
                        && (shape.rect.width() - theme::EDITOR_SCROLLBAR_WIDTH).abs() < 0.5
            )));
        }
    }
}
