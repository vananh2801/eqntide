//! DPI, bounded-resource, and warm-rendering regressions for SVG-backed icons.

use super::super::*;
use crate::{theme::ThemeTokens, ui::svg};

#[test]
fn warm_icon_frames_reuse_pixels_across_themes_and_equation_zoom() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.bridge_ready = true;
    for _ in 0..3 {
        ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
            .textures_delta
            .clear();
    }
    let misses = svg::rasterization_count();
    let texture_ids = app.palette_texture_ids();
    for dark in [false, true, false] {
        ctx.set_theme(if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        app.zoom += 0.1;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        assert_eq!(svg::rasterization_count(), misses);
        assert_eq!(app.palette_texture_ids(), texture_ids);
        for texture in output.textures_delta.set.keys() {
            assert!(
                !texture_ids.contains(texture),
                "warm palette uploaded pixels"
            );
        }
        output.textures_delta.clear();
    }
}

#[test]
fn category_lru_and_dpi_transitions_release_obsolete_textures() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0, 1.0] {
        ctx.set_pixels_per_point(scale);
        for group in palette::UI_GROUPS {
            app.category = group.id.into();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                app.ensure_palette_atlas(ui.ctx());
            })
            .textures_delta
            .clear();
            let atlas = app.palette_atlas.as_ref().unwrap();
            assert_eq!(
                atlas.pixel_size,
                svg::physical_size(Vec2::new(40.0, 26.0), scale)
            );
            assert_eq!(
                atlas.entries.len(),
                palette::items_for_ui_group(group.id).len()
            );
            let retained_pages = std::iter::once(atlas)
                .chain(app.previous_palette_atlas.iter())
                .map(|cached| 1 + cached.extra_pages.len())
                .sum::<usize>();
            let allocated = ctx.tex_manager();
            assert_eq!(
                allocated
                    .read()
                    .allocated()
                    .filter(|(_, metadata)| metadata.name.starts_with("palette-"))
                    .count(),
                retained_pages
            );
        }
        let current = app.category.clone();
        let previous = app.previous_palette_atlas.as_ref().unwrap().sources.clone();
        let misses = svg::rasterization_count();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            app.ensure_palette_sources(ui.ctx(), previous.clone(), Vec2::new(40.0, 26.0));
        })
        .textures_delta
        .clear();
        assert_eq!(
            svg::rasterization_count(),
            misses,
            "previous category was rebuilt"
        );
        app.category = current;
    }
}

#[test]
fn ui_icon_sizes_colors_and_variants_share_bounded_current_scale_cache() {
    let ctx = egui::Context::default();
    let mut icons = crate::ui::icons::IconCache::default();
    for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0, 1.0] {
        ctx.set_pixels_per_point(scale);
        ctx.run_ui(egui::RawInput::default(), |ui| {
            for size in [16.0_f32, 20.0] {
                let _ = icons.image(ui.ctx(), "arrows-left-right", size, egui::Color32::WHITE);
            }
        })
        .textures_delta
        .clear();
        let misses = svg::rasterization_count();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = icons.image(ui.ctx(), "arrows-left-right", 20.0, egui::Color32::RED);
        })
        .textures_delta
        .clear();
        assert_eq!(svg::rasterization_count(), misses);
        assert_eq!(
            icons.get("arrows-left-right").unwrap().size(),
            [(20.0 * scale).round() as usize; 2]
        );
        let manager = ctx.tex_manager();
        assert_eq!(
            manager
                .read()
                .allocated()
                .filter(|(_, meta)| meta.name.starts_with("tabler-icon-"))
                .count(),
            2
        );
    }
}

#[test]
fn constrained_atlas_pages_cover_every_icon_without_clipping() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.category = palette::UI_GROUPS.last().unwrap().id.into();
    let mut input = egui::RawInput {
        max_texture_side: Some(1024),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(3.0);
    ctx.run_ui(input, |ui| {
        app.ensure_palette_sources(
            ui.ctx(),
            palette::PALETTE.iter().map(|item| item.2).collect(),
            Vec2::new(40.0, 26.0),
        );
    })
    .textures_delta
    .clear();
    let atlas = app.palette_atlas.as_ref().unwrap();
    assert!(!atlas.extra_pages.is_empty());
    assert_eq!(atlas.entries.len(), palette::PALETTE.len());
    let pages = std::iter::once(&atlas.texture)
        .chain(atlas.extra_pages.iter())
        .collect::<Vec<_>>();
    for texture in &pages {
        assert!(texture.size().iter().all(|side| *side <= 1024));
    }
    for entry in atlas.entries.values() {
        assert!(pages.iter().any(|texture| texture.id() == entry.texture_id));
        assert!(entry.uv.min.x >= 0.0 && entry.uv.min.y >= 0.0);
        assert!(entry.uv.max.x <= 1.0 && entry.uv.max.y <= 1.0);
    }
}

#[test]
fn about_logo_rasterizes_at_display_size_and_preserves_color() {
    for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let mut app = crate::app::tests::helpers::app();
        app.tab = 3;
        ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
            .textures_delta
            .clear();
        assert_eq!(
            app.logo_texture.as_ref().unwrap().size(),
            [(80.0 * scale) as usize; 2]
        );
    }
    let image = svg::rasterize(
        include_bytes!("../../../../../assets/brand/logo.svg"),
        [80, 80],
    );
    assert!(image.pixels.iter().any(|color| color.r() != color.g()));
}
