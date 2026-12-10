//! Bundled Tabler SVG lookup and bounded, DPI-aware monochrome texture caching.

use super::svg;
use eframe::egui::{self, Color32, Vec2};
use std::collections::HashMap;

/// Default logical size (in DIP) for standard toolbar and button icons.
pub(crate) const UI_ICON_SIZE: f32 = 16.0;

/// Current-scale textures shared across theme and interaction color states.
#[derive(Default)]
pub(crate) struct IconCache {
    textures: HashMap<(&'static str, [usize; 2]), egui::TextureHandle>,
    scale_key: [usize; 7],
}

impl IconCache {
    /// Releases obsolete scale variants; returns whether the effective sizes changed.
    pub(crate) fn sync_scale(&mut self, ctx: &egui::Context) -> bool {
        let key = [16.0, 20.0, 40.0, 26.0, 44.0, 28.6, 80.0]
            .map(|size| svg::physical_size(Vec2::splat(size), ctx.pixels_per_point())[0]);
        if self.scale_key == key {
            return false;
        }
        self.scale_key = key;
        self.textures.clear();
        true
    }

    /// Returns the largest current-scale texture for a name in tests.
    #[cfg(test)]
    pub(crate) fn get(&self, name: &str) -> Option<&egui::TextureHandle> {
        self.textures
            .iter()
            .filter(|((key, _), _)| *key == name)
            .max_by_key(|((_, size), _)| size[0])
            .map(|(_, texture)| texture)
    }

    /// Returns the uploaded texture ID for a name in tests.
    #[cfg(test)]
    pub(crate) fn texture_id(&self, name: &str) -> Option<egui::TextureId> {
        self.textures
            .iter()
            .filter(|((key, _), _)| *key == name)
            .min_by_key(|((_, size), _)| size[0])
            .map(|(_, texture)| texture.id())
    }

    /// Returns a tinted image, rasterizing only on artwork or physical-size cache misses.
    pub(crate) fn image(
        &mut self,
        ctx: &egui::Context,
        name: &'static str,
        size: f32,
        tint: Color32,
    ) -> svg::SvgImage {
        self.sync_scale(ctx);
        let dimensions = svg::physical_size(Vec2::splat(size), ctx.pixels_per_point());
        let texture = self.textures.entry((name, dimensions)).or_insert_with(|| {
            let mut source = tabler_icon_source(name).replace("currentColor", "#FFFFFF");
            if matches!(
                name,
                "math-x-divide-y"
                    | "x-power-y"
                    | "parentheses"
                    | "math-integral"
                    | "sum"
                    | "matrix"
                    | "overline"
                    | "math-sin"
                    | "math-equal-lower"
                    | "arrows-left-right"
                    | "arrow-autofit-right"
                    | "math-avg"
                    | "alpha"
            ) {
                source = source
                    .replacen("stroke-width=\"2\"", "stroke-width=\"2.45\"", 1)
                    .replacen("viewBox=\"0 0 24 24\"", "viewBox=\"0.5 0.5 23 23\"", 1);
            }
            ctx.load_texture(
                format!("tabler-icon-{name}"),
                svg::rasterize(source.as_bytes(), dimensions),
                egui::TextureOptions::LINEAR,
            )
        });
        svg::SvgImage::new(
            egui::Image::new((texture.id(), Vec2::splat(size))).tint(tint),
            Vec2::splat(size),
            dimensions,
        )
    }
}

/// Returns embedded SVG markup for the named bundled Tabler UI icon.
pub(crate) fn tabler_icon_source(name: &str) -> &'static str {
    match name {
        "alpha" => include_str!("../../../../assets/icons/sources/tabler/alpha.svg"),
        "arrow-autofit-right" => {
            include_str!("../../../../assets/icons/sources/tabler/arrow-autofit-right.svg")
        }
        "arrow-back-up" => {
            include_str!("../../../../assets/icons/sources/tabler/arrow-back-up.svg")
        }
        "arrow-forward-up" => {
            include_str!("../../../../assets/icons/sources/tabler/arrow-forward-up.svg")
        }
        "arrows-left-right" => {
            include_str!("../../../../assets/icons/sources/tabler/arrows-left-right.svg")
        }
        "brand-github" => {
            include_str!("../../../../assets/icons/sources/tabler/brand-github.svg")
        }
        "chevron-down" => {
            include_str!("../../../../assets/icons/sources/tabler/chevron-down.svg")
        }
        "chevron-left" => {
            include_str!("../../../../assets/icons/sources/tabler/chevron-left.svg")
        }
        "chevron-right" => {
            include_str!("../../../../assets/icons/sources/tabler/chevron-right.svg")
        }
        "file" => include_str!("../../../../assets/icons/sources/tabler/file.svg"),
        "file-upload" => include_str!("../../../../assets/icons/sources/tabler/file-upload.svg"),
        "file-type-docx" => {
            include_str!("../../../../assets/icons/sources/tabler/file-type-docx.svg")
        }
        "folder" => include_str!("../../../../assets/icons/sources/tabler/folder.svg"),
        "folder-open" => {
            include_str!("../../../../assets/icons/sources/tabler/folder-open.svg")
        }
        "info-circle" => {
            include_str!("../../../../assets/icons/sources/tabler/info-circle.svg")
        }
        "layout-sidebar-left-expand" => {
            include_str!("../../../../assets/icons/sources/tabler/layout-sidebar-left-expand.svg")
        }
        "layout-sidebar-left-collapse" => {
            include_str!("../../../../assets/icons/sources/tabler/layout-sidebar-left-collapse.svg")
        }
        "license" => include_str!("../../../../assets/icons/sources/tabler/license.svg"),
        "math-avg" => include_str!("../../../../assets/icons/sources/tabler/math-avg.svg"),
        "math-equal-lower" => {
            include_str!("../../../../assets/icons/sources/tabler/math-equal-lower.svg")
        }
        "math-integral" => {
            include_str!("../../../../assets/icons/sources/tabler/math-integral.svg")
        }
        "math-sin" => include_str!("../../../../assets/icons/sources/tabler/math-sin.svg"),
        "math-x-divide-y" => {
            include_str!("../../../../assets/icons/sources/tabler/math-x-divide-y.svg")
        }
        "matrix" => include_str!("../../../../assets/icons/sources/tabler/matrix.svg"),
        "pencil" => include_str!("../../../../assets/icons/sources/tabler/pencil.svg"),
        "overline" => include_str!("../../../../assets/icons/sources/tabler/overline.svg"),
        "parentheses" => {
            include_str!("../../../../assets/icons/sources/tabler/parentheses.svg")
        }
        "settings" => include_str!("../../../../assets/icons/sources/tabler/settings.svg"),
        "square" => include_str!("../../../../assets/icons/sources/tabler/square.svg"),
        "square-check" => include_str!("../../../../assets/icons/sources/tabler/square-check.svg"),
        "square-minus" => include_str!("../../../../assets/icons/sources/tabler/square-minus.svg"),
        "sum" => include_str!("../../../../assets/icons/sources/tabler/sum.svg"),
        "user" => include_str!("../../../../assets/icons/sources/tabler/user.svg"),
        "x-power-y" => include_str!("../../../../assets/icons/sources/tabler/x-power-y.svg"),
        other => panic!("unknown tabler icon: {other}"),
    }
}
