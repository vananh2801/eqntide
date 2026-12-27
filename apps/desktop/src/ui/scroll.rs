//! Shared mouse-wheel, scroll-chaining suppression, styled scroll-area, and snapped stepping helpers.

use crate::theme::{self, ThemeTokens};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::ops::{Range, RangeInclusive};

const HORIZONTAL_OVERFLOW_STRIP_WIDTH: f32 = 12.0;
const HORIZONTAL_OVERFLOW_FADE_WIDTH: f32 = 14.0;

const CONSUMED_WHEEL: &str = "consumed-wheel-motion";
const MENU_MOTION_ID: &str = "menu-motion";

/// Discrete controls already applied raw wheel input, including steps at their limits.
pub(crate) fn mark_wheel_consumed(ctx: &egui::Context) {
    if ctx.input(|input| input.is_scrolling()) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(CONSUMED_WHEEL), true));
    }
}

/// Ends residual smoothing once, before processing any new input in this batch.
pub(crate) fn take_consumed_wheel(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| data.remove_temp::<bool>(egui::Id::unique(CONSUMED_WHEEL)))
        .unwrap_or(false)
}

/// Clears `smooth_scroll_delta.y` so inner controls or scroll boxes do not chain to outer scroll areas.
pub(crate) fn suppress_scroll_delta_y(ctx: &egui::Context) {
    ctx.input_mut(|input| {
        input.smooth_scroll_delta.y = 0.0;
    });
}

/// An unconsumed vertical delta at a list limit would keep smoothing for no visible work.
pub(crate) fn stop_blocked_wheel<Out>(
    ui: &egui::Ui,
    output: &egui::scroll_area::ScrollAreaOutput<Out>,
) {
    let delta = ui.input(|input| input.smooth_scroll_delta().y);
    if delta == 0.0 || !ui.is_enabled() || !ui.rect_contains_pointer(output.inner_rect) {
        return;
    }
    let offset = output.state.clamped_offset().y;
    let limit = (output.content_size.y - output.inner_rect.height()).max(0.0);
    if (delta > 0.0 && offset <= 0.0) || (delta < 0.0 && offset >= limit) {
        suppress_scroll_delta_y(ui.ctx());
        mark_wheel_consumed(ui.ctx());
    }
}

/// Keeps wheel smoothing from following the pointer out of a menu or surviving its dismissal.
pub(crate) fn record_menu_motion(
    response: &egui::Response,
    popup_id: Option<egui::Id>,
    delta: f32,
) {
    if delta != 0.0 && response.contains_pointer() {
        let ctx = &response.ctx;
        let owner = MenuMotion {
            rect: response.rect,
            layer: response.layer_id,
            pass: ctx.cumulative_pass_nr(),
            popup_id,
        };
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(MENU_MOTION_ID), owner));
    }
}

/// Discards only the previous menu's remainder before fresh wheel events.
pub(crate) fn left_scrolling_menu(ctx: &egui::Context, raw: &egui::RawInput) -> bool {
    let Some(motion) =
        ctx.data(|data| data.get_temp::<MenuMotion>(egui::Id::unique(MENU_MOTION_ID)))
    else {
        return false;
    };
    if motion.pass.saturating_add(1) != ctx.cumulative_pass_nr() || !raw.focused {
        return false;
    }
    if motion
        .popup_id
        .is_some_and(|popup_id| !egui::Popup::is_id_open(ctx, popup_id))
    {
        return true;
    }
    let mut pointer = ctx.input(|input| input.pointer.hover_pos());
    for event in &raw.events {
        match event {
            egui::Event::PointerMoved(position) => pointer = Some(*position),
            egui::Event::PointerGone => return true,
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            }
            | egui::Event::PointerButton { .. } => return true,
            _ => {}
        }
    }
    !pointer.is_some_and(|position| {
        motion.rect.contains(position) && ctx.layer_id_at(position) == Some(motion.layer)
    })
}

/// Returns `true` when `popup_id` was scrolling on the previous pass and closed before showing.
pub(crate) fn closed_scrolling_menu(ctx: &egui::Context, popup_id: egui::Id) -> bool {
    let Some(motion) =
        ctx.data(|data| data.get_temp::<MenuMotion>(egui::Id::unique(MENU_MOTION_ID)))
    else {
        return false;
    };
    motion.pass.saturating_add(1) == ctx.cumulative_pass_nr()
        && motion.popup_id == Some(popup_id)
        && !egui::Popup::is_id_open(ctx, popup_id)
}

/// Renders `scroll_area` with canvas-matched scrollbar styling while preserving inner widget visuals.
pub(crate) fn show_styled_scroll_area<Out>(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    scroll_area: egui::ScrollArea,
    add_contents: impl FnOnce(&mut egui::Ui) -> Out,
) -> egui::scroll_area::ScrollAreaOutput<Out> {
    let inner_visuals = ui.visuals().clone();
    let output = ui
        .scope(|ui| {
            theme::apply_scrollbar_spacing(ui.spacing_mut());
            tokens.scrollbar_colors().apply_to_visuals(ui.visuals_mut());
            scroll_area.show(ui, |ui| {
                *ui.visuals_mut() = inner_visuals;
                add_contents(ui)
            })
        })
        .inner;
    stop_blocked_wheel(ui, &output);
    output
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
    let output = ui
        .scope(|ui| {
            theme::apply_scrollbar_spacing(ui.spacing_mut());
            tokens.scrollbar_colors().apply_to_visuals(ui.visuals_mut());
            scroll_area.show_rows(ui, row_height_sans_spacing, total_rows, |ui, row_range| {
                *ui.visuals_mut() = inner_visuals.clone();
                add_contents(ui, row_range)
            })
        })
        .inner;
    stop_blocked_wheel(ui, &output);
    output
}

/// Returns the uniform single-line height of a selectable button row without `item_spacing.y`.
pub(crate) fn button_row_height(ui: &egui::Ui) -> f32 {
    (ui.text_style_height(&egui::TextStyle::Button) + ui.spacing().button_padding.y * 2.0)
        .max(ui.spacing().interact_size.y)
}

/// Scrolls a `show_rows` viewport so virtual row `selected` is visible even when off-screen.
pub(crate) fn scroll_to_virtual_row(
    ui: &mut egui::Ui,
    row_start: usize,
    selected: usize,
    row_height_sans_spacing: f32,
) {
    let row_stride = row_height_sans_spacing + ui.spacing().item_spacing.y;
    let selected_top =
        ui.max_rect().top() + (selected as isize - row_start as isize) as f32 * row_stride;
    let selected_rect = Rect::from_min_size(
        Pos2::new(ui.max_rect().left(), selected_top),
        Vec2::new(ui.max_rect().width().max(1.0), row_height_sans_spacing),
    );
    ui.scroll_to_rect(selected_rect, None);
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
    mark_wheel_consumed(ui.ctx());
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

/// Paints solid chevron strips and adjacent fade gradients on clipped horizontal scroll edges,
/// blocking pointer hover and clicks on the opaque chevron strips over covered widgets underneath.
pub(crate) fn paint_horizontal_overflow_fades(
    ui: &mut egui::Ui,
    id_base: egui::Id,
    viewport: Rect,
    fade_color: Color32,
    arrow_color: Color32,
    offset: f32,
    max_offset: f32,
) {
    let half_width = viewport.width() * 0.5;
    let strip_width = HORIZONTAL_OVERFLOW_STRIP_WIDTH.min(half_width);
    let fade_width = HORIZONTAL_OVERFLOW_FADE_WIDTH.min((half_width - strip_width).max(0.0));
    if strip_width <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(viewport);
    let center_y = viewport.center().y;
    let left_strip = (offset > 0.5).then(|| {
        let solid_rect = Rect::from_min_max(
            viewport.min,
            Pos2::new(viewport.left() + strip_width, viewport.bottom()),
        );
        painter.rect_filled(solid_rect, 0.0, fade_color);
        if fade_width > 0.0 {
            let fade_rect = Rect::from_min_max(
                Pos2::new(solid_rect.right(), viewport.top()),
                Pos2::new(solid_rect.right() + fade_width, viewport.bottom()),
            );
            paint_horizontal_fade_quad(&painter, fade_rect, fade_color, Color32::TRANSPARENT);
        }
        paint_overflow_chevron(
            &painter,
            Pos2::new(solid_rect.center().x, center_y),
            false,
            arrow_color,
        );
        solid_rect
    });
    let right_strip = (offset < max_offset - 0.5).then(|| {
        let solid_rect = Rect::from_min_max(
            Pos2::new(viewport.right() - strip_width, viewport.top()),
            viewport.max,
        );
        painter.rect_filled(solid_rect, 0.0, fade_color);
        if fade_width > 0.0 {
            let fade_rect = Rect::from_min_max(
                Pos2::new(solid_rect.left() - fade_width, viewport.top()),
                Pos2::new(solid_rect.left(), viewport.bottom()),
            );
            paint_horizontal_fade_quad(&painter, fade_rect, Color32::TRANSPARENT, fade_color);
        }
        paint_overflow_chevron(
            &painter,
            Pos2::new(solid_rect.center().x, center_y),
            true,
            arrow_color,
        );
        solid_rect
    });
    if let Some(left_rect) = left_strip {
        ui.interact(
            left_rect,
            id_base.with("left-overflow-strip"),
            egui::Sense::click(),
        );
    }
    if let Some(right_rect) = right_strip {
        ui.interact(
            right_rect,
            id_base.with("right-overflow-strip"),
            egui::Sense::click(),
        );
    }
}

#[derive(Clone, Copy)]
struct MenuMotion {
    rect: Rect,
    layer: egui::LayerId,
    pass: u64,
    popup_id: Option<egui::Id>,
}

fn paint_overflow_chevron(
    painter: &egui::Painter,
    center: Pos2,
    point_right: bool,
    color: Color32,
) {
    let dir = if point_right { 1.0 } else { -1.0 };
    let tip_x = center.x + dir * 2.25;
    let tail_x = center.x - dir * 2.25;
    let half_height = 4.5;
    painter.add(egui::Shape::line(
        vec![
            Pos2::new(tail_x, center.y - half_height),
            Pos2::new(tip_x, center.y),
            Pos2::new(tail_x, center.y + half_height),
        ],
        egui::Stroke::new(1.5, color),
    ));
}

fn paint_horizontal_fade_quad(
    painter: &egui::Painter,
    rect: Rect,
    left_color: Color32,
    right_color: Color32,
) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left_color);
    mesh.colored_vertex(rect.right_top(), right_color);
    mesh.colored_vertex(rect.right_bottom(), right_color);
    mesh.colored_vertex(rect.left_bottom(), left_color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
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
