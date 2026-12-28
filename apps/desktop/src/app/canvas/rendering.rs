//! Synchronous canvas rendering and delayed zoom raster updates.

use crate::{
    app::{placeholders, App, CANVAS_FONT_PT, ZOOM_RERASTER_DELAY},
    i18n::TextKey,
    Rendered,
};
use eframe::egui::{self, Color32, Vec2};
use std::time::Instant;

impl App {
    /// Computes the target raster scale matching 1 texel = 1 physical display pixel.
    pub(in crate::app) fn target_canvas_raster_scale(&self, ctx: &egui::Context) -> f32 {
        let ppp = ctx.pixels_per_point().max(1.0);
        self.persisted.zoom * (96.0 / 72.0) * ppp / eqntide::render::PX_PER_PT
    }

    /// Schedules a debounced re-rasterization after a zoom or display-scale change.
    pub(in crate::app) fn schedule_zoom_reraster(&mut self, ctx: &egui::Context, now: Instant) {
        self.canvas_render.zoom_reraster_deadline = Some(now + ZOOM_RERASTER_DELAY);
        ctx.request_repaint_after(ZOOM_RERASTER_DELAY);
    }

    /// Advances any pending zoom/DPI re-rasterization timer and bumps `render_key` once settled.
    pub(in crate::app) fn poll_zoom_reraster(&mut self, ctx: &egui::Context, now: Instant) {
        let target_scale = self.target_canvas_raster_scale(ctx);
        if let Some(deadline) = self.canvas_render.zoom_reraster_deadline {
            if now >= deadline {
                self.canvas_render.zoom_reraster_deadline = None;
                if self
                    .canvas_render
                    .rendered_raster_scale
                    .is_none_or(|prev| (prev - target_scale).abs() > 1e-3)
                {
                    self.canvas_render.render_key += 1;
                }
            } else {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
        } else if self.canvas_render.requested_key == self.canvas_render.render_key
            && self
                .canvas_render
                .rendered_raster_scale
                .is_some_and(|prev| (prev - target_scale).abs() > 1e-3)
        {
            self.schedule_zoom_reraster(ctx, now);
        }
    }

    /// Rasterizes and applies the current equation with its placeholder geometry.
    pub(in crate::app) fn request_render(&mut self, ctx: &egui::Context) {
        self.canvas_render.zoom_reraster_deadline = None;
        self.canvas_render.requested_key = self.canvas_render.render_key;
        let font = CANVAS_FONT_PT;
        let mut math = self.document.editor.math();
        placeholders::inject_placeholders(&mut math);
        let display_math = eqntide::apply_symbol_notation(&math, self.persisted.symbol_notation);
        let raster_scale = self.target_canvas_raster_scale(ctx);
        let max_side_px = ctx
            .input(|input| input.max_texture_side)
            .clamp(1, u32::MAX as usize) as u32;
        let render_started = crate::perf::diagnostics::enabled().then(Instant::now);
        let result = eqntide::render::render_interactive_alpha_bounded(
            &display_math,
            font,
            raster_scale,
            max_side_px,
        )
        .map_err(|err| err.to_string())
        .map(|(mut mask, preview)| {
            let placeholders = placeholders::placeholder_regions(&math, &preview);
            placeholders::clear_placeholder_alpha(&mut mask, &preview.preview, &placeholders);
            let pixels = mask
                .alpha
                .into_iter()
                .map(Color32::from_white_alpha)
                .collect();
            let image = egui::ColorImage {
                size: [mask.width as usize, mask.height as usize],
                source_size: Vec2::new(mask.width as f32, mask.height as f32),
                pixels,
            };
            Rendered {
                placeholders,
                image,
                preview,
            }
        });
        if let (Some(started), Ok(rendered)) = (render_started, &result) {
            crate::perf::diagnostics::trace(
                "equation-render",
                started.elapsed().as_micros() as u64,
                serde_json::json!({
                    "zoom": self.persisted.zoom,
                    "raster_scale": raster_scale,
                    "tex_w": rendered.image.size[0],
                    "tex_h": rendered.image.size[1],
                }),
            );
        }
        self.apply_render_result(ctx, raster_scale, result);
    }

    /// Refreshes the canvas immediately when its equation or raster scale changes.
    pub(in crate::app) fn sync_render(&mut self, ctx: &egui::Context) {
        let pass_nr = ctx.cumulative_pass_nr();
        // A changed equation already rasterizes at the target density.
        if self.canvas_render.requested_key == self.canvas_render.render_key
            && self.canvas_render.last_zoom_poll_pass != Some(pass_nr)
        {
            self.canvas_render.last_zoom_poll_pass = Some(pass_nr);
            self.poll_zoom_reraster(ctx, Instant::now());
        }
        if self.canvas_render.requested_key != self.canvas_render.render_key {
            self.request_render(ctx);
        }
    }

    /// Uploads a synchronous render result and updates associated hit geometry.
    pub(in crate::app) fn apply_render_result(
        &mut self,
        ctx: &egui::Context,
        raster_scale: f32,
        result: Result<Rendered, String>,
    ) {
        match result {
            Ok(mut rendered) => {
                crate::perf::diagnostics::count("equation-upload");
                let image = std::mem::take(&mut rendered.image);
                if let Some(texture) = &mut self.canvas_render.texture {
                    texture.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.canvas_render.texture =
                        Some(ctx.load_texture("equation", image, egui::TextureOptions::LINEAR));
                }
                self.canvas_render.rendered = Some(rendered);
                self.canvas_render.rendered_raster_scale = Some(raster_scale);
            }
            Err(err) => {
                let xml = self.document.editor.math().to_xml();
                let saved = self.record_editor_error(
                    "render",
                    &err,
                    None,
                    None,
                    None,
                    Some("mathml"),
                    Some(&xml),
                );
                self.status = self.status_with_report(
                    crate::status::StatusMessage::format(
                        TextKey::SessionRenderError,
                        &[("err", &err)],
                    ),
                    saved.as_deref(),
                );
                self.canvas_render.texture = None;
                self.canvas_render.rendered = None;
                self.canvas_render.rendered_raster_scale = None;
            }
        }
    }
}
