//! Visual equation canvas painting, placeholder hit-testing, caret geometry, and LaTeX source box.

use super::{App, CANVAS_FONT_PT, CONTENT_PADDING, LATEX_INPUT_HEIGHT, LATEX_PANEL_HEIGHT};
use crate::{
    settings::StartupFocus,
    theme::{self, CanvasPalette},
    ui::scroll::{ctrl_wheel_steps, step_snapped_value},
};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};
use eqntide_editor::Caret;
use std::time::{Duration, Instant};

const CARET_ASCENDER_RATIO: f32 = 0.85;
const CARET_DESCENDER_RATIO: f32 = 0.20;

impl App {
    /// Renders the central editor workspace: equation canvas and bottom LaTeX source box.
    pub(super) fn draw_editor(&mut self, ui: &mut egui::Ui) {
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
    pub(super) fn draw_canvas(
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
                            ui.painter().line_segment(
                                [
                                    Pos2::new(x, snap(cursor.top())),
                                    Pos2::new(x, snap(cursor.bottom())),
                                ],
                                Stroke::new(
                                    1.5,
                                    if self.is_caret_in_text() {
                                        pal.text_caret
                                    } else {
                                        pal.caret
                                    },
                                ),
                            );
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
    pub(super) fn draw_latex_panel(&mut self, ui: &mut egui::Ui) {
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

    fn configure_canvas_scroll_style(ui: &mut egui::Ui, pal: CanvasPalette) {
        theme::apply_scrollbar_spacing(ui.spacing_mut());
        pal.apply_scrollbar_colors(ui.visuals_mut());
    }

    /// Paints an empty structural slot as an unfilled dashed box with light corner rounding.
    pub(super) fn paint_placeholder(painter: &egui::Painter, rect: Rect, pal: CanvasPalette) {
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

    /// Resolves the merged layout bounding box for node `id` in rendered equation coordinates.
    pub(super) fn hit_region(&self, id: u64) -> Option<eqntide::render::HitRegion> {
        let path = self.editor.path(id)?;
        let rendered = self.rendered.as_ref()?;
        if let Some(region) = rendered
            .preview
            .regions
            .iter()
            .find(|region| region.path == path)
        {
            return Some(region.clone());
        }
        let mut result: Option<eqntide::render::HitRegion> = None;
        let mut best_path: Option<&[usize]> = None;
        for region in rendered
            .preview
            .regions
            .iter()
            .filter(|region| region.path.starts_with(&path))
        {
            if let Some(out) = &mut result {
                let right = (out.x + out.width).max(region.x + region.width);
                let bottom = (out.y + out.height).max(region.y + region.height);
                out.x = out.x.min(region.x);
                out.y = out.y.min(region.y);
                out.width = right - out.x;
                out.height = bottom - out.y;
                if best_path.is_none_or(|best| {
                    (region.path.len(), region.path.as_slice()) < (best.len(), best)
                }) {
                    best_path = Some(&region.path);
                    out.baseline = region.baseline;
                }
            } else {
                best_path = Some(&region.path);
                let mut merged = region.clone();
                merged.path = path.clone();
                merged.carets.clear();
                result = Some(merged);
            }
        }
        result
    }

    /// Computes a single contiguous screen-space rectangle covering the active selection span.
    pub(super) fn selection_rect(&self, origin: Pos2, scale: f32) -> Option<Rect> {
        let (container_id, start, end) = self.editor.selection_span()?;
        let node = self.editor.node(container_id)?;
        let span_pt = if node.is_token() {
            let region = self.hit_region(container_id)?;
            let char_count = node.text.chars().count();
            let start_idx = start.min(char_count);
            let end_idx = end.min(char_count);
            let (left_x, right_x) = if region.carets.len() == char_count + 1 {
                let first_x = region.carets[start_idx];
                let second_x = region.carets[end_idx];
                (first_x.min(second_x), first_x.max(second_x))
            } else {
                let total = char_count.max(1) as f32;
                let first_x = region.x + region.width * start_idx as f32 / total;
                let second_x = region.x + region.width * end_idx as f32 / total;
                (first_x.min(second_x), first_x.max(second_x))
            };
            let em_pt = self.caret_font_pt(container_id);
            let top_y = region.y.min(region.baseline - 0.72 * em_pt);
            let bottom_y = (region.y + region.height).max(region.baseline + 0.22 * em_pt);
            Some((left_x, top_y, right_x.max(left_x + 2.0), bottom_y))
        } else {
            let start_idx = start.min(node.children.len());
            let end_idx = end.min(node.children.len());
            if start_idx >= end_idx {
                return None;
            }
            let mut bounds: Option<(f32, f32, f32, f32)> = None;
            for child in &node.children[start_idx..end_idx] {
                let Some(region) = self.hit_region(child.id) else {
                    continue;
                };
                let em_pt = self.caret_font_pt(child.id);
                let child_top = region.y.min(region.baseline - 0.72 * em_pt);
                let child_bottom = (region.y + region.height).max(region.baseline + 0.22 * em_pt);
                let child_right = region.x + region.width.max(2.0);
                bounds = Some(match bounds {
                    Some((min_x, min_y, max_x, max_y)) => (
                        min_x.min(region.x),
                        min_y.min(child_top),
                        max_x.max(child_right),
                        max_y.max(child_bottom),
                    ),
                    None => (region.x, child_top, child_right, child_bottom),
                });
            }
            bounds
        }?;
        let (min_x, min_y, max_x, max_y) = span_pt;
        Some(Rect::from_min_max(
            origin + Vec2::new(min_x * scale, min_y * scale),
            origin + Vec2::new(max_x * scale, max_y * scale),
        ))
    }

    /// Computes the effective MathML script/displaystyle font size (pt) at node `id`.
    pub(super) fn caret_font_pt(&self, id: u64) -> f32 {
        let Some(path) = self.editor.path(id) else {
            return CANVAS_FONT_PT;
        };
        let mut node = self.editor.root();
        let mut style = CaretMathStyle::Display;
        for &child_idx in &path {
            let ds = node_attr(node, "displaystyle");
            match node.tag.as_str() {
                "mstyle" => {
                    style = match ds {
                        Some("false") => CaretMathStyle::Text,
                        Some("true") => CaretMathStyle::Display,
                        _ => style,
                    };
                    if let Some(level) = node_attr(node, "scriptlevel") {
                        style = style.apply_scriptlevel(level, ds);
                    }
                }
                "mfrac" => {
                    let frac_style = match ds {
                        Some("false") => CaretMathStyle::Text,
                        Some("true") => CaretMathStyle::Display,
                        _ => style,
                    };
                    style = if ds == Some("false") {
                        frac_style.for_script()
                    } else {
                        frac_style.for_fraction()
                    };
                }
                "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover"
                    if child_idx >= 1 =>
                {
                    style = style.for_script();
                }
                "mmultiscripts" if child_idx >= 1 => {
                    let is_script_slot = node
                        .children
                        .get(child_idx)
                        .is_some_and(|child| !matches!(child.tag.as_str(), "mprescripts" | "none"));
                    if is_script_slot {
                        style = style.for_script();
                    }
                }
                "mroot" if child_idx == 1 => {
                    style = CaretMathStyle::ScriptScript;
                }
                "mtable" if !style.is_script() => {
                    style = CaretMathStyle::Text;
                }
                _ => {}
            }
            let Some(next) = node.children.get(child_idx) else {
                break;
            };
            node = next;
        }
        let constants = eqntide::render::font::fonts().constants();
        let scale_factor = match style {
            CaretMathStyle::Display | CaretMathStyle::Text => 1.0,
            CaretMathStyle::Script => constants.script_percent_scale_down,
            CaretMathStyle::ScriptScript => constants.script_script_percent_scale_down,
        };
        CANVAS_FONT_PT * scale_factor
    }

    /// Computes the screen-space caret bar rectangle for the active editor selection/cursor.
    pub(super) fn caret_rect(&self, origin: Pos2, scale: f32) -> Option<Rect> {
        let caret = self.editor.caret();
        let node = self.editor.node(caret.node)?;
        let region = self.hit_region(caret.node)?;
        let is_placeholder = self.is_placeholder_node(caret.node);
        if is_placeholder {
            let slot_region = self.placeholder_region(caret.node).unwrap_or(region);
            let inset_x = (slot_region.width * 0.5).min(2.5 / scale);
            let inset_y = (2.0 / scale).min(slot_region.height * 0.25);
            let top = slot_region.y + inset_y;
            let height = (slot_region.height - 2.0 * inset_y).max(4.0 / scale);
            return Some(Rect::from_min_size(
                origin + Vec2::new((slot_region.x + inset_x) * scale, top * scale),
                Vec2::new(1.0, height * scale),
            ));
        }
        let raw_x = self.resolve_caret_x(caret, node, &region);
        let x = self.selection_caret_x(origin, scale).unwrap_or(raw_x);
        let em_pt = self.caret_font_pt(caret.node);
        let default_top = region.baseline - CARET_ASCENDER_RATIO * em_pt;
        let default_bottom = region.baseline + CARET_DESCENDER_RATIO * em_pt;
        let (top, height) = if let Some(emb) = self.active_embellishment_base() {
            let (mut allowed_top, mut allowed_bottom) = self.clamp_vertical_to_embellishment(
                &emb,
                region.baseline,
                scale,
                default_top,
                default_bottom,
            );
            if allowed_bottom <= allowed_top {
                allowed_top = default_top;
                allowed_bottom = default_bottom;
            }
            let bottom_pad = if emb.under.is_some() {
                0.03 * em_pt
            } else {
                0.06 * em_pt
            };
            let mut fitted_top = (region.y - 0.04 * em_pt).clamp(allowed_top, allowed_bottom);
            let mut fitted_bottom =
                (region.y + region.height + bottom_pad).clamp(allowed_top, allowed_bottom);
            let min_height = (0.35 * em_pt).min((allowed_bottom - allowed_top).max(0.0));
            if fitted_bottom - fitted_top < min_height {
                let center = (fitted_top + fitted_bottom) * 0.5;
                fitted_top = (center - min_height * 0.5)
                    .clamp(allowed_top, (allowed_bottom - min_height).max(allowed_top));
                fitted_bottom = (fitted_top + min_height).min(allowed_bottom);
            }
            (fitted_top, fitted_bottom - fitted_top)
        } else if let Some((emb_top, emb_bottom)) =
            self.adjacent_embellishment_vertical_bounds(caret, node)
        {
            let top = default_top.min(emb_top);
            let bottom = default_bottom.max(emb_bottom);
            (top, bottom - top)
        } else {
            (default_top, default_bottom - default_top)
        };
        Some(Rect::from_min_size(
            origin + Vec2::new(x * scale, top * scale),
            Vec2::new(1.0, (height * scale).max(6.0)),
        ))
    }

    /// Maps a screen-space pointer coordinate to the deepest matching structural [`Caret`].
    pub(super) fn hit_test_caret(&self, pos: Pos2, origin: Pos2, scale: f32) -> Option<Caret> {
        let rendered = self.rendered.as_ref()?;
        let point = ((pos - origin) / scale).to_pos2();
        let contains = |region: &eqntide::render::HitRegion, margin: f32| {
            point.x >= region.x - margin
                && point.x <= region.x + region.width + margin
                && point.y >= region.y - margin
                && point.y <= region.y + region.height + margin
        };
        let matched = rendered
            .preview
            .regions
            .iter()
            .filter(|region| contains(region, 0.0))
            .max_by_key(|region| region.path.len())
            .or_else(|| {
                rendered
                    .preview
                    .regions
                    .iter()
                    .filter(|region| contains(region, 1.0))
                    .max_by_key(|region| region.path.len())
            });
        let Some(matched) = matched else {
            let root_id = self.editor.root().id;
            let root_region = self.hit_region(root_id).or_else(|| {
                rendered
                    .preview
                    .regions
                    .iter()
                    .find(|region| region.path.is_empty())
                    .cloned()
            });
            if root_region.is_some_and(|root| point.x < root.x) {
                return self.editor.canonical_stops().into_iter().next();
            }
            return self
                .editor
                .trailing_caret_in(root_id)
                .and_then(|caret| self.editor.canonicalize_caret(caret))
                .or_else(|| self.editor.canonical_stops().into_iter().last());
        };
        let mut path = matched.path.clone();
        let id = loop {
            if let Some(id) = self.editor.id_at_path(&path) {
                break id;
            }
            path.pop()?;
        };
        let mut id = id;
        for depth in 0..=path.len() {
            if let Some(ancestor) = self.editor.id_at_path(&path[..depth]) {
                if self
                    .editor
                    .node(ancestor)
                    .is_some_and(|node| node.is_opaque())
                {
                    id = ancestor;
                    path.truncate(depth);
                    break;
                }
            }
        }
        let node = self.editor.node(id)?;
        // Unknown elements are selected atomically, never flattened into text.
        if node.is_opaque() {
            return Some(Caret {
                node: id,
                offset: 0,
            });
        }
        if node.is_fence_delimiter() {
            return self.fence_delimiter_click_caret(id, &path, matched, point.x);
        }
        if node.is_token() {
            let stops = self.editor.canonical_stops();
            if !stops.iter().any(|stop| stop.node == id) {
                return self
                    .nearest_canonical_stop(&stops, Some(&path), point)
                    .or_else(|| {
                        self.editor.canonicalize_caret(Caret {
                            node: id,
                            offset: 0,
                        })
                    });
            }
            let char_count = node.text.chars().count();
            let offset = if matched.carets.len() == char_count + 1 {
                matched
                    .carets
                    .iter()
                    .enumerate()
                    .min_by(|(_, left_x), (_, right_x)| {
                        (**left_x - point.x)
                            .abs()
                            .total_cmp(&(**right_x - point.x).abs())
                    })
                    .map_or(0, |(idx, _)| idx)
            } else {
                ((point.x - matched.x) / matched.width.max(1.0) * char_count as f32)
                    .round()
                    .clamp(0.0, char_count as f32) as usize
            };
            return Some(Caret { node: id, offset });
        }
        if node.is_row() {
            if node.children.is_empty() {
                let candidate = Caret {
                    node: id,
                    offset: 0,
                };
                return self
                    .editor
                    .canonicalize_caret(candidate)
                    .or(Some(candidate));
            }
            let offset = node
                .children
                .iter()
                .position(|child| {
                    self.hit_region(child.id)
                        .is_some_and(|region| point.x < region.x + region.width / 2.0)
                })
                .unwrap_or(node.children.len());
            if offset == 0 {
                let candidate = Caret {
                    node: id,
                    offset: 0,
                };
                return self
                    .editor
                    .canonicalize_caret(candidate)
                    .or(Some(candidate));
            }
            if let Some(next_child) = node.children.get(offset) {
                if let (Some((prev_child, prev_region)), Some(next_region)) = (
                    node.children[..offset]
                        .iter()
                        .rev()
                        .find_map(|child| self.hit_region(child.id).map(|region| (child, region))),
                    self.hit_region(next_child.id),
                ) {
                    let gap_midpoint = (prev_region.x + prev_region.width + next_region.x) * 0.5;
                    if point.x < gap_midpoint
                        && prev_child.is_token()
                        && !prev_child.is_fence_delimiter()
                    {
                        let candidate = Caret {
                            node: prev_child.id,
                            offset: prev_child.text.chars().count(),
                        };
                        return self
                            .editor
                            .canonicalize_caret(candidate)
                            .or(Some(candidate));
                    }
                }
            }
            if offset == node.children.len() {
                let trailing = self
                    .editor
                    .trailing_caret_in(id)
                    .unwrap_or(Caret { node: id, offset });
                return self.editor.canonicalize_caret(trailing).or(Some(trailing));
            }
            let candidate = Caret { node: id, offset };
            let next_child = &node.children[offset];
            if next_child.is_fence_delimiter() || self.hit_region(next_child.id).is_none() {
                return self
                    .editor
                    .canonicalize_caret(candidate)
                    .or(Some(candidate));
            }
            return Some(candidate);
        }
        let stops = self.editor.canonical_stops();
        self.nearest_canonical_stop(&stops, Some(&path), point)
            .or_else(|| {
                self.editor.canonicalize_caret(Caret {
                    node: id,
                    offset: 0,
                })
            })
    }

    /// Moves the caret up or down across stacked fractions, scripts, roots, matrix rows, or baselines.
    pub(super) fn move_caret_vertically(&mut self, down: bool, extend: bool) {
        let caret = self.editor.caret();
        let Some(node) = self.editor.node(caret.node) else {
            return;
        };
        let Some(current) = self
            .placeholder_region(caret.node)
            .or_else(|| self.hit_region(caret.node))
        else {
            return;
        };
        let x = self.resolve_caret_x(caret, node, &current);
        let stops = self.editor.canonical_stops();
        if let Some(mut path) = self.editor.path(caret.node) {
            while let Some(index) = path.pop() {
                let Some(parent_id) = self.editor.id_at_path(&path) else {
                    break;
                };
                let Some(parent) = self.editor.node(parent_id) else {
                    break;
                };
                let target_index = match (parent.tag.as_str(), index, down) {
                    ("mfrac", 0, true) => Some(1),
                    ("mfrac", 1, false) => Some(0),
                    ("mroot", 0, false) => Some(1),
                    ("mroot", 1, true) => Some(0),
                    ("msup" | "mover", 0, false) => Some(1),
                    ("msup" | "mover", 1, true) => Some(0),
                    ("msub" | "munder", 0, true) => Some(1),
                    ("msub" | "munder", 1, false) => Some(0),
                    ("msubsup" | "munderover", 0, true) => Some(1),
                    ("msubsup" | "munderover", 0, false) => Some(2),
                    ("msubsup" | "munderover", 1, false) | ("msubsup" | "munderover", 2, true) => {
                        Some(0)
                    }
                    ("mmultiscripts", _, _) => mmultiscripts_vertical_target(parent, index, down),
                    _ => None,
                };
                let is_mtr = parent.tag == "mtr";
                let alt_munderover_id = if parent.tag == "munderover" && target_index == Some(0) {
                    let opposite = match (index, down) {
                        (1, false) => Some(2),
                        (2, true) => Some(1),
                        _ => None,
                    };
                    opposite
                        .and_then(|alt_idx| parent.children.get(alt_idx))
                        .map(|child| child.id)
                } else {
                    None
                };
                if let Some(target) = target_index
                    .and_then(|target_idx| parent.children.get(target_idx))
                    .map(|child| child.id)
                {
                    if self.enter_subtree(target, x, Some(down), extend, &stops) {
                        return;
                    }
                    if let Some(alt_id) = alt_munderover_id {
                        if self.enter_subtree(alt_id, x, Some(down), extend, &stops) {
                            return;
                        }
                    }
                }
                if is_mtr {
                    let column = index;
                    if let Some(row) = path.pop() {
                        if let Some(table) = self
                            .editor
                            .id_at_path(&path)
                            .and_then(|id| self.editor.node(id))
                        {
                            if table.tag == "mtable" {
                                let other = if down {
                                    row.checked_add(1)
                                } else {
                                    row.checked_sub(1)
                                };
                                if let Some(cell) = other
                                    .and_then(|row_idx| table.children.get(row_idx))
                                    .and_then(|row_node| row_node.children.get(column))
                                {
                                    let id = cell.id;
                                    if self.enter_subtree(id, x, Some(down), extend, &stops) {
                                        return;
                                    }
                                }
                            }
                        }
                        path.push(row);
                    }
                }
            }
        }
        let Some(rendered) = &self.rendered else {
            return;
        };
        let candidate = rendered
            .preview
            .regions
            .iter()
            .filter(|region| {
                if down {
                    region.baseline > current.baseline + 1.0
                } else {
                    region.baseline < current.baseline - 1.0
                }
            })
            .filter_map(|region| {
                let id = self.editor.id_at_path(&region.path)?;
                let target_node = self.editor.node(id)?;
                if !is_vertical_target_node(target_node, &stops) {
                    return None;
                }
                let active_region = self
                    .placeholder_region(id)
                    .unwrap_or_else(|| region.clone());
                let (offset, target_x) = nearest_offset_and_x(target_node, &active_region, x);
                let score =
                    (active_region.baseline - current.baseline).abs() * 3.0 + (target_x - x).abs();
                Some((score, Caret { node: id, offset }))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0));
        if let Some((_, next_caret)) = candidate {
            self.editor.set_caret(next_caret, extend);
        }
    }

    /// Places the caret at the closest stop inside subtree `id` aligned with `x`,
    /// preferring the vertically closest entry slot when `from_above` is set.
    pub(super) fn enter_subtree(
        &mut self,
        id: u64,
        x: f32,
        from_above: Option<bool>,
        extend: bool,
        stops: &[Caret],
    ) -> bool {
        if let Some(down) = from_above {
            if let Some(caret) = self.directed_subtree_caret(id, x, down, stops) {
                self.editor.set_caret(caret, extend);
                return true;
            }
        }
        let Some(path) = self.editor.path(id) else {
            return false;
        };
        let Some(rendered) = &self.rendered else {
            return false;
        };
        let target = rendered
            .preview
            .regions
            .iter()
            .filter(|region| region.path.starts_with(&path))
            .filter_map(|region| {
                let node_id = self.editor.id_at_path(&region.path)?;
                let node = self.editor.node(node_id)?;
                if !is_vertical_target_node(node, stops) {
                    return None;
                }
                let active_region = self
                    .placeholder_region(node_id)
                    .unwrap_or_else(|| region.clone());
                let (offset, target_x) = nearest_offset_and_x(node, &active_region, x);
                Some((
                    (target_x - x).abs(),
                    Caret {
                        node: node_id,
                        offset,
                    },
                ))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0));
        if let Some((_, caret)) = target {
            self.editor.set_caret(caret, extend);
            true
        } else {
            false
        }
    }

    /// Returns whether the canvas caret should be painted on this frame and schedules blink wakes.
    pub(super) fn is_canvas_caret_visible(&mut self, ui: &egui::Ui) -> bool {
        let style = ui.visuals().text_cursor.clone();
        if !style.blink {
            self.caret_blink = None;
            return true;
        }
        let now = ui.input(|input| input.time);
        let caret = self.editor.caret();
        let revision = self.editor.revision;
        let command_len = self
            .command_input
            .as_ref()
            .map_or(0, |input| input.name.len() + 1);
        let start = match self.caret_blink {
            Some((prev_caret, prev_rev, prev_cmd, start))
                if prev_caret == caret && prev_rev == revision && prev_cmd == command_len =>
            {
                start
            }
            _ => {
                self.caret_blink = Some((caret, revision, command_len, now));
                now
            }
        };
        let on = f64::from(style.on_duration.max(0.05));
        let off = f64::from(style.off_duration.max(0.05));
        let period = on + off;
        let elapsed = (now - start).max(0.0);
        let phase = elapsed % period;
        let visible = phase < on;
        let next_toggle = if visible { on - phase } else { period - phase };
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(next_toggle.max(0.01)));
        visible
    }

    /// Synchronizes keyboard focus tracking between the visual canvas and LaTeX source box.
    pub(super) fn sync_editor_focus(&mut self, ui: &mut egui::Ui) {
        if self.tab != 0 || !ui.is_enabled() {
            return;
        }
        let canvas_id = Self::editor_focus_id(StartupFocus::Canvas);
        let latex_id = Self::editor_focus_id(StartupFocus::Latex);
        let (has_canvas, has_latex) =
            ui.memory(|mem| (mem.has_focus(canvas_id), mem.has_focus(latex_id)));
        if let Some(target) = self.pending_focus_restore.take() {
            if has_canvas {
                self.active_editor_focus = StartupFocus::Canvas;
            } else if has_latex {
                self.active_editor_focus = StartupFocus::Latex;
                self.dismiss_command_input();
            } else {
                ui.memory_mut(|mem| mem.request_focus(Self::editor_focus_id(target)));
                self.active_editor_focus = target;
            }
        } else if has_canvas {
            self.active_editor_focus = StartupFocus::Canvas;
        } else if has_latex {
            self.active_editor_focus = StartupFocus::Latex;
            self.dismiss_command_input();
        }
    }

    /// Returns the deterministic `egui::Id` associated with `target`'s editor widget.
    pub(super) fn editor_focus_id(target: StartupFocus) -> egui::Id {
        match target {
            StartupFocus::Canvas => egui::Id::unique("equation-canvas"),
            StartupFocus::Latex => egui::Id::unique("latex-source"),
        }
    }

    /// Snaps the caret bar to the moving edge of an active selection when the caret lies on
    /// that outer boundary, preventing inter-element spacing jumps while dragging.
    fn selection_caret_x(&self, origin: Pos2, scale: f32) -> Option<f32> {
        let anchor = self.editor.anchor()?;
        let head = self.editor.caret();
        if anchor == head {
            return None;
        }
        let (container_id, start, end) = self.editor.selection_span()?;
        let selection_rect = self.selection_rect(origin, scale)?;
        let anchor_path = self.editor.path(anchor.node)?;
        let head_path = self.editor.path(head.node)?;
        let container_depth = self.editor.path(container_id)?.len();
        let is_forward = self.is_caret_at_or_before(anchor, &anchor_path, head, &head_path);
        let is_on_outer_boundary = if head.node == container_id {
            true
        } else if let Some(&child_idx) = head_path.get(container_depth) {
            if is_forward {
                child_idx == end || child_idx + 1 == end
            } else {
                child_idx == start || child_idx + 1 == start
            }
        } else {
            false
        };
        if !is_on_outer_boundary {
            return None;
        }
        if head.node != container_id {
            let container = self.editor.node(container_id)?;
            if let Some(child_idx) = head_path.get(container_depth).copied() {
                if let Some(child) = container.children.get(child_idx) {
                    if matches!(
                        child.tag.as_str(),
                        "mfrac"
                            | "mroot"
                            | "msqrt"
                            | "msup"
                            | "msub"
                            | "msubsup"
                            | "munder"
                            | "mover"
                            | "munderover"
                            | "mmultiscripts"
                            | "mtable"
                    ) && head_path.len() > container_depth + 1
                    {
                        return None;
                    }
                }
            }
        }
        let target_screen_x = if is_forward {
            selection_rect.right()
        } else {
            selection_rect.left()
        };
        Some((target_screen_x - origin.x) / scale)
    }

    /// Returns `true` if `left` precedes or equals `right` in visual left-to-right order.
    fn is_caret_at_or_before(
        &self,
        left: Caret,
        left_path: &[usize],
        right: Caret,
        right_path: &[usize],
    ) -> bool {
        if left.node == right.node {
            return left.offset <= right.offset;
        }
        let common = left_path
            .iter()
            .zip(right_path)
            .take_while(|(first, second)| first == second)
            .count();
        match (left_path.get(common), right_path.get(common)) {
            (Some(&left_idx), Some(&right_idx)) => {
                if let Some(parent) = self
                    .editor
                    .id_at_path(&left_path[..common])
                    .and_then(|id| self.editor.node(id))
                {
                    visual_child_order(parent, left_idx) <= visual_child_order(parent, right_idx)
                } else {
                    left_idx <= right_idx
                }
            }
            (None, Some(&right_idx)) => left.offset <= right_idx,
            (Some(&left_idx), None) => left_idx < right.offset,
            (None, None) => left.offset <= right.offset,
        }
    }

    /// Returns the injected placeholder `HitRegion` for an empty slot node `id`, if any.
    fn placeholder_region(&self, id: u64) -> Option<eqntide::render::HitRegion> {
        let path = self.editor.path(id)?;
        let rendered = self.rendered.as_ref()?;
        rendered
            .placeholders
            .iter()
            .find(|slot| {
                slot.path == path
                    || (slot.path.len() == path.len() + 1
                        && slot.path.starts_with(&path)
                        && slot.path.last() == Some(&0))
            })
            .cloned()
    }

    /// Resolves the horizontal caret coordinate (in equation points) within `node` and `region`.
    fn resolve_caret_x(
        &self,
        caret: Caret,
        node: &eqntide_editor::Node,
        region: &eqntide::render::HitRegion,
    ) -> f32 {
        if caret.node != self.editor.root().id && node.text.is_empty() && node.children.is_empty() {
            let slot_region = self.placeholder_region(caret.node);
            let active_region = slot_region.as_ref().unwrap_or(region);
            return active_region.x + (active_region.width * 0.5).min(2.5);
        }
        if node.is_token() {
            let char_count = node.text.chars().count();
            return if region.carets.len() == char_count + 1 {
                region.carets[caret.offset.min(region.carets.len() - 1)]
            } else {
                region.x + region.width * caret.offset as f32 / char_count.max(1) as f32
            };
        }
        if let Some(previous_text) = caret
            .offset
            .checked_sub(1)
            .and_then(|index| node.children.get(index))
            .filter(|child| child.tag == "mtext")
            .and_then(|child| self.hit_region(child.id))
        {
            return previous_text.x + previous_text.width;
        }
        let clamped_offset = caret.offset.min(node.children.len());
        if let Some(child_region) = node
            .children
            .get(clamped_offset)
            .and_then(|child| self.hit_region(child.id))
        {
            return child_region.x;
        }
        if let Some(prev_region) = node.children[..clamped_offset]
            .iter()
            .rev()
            .find_map(|child| self.hit_region(child.id))
        {
            return prev_region.x + prev_region.width;
        }
        if let Some(next_region) = node
            .children
            .get(clamped_offset + 1..)
            .into_iter()
            .flatten()
            .find_map(|child| self.hit_region(child.id))
        {
            return next_region.x;
        }
        if clamped_offset >= node.children.len() && !node.children.is_empty() {
            region.x + region.width
        } else {
            region.x
        }
    }

    /// Maps a click on a `FenceDelimiter` token to its enclosing fence's outside or inside boundary stop.
    fn fence_delimiter_click_caret(
        &self,
        id: u64,
        path: &[usize],
        matched: &eqntide::render::HitRegion,
        point_x: f32,
    ) -> Option<Caret> {
        let node = self.editor.node(id)?;
        let Some(&child_idx) = path.last() else {
            return self.editor.canonicalize_caret(Caret {
                node: id,
                offset: 0,
            });
        };
        let parent_path = &path[..path.len() - 1];
        let parent_id = self.editor.id_at_path(parent_path)?;
        let parent = self.editor.node(parent_id)?;
        let form = node_attr(node, "form");
        let is_left_half = point_x < matched.x + matched.width * 0.5;
        let is_prefix = form == Some("prefix") || (form.is_none() && child_idx == 0);
        let is_postfix = form == Some("postfix")
            || (form.is_none() && child_idx + 1 == parent.children.len() && child_idx > 0);
        let candidate = if is_prefix {
            if is_left_half {
                self.enclosing_boundary_caret(parent_path, parent_id, 0)
            } else {
                Caret {
                    node: parent_id,
                    offset: (child_idx + 1).min(parent.children.len()),
                }
            }
        } else if is_postfix {
            if is_left_half {
                Caret {
                    node: parent_id,
                    offset: child_idx,
                }
            } else {
                self.enclosing_boundary_caret(parent_path, parent_id, parent.children.len())
            }
        } else if is_left_half {
            Caret {
                node: parent_id,
                offset: child_idx,
            }
        } else {
            Caret {
                node: parent_id,
                offset: (child_idx + 1).min(parent.children.len()),
            }
        };
        self.editor.canonicalize_caret(candidate).or_else(|| {
            self.nearest_canonical_stop(
                &self.editor.canonical_stops(),
                Some(parent_path),
                Pos2::new(point_x, matched.baseline),
            )
        })
    }

    fn enclosing_boundary_caret(
        &self,
        row_path: &[usize],
        row_id: u64,
        fallback_offset: usize,
    ) -> Caret {
        if let Some(&row_idx) = row_path.last() {
            if let Some(grandparent_id) = self.editor.id_at_path(&row_path[..row_path.len() - 1]) {
                let offset = if fallback_offset == 0 {
                    row_idx
                } else {
                    row_idx + 1
                };
                return Caret {
                    node: grandparent_id,
                    offset,
                };
            }
        }
        Caret {
            node: row_id,
            offset: fallback_offset,
        }
    }

    /// Picks the canonical stop nearest `point` in `(vertical_distance, horizontal_distance)` order.
    fn nearest_canonical_stop(
        &self,
        stops: &[Caret],
        prefix_path: Option<&[usize]>,
        point: Pos2,
    ) -> Option<Caret> {
        let mut scoped: Vec<Caret> = if let Some(prefix) = prefix_path {
            stops
                .iter()
                .copied()
                .filter(|stop| {
                    self.editor
                        .path(stop.node)
                        .is_some_and(|stop_path| stop_path.starts_with(prefix))
                })
                .collect()
        } else {
            Vec::new()
        };
        if scoped.is_empty() {
            if let Some(prefix) = prefix_path {
                if let Some(&child_idx) = prefix.last() {
                    if let Some(parent_id) = self.editor.id_at_path(&prefix[..prefix.len() - 1]) {
                        for offset in [child_idx, child_idx + 1] {
                            if let Some(stop) = self.editor.canonicalize_caret(Caret {
                                node: parent_id,
                                offset,
                            }) {
                                if !scoped.contains(&stop) {
                                    scoped.push(stop);
                                }
                            }
                        }
                    }
                }
            }
        }
        let candidates = if scoped.is_empty() { stops } else { &scoped };
        candidates
            .iter()
            .copied()
            .filter_map(|stop| {
                let node = self.editor.node(stop.node)?;
                let region = self
                    .placeholder_region(stop.node)
                    .or_else(|| self.hit_region(stop.node))?;
                let stop_x = self.resolve_caret_x(stop, node, &region);
                let em_pt = self.caret_font_pt(stop.node);
                let top_y = region.y.min(region.baseline - 0.72 * em_pt);
                let bottom_y = (region.y + region.height).max(region.baseline + 0.22 * em_pt);
                let dy = if point.y < top_y {
                    top_y - point.y
                } else if point.y > bottom_y {
                    point.y - bottom_y
                } else {
                    0.0
                };
                let dx = (stop_x - point.x).abs();
                Some(((dy, dx), stop))
            })
            .min_by(|(first_dist, _), (second_dist, _)| {
                first_dist
                    .0
                    .total_cmp(&second_dist.0)
                    .then_with(|| first_dist.1.total_cmp(&second_dist.1))
            })
            .map(|(_, stop)| stop)
            .or_else(|| candidates.first().copied())
    }

    /// Recursively locates the vertically closest editable target inside `id` aligned with `x`.
    fn directed_subtree_caret(
        &self,
        id: u64,
        x: f32,
        from_above: bool,
        stops: &[Caret],
    ) -> Option<Caret> {
        let node = self.editor.node(id)?;
        if is_vertical_target_node(node, stops) {
            let region = self
                .placeholder_region(id)
                .or_else(|| self.hit_region(id))?;
            let (offset, _) = nearest_offset_and_x(node, &region, x);
            return Some(Caret { node: id, offset });
        }
        match node.tag.as_str() {
            "mfrac" => {
                let order: &[usize] = if from_above { &[0, 1] } else { &[1, 0] };
                for &child_idx in order {
                    if let Some(child) = node.children.get(child_idx) {
                        if let Some(caret) =
                            self.directed_subtree_caret(child.id, x, from_above, stops)
                        {
                            return Some(caret);
                        }
                    }
                }
                None
            }
            "mtable" => {
                let mut rows: Vec<&eqntide_editor::Node> = node.children.iter().collect();
                if !from_above {
                    rows.reverse();
                }
                for row in rows {
                    let mut cells: Vec<(f32, &eqntide_editor::Node)> = row
                        .children
                        .iter()
                        .filter_map(|cell| {
                            let region = self.hit_region(cell.id)?;
                            Some((dx_to_region(&region, x), cell))
                        })
                        .collect();
                    cells.sort_by(|first, second| first.0.total_cmp(&second.0));
                    for (_, cell) in cells {
                        if let Some(caret) =
                            self.directed_subtree_caret(cell.id, x, from_above, stops)
                        {
                            return Some(caret);
                        }
                    }
                }
                None
            }
            "mover" | "munder" | "munderover" => {
                let order: &[usize] = match (node.tag.as_str(), from_above) {
                    ("mover", true) => &[1, 0],
                    ("mover", false) => &[0, 1],
                    ("munder", true) => &[0, 1],
                    ("munder", false) => &[1, 0],
                    ("munderover", true) => &[2, 0, 1],
                    ("munderover", false) => &[1, 0, 2],
                    _ => &[],
                };
                for &child_idx in order {
                    if let Some(child) = node.children.get(child_idx) {
                        if let Some(caret) =
                            self.directed_subtree_caret(child.id, x, from_above, stops)
                        {
                            return Some(caret);
                        }
                    }
                }
                None
            }
            _ => {
                let mut candidates: Vec<(f32, f32, &eqntide_editor::Node)> = node
                    .children
                    .iter()
                    .filter_map(|child| {
                        let region = self.hit_region(child.id)?;
                        let vertical_key = if from_above {
                            region.baseline
                        } else {
                            -region.baseline
                        };
                        Some((dx_to_region(&region, x), vertical_key, child))
                    })
                    .collect();
                candidates.sort_by(|first, second| {
                    first
                        .0
                        .total_cmp(&second.0)
                        .then_with(|| first.1.total_cmp(&second.1))
                });
                for (_, _, child) in candidates {
                    if let Some(caret) = self.directed_subtree_caret(child.id, x, from_above, stops)
                    {
                        return Some(caret);
                    }
                }
                if node.is_row() {
                    return stops.iter().find(|stop| stop.node == id).copied();
                }
                None
            }
        }
    }

    /// Clamps `[top, bottom]` inside any rendered decorative over/under regions relative to `baseline`.
    fn clamp_vertical_to_embellishment(
        &self,
        emb: &ActiveEmbellishment<'_>,
        baseline: f32,
        scale: f32,
        mut top: f32,
        mut bottom: f32,
    ) -> (f32, f32) {
        if let Some(over_region) = emb.over.and_then(|over| self.hit_region(over.id)) {
            if over_region.y + over_region.height < baseline {
                top = top.max(over_region.y + over_region.height + 0.5 / scale);
            }
        }
        if let Some(under_region) = emb.under.and_then(|under| self.hit_region(under.id)) {
            if under_region.y > baseline {
                bottom = bottom.min(under_region.y - 0.5 / scale);
            }
        }
        (top, bottom)
    }

    /// Returns `true` when `id` denotes a non-root empty placeholder node.
    fn is_placeholder_node(&self, id: u64) -> bool {
        id != self.editor.root().id
            && self
                .editor
                .node(id)
                .is_some_and(|node| node.text.is_empty() && node.children.is_empty())
    }

    /// Returns the union `(min_y, max_y)` of any decorative embellishments immediately
    /// adjacent to `caret` in equation coordinates.
    fn adjacent_embellishment_vertical_bounds(
        &self,
        caret: Caret,
        node: &eqntide_editor::Node,
    ) -> Option<(f32, f32)> {
        let mut siblings: [Option<&eqntide_editor::Node>; 2] = [None, None];
        if !node.is_token() {
            siblings[0] = caret
                .offset
                .checked_sub(1)
                .and_then(|idx| node.children.get(idx));
            siblings[1] = node.children.get(caret.offset);
        } else if let Some(mut path) = self.editor.path(caret.node) {
            if let Some(child_idx) = path.pop() {
                if let Some(parent) = self
                    .editor
                    .id_at_path(&path)
                    .and_then(|parent_id| self.editor.node(parent_id))
                {
                    if caret.offset == 0 {
                        siblings[0] = child_idx
                            .checked_sub(1)
                            .and_then(|idx| parent.children.get(idx));
                    }
                    if caret.offset == node.text.chars().count() {
                        siblings[1] = parent.children.get(child_idx + 1);
                    }
                }
            }
        }
        let mut bounds: Option<(f32, f32)> = None;
        for sibling in siblings.into_iter().flatten() {
            if !is_decorative_embellishment(sibling) {
                continue;
            }
            let Some(emb_region) = self.hit_region(sibling.id) else {
                continue;
            };
            let emb_top = emb_region.y;
            let emb_bottom = emb_region.y + emb_region.height;
            bounds = Some(match bounds {
                Some((min_y, max_y)) => (min_y.min(emb_top), max_y.max(emb_bottom)),
                None => (emb_top, emb_bottom),
            });
        }
        bounds
    }

    /// Finds the innermost enclosing `mover`/`munder`/`munderover` ancestor whose base contains
    /// the active caret and carries at least one decorative accent/bar/brace script.
    fn active_embellishment_base(&self) -> Option<ActiveEmbellishment<'_>> {
        let caret = self.editor.caret();
        let path = self.editor.path(caret.node)?;
        for depth in (0..path.len()).rev() {
            let parent_id = self.editor.id_at_path(&path[..depth])?;
            let parent = self.editor.node(parent_id)?;
            if path[depth] != 0 || !is_decorative_embellishment(parent) {
                continue;
            }
            let (under_idx, over_idx) = match parent.tag.as_str() {
                "munder" => (Some(1), None),
                "mover" => (None, Some(1)),
                "munderover" => (Some(1), Some(2)),
                _ => (None, None),
            };
            let under = under_idx
                .filter(|&idx| parent.is_decorative_under_over_child(idx))
                .and_then(|idx| parent.children.get(idx));
            let over = over_idx
                .filter(|&idx| parent.is_decorative_under_over_child(idx))
                .and_then(|idx| parent.children.get(idx));
            if over.is_some() || under.is_some() {
                return Some(ActiveEmbellishment { over, under });
            }
        }
        None
    }
}

struct ActiveEmbellishment<'a> {
    over: Option<&'a eqntide_editor::Node>,
    under: Option<&'a eqntide_editor::Node>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaretMathStyle {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl CaretMathStyle {
    fn is_script(self) -> bool {
        matches!(self, Self::Script | Self::ScriptScript)
    }

    fn for_fraction(self) -> Self {
        match self {
            Self::Display | Self::Text => Self::Text,
            Self::Script | Self::ScriptScript => self,
        }
    }

    fn for_script(self) -> Self {
        match self {
            Self::Display | Self::Text => Self::Script,
            Self::Script | Self::ScriptScript => Self::ScriptScript,
        }
    }

    fn apply_scriptlevel(self, raw: &str, displaystyle: Option<&str>) -> Self {
        let trimmed = raw.trim();
        let current_level: i32 = match self {
            Self::Display | Self::Text => 0,
            Self::Script => 1,
            Self::ScriptScript => 2,
        };
        let next_level = if trimmed.starts_with('+') || trimmed.starts_with('-') {
            trimmed
                .parse::<i32>()
                .map_or(current_level, |delta| (current_level + delta).max(0))
        } else {
            trimmed
                .parse::<i32>()
                .map_or(current_level, |abs| abs.max(0))
        };
        match next_level {
            0 => {
                if displaystyle == Some("true") || matches!(self, Self::Display) {
                    Self::Display
                } else {
                    Self::Text
                }
            }
            1 => Self::Script,
            _ => Self::ScriptScript,
        }
    }
}

fn anchored_canvas_scroll_offset(
    old_zoom: f32,
    new_zoom: f32,
    old_offset: Vec2,
    cursor_in_viewport: Vec2,
    content_size: Vec2,
    viewport_size: Vec2,
) -> Vec2 {
    let pad = Vec2::new(4.0, 8.0);
    let ratio = new_zoom / old_zoom.max(f32::EPSILON);
    let raw_offset = pad + (old_offset + cursor_in_viewport - pad) * ratio - cursor_in_viewport;
    let max_offset = (content_size - viewport_size).max(Vec2::ZERO);
    raw_offset.clamp(Vec2::ZERO, max_offset)
}

fn is_decorative_embellishment(node: &eqntide_editor::Node) -> bool {
    matches!(node.tag.as_str(), "mover" | "munder" | "munderover")
        && !node.is_decorative_under_over_child(0)
        && (1..node.children.len()).any(|idx| node.is_decorative_under_over_child(idx))
}

fn node_attr<'a>(node: &'a eqntide_editor::Node, name: &str) -> Option<&'a str> {
    node.attrs
        .iter()
        .find(|(attr_name, _)| attr_name == name)
        .map(|(_, attr_val)| attr_val.as_str())
}

fn mmultiscripts_vertical_target(
    parent: &eqntide_editor::Node,
    index: usize,
    down: bool,
) -> Option<usize> {
    if index == 0 {
        return None;
    }
    let mp_idx = parent
        .children
        .iter()
        .position(|child| child.tag == "mprescripts");
    let (group_start, group_end) = match mp_idx {
        Some(mp) if index > mp => (mp + 1, parent.children.len()),
        Some(mp) => (1, mp),
        None => (1, parent.children.len()),
    };
    let rel = index - group_start;
    let target = if rel.is_multiple_of(2) && !down {
        index + 1
    } else if !rel.is_multiple_of(2) && down {
        index - 1
    } else {
        return None;
    };
    (target >= group_start
        && target < group_end
        && parent
            .children
            .get(target)
            .is_some_and(|child| !matches!(child.tag.as_str(), "mprescripts" | "none")))
    .then_some(target)
}

fn is_vertical_target_node(node: &eqntide_editor::Node, stops: &[Caret]) -> bool {
    if node.is_fence_delimiter() {
        return false;
    }
    if node.is_row() && node.children.is_empty() {
        return true;
    }
    node.is_token() && stops.iter().any(|stop| stop.node == node.id)
}

fn nearest_offset_and_x(
    node: &eqntide_editor::Node,
    region: &eqntide::render::HitRegion,
    target_x: f32,
) -> (usize, f32) {
    if !node.is_token() {
        return (0, region.x + region.width * 0.5);
    }
    let char_count = node.text.chars().count();
    if region.carets.len() == char_count + 1 {
        let (offset, caret_x) = region
            .carets
            .iter()
            .enumerate()
            .min_by(|(_, left_x), (_, right_x)| {
                (**left_x - target_x)
                    .abs()
                    .total_cmp(&(**right_x - target_x).abs())
            })
            .map_or((0, region.x), |(idx, caret_x)| (idx, *caret_x));
        return (offset.min(char_count), caret_x);
    }
    if char_count == 0 {
        return (0, region.x + region.width * 0.5);
    }
    let offset = ((target_x - region.x) / region.width.max(1.0) * char_count as f32)
        .round()
        .clamp(0.0, char_count as f32) as usize;
    let caret_x = region.x + region.width * offset as f32 / char_count as f32;
    (offset, caret_x)
}

fn dx_to_region(region: &eqntide::render::HitRegion, x: f32) -> f32 {
    if x < region.x {
        region.x - x
    } else if x > region.x + region.width {
        x - (region.x + region.width)
    } else {
        0.0
    }
}

fn visual_child_order(parent: &eqntide_editor::Node, child_idx: usize) -> (u8, usize) {
    match parent.tag.as_str() {
        "mroot" => (0, usize::MAX - child_idx),
        "mmultiscripts" => {
            let mp_idx = parent
                .children
                .iter()
                .position(|child| child.tag == "mprescripts");
            if mp_idx.is_some_and(|mp| child_idx > mp) {
                (0, child_idx)
            } else if child_idx == 0 {
                (1, 0)
            } else {
                (2, child_idx)
            }
        }
        _ => (0, child_idx),
    }
}
