use super::*;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

#[test]
fn fragment_drag_feedback_renders_without_layout_changes_across_theme_accent_and_dpi() {
    let directory = tempfile::tempdir().unwrap();
    for dark in [false, true] {
        for adaptive in [false, true] {
            for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0] {
                let context = egui::Context::default();
                crate::app::gpu::register_fonts(&context);
                crate::theme::ThemeTokens::apply_style(&context);
                context.set_theme(if dark {
                    egui::Theme::Dark
                } else {
                    egui::Theme::Light
                });
                context.set_pixels_per_point(scale);
                let mut app = app();
                app.document
                    .editor
                    .replace(&crate::palette::template(r"\frac{#?}{\sqrt{#?}}+x").unwrap());
                app.document.editor.select_all();
                app.source.latex = app.document.editor.math().to_latex();
                if adaptive {
                    app.persisted.background_mode = crate::settings::BackgroundMode::Image;
                    app.persisted.background_accent = Some([40, 140, 190]);
                    app.upload_background_image(
                        &context,
                        egui::ColorImage::filled([16, 16], egui::Color32::from_rgb(40, 100, 120)),
                    );
                }
                let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
                let width = (1100.0 * scale).round() as usize;
                let height = (800.0 * scale).round() as usize;
                let mut pixels = vec![[0_u8; 4]; width * height];
                let mut position = egui::Pos2::ZERO;
                let mut toolbar = None;
                let original = app.document.editor.math();
                let selection = app.document.editor.selected_math();
                for phase in 0..8 {
                    let target = app
                        .pins
                        .toolbar
                        .map(|rect| rect.center())
                        .unwrap_or_default();
                    let moved = position + egui::vec2(35.0, 25.0);
                    let events = match phase {
                        2 => vec![egui::Event::PointerMoved(position), pointer(position, true)],
                        3 | 5 => vec![egui::Event::PointerMoved(moved)],
                        4 | 6 => vec![egui::Event::PointerMoved(target)],
                        7 => vec![egui::Event::PointerMoved(target), pointer(target, false)],
                        _ => vec![],
                    };
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1100.0, 800.0),
                            )),
                            time: Some(phase as f64 * 0.1),
                            events,
                            ..Default::default()
                        },
                        |ui| app.draw_ui(ui),
                    );
                    let rect = app.pins.toolbar.unwrap();
                    assert_eq!(rect.width(), 68.0);
                    if let Some(previous) = toolbar {
                        assert_eq!(rect, previous);
                    }
                    if phase >= 1 {
                        toolbar = Some(rect);
                    }
                    if phase == 1 {
                        let canvas = context
                            .read_response(egui::Id::unique("equation-canvas"))
                            .unwrap()
                            .rect;
                        position = app
                            .selection_rect(
                                canvas.min + egui::vec2(4.0, 8.0),
                                app.persisted.zoom * 96.0 / 72.0,
                            )
                            .unwrap()
                            .center();
                    }
                    if (3..7).contains(&phase) {
                        assert!(app.is_selection_pin_dragging());
                        assert!(!app.pins.open);
                        let tokens = crate::theme::ThemeTokens::for_mode_with_background_and_accent(
                            dark,
                            adaptive,
                            app.persisted.background_opacity,
                            if adaptive {
                                app.persisted.background_accent
                            } else {
                                None
                            },
                        );
                        let base = if dark {
                            tokens.card_bg.to_opaque()
                        } else {
                            egui::Color32::WHITE
                        };
                        let ready = phase == 4 || phase == 6;
                        let fill =
                            base.lerp_to_gamma(tokens.accent, if ready { 0.14 } else { 0.06 });
                        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                            egui::Shape::Rect(shape) if shape.rect == rect && shape.fill == fill)));
                        let manager = context.tex_manager();
                        let manager = manager.read();
                        assert!(output.shapes.iter().any(|shape| match &shape.shape {
                            egui::Shape::Mesh(mesh) =>
                                manager.meta(mesh.texture_id).is_some_and(|metadata| {
                                    if metadata.name != "pinned-preview" {
                                        return false;
                                    }
                                    let size = mesh.calc_bounds().size() * scale;
                                    assert!((size.x - metadata.size[0] as f32).abs() < 0.01);
                                    assert!((size.y - metadata.size[1] as f32).abs() < 0.01);
                                    true
                                }),
                            _ => false,
                        }));
                    }
                    assert_eq!(app.document.editor.math(), original);
                    assert_eq!(app.document.editor.selected_math(), selection);
                    let primitives = context.tessellate(output.shapes, output.pixels_per_point);
                    renderer.render(
                        &mut BufferMutRef::new(&mut pixels, width, height),
                        &primitives,
                        &output.textures_delta,
                        output.pixels_per_point,
                    );
                    output.textures_delta.clear();
                    if std::env::var_os("EQNTIDE_PIN_CAPTURE").is_some() && phase >= 3 {
                        image::save_buffer(
                            directory
                                .path()
                                .join(format!("drag-{dark}-{adaptive}-{scale}-{phase}.png")),
                            bytemuck::cast_slice(&pixels),
                            width as u32,
                            height as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                    }
                }
                assert!(!app.is_selection_pin_dragging());
                assert_eq!(app.pins.store.slots.iter().flatten().count(), 1);
            }
        }
    }
    if std::env::var_os("EQNTIDE_PIN_CAPTURE").is_some() {
        println!("Drag captures: {}", directory.keep().display());
    }
}
