use super::*;

fn timed_pin_frame(app: &mut App, context: &egui::Context, time: f64, events: Vec<egui::Event>) {
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 800.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| {
            app.draw_pin_toolbar(ui);
        },
    );
    output.textures_delta.clear();
}

fn direction(key: egui::Key, pressed: bool, repeat: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn pin_holds_are_paced_across_origins_and_management_modes() {
    for source in [false, true] {
        for mode in 0..3 {
            let context = egui::Context::default();
            let mut app = app();
            app.pins.store.slots[0] = Some(formula("x"));
            if source {
                app.active_editor_focus = crate::settings::StartupFocus::Latex;
                app.pin_selection();
            } else {
                app.open_pins();
            }
            match mode {
                1 => app.pins.pending = Some(formula("y")),
                2 => app.pins.moving = Some(0),
                _ => {}
            }
            timed_pin_frame(&mut app, &context, 0.0, vec![]);
            timed_pin_frame(
                &mut app,
                &context,
                0.1,
                vec![direction(egui::Key::ArrowDown, true, false)],
            );
            assert_eq!(app.pins.selected, 1);
            timed_pin_frame(
                &mut app,
                &context,
                0.2,
                vec![direction(egui::Key::ArrowDown, true, true)],
            );
            assert_eq!(app.pins.selected, 1);
            timed_pin_frame(&mut app, &context, 0.45, vec![]);
            assert_eq!(app.pins.selected, 2);
            timed_pin_frame(&mut app, &context, 0.55, vec![]);
            assert_eq!(app.pins.selected, 3);
            timed_pin_frame(
                &mut app,
                &context,
                0.56,
                vec![direction(egui::Key::ArrowDown, false, false)],
            );
            timed_pin_frame(&mut app, &context, 1.0, vec![]);
            assert_eq!(app.pins.selected, 3);
            app.pins.selected = 0;
            timed_pin_frame(
                &mut app,
                &context,
                1.1,
                vec![direction(egui::Key::ArrowUp, true, false)],
            );
            assert_eq!(app.pins.selected, 9);
            app.dismiss_pin_navigation();
            app.open_pins();
            timed_pin_frame(&mut app, &context, 2.0, vec![]);
            assert_eq!(app.pins.selected, 0);
        }
    }
}

#[test]
fn empty_row_highlights_fill_unused_actions_across_themes_and_scales() {
    use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
    let directory = tempfile::tempdir().unwrap();
    for dark in [false, true] {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let context = egui::Context::default();
            crate::theme::ThemeTokens::apply_style(&context);
            context.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            context.set_pixels_per_point(scale);
            let mut app = app();
            app.pins.store.slots[0] = Some(formula(r"\frac{x}{y}"));
            app.open_pins();
            let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
            let width = (800.0 * scale).round() as usize;
            let height = (700.0 * scale).round() as usize;
            let mut pixels = vec![[0_u8; 4]; width * height];
            let mut hover = egui::pos2(700.0, 600.0);
            for phase in 0..3 {
                if phase == 2 {
                    app.pins.selected = 1;
                }
                for _ in 0..3 {
                    let mut output = context.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(800.0, 700.0),
                            )),
                            events: vec![egui::Event::PointerMoved(hover)],
                            ..Default::default()
                        },
                        |ui| app.draw_pin_toolbar(ui),
                    );
                    let row = app.pins.rows[1].unwrap();
                    let highlight = app.pins.highlights[1].unwrap();
                    assert_eq!(highlight.right(), row.right());
                    assert!(highlight.left() > row.left() + 20.0);
                    assert!(highlight.right() <= app.pins.scroll_viewport.unwrap().right());
                    assert!(
                        app.pins.highlights[0].unwrap().right() < app.pins.trash[0].unwrap().left()
                    );
                    assert!(app.pins.trash[1].is_none() && app.pins.handles[1].is_none());
                    if phase == 1 {
                        hover = egui::pos2(highlight.right() - 8.0, highlight.center().y);
                    }
                    let primitives = context.tessellate(output.shapes, output.pixels_per_point);
                    renderer.render(
                        &mut BufferMutRef::new(&mut pixels, width, height),
                        &primitives,
                        &output.textures_delta,
                        output.pixels_per_point,
                    );
                    output.textures_delta.clear();
                }
                assert!(pixels.iter().any(|pixel| pixel[0] != pixels[0][0]));
                if std::env::var_os("EQNTIDE_PIN_CAPTURE").is_some() {
                    image::save_buffer(
                        directory
                            .path()
                            .join(format!("empty-{dark}-{scale}-{phase}.png")),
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
    if std::env::var_os("EQNTIDE_PIN_CAPTURE").is_some() {
        println!("Pin captures: {}", directory.keep().display());
    }
}
