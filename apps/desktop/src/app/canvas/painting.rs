//! Canvas painting behavior.

use super::*;

impl App {
    /// Renders the central editor workspace: equation canvas and bottom LaTeX source box.
    pub(in crate::app) fn draw_editor(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("latex-panel")
            .exact_size(LATEX_PANEL_HEIGHT)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                top: CONTENT_PADDING,
                ..Default::default()
            }))
            .show(ui, |ui| self.draw_latex_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                ui.add_enabled_ui(!self.draft_dirty, |ui| {
                    self.draw_canvas(ui);
                });
            });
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
        if self.busy
            || self.pending.is_some()
            || self.matrix_dialog.is_some()
            || self.shortcut_conflict.is_some()
        {
            ui.set_opacity(ui.visuals().disabled_alpha());
        } else {
            ui.set_opacity(1.0);
        }
        let height = (ui.available_height() - 2.0 * theme::SPACE_LG).max(12.0);
        let pal = self.active_canvas_palette(ui.visuals().dark_mode);
        egui::Frame::new()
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
                let mut anchored_zoom = None;
                if ui.is_enabled() && ui.rect_contains_pointer(canvas_hit_rect) {
                    let steps = ctrl_wheel_steps(ui, scroll_id.with("ctrl-wheel-accum"));
                    if steps != 0 {
                        let old_zoom = self.zoom;
                        let new_zoom =
                            step_snapped_value(old_zoom, steps, 10.0, crate::settings::ZOOM_RANGE);
                        if (new_zoom - old_zoom).abs() > f32::EPSILON {
                            let old_offset = egui::scroll_area::State::load(ui.ctx(), scroll_id)
                                .map_or(Vec2::ZERO, |state| state.clamped_offset());
                            let pointer_pos = ui
                                .ctx()
                                .input(|input| input.pointer.interact_pos())
                                .unwrap_or(viewport_min);
                            let cursor_in_viewport =
                                (pointer_pos - viewport_min).clamp(Vec2::ZERO, viewport_size);
                            anchored_zoom = Some((old_zoom, old_offset, cursor_in_viewport));
                            self.zoom = new_zoom;
                            self.persisted.zoom = new_zoom;
                            self.settings_dirty = true;
                            ui.ctx().request_repaint();
                        }
                    }
                }

                let scale = self.zoom * 96.0 / 72.0;
                let size = self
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
                        self.zoom,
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
                    let response = ui.interact(
                        rect,
                        egui::Id::unique("equation-canvas"),
                        egui::Sense::click_and_drag(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::TextInput,
                            true,
                            "Visual equation editor",
                        )
                    });
                    let origin = rect.min + Vec2::new(4.0, 8.0);
                    if let Some(texture) = &self.texture {
                        ui.painter().image(
                            texture.id(),
                            Rect::from_min_size(origin, size),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            pal.ink,
                        );
                    }
                    if let Some(rendered) = &self.rendered {
                        for slot in &rendered.placeholders {
                            let slot_rect = Rect::from_min_size(
                                origin + Vec2::new(slot.x, slot.y) * scale,
                                Vec2::new(slot.width, slot.height) * scale,
                            );
                            Self::paint_placeholder(ui.painter(), slot_rect, pal);
                        }
                    }
                    if response.clicked() || response.drag_started() {
                        response.request_focus();
                    }
                    // Enter/Space also set clicked() for a focused egui widget.
                    // Only a real pointer click may cancel command entry or reposition the caret.
                    let pointer_clicked = response.clicked_by(egui::PointerButton::Primary);
                    if pointer_clicked || response.drag_started() {
                        self.dismiss_command_input();
                        self.latex_groups.clear();
                        self.expects_latex_group = false;
                    }
                    if response.drag_started() {
                        if let Some(pos) = ui.input(|input| input.pointer.press_origin()) {
                            if let Some(caret) = self.hit_test_caret(pos, origin, scale) {
                                self.editor.set_caret(caret, false);
                            }
                        }
                    }
                    if (pointer_clicked || response.dragged()) && !self.render_busy {
                        if let Some(pos) = response.interact_pointer_pos() {
                            if let Some(caret) = self.hit_test_caret(pos, origin, scale) {
                                let extend =
                                    ui.input(|input| input.modifiers.shift) || response.dragged();
                                if self
                                    .editor
                                    .node(caret.node)
                                    .is_some_and(|node| node.is_opaque())
                                {
                                    self.editor.select_node(caret.node);
                                } else {
                                    self.editor.set_caret(caret, extend);
                                }
                                if response.double_clicked() {
                                    self.editor.select_node(caret.node);
                                }
                            }
                        }
                    }
                    if let Some(selection_rect) = self.selection_rect(origin, scale) {
                        ui.painter().rect_filled(
                            selection_rect,
                            theme::CANVAS_OVERLAY_CORNER_RADIUS,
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
                        if !self.keyboard_handled {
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
                        if !self.ime.is_empty() {
                            ui.painter().text(
                                cursor.right_bottom(),
                                egui::Align2::LEFT_TOP,
                                &self.ime,
                                egui::FontId::proportional(18.0),
                                pal.ime_fg,
                            );
                        }
                    } else {
                        self.caret_blink = None;
                    }
                    self.draw_mode_popup(ui, origin, scale);
                    self.keyboard_handled = false;
                    if self.command_input.is_some() && ui.is_enabled() {
                        let cursor = self
                            .caret_rect(origin, scale)
                            .unwrap_or(Rect::from_min_size(origin, Vec2::new(1.0, 24.0)));
                        self.draw_command_popup(ui, cursor.left_bottom() + Vec2::new(0.0, 6.0));
                    }
                })
            })
            .inner
    }

    /// Renders the synchronized multiline LaTeX source editor panel beneath the canvas.
    pub(in crate::app) fn draw_latex_panel(&mut self, ui: &mut egui::Ui) {
        let pal = self.active_canvas_palette(ui.visuals().dark_mode);
        let latex_id = Self::editor_focus_id(StartupFocus::Latex);
        let box_height = ui.available_height().clamp(24.0, LATEX_INPUT_HEIGHT);
        let latex_hit_rect = Rect::from_min_size(
            ui.next_widget_position(),
            Vec2::new(ui.available_width(), box_height),
        );
        if ui.is_enabled() && ui.rect_contains_pointer(latex_hit_rect) {
            let steps = ctrl_wheel_steps(ui, latex_id.with("ctrl-wheel-accum"));
            if steps != 0 {
                let next_font = step_snapped_value(
                    self.latex_font_pt,
                    steps,
                    2.0,
                    crate::settings::LATEX_FONT_PT_RANGE,
                );
                if (next_font - self.latex_font_pt).abs() > f32::EPSILON {
                    self.latex_font_pt = next_font;
                    self.persisted.latex_font_pt = next_font;
                    self.settings_dirty = true;
                }
            }
        }
        let frame_resp = egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(theme::CONTROL_CORNER_RADIUS)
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
                        ui.add(
                            egui::TextEdit::multiline(&mut self.latex)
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
                                .font(egui::FontId::monospace(self.latex_font_pt))
                                .text_color(pal.ink)
                                .hint_text(
                                    egui::RichText::new("Type LaTeX here…")
                                        .font(egui::FontId::monospace(self.latex_font_pt)),
                                ),
                        )
                    })
                    .inner
            });
        if frame_resp.inner.changed() {
            self.mark_source_changed(Instant::now());
        }
    }

    pub(in crate::app::canvas) fn configure_canvas_scroll_style(
        ui: &mut egui::Ui,
        pal: CanvasPalette,
    ) {
        theme::apply_scrollbar_spacing(ui.spacing_mut());
        pal.apply_scrollbar_colors(ui.visuals_mut());
    }

    /// Paints an empty structural slot as an unfilled dashed box with light corner rounding.
    pub(in crate::app) fn paint_placeholder(
        painter: &egui::Painter,
        rect: Rect,
        pal: CanvasPalette,
    ) {
        let rect = rect.shrink(1.0);
        let radius = theme::CANVAS_OVERLAY_CORNER_RADIUS;
        if pal.placeholder_bg.a() > 0 {
            painter.rect_filled(rect, radius, pal.placeholder_bg);
        }
        let mut path = vec![];
        egui::epaint::tessellator::path::rounded_rectangle(
            &mut path,
            egui::epaint::RoundedRect::new(rect, radius),
        );
        if let Some(&first) = path.first() {
            path.push(first);
        }
        painter.extend(egui::Shape::dashed_line(
            &path,
            Stroke::new(1.2, pal.placeholder_stroke),
            4.0,
            3.0,
        ));
    }
}
