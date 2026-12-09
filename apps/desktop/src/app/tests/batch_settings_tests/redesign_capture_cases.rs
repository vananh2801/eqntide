use super::*;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

#[test]
fn batch_workspace_renders_with_software_in_both_themes_and_background_modes() {
    let directory = tempfile::tempdir().unwrap();
    let wallpaper = directory.path().join("wallpaper.png");
    image::RgbaImage::from_pixel(32, 32, image::Rgba([40, 100, 120, 255]))
        .save(&wallpaper)
        .unwrap();
    for dark in [false, true] {
        for background in [false, true] {
            for width in [1058, 1400] {
                let ctx = egui::Context::default();
                ThemeTokens::apply_style(&ctx);
                ctx.set_theme(if dark {
                    egui::Theme::Dark
                } else {
                    egui::Theme::Light
                });
                let mut app = crate::app::tests::helpers::app();
                app.tab = 1;
                app.batch_target = 1;
                app.batch_font_pt = Some(14.0);
                if background {
                    app.set_background_image_from_path(&wallpaper, &ctx);
                    app.background_opacity = 0.81;
                    app.background_accent_enabled = true;
                }
                let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
                let mut pixels = vec![[0_u8; 4]; width * 570];
                for phase in ["empty", "ready", "running", "stopping", "completed"] {
                    if phase == "ready" {
                        for name in ["chapter-01.docx", "chapter-02.docx", "appendix.docx"] {
                            app.push_batch_item(batch::BatchItem::from_folder(
                                PathBuf::from("Documents").join(name),
                                PathBuf::from("Documents"),
                            ));
                        }
                        app.batch_entries[2].state.selected = false;
                    }
                    app.batch_run.running = matches!(phase, "running" | "stopping");
                    app.batch_run
                        .stop
                        .store(phase == "stopping", std::sync::atomic::Ordering::Relaxed);
                    if phase == "running" {
                        app.batch_run.total = 2;
                        for entry in app
                            .batch_entries
                            .iter_mut()
                            .filter(|entry| entry.state.selected)
                        {
                            entry.outcome = batch::BatchOutcome::Waiting;
                        }
                    }
                    if phase == "completed" {
                        app.batch_run.completed = 2;
                        app.batch_run.document_failures = 1;
                        app.batch_run.totals = [10, 9, 1, 0];
                        app.batch_entries[0].outcome = batch::BatchOutcome::Completed {
                            counts: [10, 9, 1, 0],
                            output_path: PathBuf::from("Documents_mathtype/chapter-01.docx"),
                        };
                        app.batch_entries[0].state.last_output = Some(batch::BatchRowOutput {
                            file_dir: PathBuf::from("Documents_mathtype"),
                            root_output_dir: Some(PathBuf::from("Documents_mathtype")),
                        });
                        app.batch_entries[1].outcome =
                            batch::BatchOutcome::Failed("Document cannot be read".into());
                    }
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(Rect::from_min_size(
                                    Pos2::ZERO,
                                    Vec2::new(width as f32, 570.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.draw_ui(ui),
                        );
                        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                        let mut buffer = BufferMutRef::new(&mut pixels, width, 570);
                        renderer.render(
                            &mut buffer,
                            &primitives,
                            &output.textures_delta,
                            output.pixels_per_point,
                        );
                        output.textures_delta.clear();
                    }
                    assert!(pixels.iter().any(|pixel| pixel[0] != pixels[0][0]));
                    if std::env::var_os("EQNTIDE_BATCH_CAPTURE").is_some() {
                        image::save_buffer(
                            directory
                                .path()
                                .join(format!("batch-{dark}-{background}-{width}-{phase}.png")),
                            bytemuck::cast_slice(&pixels),
                            width as u32,
                            570,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
    if std::env::var_os("EQNTIDE_BATCH_CAPTURE").is_some() {
        println!("Batch captures: {}", directory.keep().display());
    }
}
