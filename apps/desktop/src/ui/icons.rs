//! Bundled Tabler and math SVG lookup and bounded, DPI-aware monochrome texture caching.

use super::svg;
use crate::theme::IconStyle;
use eframe::egui::{self, Color32, Vec2};
use std::collections::HashMap;

/// Default logical size (in DIP) for standard toolbar and button icons.
pub(crate) const UI_ICON_SIZE: f32 = 16.0;

/// Current-scale textures shared across theme and interaction color states.
#[derive(Default)]
pub(crate) struct IconCache {
    textures: HashMap<(IconKey, [usize; 2]), egui::TextureHandle>,
    scale_key: [usize; 7],
    sidebar_style: IconStyle,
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

    /// Updates the active sidebar icon style and evicts cached sidebar-category textures on change.
    pub(crate) fn set_sidebar_style(&mut self, style: IconStyle) {
        if self.sidebar_style == style {
            return;
        }
        self.sidebar_style = style;
        self.textures
            .retain(|(key, _), _| matches!(key, IconKey::Tabler(_)));
    }

    /// Returns the largest current-scale texture for a name in tests.
    #[cfg(test)]
    pub(crate) fn get(&self, name: &str) -> Option<&egui::TextureHandle> {
        self.textures
            .iter()
            .filter(|((key, _), _)| key.name() == name)
            .max_by_key(|((_, size), _)| size[0])
            .map(|(_, texture)| texture)
    }

    /// Returns the uploaded texture ID for a name in tests.
    #[cfg(test)]
    pub(crate) fn texture_id(&self, name: &str) -> Option<egui::TextureId> {
        self.textures
            .iter()
            .filter(|((key, _), _)| key.name() == name)
            .min_by_key(|((_, size), _)| size[0])
            .map(|(_, texture)| texture.id())
    }

    /// Returns the cached sidebar texture ID for `name` under `style` in tests.
    #[cfg(test)]
    pub(crate) fn sidebar_texture_id(
        &self,
        name: &str,
        style: IconStyle,
    ) -> Option<egui::TextureId> {
        self.textures
            .iter()
            .filter(|((key, _), _)| {
                matches!(
                    (style, key),
                    (IconStyle::Math, IconKey::SidebarMath(key_name))
                        | (IconStyle::Outline, IconKey::SidebarOutline(key_name))
                        if *key_name == name
                )
            })
            .max_by_key(|((_, size), _)| size[0])
            .map(|(_, texture)| texture.id())
    }

    /// Returns a tinted Tabler UI chrome image, rasterizing only on cache misses.
    pub(crate) fn image(
        &mut self,
        ctx: &egui::Context,
        name: &'static str,
        size: f32,
        tint: Color32,
    ) -> svg::SvgImage {
        self.sync_scale(ctx);
        let dimensions = svg::physical_size(Vec2::splat(size), ctx.pixels_per_point());
        let texture = self
            .textures
            .entry((IconKey::Tabler(name), dimensions))
            .or_insert_with(|| load_tabler_texture(ctx, name, dimensions));
        svg::SvgImage::new(
            egui::Image::new((texture.id(), Vec2::splat(size))).tint(tint),
            Vec2::splat(size),
            dimensions,
        )
    }

    /// Returns a tinted sidebar category icon image using the selected `style`.
    pub(crate) fn sidebar_image(
        &mut self,
        ctx: &egui::Context,
        name: &'static str,
        style: IconStyle,
        size: f32,
        tint: Color32,
    ) -> svg::SvgImage {
        self.sync_scale(ctx);
        self.set_sidebar_style(style);
        let dimensions = svg::physical_size(Vec2::splat(size), ctx.pixels_per_point());
        let key = match style {
            IconStyle::Math => IconKey::SidebarMath(name),
            IconStyle::Outline => IconKey::SidebarOutline(name),
        };
        let texture = self
            .textures
            .entry((key, dimensions))
            .or_insert_with(|| match style {
                IconStyle::Math => {
                    let source = sidebar_math_icon_source(name).replace("currentColor", "#FFFFFF");
                    ctx.load_texture(
                        format!("sidebar-math-icon-{name}"),
                        svg::rasterize(source.as_bytes(), dimensions),
                        egui::TextureOptions::LINEAR,
                    )
                }
                IconStyle::Outline => load_tabler_texture(ctx, name, dimensions),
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
        "pin" => include_str!("../../../../assets/icons/sources/tabler/pin.svg"),
        "pin-pinned" => include_str!("../../../../assets/icons/sources/tabler/pin-pinned.svg"),
        "trash" => include_str!("../../../../assets/icons/sources/tabler/trash.svg"),
        "grip-vertical" => {
            include_str!("../../../../assets/icons/sources/tabler/grip-vertical.svg")
        }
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
        "caret-down" => include_str!("../../../../assets/icons/sources/tabler/caret-down.svg"),
        "caret-up" => include_str!("../../../../assets/icons/sources/tabler/caret-up.svg"),
        "chevron-down" => {
            include_str!("../../../../assets/icons/sources/tabler/chevron-down.svg")
        }
        "chevron-left" => {
            include_str!("../../../../assets/icons/sources/tabler/chevron-left.svg")
        }
        "chevron-right" => {
            include_str!("../../../../assets/icons/sources/tabler/chevron-right.svg")
        }
        "eye" => include_str!("../../../../assets/icons/sources/tabler/eye.svg"),
        "file" => include_str!("../../../../assets/icons/sources/tabler/file.svg"),
        "file-upload" => include_str!("../../../../assets/icons/sources/tabler/file-upload.svg"),
        "file-type-docx" => {
            include_str!("../../../../assets/icons/sources/tabler/file-type-docx.svg")
        }
        "folder" => include_str!("../../../../assets/icons/sources/tabler/folder.svg"),
        "folder-open" => {
            include_str!("../../../../assets/icons/sources/tabler/folder-open.svg")
        }
        "geometry" => include_str!("../../../../assets/icons/sources/tabler/geometry.svg"),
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
        "template" => include_str!("../../../../assets/icons/sources/tabler/template.svg"),
        "user" => include_str!("../../../../assets/icons/sources/tabler/user.svg"),
        "x-power-y" => include_str!("../../../../assets/icons/sources/tabler/x-power-y.svg"),
        other => panic!("unknown tabler icon: {other}"),
    }
}

/// Returns embedded SVG markup for the named bundled sidebar math icon.
pub(crate) fn sidebar_math_icon_source(name: &str) -> &'static str {
    match name {
        "alpha" => include_str!("../../../../assets/icons/sources/sidebar-math/alpha.svg"),
        "arrow-autofit-right" => {
            include_str!("../../../../assets/icons/sources/sidebar-math/arrow-autofit-right.svg")
        }
        "arrows-left-right" => {
            include_str!("../../../../assets/icons/sources/sidebar-math/arrows-left-right.svg")
        }
        "math-avg" => include_str!("../../../../assets/icons/sources/sidebar-math/math-avg.svg"),
        "math-equal-lower" => {
            include_str!("../../../../assets/icons/sources/sidebar-math/math-equal-lower.svg")
        }
        "math-integral" => {
            include_str!("../../../../assets/icons/sources/sidebar-math/math-integral.svg")
        }
        "math-sin" => include_str!("../../../../assets/icons/sources/sidebar-math/math-sin.svg"),
        "math-x-divide-y" => {
            include_str!("../../../../assets/icons/sources/sidebar-math/math-x-divide-y.svg")
        }
        "matrix" => include_str!("../../../../assets/icons/sources/sidebar-math/matrix.svg"),
        "overline" => include_str!("../../../../assets/icons/sources/sidebar-math/overline.svg"),
        "parentheses" => {
            include_str!("../../../../assets/icons/sources/sidebar-math/parentheses.svg")
        }
        "sum" => include_str!("../../../../assets/icons/sources/sidebar-math/sum.svg"),
        "x-power-y" => include_str!("../../../../assets/icons/sources/sidebar-math/x-power-y.svg"),
        other => panic!("unknown sidebar math icon: {other}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum IconKey {
    Tabler(&'static str),
    SidebarOutline(&'static str),
    SidebarMath(&'static str),
}

impl IconKey {
    #[cfg(test)]
    fn name(self) -> &'static str {
        match self {
            Self::Tabler(name) | Self::SidebarOutline(name) | Self::SidebarMath(name) => name,
        }
    }
}

fn load_tabler_texture(
    ctx: &egui::Context,
    name: &'static str,
    dimensions: [usize; 2],
) -> egui::TextureHandle {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_carets_are_visible_and_distinct_at_both_scales() {
        for size in [16, 32] {
            let render = |name| {
                let source = tabler_icon_source(name).replace("currentColor", "#FFFFFF");
                let image = svg::rasterize(source.as_bytes(), [size, size]);
                assert!(image.pixels.iter().any(|pixel| pixel.a() > 0));
                image.pixels
            };
            assert_ne!(render("caret-down"), render("caret-up"));
        }
    }
}
