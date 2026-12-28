use super::*;
use crate::app::AppTab;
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
                let scale = if width == 1400 { 1.25 } else { 1.0 };
                ctx.set_pixels_per_point(scale);
                let pixel_width = (width as f32 * scale).round() as usize;
                let pixel_height = (570.0 * scale).round() as usize;
                let mut app = crate::app::tests::helpers::app();
                app.navigation.tab = AppTab::Batch;
                app.persisted.batch_target = 1;
                app.persisted.batch_font_pt = Some(14.0);
                if background {
                    app.set_background_image_from_path(&wallpaper, &ctx);
                    app.persisted.background_opacity = 0.81;
                    app.persisted.background_accent_enabled = true;
                }
                let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
                let mut pixels = vec![[0_u8; 4]; pixel_width * pixel_height];
                for phase in [
                    "empty",
                    "ready",
                    "disclosure-hovered",
                    "checkbox-hovered",
                    "folder-hovered",
                    "hovered",
                    "running",
                    "stopping",
                    "completed",
                    "scrolled",
                ] {
                    if phase == "ready" {
                        for name in [
                            "latex/TikZ/data/chapter-01.docx",
                            "chapter-02-with-a-long-document-name-for-batch-conversion.docx",
                            "appendix.docx",
                            "archive/previous.docx",
                        ] {
                            app.push_batch_item(batch::BatchItem::from_folder(
                                PathBuf::from("Documents").join(name),
                                PathBuf::from("Documents"),
                            ));
                        }
                        app.batch.batch_entries[2].state.selected = false;
                        app.batch
                            .batch_collapsed_dirs
                            .insert("root:Documents/archive".into());
                        app.push_batch_item(batch::BatchItem::file(PathBuf::from(
                            "standalone.docx",
                        )));
                        app.batch.batch_entries[4].state.selected = false;
                        for index in 0..8 {
                            app.push_batch_item(batch::BatchItem::file(PathBuf::from(format!(
                                "additional-{index}.docx",
                            ))));
                            app.batch.batch_entries.last_mut().unwrap().state.selected = false;
                        }
                    }
                    app.batch.batch_run.running = matches!(phase, "running" | "stopping");
                    app.batch
                        .batch_run
                        .stop
                        .store(phase == "stopping", std::sync::atomic::Ordering::Relaxed);
                    if phase == "running" {
                        app.batch.batch_run.total = 3;
                        for entry in app
                            .batch
                            .batch_entries
                            .iter_mut()
                            .filter(|entry| entry.state.selected)
                        {
                            entry.outcome = batch::BatchOutcome::Waiting;
                        }
                    }
                    if phase == "completed" {
                        app.batch.batch_run.completed = 2;
                        app.batch.batch_run.document_failures = 1;
                        app.batch.batch_run.totals = [10, 9, 1, 0];
                        app.batch.batch_entries[0].outcome = batch::BatchOutcome::Completed {
                            counts: [10, 9, 1, 0],
                            output_path: PathBuf::from("Documents_mathtype/chapter-01.docx"),
                        };
                        app.batch.batch_entries[0].state.last_output =
                            Some(batch::BatchRowOutput {
                                file_dir: PathBuf::from("Documents_mathtype"),
                                root_output_dir: Some(PathBuf::from("Documents_mathtype")),
                            });
                        app.batch.batch_entries[1].outcome =
                            batch::BatchOutcome::Failed("Document cannot be read".into());
                    }
                    let mut hover_position = Pos2::new(500.0, 290.0);
                    for frame in 0..3 {
                        let events = match phase {
                            "hovered" | "disclosure-hovered" | "checkbox-hovered"
                            | "folder-hovered" => {
                                vec![egui::Event::PointerMoved(hover_position)]
                            }
                            "scrolled" => vec![
                                egui::Event::PointerMoved(Pos2::new(500.0, 300.0)),
                                egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    phase: egui::TouchPhase::Move,
                                    source: egui::MouseWheelSource::Unknown,
                                    delta: Vec2::new(0.0, if frame == 0 { -110.0 } else { 0.0 }),
                                    modifiers: egui::Modifiers::NONE,
                                },
                            ],
                            _ => vec![egui::Event::PointerGone],
                        };
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(Rect::from_min_size(
                                    Pos2::ZERO,
                                    Vec2::new(width as f32, 570.0),
                                )),
                                events,
                                ..Default::default()
                            },
                            |ui| app.draw_ui(ui),
                        );
                        if phase == "hovered" {
                            hover_position =
                                find_text_center(&output, |text| text == "chapter-01.docx");
                        }
                        let hover_icon = match phase {
                            "disclosure-hovered" => Some("chevron-down"),
                            "checkbox-hovered" => Some("square-minus"),
                            "folder-hovered" => Some("folder-open"),
                            _ => None,
                        };
                        if let Some(icon) = hover_icon {
                            hover_position = find_icon_center(&output, &app, icon);
                        }
                        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                        let mut buffer = BufferMutRef::new(&mut pixels, pixel_width, pixel_height);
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
                            pixel_width as u32,
                            pixel_height as u32,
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
