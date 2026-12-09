//! Shared CPU SVG rasterization for backend-independent, DPI-sized icon textures.
//!
//! Bundled SVG --> physical-size RGBA --> cached egui texture --> hardware/software painter.

use eframe::egui::{self, emath::GuiRounding as _, ColorImage, Rect, Vec2};
use resvg::{tiny_skia, usvg};

#[cfg(test)]
thread_local! {
    static RASTERIZATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Paints cached SVG pixels at their exact raster size inside an unchanged logical slot.
pub(crate) struct SvgImage {
    image: egui::Image<'static>,
    logical_size: Vec2,
    pixel_size: [usize; 2],
}

impl SvgImage {
    /// Wraps a texture-backed image while keeping layout and raster dimensions separate.
    pub(crate) fn new(
        image: egui::Image<'static>,
        logical_size: Vec2,
        pixel_size: [usize; 2],
    ) -> Self {
        Self {
            image,
            logical_size,
            pixel_size,
        }
    }

    /// Paints the image centered and pixel-aligned in an existing logical slot.
    pub(crate) fn paint_at(&self, ui: &egui::Ui, slot: Rect) {
        let scale = ui.pixels_per_point();
        let size = Vec2::new(self.pixel_size[0] as f32, self.pixel_size[1] as f32) / scale;
        let origin = (slot.center() - size * 0.5).round_to_pixels(scale);
        self.image.paint_at(ui, Rect::from_min_size(origin, size));
    }
}

impl egui::Widget for SvgImage {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let (slot, response) = ui.allocate_exact_size(self.logical_size, egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::new(egui::Role::Image));
        if ui.is_rect_visible(slot) {
            self.paint_at(ui, slot);
        }
        response
    }
}

impl From<SvgImage> for egui::Atom<'static> {
    fn from(image: SvgImage) -> Self {
        Self::paint(image.logical_size, move |ui, args| {
            image.paint_at(ui, args.rect)
        })
    }
}

/// Reports this test thread's SVG cache misses without interference from other tests.
#[cfg(test)]
pub(crate) fn rasterization_count() -> usize {
    RASTERIZATIONS.with(std::cell::Cell::get)
}

/// Rounds logical dimensions to positive physical pixel dimensions.
pub(crate) fn physical_size(logical: Vec2, pixels_per_point: f32) -> [usize; 2] {
    [logical.x, logical.y].map(|dimension| (dimension * pixels_per_point).round().max(1.0) as usize)
}

/// Rasterizes trusted bundled SVG bytes without fonts or external image resources.
pub(crate) fn rasterize(bytes: &[u8], size: [usize; 2]) -> ColorImage {
    #[cfg(test)]
    RASTERIZATIONS.with(|counter| counter.set(counter.get() + 1));
    let source = std::str::from_utf8(bytes).expect("bundled SVG is UTF-8");
    let source = source.replace("currentColor", "#FFFFFF");
    let tree =
        usvg::Tree::from_str(&source, &usvg::Options::default()).expect("bundled SVG is valid");
    let mut pixels = tiny_skia::Pixmap::new(size[0] as u32, size[1] as u32)
        .expect("bundled SVG physical size is valid");
    let transform = tiny_skia::Transform::from_scale(
        size[0] as f32 / tree.size().width(),
        size[1] as f32 / tree.size().height(),
    );
    resvg::render(&tree, transform, &mut pixels.as_mut());
    ColorImage::from_rgba_premultiplied(size, pixels.data())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_physical_dimensions_at_supported_scales() {
        for (scale, expected) in [(1.0, 16), (1.25, 20), (1.5, 24), (2.0, 32), (3.0, 48)] {
            assert_eq!(physical_size(Vec2::splat(16.0), scale), [expected; 2]);
        }
        assert_eq!(physical_size(Vec2::ZERO, 0.0), [1; 2]);
    }

    #[test]
    fn preserves_premultiplied_alpha_and_color() {
        let pixels = rasterize(br##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><path fill="#ff0000" opacity="0.5" d="M0 0h2v2H0z"/></svg>"##, [2, 2]);
        for pixel in pixels.pixels {
            assert!((127..=128).contains(&pixel.a()));
            assert_eq!(pixel.r(), pixel.a());
            assert_eq!(pixel.g(), 0);
        }
    }

    #[test]
    fn current_color_is_a_white_mask_for_theme_tinting() {
        let image = rasterize(br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><circle cx="2" cy="2" r="1.8" fill="currentColor" opacity="0.68"/></svg>"#, [4, 4]);
        assert!(image.pixels.iter().any(|pixel| pixel.a() > 0));
        for pixel in image.pixels {
            assert_eq!(pixel.r(), pixel.a());
            assert_eq!(pixel.g(), pixel.a());
            assert_eq!(pixel.b(), pixel.a());
        }
    }
}
