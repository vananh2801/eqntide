//! CPU-based egui software frame presenter and cached cover-cropped wallpaper rasterizer.

use crate::perf::damage::{can_reuse_pixels, composite, FrameChange};
use eframe::egui;
use egui_software_backend::{ColorFieldOrder, EguiSoftwareRender};
use std::{num::NonZeroU32, sync::Arc};
use winit::window::Window;

/// Pre-decoded wallpaper pixels paired with a monotonic revision key for software caching.
#[derive(Clone)]
pub(crate) struct SoftwareBackgroundImage {
    /// Revision key for the source image.
    pub(crate) revision: u64,
    /// Source width in pixels.
    pub(crate) width: usize,
    /// Source height in pixels.
    pub(crate) height: usize,
    /// Decoded pixels in row-major order.
    pub(crate) pixels: Vec<egui::Color32>,
    /// Whether any source pixel is translucent.
    pub(crate) has_alpha: bool,
}

impl SoftwareBackgroundImage {
    /// Builds a software background image buffer from an egui color image.
    pub(crate) fn from_color_image(revision: u64, image: &egui::ColorImage) -> Self {
        let has_alpha = image.pixels.iter().any(|pixel| pixel.a() < 255);
        Self {
            revision,
            width: image.width(),
            height: image.height(),
            pixels: image.pixels.clone(),
            has_alpha,
        }
    }
}

/// Active wallpaper image together with the theme scrim and fallback background color.
#[derive(Clone)]
pub(crate) struct SoftwareBackgroundLayer {
    /// Wallpaper image shared with the software presenter.
    pub(crate) image: Arc<SoftwareBackgroundImage>,
    /// Theme overlay color above the wallpaper.
    pub(crate) scrim: egui::Color32,
    /// Fallback color beneath translucent wallpaper pixels.
    pub(crate) base_bg: egui::Color32,
}

/// Presents egui primitives into a `softbuffer` CPU backbuffer.
pub(crate) struct SoftwarePainter {
    _context: softbuffer::Context<Arc<Window>>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    renderer: EguiSoftwareRender,
    dims: Option<[NonZeroU32; 2]>,
    background: Option<SoftwareBackgroundLayer>,
    cached_bg: Option<CachedBackground>,
    identical_frames: u8,
}

impl SoftwarePainter {
    /// Creates a software backbuffer surface bound to `window`.
    pub(crate) fn new(window: Arc<Window>) -> Result<Self, String> {
        let context = softbuffer::Context::new(Arc::clone(&window))
            .map_err(|err| format!("Failed to create software rendering context: {err}"))?;
        let surface = softbuffer::Surface::new(&context, Arc::clone(&window))
            .map_err(|err| format!("Failed to create software rendering surface: {err}"))?;
        Ok(Self {
            _context: context,
            surface,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
            dims: None,
            background: None,
            cached_bg: None,
            identical_frames: 0,
        })
    }

    /// Reports the maximum texture edge supported by the software renderer.
    pub(crate) fn max_texture_side(&self) -> usize {
        8192
    }

    /// Updates or clears the background layer composited behind each frame.
    pub(crate) fn set_background(&mut self, background: Option<SoftwareBackgroundLayer>) {
        let key =
            |layer: &SoftwareBackgroundLayer| (layer.image.revision, layer.scrim, layer.base_bg);
        if self.background.as_ref().map(key) != background.as_ref().map(key) {
            self.identical_frames = 0;
        }
        if background.is_none() {
            self.cached_bg = None;
        }
        self.background = background;
    }

    /// Resizes the underlying `softbuffer` surface when the physical window dimensions change.
    pub(crate) fn on_window_resized(&mut self, width: NonZeroU32, height: NonZeroU32) {
        if self.dims == Some([width, height]) {
            return;
        }
        self.identical_frames = 0;
        if let Err(err) = self.surface.resize(width, height) {
            eprintln!("Failed to resize software surface: {err}");
            self.dims = None;
        } else {
            self.dims = Some([width, height]);
        }
    }

    /// Composites the background layer, renders `clipped_primitives`, and presents the frame.
    pub(crate) fn paint_and_update_textures(
        &mut self,
        pixels_per_point: f32,
        clear_color: [f32; 4],
        clipped_primitives: &[egui::ClippedPrimitive],
        textures_delta: &mut egui::TexturesDelta,
        window: &Window,
        change: FrameChange,
    ) {
        if matches!(change, FrameChange::Full) || !textures_delta.is_empty() {
            self.identical_frames = 0;
        }
        let size = window.inner_size();
        let (Some(nz_width), Some(nz_height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            self.identical_frames = 0;
            return;
        };
        if self.dims != Some([nz_width, nz_height]) {
            self.on_window_resized(nz_width, nz_height);
            if self.dims != Some([nz_width, nz_height]) {
                return;
            }
        }

        // Every early return invalidates the history, including failed presents.
        let history = std::mem::take(&mut self.identical_frames);
        let mut buffer = match self.surface.buffer_mut() {
            Ok(buffer) => buffer,
            Err(err) => {
                eprintln!("Failed to lock software backbuffer: {err}");
                return;
            }
        };

        let width = nz_width.get() as usize;
        let height = nz_height.get() as usize;
        let Some(pixel_count) = width.checked_mul(height) else {
            return;
        };
        if buffer.len() < pixel_count {
            return;
        }

        let mut damage = None;
        let reuse =
            matches!(change, FrameChange::Unchanged) && can_reuse_pixels(buffer.age(), history);
        if reuse {
            crate::perf::diagnostics::count("software-buffer-reused");
        } else {
            crate::perf::diagnostics::count("software-raster");
            let background = if let Some(layer) = self
                .background
                .as_ref()
                .filter(|layer| layer.image.width > 0 && layer.image.height > 0)
            {
                let key = CachedBackgroundKey {
                    width,
                    height,
                    revision: layer.image.revision,
                    scrim: layer.scrim.to_array(),
                    base_bg: layer.base_bg.to_array(),
                };
                let needs_rebuild = self
                    .cached_bg
                    .as_ref()
                    .is_none_or(|cached| cached.key != key);
                if needs_rebuild {
                    let mut pixels_0rgb = self
                        .cached_bg
                        .take()
                        .map(|cached| cached.pixels_0rgb)
                        .unwrap_or_default();
                    rasterize_cover_background(layer, width, height, &mut pixels_0rgb);
                    self.cached_bg = Some(CachedBackground { key, pixels_0rgb });
                }
                self.cached_bg
                    .as_ref()
                    .map(|cache| cache.pixels_0rgb.as_slice())
            } else {
                None
            };
            let started = crate::perf::diagnostics::enabled().then(std::time::Instant::now);
            self.renderer.render_to_canvas(
                width,
                height,
                clipped_primitives,
                textures_delta,
                pixels_per_point.max(0.5),
            );
            let incremental =
                change == FrameChange::Incremental && can_reuse_pixels(buffer.age(), history);
            damage = composite(
                &mut self.renderer,
                &mut buffer[..pixel_count],
                width,
                background,
                clear_color_to_0rgb(clear_color),
                incremental,
            );
            if let Some(started) = started {
                crate::perf::diagnostics::trace(
                    "raster",
                    started.elapsed().as_micros() as u64,
                    serde_json::Value::Null,
                );
            }
            textures_delta.clear();
        }
        window.pre_present_notify();
        let result = if let Some(rect) = damage {
            crate::perf::diagnostics::scroll_sample("software-damage", || {
                serde_json::json!([rect.x, rect.y, rect.width.get(), rect.height.get()])
            });
            buffer.present_with_damage(&[rect])
        } else {
            buffer.present()
        };
        if let Err(err) = result {
            eprintln!("Failed to present software backbuffer: {err}");
        } else {
            self.identical_frames = if matches!(change, FrameChange::Unchanged) {
                history.saturating_add(1)
            } else {
                1
            };
        }
    }
}

/// Rasterizes `layer` into `out_0rgb` using centered cover-crop scaling and scrim blending.
pub(crate) fn rasterize_cover_background(
    layer: &SoftwareBackgroundLayer,
    width: usize,
    height: usize,
    out_0rgb: &mut Vec<u32>,
) {
    let pixel_count = width * height;
    out_0rgb.resize(pixel_count, 0);
    if pixel_count == 0 || layer.image.width == 0 || layer.image.height == 0 {
        return;
    }

    let img_w = layer.image.width;
    let img_h = layer.image.height;
    let view_aspect = width as f32 / height as f32;
    let tex_aspect = img_w as f32 / img_h as f32;
    let (u0, u_span, v0, v_span) = if tex_aspect > view_aspect {
        let uv_w = (view_aspect / tex_aspect).clamp(0.0, 1.0);
        ((1.0 - uv_w) * 0.5, uv_w, 0.0, 1.0)
    } else {
        let uv_h = (tex_aspect / view_aspect).clamp(0.0, 1.0);
        (0.0, 1.0, (1.0 - uv_h) * 0.5, uv_h)
    };

    let x_lut = cover_crop_axis(width, u0, u_span, img_w);
    let y_lut = cover_crop_axis(height, v0, v_span, img_h);

    // `Color32::to_array()` stores premultiplied RGBA bytes.
    let [sr, sg, sb, sa] = layer.scrim.to_array();
    let inv_sa = 255 - sa as u32;
    let lut_r: [u32; 256] = std::array::from_fn(|channel| {
        let blended = (sr as u32 + ((channel as u32 * inv_sa + 127) / 255)).min(255);
        blended << 16
    });
    let lut_g: [u32; 256] = std::array::from_fn(|channel| {
        let blended = (sg as u32 + ((channel as u32 * inv_sa + 127) / 255)).min(255);
        blended << 8
    });
    let lut_b: [u32; 256] = std::array::from_fn(|channel| {
        (sb as u32 + ((channel as u32 * inv_sa + 127) / 255)).min(255)
    });

    let src_pixels = &layer.image.pixels;
    if !layer.image.has_alpha {
        for (y, &src_y) in y_lut.iter().enumerate() {
            let src_row = &src_pixels[src_y * img_w..(src_y + 1) * img_w];
            let dst_row = &mut out_0rgb[y * width..(y + 1) * width];
            for (dst, &src_x) in dst_row.iter_mut().zip(x_lut.iter()) {
                let pixel = src_row[src_x];
                *dst = lut_r[pixel.r() as usize]
                    | lut_g[pixel.g() as usize]
                    | lut_b[pixel.b() as usize];
            }
        }
    } else {
        let [br, bg, bb, _] = layer.base_bg.to_array();
        for (y, &src_y) in y_lut.iter().enumerate() {
            let src_row = &src_pixels[src_y * img_w..(src_y + 1) * img_w];
            let dst_row = &mut out_0rgb[y * width..(y + 1) * width];
            for (dst, &src_x) in dst_row.iter_mut().zip(x_lut.iter()) {
                let pixel = src_row[src_x];
                let alpha = pixel.a();
                let (r, g, b) = if alpha == 255 {
                    (pixel.r(), pixel.g(), pixel.b())
                } else {
                    let inv_a = 255 - alpha as u32;
                    (
                        (pixel.r() as u32 + ((br as u32 * inv_a + 127) / 255)).min(255) as u8,
                        (pixel.g() as u32 + ((bg as u32 * inv_a + 127) / 255)).min(255) as u8,
                        (pixel.b() as u32 + ((bb as u32 * inv_a + 127) / 255)).min(255) as u8,
                    )
                };
                *dst = lut_r[r as usize] | lut_g[g as usize] | lut_b[b as usize];
            }
        }
    }
}

#[derive(PartialEq, Eq)]
struct CachedBackgroundKey {
    width: usize,
    height: usize,
    revision: u64,
    scrim: [u8; 4],
    base_bg: [u8; 4],
}

struct CachedBackground {
    key: CachedBackgroundKey,
    pixels_0rgb: Vec<u32>,
}

fn cover_crop_axis(dst_len: usize, uv_start: f32, uv_span: f32, src_len: usize) -> Vec<usize> {
    if dst_len == 0 || src_len == 0 {
        return Vec::new();
    }
    let max_idx = src_len - 1;
    let src_f = src_len as f32;
    let inv_dst = 1.0 / dst_len as f32;
    (0..dst_len)
        .map(|i| {
            let u = uv_start + ((i as f32 + 0.5) * inv_dst) * uv_span;
            let idx = (u * src_f).floor() as isize;
            idx.clamp(0, max_idx as isize) as usize
        })
        .collect()
}

fn clear_color_to_0rgb(clear_color: [f32; 4]) -> u32 {
    let to_u8 = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u32;
    (to_u8(clear_color[0]) << 16) | (to_u8(clear_color[1]) << 8) | to_u8(clear_color[2])
}

#[cfg(test)]
mod tests;
