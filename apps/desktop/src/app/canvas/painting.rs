//! Canvas painting behavior.

use super::*;
use crate::app::zone_nav::ZoneKind;
use eframe::egui::emath::GuiRounding as _;

impl App {
    /// Renders the central editor workspace: equation canvas and bottom LaTeX source box.
    pub(in crate::app) fn draw_editor(&mut self, ui: &mut egui::Ui) {
        let latex_rect = egui::Panel::bottom("latex-panel")
            .exact_size(LATEX_PANEL_HEIGHT)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                top: CONTENT_PADDING,
                ..Default::default()
            }))
            .show(ui, |ui| self.draw_latex_panel(ui))
            .response
            .rect;
        self.register_zone_rect(ZoneKind::LatexSource, latex_rect);
        let canvas_rect = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                ui.add_enabled_ui(!self.source.draft_dirty, |ui| {
                    self.draw_canvas(ui);
                });
            })
            .response
            .rect;
        self.register_zone_rect(ZoneKind::EquationCanvas, canvas_rect);
        self.sync_editor_focus(ui);
    }

    /// Renders the scrollable interactive equation preview, placeholders, selection, and blinking caret.
    pub(in crate::app) fn draw_canvas(
        &mut self,
        ui: &mut egui::Ui,
    ) -> egui::scroll_area::ScrollAreaOutput<()> {
        self.sync_render(ui.ctx());
        // Keep the preview legible while editing an invalid/pending LaTeX draft,
        // but dim uniformly when disabled by a modal or blocking operation.
        if self.office.busy
            || self.office.pending.is_some()
            || self.matrix_dialog.is_some()
            || self.shortcut_ui.shortcut_conflict.is_some()
        {
            ui.set_opacity(ui.visuals().disabled_alpha());
        } else {
            ui.set_opacity(1.0);
        }
        let height = (ui.available_height() - 2.0 * theme::SPACE_LG).max(12.0);
        let pal = self.active_canvas_palette(ui.visuals().dark_mode);
        let mut command_cursor = None;
        let output = egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(theme::SURFACE_CORNER_RADIUS)
            .stroke(Stroke::NONE)
            .inner_margin(theme::SPACE_LG)
            .show(ui, |ui| {
                Self::configure_canvas_scroll_style(ui, pal);

                let viewport_size =
                    Vec2::new(ui.available_width(), ui.available_height().min(height));
                let viewport_min = ui.next_widget_position();
                let canvas_hit_rect =
                    Rect::from_min_size(viewport_min, viewport_size).expand(theme::SPACE_LG);
                let scroll_id = ui.make_persistent_id(egui::IdSalt::new("formula-scroll"));
                let anchored_zoom =
                    self.canvas_zoom_anchor(ui, canvas_hit_rect, scroll_id)
                        .map(|old_zoom| {
                            let old_offset = egui::scroll_area::State::load(ui.ctx(), scroll_id)
                                .map_or(Vec2::ZERO, |state| state.clamped_offset());
                            let pointer_pos = ui
                                .input(|input| input.pointer.interact_pos())
                                .unwrap_or(viewport_min);
                            let cursor =
                                (pointer_pos - viewport_min).clamp(Vec2::ZERO, viewport_size);
                            (old_zoom, old_offset, cursor)
                        });

                let scale = self.persisted.zoom * 96.0 / 72.0;
                let size = self
                    .canvas_render
                    .rendered
                    .as_ref()
                    .map(|rendered| {
                        Vec2::new(
                            rendered.preview.preview.width_pt * scale,
                            rendered.preview.preview.height_pt * scale,
                        )
                    })
                    .unwrap_or(Vec2::new(60.0, 40.0));
                let content_size = size + Vec2::new(12.0, 20.0);
                let gutter = ui.spacing().scroll.allocated_width();
                // Start with the full viewport so two existing gutters cannot keep each other open.
                let overflows_x = content_size.x > viewport_size.x.ceil();
                let overflows_y = content_size.y > viewport_size.y.ceil();
                let scroll_x = overflows_x
                    || (overflows_y && content_size.x > (viewport_size.x - gutter).ceil());
                let scroll_y = overflows_y
                    || (overflows_x && content_size.y > (viewport_size.y - gutter).ceil());
                let mut scroll_area = egui::ScrollArea::new([scroll_x, scroll_y])
                    .id_salt("formula-scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .max_height(height)
                    .min_scrolled_height(0.0)
                    .auto_shrink([false, false]);
                if let Some((old_zoom, old_offset, cursor_in_viewport)) = anchored_zoom {
                    let effective_viewport = Vec2::new(
                        if scroll_y {
                            (viewport_size.x - gutter).max(1.0)
                        } else {
                            viewport_size.x
                        },
                        if scroll_x {
                            (viewport_size.y - gutter).max(1.0)
                        } else {
                            viewport_size.y
                        },
                    );
                    let next_offset = anchored_canvas_scroll_offset(
                        old_zoom,
                        self.persisted.zoom,
                        old_offset,
                        cursor_in_viewport.min(effective_viewport),
                        content_size,
                        effective_viewport,
                    );
                    scroll_area = scroll_area.scroll_offset(next_offset);
                }
                scroll_area.show_viewport(ui, |ui, viewport| {
                    // Only the formula contributes to scrollable content. Filling the
                    // viewport via allocate_space can round past its width at fractional DPI.
                    let (_, content_rect) = ui.allocate_space(content_size);
                    // Empty canvas space remains clickable without creating overflow.
                    let rect =
                        Rect::from_min_size(content_rect.min, viewport.size().max(content_size));
                    let canvas_id = egui::Id::unique("equation-canvas");
                    let response = ui.interact(rect, canvas_id, egui::Sense::click_and_drag());
                    self.register_zone_control(
                        ZoneKind::EquationCanvas,
                        canvas_id,
                        ui.is_enabled(),
                    );
                    self.set_zone_default(ZoneKind::EquationCanvas, canvas_id);
                    let allow_pointer = !self.blocks_pin_canvas_pointer(ui.ctx());
                    if allow_pointer {
                        let pin_selection_label = self.tr(crate::i18n::TextKey::CanvasPinSelection);
                        response.context_menu(|ui| {
                            if self.document.editor.selected_math().is_some()
                                && ui.button(pin_selection_label).clicked()
                            {
                                self.pin_canvas_context_selection(ui.ctx());
                                ui.close();
                            }
                        });
                    }
                    let canvas_label = self.tr(crate::i18n::TextKey::CanvasEditor);
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, true, canvas_label)
                    });
                    let ppp = ui.ctx().pixels_per_point();
                    let origin = (rect.min + Vec2::new(4.0, 8.0)).round_to_pixels(ppp);
                    if let Some(texture) = &self.canvas_render.texture {
                        let tex_size = texture.size();
                        let is_pixel_matched = self.canvas_render.zoom_reraster_deadline.is_none()
                            && (tex_size[0] as f32 - size.x * ppp).abs() <= 2.0
                            && (tex_size[1] as f32 - size.y * ppp).abs() <= 2.0;
                        let paint_size = if is_pixel_matched {
                            Vec2::new(tex_size[0] as f32, tex_size[1] as f32) / ppp
                        } else {
                            size
                        };
                        ui.painter().image(
                            texture.id(),
                            Rect::from_min_size(origin, paint_size),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            pal.ink,
                        );
                    }
                    if let Some(rendered) = &self.canvas_render.rendered {
                        for slot in &rendered.placeholders {
                            let slot_rect = Rect::from_min_size(
                                origin + Vec2::new(slot.x, slot.y) * scale,
                                Vec2::new(slot.width, slot.height) * scale,
                            );
                            Self::paint_placeholder(ui.painter(), slot_rect, pal);
                        }
                    }
                    let selection_drag = allow_pointer
                        && self.handle_selection_pin_drag(ui, &response, origin, scale);
                    let allow_pointer = allow_pointer && !selection_drag;
                    if allow_pointer && (response.clicked() || response.drag_started()) {
                        response.request_focus();
                    }
                    // Enter/Space also set clicked() for a focused egui widget.
                    // Only a real pointer click may cancel command entry or reposition the caret.
                    let pointer_clicked =
                        allow_pointer && response.clicked_by(egui::PointerButton::Primary);
                    if pointer_clicked || (allow_pointer && response.drag_started()) {
                        self.dismiss_command_input();
                        self.canvas_input.latex_groups.clear();
                        self.canvas_input.expects_latex_group = false;
                    }
                    if allow_pointer && response.drag_started() {
                        if let Some(pos) = ui.input(|input| input.pointer.press_origin()) {
                            if let Some(caret) = self.hit_test_caret(pos, origin, scale) {
                                self.document.editor.set_caret(caret, false);
                            }
                        }
                    }
                    if allow_pointer && (pointer_clicked || response.dragged()) {
                        if let Some(pos) = response.interact_pointer_pos() {
                            if let Some(caret) = self.hit_test_caret(pos, origin, scale) {
                                let extend =
                                    ui.input(|input| input.modifiers.shift) || response.dragged();
                                if self
                                    .document
                                    .editor
                                    .node(caret.node)
                                    .is_some_and(|node| node.is_opaque())
                                {
                                    self.document.editor.select_node(caret.node);
                                } else {
                                    self.document.editor.set_caret(caret, extend);
                                }
                                if response.double_clicked() {
                                    self.document.editor.select_node(caret.node);
                                }
                            }
                        }
                    }
                    if let Some(selection_rect) = self.selection_rect(origin, scale) {
                        ui.painter().rect_filled(
                            selection_rect,
                            theme::MICRO_CORNER_RADIUS,
                            pal.selection_bg,
                        );
                    }
                    let has_canvas_focus =
                        response.has_focus() || ui.memory(|mem| mem.has_focus(response.id));
                    if has_canvas_focus && ui.is_enabled() {
                        ui.memory_mut(|mem| {
                            mem.set_focus_lock_filter(
                                response.id,
                                egui::EventFilter {
                                    tab: true,
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    escape: true,
                                },
                            )
                        });
                        if !self.navigation.keyboard_handled {
                            self.handle_canvas_keyboard(ui);
                            self.sync_render(ui.ctx());
                        }
                        let cursor = self
                            .caret_rect(origin, scale)
                            .unwrap_or(Rect::from_min_size(origin, Vec2::new(1.0, 24.0)));
                        if self.is_canvas_caret_visible(ui) {
                            let ppp = ui.ctx().pixels_per_point();
                            let snap = |coord: f32| (coord * ppp).round() / ppp;
                            let x = snap(cursor.left());
                            let top = snap(cursor.top());
                            let bottom = snap(cursor.bottom());
                            let caret_stroke = Stroke::new(
                                1.5,
                                if self.is_caret_in_text() {
                                    pal.text_caret
                                } else {
                                    pal.caret
                                },
                            );
                            ui.painter().line_segment(
                                [Pos2::new(x, top), Pos2::new(x, bottom)],
                                caret_stroke,
                            );
                            if let Some((left, right)) =
                                self.caret_underline_span(origin, scale, cursor.left())
                            {
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(snap(left), bottom),
                                        Pos2::new(snap(right), bottom),
                                    ],
                                    caret_stroke,
                                );
                            }
                        }
                        ui.output_mut(|out| {
                            out.ime = Some(egui::output::IMEOutput {
                                purpose: egui::IMEPurpose::Normal,
                                rect,
                                cursor_rect: cursor,
                                should_interrupt_composition: false,
                            })
                        });
                        if !self.canvas_input.ime.is_empty() {
                            ui.painter().text(
                                cursor.right_bottom(),
                                egui::Align2::LEFT_TOP,
                                &self.canvas_input.ime,
                                egui::FontId::proportional(18.0),
                                pal.ime_fg,
                            );
                        }
                    } else {
                        self.canvas_input.caret_blink = None;
                    }
                    self.draw_mode_popup(ui, origin, scale);
                    self.navigation.keyboard_handled = false;
                    let canvas_viewport = ui.clip_rect();
                    let cursor = self
                        .caret_rect(origin, scale)
                        .unwrap_or(Rect::from_min_size(origin, Vec2::new(1.0, 24.0)));
                    let visible_caret =
                        crate::ui::popup::clip_caret_to_viewport(cursor, canvas_viewport);
                    self.sync_canvas_pin_caret(visible_caret);
                    command_cursor = Some(visible_caret);
                })
            })
            .inner;
        // Render floating foreground popups outside `formula-scroll` so their internal
        // widgets (such as `TextEdit` cursor tracking) never emit scroll targets into the canvas.
        if let Some(cursor) = command_cursor {
            if self.canvas_input.command_input.is_some() && ui.is_enabled() {
                self.draw_command_popup(ui, cursor);
            }
        }
        self.draw_editor_pin_popup(ui, false);
        output
    }

    /// Renders the synchronized multiline LaTeX source editor panel beneath the canvas.
    pub(in crate::app) fn draw_latex_panel(&mut self, ui: &mut egui::Ui) {
        let latex_id = Self::editor_focus_id(StartupFocus::Latex);
        self.register_zone_control(ZoneKind::LatexSource, latex_id, ui.is_enabled());
        self.set_zone_default(ZoneKind::LatexSource, latex_id);
        self.apply_source_pin_edit(ui.ctx());
        self.handle_source_pin_shortcut(ui);
        if self.is_pin_picker_open() || self.is_source_pin_picker_open() {
            self.source.source_completion.dismiss();
        }
        let pre_input = self.prepare_source_completion_before_edit(ui, latex_id);
        let source_interactive = !self.is_source_pin_picker_open();
        let pal = self.active_canvas_palette(ui.visuals().dark_mode);
        let box_height = ui.available_height().clamp(24.0, LATEX_INPUT_HEIGHT);
        let latex_hit_rect = Rect::from_min_size(
            ui.next_widget_position(),
            Vec2::new(ui.available_width(), box_height),
        );
        if ui.is_enabled() && ui.rect_contains_pointer(latex_hit_rect) {
            let steps = ctrl_wheel_steps(ui, latex_id.with("ctrl-wheel-accum"));
            if steps != 0 {
                let next_font = step_snapped_value(
                    self.persisted.latex_font_pt,
                    steps,
                    2.0,
                    crate::settings::LATEX_FONT_PT_RANGE,
                );
                if (next_font - self.persisted.latex_font_pt).abs() > f32::EPSILON {
                    self.persisted.latex_font_pt = next_font;
                    self.save_wheel_zoom();
                }
            }
        }
        let frame_resp = egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(theme::SURFACE_CORNER_RADIUS)
            .show(ui, |ui| {
                Self::configure_canvas_scroll_style(ui, pal);
                ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                ui.visuals_mut().text_cursor.stroke = Stroke::new(1.5, pal.caret);
                ui.visuals_mut().selection.bg_fill = pal.selection_bg;
                ui.visuals_mut().selection.stroke = Stroke::new(1.0, pal.caret);
                egui::ScrollArea::vertical()
                    .id_salt("latex-scroll")
                    .max_height(box_height)
                    .min_scrolled_height(box_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width();
                        let placeholder = self.tr(crate::i18n::TextKey::CanvasLatexPlaceholder);
                        let output = egui::TextEdit::multiline(&mut self.source.latex)
                            .interactive(source_interactive)
                            .id(latex_id)
                            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                                left: 8,
                                right: 12,
                                top: 6,
                                bottom: 6,
                            }))
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .min_size(Vec2::new(width, box_height))
                            .font(egui::FontId::monospace(self.persisted.latex_font_pt))
                            .text_color(pal.ink)
                            .hint_text(
                                egui::RichText::new(placeholder)
                                    .font(egui::FontId::monospace(self.persisted.latex_font_pt)),
                            )
                            .show(ui);
                        let source_viewport = ui.clip_rect();
                        let shared_caret = self.source.source_completion.sync_caret(
                            &output,
                            source_viewport,
                            self.persisted.latex_font_pt,
                        );
                        self.sync_source_pin_caret(&output, source_viewport, shared_caret);
                        output.response
                    })
                    .inner
            });
        let changed = frame_resp.inner.changed();
        if changed {
            self.mark_source_changed(Instant::now());
        }
        self.sync_source_pin_context(ui, pre_input.typed_for_pin && changed);
        self.update_and_draw_source_completion(ui, latex_id, &frame_resp.inner, changed, pre_input);
        self.draw_editor_pin_popup(ui, true);
    }

    pub(in crate::app::canvas) fn configure_canvas_scroll_style(
        ui: &mut egui::Ui,
        pal: CanvasPalette,
    ) {
        theme::apply_scrollbar_spacing(ui.spacing_mut());
        pal.apply_scrollbar_colors(ui.visuals_mut());
    }

    /// Paints an empty structural slot as an unfilled dashed 1:1 square matching cap height.
    pub(in crate::app) fn paint_placeholder(
        painter: &egui::Painter,
        rect: Rect,
        pal: CanvasPalette,
    ) {
        let side = rect.height().min(rect.width());
        let stroke_w = (side * 0.055).clamp(0.85, 1.5);
        // Strip layout sidebearings and half-stroke thickness so the outer painted dashed
        // square spans `side x side` flush from cap height down to the baseline.
        let horiz_bearing = ((rect.width() - side) * 0.5).max(0.0);
        let vert_bearing = ((rect.height() - side) * 0.5).max(0.0);
        let rect = rect.shrink2(Vec2::new(
            horiz_bearing + stroke_w * 0.5,
            vert_bearing + stroke_w * 0.5,
        ));
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let inner_side = rect.width().min(rect.height());
        let radius = (inner_side * 0.11).clamp(0.8, f32::from(theme::MICRO_CORNER_RADIUS.nw));
        if pal.placeholder_bg.a() > 0 {
            painter.rect_filled(rect, radius, pal.placeholder_bg);
        }
        paint_symmetric_dashed_rounded_rect(
            painter,
            rect,
            radius,
            Stroke::new(stroke_w, pal.placeholder_stroke),
        );
    }
}

fn paint_symmetric_dashed_rounded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    stroke: Stroke,
) {
    let corner_radius = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    let left_cx = rect.left() + corner_radius;
    let right_cx = rect.right() - corner_radius;
    let top_cy = rect.top() + corner_radius;
    let bottom_cy = rect.bottom() - corner_radius;

    let mut loop_pts: Vec<Pos2> = Vec::with_capacity(24);
    let mut push_arc = |center: Pos2, start_angle: f32, end_angle: f32, steps: usize| -> usize {
        for step in 0..=steps {
            let ratio = step as f32 / steps as f32;
            let angle = start_angle + (end_angle - start_angle) * ratio;
            let pt = Pos2::new(
                center.x + corner_radius * angle.cos(),
                center.y + corner_radius * angle.sin(),
            );
            if loop_pts.last().is_none_or(|prev| prev.distance(pt) > 1e-4) {
                loop_pts.push(pt);
            }
        }
        loop_pts.len() - 1
    };

    // Walk clockwise starting at the top-left corner's 45-degree midpoint so every
    // corner and edge receives identical symmetric dash placement.
    let frac_pi_4 = std::f32::consts::FRAC_PI_4;
    let half_pi = std::f32::consts::FRAC_PI_2;
    let pi = std::f32::consts::PI;
    push_arc(Pos2::new(left_cx, top_cy), pi + frac_pi_4, 1.5 * pi, 2);
    let top_right_mid_idx = push_arc(
        Pos2::new(right_cx, top_cy),
        1.5 * pi,
        1.5 * pi + frac_pi_4,
        2,
    );
    push_arc(
        Pos2::new(right_cx, top_cy),
        1.5 * pi + frac_pi_4,
        2.0 * pi,
        2,
    );
    let bottom_right_mid_idx = push_arc(Pos2::new(right_cx, bottom_cy), 0.0, frac_pi_4, 2);
    push_arc(Pos2::new(right_cx, bottom_cy), frac_pi_4, half_pi, 2);
    let bottom_left_mid_idx = push_arc(
        Pos2::new(left_cx, bottom_cy),
        half_pi,
        half_pi + frac_pi_4,
        2,
    );
    push_arc(Pos2::new(left_cx, bottom_cy), half_pi + frac_pi_4, pi, 2);
    push_arc(Pos2::new(left_cx, top_cy), pi, pi + frac_pi_4, 2);

    if loop_pts.len() < 2 {
        return;
    }
    let mut cum_len = Vec::with_capacity(loop_pts.len());
    cum_len.push(0.0);
    for idx in 1..loop_pts.len() {
        let seg_len = loop_pts[idx - 1].distance(loop_pts[idx]);
        cum_len.push(cum_len[idx - 1] + seg_len);
    }
    let total_len = *cum_len.last().unwrap_or(&0.0);
    if total_len <= 0.0 {
        return;
    }

    let side_anchors = [
        0.0,
        cum_len[top_right_mid_idx],
        cum_len[bottom_right_mid_idx],
        cum_len[bottom_left_mid_idx],
        total_len,
    ];
    let mut edge_dashes = Vec::with_capacity(4);
    for idx in 0..4 {
        let edge_start = side_anchors[idx];
        let edge_end = side_anchors[idx + 1];
        let edge_len = edge_end - edge_start;
        let cycles = if edge_len < 13.0 {
            1usize
        } else if edge_len < 26.0 {
            2usize
        } else {
            3usize
        };
        let period = edge_len / cycles as f32;
        let dash = period * 0.58;
        edge_dashes.push(dash);
        for cycle in 1..cycles {
            let center = edge_start + cycle as f32 * period;
            emit_loop_dash_span(
                painter,
                &loop_pts,
                &cum_len,
                center - dash * 0.5,
                center + dash * 0.5,
                stroke,
            );
        }
    }

    // Emit the 4 corner brackets wrapping symmetrically around each corner midpoint.
    for idx in 0..4 {
        let corner_pos = side_anchors[idx];
        let prev_half = edge_dashes[(idx + 3) % 4] * 0.5;
        let next_half = edge_dashes[idx] * 0.5;
        if idx == 0 {
            emit_loop_dash_span(
                painter,
                &loop_pts,
                &cum_len,
                total_len - prev_half,
                total_len,
                stroke,
            );
            emit_loop_dash_span(painter, &loop_pts, &cum_len, 0.0, next_half, stroke);
        } else {
            emit_loop_dash_span(
                painter,
                &loop_pts,
                &cum_len,
                corner_pos - prev_half,
                corner_pos + next_half,
                stroke,
            );
        }
    }
}

fn emit_loop_dash_span(
    painter: &egui::Painter,
    loop_pts: &[Pos2],
    cum_len: &[f32],
    start_s: f32,
    end_s: f32,
    stroke: Stroke,
) {
    let total_len = *cum_len.last().unwrap_or(&0.0);
    let span_start = start_s.clamp(0.0, total_len);
    let span_end = end_s.clamp(0.0, total_len);
    if span_end <= span_start + 1e-4 {
        return;
    }
    for idx in 0..loop_pts.len() - 1 {
        let seg_start = cum_len[idx];
        let seg_end = cum_len[idx + 1];
        let seg_len = seg_end - seg_start;
        if seg_len <= 1e-5 || seg_end <= span_start || seg_start >= span_end {
            continue;
        }
        let ratio_a = ((span_start - seg_start) / seg_len).clamp(0.0, 1.0);
        let ratio_b = ((span_end - seg_start) / seg_len).clamp(0.0, 1.0);
        if ratio_b <= ratio_a + 1e-4 {
            continue;
        }
        let pt_a = loop_pts[idx].lerp(loop_pts[idx + 1], ratio_a);
        let pt_b = loop_pts[idx].lerp(loop_pts[idx + 1], ratio_b);
        painter.line_segment([pt_a, pt_b], stroke);
    }
}
