//! Cached formula masks and themed placeholder geometry for picker and drag previews.

use super::App;
use crate::{app::placeholders, theme::CanvasPalette};
use eframe::egui::{self, Rect, Vec2};
use eqntide::{mathml::MathNode, render};

const PREVIEW_EM: f32 = 22.0;

/// A device-sized formula texture with logical placeholder rectangles.
#[derive(Clone)]
pub(super) struct Preview {
    /// Monochrome formula ink, excluding placeholder outlines.
    pub(super) texture: egui::TextureHandle,
    /// Empty slots measured in logical coordinates relative to the texture origin.
    pub(super) placeholders: Vec<Rect>,
}

impl Preview {
    /// Rasterizes a bounded formula without storing display-only markers in its snapshot.
    pub(super) fn render(
        context: &egui::Context,
        math: &MathNode,
        width: f32,
        scale: f32,
        symbol_notation: eqntide::SymbolNotation,
    ) -> Option<Self> {
        let mut decorated = math.clone();
        placeholders::inject_placeholders(&mut decorated);
        let display = eqntide::apply_symbol_notation(&decorated, symbol_notation);
        let height = render::measure(&display, 12.0)
            .map(|(_, ascent, descent)| ((ascent + descent) * PREVIEW_EM / 12.0 + 4.0).ceil())
            .unwrap_or(96.0)
            .clamp(40.0, 128.0);
        let (mask, slots) = if has_placeholder(&decorated) {
            render_template(context, &decorated, &display, width, height, scale)?
        } else {
            (
                render::render_alpha_at(
                    &display,
                    PREVIEW_EM * scale,
                    width * scale,
                    height * scale,
                )
                .ok()?,
                vec![],
            )
        };
        let image = egui::ColorImage::new(
            [mask.width as usize, mask.height as usize],
            mask.alpha
                .into_iter()
                .map(egui::Color32::from_white_alpha)
                .collect(),
        );
        Some(Self {
            texture: context.load_texture("pinned-preview", image, egui::TextureOptions::LINEAR),
            placeholders: slots,
        })
    }

    /// Paints the same dashed placeholder outlines used on the equation canvas.
    pub(super) fn paint(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        tint: egui::Color32,
        palette: CanvasPalette,
    ) {
        painter.image(
            self.texture.id(),
            rect,
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            tint,
        );
        for slot in &self.placeholders {
            App::paint_placeholder(painter, slot.translate(rect.min.to_vec2()), palette);
        }
    }
}

fn render_template(
    context: &egui::Context,
    math: &MathNode,
    display: &MathNode,
    width: f32,
    height: f32,
    scale: f32,
) -> Option<(render::AlphaMask, Vec<Rect>)> {
    let max_side = ((width.max(height) * scale).ceil() as usize)
        .min(context.input(|input| input.max_texture_side))
        .max(1) as u32;
    let font = PREVIEW_EM / render::PX_PER_PT;
    let (mut mask, mut preview) =
        render::render_interactive_alpha_bounded(display, font, scale, max_side).ok()?;
    let logical =
        Vec2::new(preview.preview.width_pt, preview.preview.height_pt) * render::PX_PER_PT;
    let fit = (width / logical.x).min(height / logical.y).min(1.0);
    if fit < 1.0 {
        let fitted_side =
            ((logical.x.max(logical.y) * fit * scale).floor() as u32).clamp(1, max_side);
        (mask, preview) =
            render::render_interactive_alpha_bounded(display, font, scale, fitted_side).ok()?;
    }
    let regions = placeholders::placeholder_regions(math, &preview);
    placeholders::clear_placeholder_alpha(&mut mask, &preview.preview, &regions);
    let pixels_per_point = Vec2::new(
        mask.width as f32 / preview.preview.width_pt,
        mask.height as f32 / preview.preview.height_pt,
    ) / scale;
    let slots = regions
        .iter()
        .map(|region| {
            Rect::from_min_size(
                egui::pos2(region.x * pixels_per_point.x, region.y * pixels_per_point.y),
                Vec2::new(
                    region.width * pixels_per_point.x,
                    region.height * pixels_per_point.y,
                ),
            )
        })
        .collect();
    Some((mask, slots))
}

fn has_placeholder(math: &MathNode) -> bool {
    math.attrs
        .iter()
        .any(|(key, _)| key == render::PLACEHOLDER_ATTR)
        || math.children.iter().any(has_placeholder)
}
