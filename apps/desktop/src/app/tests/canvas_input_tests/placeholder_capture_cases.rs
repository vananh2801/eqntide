use super::*;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

#[test]
fn placeholder_carets_render_in_both_themes_across_zoom_and_display_scale() {
    let directory = tempfile::tempdir().unwrap();
    let capture = std::env::var_os("EQNTIDE_CARET_CAPTURE").is_some();
    for dark in [false, true] {
        for zoom in [1.5, 2.0, 4.0] {
            for dpi in [1.0, 1.25] {
                for (name, source, exterior) in [
                    ("startup", "", false),
                    ("hat-body-short", "<math><mover accent=\"true\"><mrow><mi>a</mi><mi>b</mi></mrow><mo stretchy=\"true\">^</mo></mover></math>", false),
                    ("hat-body-tall", "<math><mover accent=\"true\"><mrow><mi>a</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>b</mi></mrow><mo stretchy=\"true\">^</mo></mover></math>", false),
                    ("fraction", "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>", true),
                    ("denominator", "<math><mfrac><mn>1</mn><mrow/></mfrac></math>", false),
                    ("radical", "<math><msqrt/></math>", false),
                    ("script", "<math><msup><mi>x</mi><mrow/></msup></math>", false),
                    ("accent", "<math><mover accent=\"true\"><mi>ABC</mi><mo stretchy=\"true\">^</mo></mover></math>", true),
                    ("matrix", "<math><mfenced><mtable><mtr><mtd/><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></mfenced></math>", false),
                ] {
                    let ctx = egui::Context::default();
                    crate::theme::ThemeTokens::apply_style(&ctx);
                    ctx.set_theme(if dark {
                        egui::Theme::Dark
                    } else {
                        egui::Theme::Light
                    });
                    ctx.set_pixels_per_point(dpi);
                    let mut app = crate::app::tests::helpers::app();
                    if !source.is_empty() {
                        let math = MathNode::parse(source).unwrap();
                        assert!(app.load_math(&math.to_xml(), None, None));
                    }
                    app.persisted.zoom = zoom;
                    if exterior {
                        app.document.editor.move_caret(Move::End, false);
                    } else if name.starts_with("hat-body") {
                        let node = app.document.editor.root().children[0].children[0].children[0].id;
                        app.document.editor.set_caret(Caret { node, offset: 1 }, false);
                    } else {
                        let slot = app.document.editor.canonical_stops().into_iter().find(|stop| {
                            let node = app.document.editor.node(stop.node).unwrap();
                            node.text.is_empty() && node.children.is_empty()
                        }).unwrap();
                        app.document.editor.set_caret(slot, false);
                    }
                    app.sync_render(&ctx);
                    let ink = app.active_canvas_palette(dark).caret;
                    let width = (400.0 * dpi) as usize;
                    let height = (220.0 * dpi) as usize;
                    let mut pixels = vec![[0_u8; 4]; width * height];
                    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
                    for frame in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(Rect::from_min_size(
                                    Pos2::ZERO,
                                    Vec2::new(400.0, 220.0),
                                )),
                                time: Some(frame as f64 * 0.01),
                                ..Default::default()
                            },
                            |ui| {
                                ui.memory_mut(|memory| {
                                    memory.request_focus(App::editor_focus_id(StartupFocus::Canvas))
                                });
                                app.draw_canvas(ui);
                            },
                        );
                        assert!(output.shapes.iter().any(|shape| matches!(
                            &shape.shape, egui::Shape::LineSegment { points, stroke }
                                if stroke.color == ink && stroke.width == 1.5 && points[0].x == points[1].x
                        )), "missing caret: {name}, dark={dark}, zoom={zoom}, dpi={dpi}");
                        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                        let mut buffer = BufferMutRef::new(&mut pixels, width, height);
                        renderer.render(
                            &mut buffer,
                            &primitives,
                            &output.textures_delta,
                            output.pixels_per_point,
                        );
                        output.textures_delta.clear();
                    }
                    assert!(pixels.iter().any(|pixel| pixel != &pixels[0]));
                    if capture {
                        image::save_buffer(
                            directory
                                .path()
                                .join(format!("{name}-{dark}-{zoom}-{dpi}.png")),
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
    if capture {
        println!("Caret captures: {}", directory.keep().display());
    }
}
