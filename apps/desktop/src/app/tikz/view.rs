//! Two-pane TikZ workspace, raster preview, and compiler diagnostics.

use crate::{
    app::{zone_nav::ZoneKind, App},
    i18n::TextKey,
    perf::wheel,
    settings, theme,
    ui::{self, scroll},
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

const CODE_PANE_FRACTION: f32 = 0.48;
const CHECKER_SIZE: f32 = 12.0;
const PREVIEW_PADDING: f32 = theme::SPACE_LG;
const PREVIEW_MIN_VISIBLE: f32 = 48.0;
const CODE_FRAME_VERTICAL_MARGIN: i8 = 4;
const CODE_INNER_MARGIN: egui::Margin = egui::Margin::symmetric(10, 4);

impl App {
    /// Draws the source and preview cards in a fixed horizontal split.
    pub(in crate::app) fn draw_tikz_tab(&mut self, ui: &mut egui::Ui) {
        let size = ui.available_size();
        let tokens = self.theme_tokens(ui);
        let gap = theme::SPACE_MD;
        let widths = [
            (size.x - gap) * CODE_PANE_FRACTION,
            (size.x - gap) * (1.0 - CODE_PANE_FRACTION),
        ];
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let code_resp = draw_pane(ui, tokens, egui::vec2(widths[0], size.y), |ui| {
                self.draw_tikz_code(ui, tokens);
            });
            self.register_zone_rect(ZoneKind::TikzCode, code_resp.rect);
            let preview_resp = draw_pane(ui, tokens, egui::vec2(widths[1], size.y), |ui| {
                self.draw_tikz_preview(ui, tokens);
            });
            self.register_zone_rect(ZoneKind::TikzPreview, preview_resp.rect);
        });
    }

    fn draw_tikz_code(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        self.draw_tikz_code_header(ui, tokens);
        let pal = self.active_canvas_palette(tokens.dark_mode);
        let enabled = !self.is_tikz_saving();
        let hint = self.tr(TextKey::TikzCodeHint);
        let id = ui.make_persistent_id("tikz-code-input");
        let box_size = ui.available_size().max(Vec2::ZERO);
        let scroll_height = (box_size.y - 2.0 * f32::from(CODE_FRAME_VERTICAL_MARGIN)).max(0.0);
        let frame_resp = egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(theme::CONTROL_CORNER_RADIUS)
            .inner_margin(egui::Margin::symmetric(0, CODE_FRAME_VERTICAL_MARGIN))
            .show(ui, |ui| {
                ui.set_min_size(egui::vec2(box_size.x, scroll_height));
                ui.set_max_width(box_size.x);
                ui.set_max_height(scroll_height);
                ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                ui.visuals_mut().text_cursor.stroke = Stroke::new(1.5, pal.caret);
                ui.visuals_mut().selection.bg_fill = pal.selection_bg;
                ui.visuals_mut().selection.stroke = Stroke::new(1.0, pal.caret);
                let area = egui::ScrollArea::vertical()
                    .id_salt("tikz-code-scroll")
                    .max_width(box_size.x)
                    .max_height(scroll_height)
                    .min_scrolled_height(scroll_height)
                    .auto_shrink([false, false]);
                scroll::show_styled_scroll_area(ui, tokens, area, |ui| {
                    let inner_width = ui.available_width();
                    let editor = egui::TextEdit::multiline(&mut self.tikz.source.code)
                        .id(id)
                        .font(egui::TextStyle::Monospace)
                        .text_color(pal.ink)
                        .hint_text(hint)
                        .frame(egui::Frame::NONE.inner_margin(CODE_INNER_MARGIN))
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(inner_width, scroll_height));
                    ui.add_enabled(enabled, editor)
                })
                .inner
            });
        let editor_resp = &frame_resp.inner;
        self.register_zone_response(ZoneKind::TikzCode, editor_resp);
        self.set_zone_default(ZoneKind::TikzCode, id);
        if editor_resp.enabled()
            && editor_resp.has_focus()
            && ui::focus::is_keyboard_focus_visible(ui.ctx())
        {
            ui::focus::paint_focus_ring(
                ui,
                frame_resp.response.rect,
                theme::CONTROL_CORNER_RADIUS,
                tokens,
                false,
            );
        }
    }

    fn draw_tikz_preview(&mut self, ui: &mut egui::Ui, tokens: theme::ThemeTokens) {
        let checker_id = self.tikz_checker_texture_id(ui.ctx(), tokens.dark_mode);
        let pal = self.active_canvas_palette(tokens.dark_mode);
        self.draw_tikz_preview_header(ui, tokens);
        if self.tikz.error_log.is_some() {
            self.draw_tikz_error_log(ui, tokens, pal);
            return;
        }
        let preview_info = self
            .tikz
            .preview
            .as_ref()
            .map(|preview| (preview.texture.id(), preview.size_pt));
        egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(theme::CONTROL_CORNER_RADIUS)
            .show(ui, |ui| {
                let viewport = ui.available_size().max(Vec2::ZERO);
                ui.set_width(viewport.x);
                ui.set_height(viewport.y);
                let Some((texture_id, size_pt)) = preview_info else {
                    let placeholder = if let Some(job) = &self.tikz.job {
                        self.tr(if job.is_stopping() {
                            TextKey::TikzStopping
                        } else {
                            TextKey::TikzCompiling
                        })
                    } else {
                        self.tr(TextKey::TikzEmptyPreview)
                    };
                    ui.allocate_ui_with_layout(
                        viewport,
                        egui::Layout::centered_and_justified(egui::Direction::TopDown),
                        |ui| {
                            ui.label(egui::RichText::new(placeholder).color(tokens.text_muted));
                        },
                    );
                    return;
                };
                let (preview_rect, response) =
                    ui.allocate_exact_size(viewport, egui::Sense::click_and_drag());
                let padded = (viewport - Vec2::splat(PREVIEW_PADDING * 2.0)).max(Vec2::splat(16.0));
                let fit = (padded.x / size_pt.x).min(padded.y / size_pt.y).max(0.01);
                let scroll_id = ui.make_persistent_id("tikz-preview-canvas");
                if ui.is_enabled() && ui.rect_contains_pointer(preview_rect) {
                    let steps = scroll::ctrl_wheel_steps(ui, scroll_id.with("ctrl-wheel-accum"));
                    if steps != 0 {
                        let previous = self.persisted.tikz_zoom;
                        self.persisted.tikz_zoom = scroll::step_snapped_value(
                            previous,
                            steps,
                            scroll::ZOOM_STEPS_PER_UNIT,
                            settings::TIKZ_ZOOM_RANGE,
                        );
                        if (self.persisted.tikz_zoom - previous).abs() > f32::EPSILON {
                            let pointer = ui
                                .input(|input| input.pointer.interact_pos())
                                .unwrap_or_else(|| preview_rect.center());
                            let cursor = pointer - preview_rect.center();
                            let ratio = self.persisted.tikz_zoom / previous.max(f32::EPSILON);
                            self.tikz.preview_pan =
                                cursor + (self.tikz.preview_pan - cursor) * ratio;
                            self.save_wheel_zoom();
                            ui.ctx()
                                .request_discard("synchronize TikZ zoom and preview header");
                            if !ui.ctx().will_discard() {
                                ui.ctx().request_repaint();
                            }
                        }
                    } else {
                        let scroll_delta = ui.input(|input| input.smooth_scroll_delta());
                        if scroll_delta != Vec2::ZERO {
                            let current_size = size_pt * fit * self.persisted.tikz_zoom;
                            let target = self.tikz.preview_pan + scroll_delta;
                            let clamped = clamp_preview_pan(target, viewport, current_size);
                            self.tikz.preview_pan = clamped;
                            if (clamped - target).length_sq() > 1e-4 {
                                wheel::absorb_zoom_wheel(ui.ctx());
                            }
                        }
                    }
                }
                let size = size_pt * fit * self.persisted.tikz_zoom;
                if ui.is_enabled() {
                    if response.double_clicked_by(egui::PointerButton::Primary) {
                        self.tikz.preview_pan = Vec2::ZERO;
                    } else if response.dragged_by(egui::PointerButton::Primary)
                        || response.dragged_by(egui::PointerButton::Middle)
                    {
                        self.tikz.preview_pan += response.drag_delta();
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                }
                self.tikz.preview_pan = clamp_preview_pan(self.tikz.preview_pan, viewport, size);
                let rect =
                    Rect::from_center_size(preview_rect.center() + self.tikz.preview_pan, size);
                if ui.is_enabled()
                    && response.hovered()
                    && !response.dragged_by(egui::PointerButton::Primary)
                    && !response.dragged_by(egui::PointerButton::Middle)
                    && ui
                        .input(|input| input.pointer.hover_pos())
                        .is_some_and(|position| rect.contains(position))
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                let painter = ui.painter().with_clip_rect(preview_rect);
                let uv_max = Pos2::new(
                    rect.width() / (2.0 * CHECKER_SIZE),
                    rect.height() / (2.0 * CHECKER_SIZE),
                );
                painter.image(
                    checker_id,
                    rect,
                    Rect::from_min_max(Pos2::ZERO, uv_max),
                    Color32::WHITE,
                );
                painter.image(
                    texture_id,
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                painter.rect_stroke(
                    rect.expand(0.5),
                    0.0,
                    Stroke::new(1.0, tokens.border),
                    egui::StrokeKind::Inside,
                );
            });
    }

    fn draw_tikz_error_log(
        &self,
        ui: &mut egui::Ui,
        tokens: theme::ThemeTokens,
        pal: theme::CanvasPalette,
    ) {
        let log = self.tikz.error_log.as_deref().unwrap_or("");
        let summary = self
            .tikz
            .notice
            .as_ref()
            .map_or_else(String::new, |notice| {
                notice.localized(self.persisted.language)
            });
        let box_size = ui.available_size().max(Vec2::ZERO);
        let scroll_height = (box_size.y - 2.0 * f32::from(CODE_FRAME_VERTICAL_MARGIN)).max(0.0);
        egui::Frame::new()
            .fill(pal.bg)
            .corner_radius(theme::CONTROL_CORNER_RADIUS)
            .inner_margin(egui::Margin::symmetric(0, CODE_FRAME_VERTICAL_MARGIN))
            .show(ui, |ui| {
                ui.set_min_size(egui::vec2(box_size.x, scroll_height));
                ui.set_max_width(box_size.x);
                ui.set_max_height(scroll_height);
                ui.spacing_mut().scroll.bar_outer_margin = 4.0;
                let area = egui::ScrollArea::vertical()
                    .id_salt("tikz-compiler-log-scroll")
                    .max_width(box_size.x)
                    .max_height(scroll_height)
                    .min_scrolled_height(scroll_height)
                    .auto_shrink([false, false]);
                scroll::show_styled_scroll_area(ui, tokens, area, |ui| {
                    egui::Frame::NONE
                        .inner_margin(CODE_INNER_MARGIN)
                        .show(ui, |ui| {
                            let inner_width = ui.available_width();
                            ui.set_min_width(inner_width);
                            ui.set_max_width(inner_width);
                            if !summary.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&summary)
                                            .color(ui.visuals().error_fg_color),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            }
                            if !log.is_empty() {
                                if !summary.is_empty() {
                                    ui.add_space(theme::SPACE_SM);
                                    ui.label(
                                        egui::RichText::new(self.tr(TextKey::TikzCompilerLog))
                                            .color(tokens.text_muted),
                                    );
                                    ui.add_space(theme::SPACE_XS);
                                }
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(log).monospace().color(pal.ink),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            }
                        });
                });
            });
    }

    fn tikz_checker_texture_id(&mut self, ctx: &egui::Context, dark_mode: bool) -> egui::TextureId {
        if let Some((cached_dark, texture)) = &self.tikz.checker {
            if *cached_dark == dark_mode {
                return texture.id();
            }
        }
        let (light_cell, dark_cell) = if dark_mode {
            (Color32::from_gray(236), Color32::from_gray(216))
        } else {
            (Color32::from_gray(246), Color32::from_gray(228))
        };
        let image = egui::ColorImage {
            size: [2, 2],
            source_size: Vec2::splat(2.0),
            pixels: vec![light_cell, dark_cell, dark_cell, light_cell],
        };
        let texture = ctx.load_texture(
            "tikz-transparency-checker",
            image,
            egui::TextureOptions::NEAREST_REPEAT,
        );
        let texture_id = texture.id();
        self.tikz.checker = Some((dark_mode, texture));
        texture_id
    }
}

fn clamp_preview_pan(pan: Vec2, viewport: Vec2, size: Vec2) -> Vec2 {
    let min_visible = Vec2::new(
        size.x.min(PREVIEW_MIN_VISIBLE),
        size.y.min(PREVIEW_MIN_VISIBLE),
    );
    let max_pan = ((size + viewport) * 0.5 - min_visible).max(Vec2::ZERO);
    pan.clamp(-max_pan, max_pan)
}

fn draw_pane(
    ui: &mut egui::Ui,
    tokens: theme::ThemeTokens,
    outer: Vec2,
    draw: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let inner = (outer - Vec2::splat(2.0 * theme::SPACE_LG)).max(Vec2::ZERO);
    ui.allocate_ui_with_layout(outer, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        tokens.group_frame().show(ui, |ui| {
            ui.set_min_size(inner);
            ui.set_max_width(inner.x);
            ui.set_max_height(inner.y);
            draw(ui);
        });
    })
    .response
}
