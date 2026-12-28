use super::*;
use crate::app::AppTab;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

#[test]
fn drop_overlay_renders_in_both_themes_backgrounds_and_display_scales() {
    let directory = tempfile::tempdir().unwrap();
    let wallpaper = directory.path().join("wallpaper.png");
    image::RgbaImage::from_pixel(32, 32, image::Rgba([40, 100, 120, 255]))
        .save(&wallpaper)
        .unwrap();
    for dark in [false, true] {
        for background in [false, true] {
            for scale in [1.0_f32, 1.2, 1.25, 1.5] {
                let ctx = egui::Context::default();
                ThemeTokens::apply_style(&ctx);
                ctx.set_theme(if dark {
                    egui::Theme::Dark
                } else {
                    egui::Theme::Light
                });
                ctx.set_pixels_per_point(scale);
                let mut app = crate::app::tests::helpers::app();
                app.navigation.tab = AppTab::Batch;
                if background {
                    app.set_background_image_from_path(&wallpaper, &ctx);
                }
                for index in 0..25 {
                    app.add_files(vec![PathBuf::from(format!("sample-{index}.docx"))]);
                }
                let width = (MIN_WINDOW_SIZE[0] * scale).round() as usize;
                let height = (MIN_WINDOW_SIZE[1] * scale).round() as usize;
                let mut pixels = vec![[0_u8; 4]; width * height];
                let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
                for phase in ["idle", "guiding", "ready"] {
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(Rect::from_min_size(
                                    Pos2::ZERO,
                                    Vec2::from(MIN_WINDOW_SIZE),
                                )),
                                hovered_files: if phase == "idle" {
                                    vec![]
                                } else {
                                    vec![egui::HoveredFile {
                                        path: Some(PathBuf::from("sample.docx")),
                                        ..Default::default()
                                    }]
                                },
                                events: vec![egui::Event::PointerMoved(if phase == "guiding" {
                                    Pos2::new(30.0, 25.0)
                                } else {
                                    Pos2::new(500.0, 250.0)
                                })],
                                ..Default::default()
                            },
                            |ui| app.draw_ui(ui),
                        );
                        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                        renderer.render(
                            &mut BufferMutRef::new(&mut pixels, width, height),
                            &primitives,
                            &output.textures_delta,
                            output.pixels_per_point,
                        );
                        output.textures_delta.clear();
                    }
                    let workspace = app.batch.file_drag.target.unwrap();
                    if phase != "idle" {
                        let sample = |position: Pos2| {
                            pixels[(position.y * scale) as usize * width
                                + (position.x * scale) as usize]
                        };
                        let corner = workspace.left_top() + Vec2::splat(20.0);
                        assert_eq!(
                            sample(corner),
                            sample(corner + Vec2::new(0.0, 80.0)),
                            "overlay revealed toolbar/list pixels"
                        );
                        if !dark {
                            let fill = sample(corner);
                            assert!(
                                fill[..3].iter().all(|channel| *channel >= 220),
                                "Light overlay should use a pale accent tint: {fill:?}"
                            );
                        }
                    }
                    if std::env::var_os("EQNTIDE_DROP_CAPTURE").is_some() {
                        image::save_buffer(
                            directory
                                .path()
                                .join(format!("drop-{dark}-{background}-{scale}-{phase}.png")),
                            bytemuck::cast_slice(&pixels),
                            width as u32,
                            height as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
    if std::env::var_os("EQNTIDE_DROP_CAPTURE").is_some() {
        println!("Drop captures: {}", directory.keep().display());
    }
}
