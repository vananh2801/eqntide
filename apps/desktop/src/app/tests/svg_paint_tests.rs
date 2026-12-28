//! Physical-pixel painting regressions for cached SVG artwork.

use super::super::*;
use crate::app::AppTab;

#[test]
fn cached_svg_pixels_match_painted_bounds_at_fractional_scales() {
    for scale in [1.2_f32, 1.25, 1.5, 1.75, 2.0] {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        ctx.set_pixels_per_point(scale);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        assert_matching_painted_pixels(&ctx, &app, &output, scale);
        app.navigation.tab = AppTab::About;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        assert_matching_painted_pixels(&ctx, &app, &output, scale);
    }
}

#[test]
fn shortcut_preview_pixels_match_their_raster_size() {
    for scale in [1.2_f32, 1.25, 1.5, 1.75] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let mut app = crate::app::tests::helpers::app();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.draw_keyboard_shortcuts_card(ui, ThemeTokens::for_mode(false));
        });
        output.textures_delta.clear();
        assert_matching_painted_pixels(&ctx, &app, &output, scale);
    }
}

fn assert_matching_painted_pixels(
    ctx: &egui::Context,
    app: &App,
    output: &egui::FullOutput,
    scale: f32,
) {
    let manager = ctx.tex_manager();
    let manager = manager.read();
    let mut painted_icons = 0;
    for clipped in &output.shapes {
        let egui::Shape::Rect(shape) = &clipped.shape else {
            continue;
        };
        let Some(brush) = &shape.brush else {
            continue;
        };
        let Some(metadata) = manager.meta(brush.fill_texture_id) else {
            continue;
        };
        let expected = if metadata.name.starts_with("palette-") {
            app.palette.palette_atlas.as_ref().unwrap().pixel_size
        } else if metadata.name.starts_with("tabler-icon-")
            || metadata.name.starts_with("sidebar-math-icon-")
            || metadata.name == "eqntide-logo"
        {
            metadata.size
        } else {
            continue;
        };
        let size = shape.rect.size() * scale;
        assert_eq!(
            [size.x.round() as usize, size.y.round() as usize],
            expected,
            "{} resampled at scale {scale}",
            metadata.name
        );
        let origin = shape.rect.min.to_vec2() * scale;
        assert!((origin.x - origin.x.round()).abs() < 0.001);
        assert!((origin.y - origin.y.round()).abs() < 0.001);
        painted_icons += 1;
    }
    assert!(painted_icons > 0, "expected painted SVG artwork");
}
