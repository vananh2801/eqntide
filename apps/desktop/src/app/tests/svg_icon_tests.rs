//! DPI, bounded-resource, and warm-rendering regressions for SVG-backed icons.

use super::super::*;
use crate::app::AppTab;
use crate::palette;
use crate::{theme::ThemeTokens, ui::svg};

#[test]
fn warm_icon_frames_reuse_pixels_across_themes_and_equation_zoom() {
    for style in [IconStyle::Math, IconStyle::Outline] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app = crate::app::tests::helpers::app();
        app.office.bridge_ready = true;
        app.persisted.icon_style = style;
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
            app.persisted.zoom += 0.1;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
            assert_eq!(svg::rasterization_count(), misses);
            assert_eq!(app.palette_texture_ids(), texture_ids);
            for texture in output.textures_delta.set.keys() {
                assert!(
                    !texture_ids.contains(texture),
                    "warm palette uploaded pixels for {style:?}"
                );
            }
            output.textures_delta.clear();
        }
    }
}

#[test]
fn category_lru_and_dpi_transitions_release_obsolete_textures() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0, 1.0] {
        ctx.set_pixels_per_point(scale);
        for group in palette::UI_GROUPS {
            app.persisted.category = group.id.into();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                app.ensure_palette_atlas(ui.ctx());
            })
            .textures_delta
            .clear();
            let atlas = app.palette.palette_atlas.as_ref().unwrap();
            assert_eq!(
                atlas.pixel_size,
                svg::physical_size(Vec2::new(40.0, 26.0), scale)
            );
            assert_eq!(
                atlas.entries.len(),
                palette::items_for_ui_group(group.id).len()
            );
            let retained_pages = std::iter::once(atlas)
                .chain(app.palette.previous_palette_atlas.iter())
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
        let current = app.persisted.category.clone();
        let previous = app
            .palette
            .previous_palette_atlas
            .as_ref()
            .unwrap()
            .sources
            .clone();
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
        app.persisted.category = current;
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
    app.persisted.category = palette::UI_GROUPS.last().unwrap().id.into();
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
    let atlas = app.palette.palette_atlas.as_ref().unwrap();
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
        app.navigation.tab = AppTab::About;
        ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
            .textures_delta
            .clear();
        assert_eq!(
            app.updates.logo_texture.as_ref().unwrap().size(),
            [(80.0 * scale) as usize; 2]
        );
    }
    let image = svg::rasterize(
        include_bytes!("../../../../../assets/brand/logo.svg"),
        [80, 80],
    );
    assert!(image.pixels.iter().any(|color| color.r() != color.g()));
}

#[test]
fn icon_style_switch_updates_sidebar_and_palette_textures_and_releases_obsolete_cache() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();

    // Start in default Math mode: sidebar uses sidebar-math-icon-*, palette uses Math atlas.
    ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
        .textures_delta
        .clear();
    let math_palette_ids = app.palette_texture_ids();
    let math_sidebar_id = app
        .sidebar_icon_texture_id("arrows-left-right")
        .expect("math sidebar arrows icon");
    assert_eq!(
        app.palette.palette_atlas.as_ref().unwrap().icon_style,
        IconStyle::Math
    );
    {
        let manager = ctx.tex_manager();
        let reader = manager.read();
        assert_eq!(
            reader.meta(math_sidebar_id).unwrap().name,
            "sidebar-math-icon-arrows-left-right"
        );
        assert_eq!(
            reader
                .allocated()
                .filter(|(_, meta)| meta.name.starts_with("sidebar-math-icon-"))
                .count(),
            palette::UI_GROUPS.len()
        );
    }

    // Batch tab 16px "arrows-left-right" stays Tabler even in Math mode.
    app.navigation.tab = AppTab::Batch;
    ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
        .textures_delta
        .clear();
    let batch_arrows_id = app
        .ui_icon_texture_id("arrows-left-right")
        .expect("batch tabler arrows icon");
    assert_ne!(batch_arrows_id, math_sidebar_id);
    {
        let manager = ctx.tex_manager();
        let reader = manager.read();
        let batch_meta = reader.meta(batch_arrows_id).unwrap();
        assert_eq!(batch_meta.name, "tabler-icon-arrows-left-right");
        assert_eq!(batch_meta.size, [16, 16]);
    }

    // Switch to Outline: obsolete sidebar-math textures are evicted, batch 16px Tabler stays,
    // and palette atlas rebuilds for Outline.
    app.navigation.tab = AppTab::Editor;
    app.persisted.icon_style = IconStyle::Outline;
    app.palette.ui_icons.set_sidebar_style(IconStyle::Outline);
    app.palette.palette_atlas = None;
    app.palette.previous_palette_atlas = None;
    ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
        .textures_delta
        .clear();

    let outline_palette_ids = app.palette_texture_ids();
    assert_ne!(outline_palette_ids, math_palette_ids);
    assert_eq!(
        app.palette.palette_atlas.as_ref().unwrap().icon_style,
        IconStyle::Outline
    );
    let outline_sidebar_id = app
        .sidebar_icon_texture_id("arrows-left-right")
        .expect("outline sidebar arrows icon");
    assert_ne!(outline_sidebar_id, math_sidebar_id);
    assert_ne!(outline_sidebar_id, batch_arrows_id);
    {
        let manager = ctx.tex_manager();
        let reader = manager.read();
        assert_eq!(
            reader
                .allocated()
                .filter(|(_, meta)| meta.name.starts_with("sidebar-math-icon-"))
                .count(),
            0
        );
        assert_eq!(
            reader.meta(outline_sidebar_id).unwrap().name,
            "tabler-icon-arrows-left-right"
        );
        assert!(reader.meta(batch_arrows_id).is_some());
        assert_eq!(
            reader
                .allocated()
                .filter(|(_, meta)| meta.name.starts_with("palette-"))
                .count(),
            1
        );
    }
}
