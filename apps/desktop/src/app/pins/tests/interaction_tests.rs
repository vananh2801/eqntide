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
                app.navigation.active_editor_focus = crate::settings::StartupFocus::Latex;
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

fn click_footer_pin_button(app: &mut App, context: &egui::Context) -> u64 {
    let toolbar = app.pins.toolbar.unwrap().center();
    full_frame(
        app,
        context,
        vec![egui::Event::PointerMoved(toolbar), pointer(toolbar, true)],
    );
    let release_frame = context.cumulative_frame_nr();
    full_frame(app, context, vec![pointer(toolbar, false)]);
    release_frame
}

#[test]
fn footer_pin_button_toggles_open_footer_picker_and_restores_focus() {
    for source_focus in [false, true] {
        let mut app = app();
        app.pins.store.slots[0] = Some(formula("x"));
        app.document.editor.replace(&formula("y"));
        let equation = app.document.editor.math();
        let snapshot = app.pins.store.slots.clone();
        let context = egui::Context::default();
        if source_focus {
            prepare_source(&mut app, &context, "y", 1, 1);
            app.navigation.active_editor_focus = crate::settings::StartupFocus::Latex;
        } else {
            full_frame(&mut app, &context, vec![]);
            context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
            full_frame(&mut app, &context, vec![]);
        }
        let latex_before = app.source.latex.clone();

        click_footer_pin_button(&mut app, &context);
        assert!(app.pins.open);
        assert!(app.pins.placement == Placement::Footer);
        assert!(app.pins.popup.is_some());

        let dismiss_frame = click_footer_pin_button(&mut app, &context);
        assert!(!app.pins.open);
        assert_eq!(app.pins.dismissed_frame, Some(dismiss_frame));
        assert_eq!(app.pins.store.slots, snapshot);
        assert_eq!(app.document.editor.math(), equation);
        assert_eq!(app.source.latex, latex_before);

        full_frame(&mut app, &context, vec![]);
        assert!(!app.pins.open);
        let expected_focus = if source_focus {
            egui::Id::unique("latex-source")
        } else {
            egui::Id::unique("equation-canvas")
        };
        assert!(context.memory(|memory| memory.has_focus(expected_focus)));
    }
}

#[test]
fn footer_pin_button_dismisses_canvas_and_source_caret_pickers_without_repositioning() {
    for typed in [true, false] {
        // Canvas caret-anchored picker (\pin or Ctrl+D).
        let mut canvas_app = app();
        canvas_app.pins.store.slots[0] = Some(formula("x"));
        canvas_app.document.editor.replace(&formula("z"));
        canvas_app
            .document
            .editor
            .move_caret(eqntide_editor::Move::End, false);
        let equation = canvas_app.document.editor.math();
        let snapshot = canvas_app.pins.store.slots.clone();
        let canvas_ctx = egui::Context::default();
        full_frame(&mut canvas_app, &canvas_ctx, vec![]);
        canvas_ctx.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
        full_frame(&mut canvas_app, &canvas_ctx, vec![]);
        let open_event = if typed {
            egui::Event::Text(r"\pin".into())
        } else {
            pin_shortcut_event()
        };
        full_frame(&mut canvas_app, &canvas_ctx, vec![open_event]);
        assert!(canvas_app.pins.open);
        assert!(canvas_app.pins.placement == Placement::Canvas);

        let canvas_dismiss_frame = click_footer_pin_button(&mut canvas_app, &canvas_ctx);
        assert!(!canvas_app.pins.open);
        assert!(canvas_app.pins.placement == Placement::Canvas);
        assert!(canvas_app.canvas_input.command_input.is_none());
        assert_eq!(canvas_app.pins.dismissed_frame, Some(canvas_dismiss_frame));
        assert_eq!(canvas_app.pins.store.slots, snapshot);
        assert_eq!(canvas_app.document.editor.math(), equation);

        full_frame(&mut canvas_app, &canvas_ctx, vec![]);
        assert!(canvas_ctx.memory(|memory| memory.has_focus(egui::Id::unique("equation-canvas"))));

        // Source caret-anchored picker (\pin or Ctrl+D).
        let mut source_app = app();
        source_app.pins.store.slots[0] = Some(formula("x"));
        let source_equation = source_app.document.editor.math();
        let source_snapshot = source_app.pins.store.slots.clone();
        let source_ctx = egui::Context::default();
        prepare_source(&mut source_app, &source_ctx, "α+", 2, 2);
        let source_event = if typed {
            egui::Event::Text(r"\pin".into())
        } else {
            pin_shortcut_event()
        };
        full_frame(&mut source_app, &source_ctx, vec![source_event]);
        assert!(source_app.pins.open);
        assert!(source_app.pins.placement == Placement::Source);
        assert!(source_app.pins.source.is_some());

        let source_dismiss_frame = click_footer_pin_button(&mut source_app, &source_ctx);
        assert!(!source_app.pins.open);
        assert!(source_app.pins.placement == Placement::Source);
        assert!(source_app.pins.source.is_none());
        assert_eq!(source_app.source.latex, "α+");
        assert_eq!(source_app.pins.dismissed_frame, Some(source_dismiss_frame));
        assert_eq!(source_app.pins.store.slots, source_snapshot);
        assert_eq!(source_app.document.editor.math(), source_equation);

        full_frame(&mut source_app, &source_ctx, vec![]);
        assert!(source_ctx.memory(|memory| memory.has_focus(egui::Id::unique("latex-source"))));
    }
}

#[test]
fn footer_pin_button_cancels_replacement_and_move_modes_and_respects_removal_modal() {
    // Full-collection replacement mode.
    let mut replace_app = app();
    for (slot_index, slot) in replace_app.pins.store.slots.iter_mut().enumerate() {
        *slot = Some(formula(&format!("x_{{{slot_index}}}")));
    }
    replace_app.document.editor.replace(&formula("y"));
    replace_app.document.editor.select_all();
    let replace_equation = replace_app.document.editor.math();
    let replace_snapshot = replace_app.pins.store.slots.clone();
    let replace_ctx = egui::Context::default();
    full_frame(&mut replace_app, &replace_ctx, vec![]);
    replace_ctx.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
    full_frame(&mut replace_app, &replace_ctx, vec![]);
    click_footer_pin_button(&mut replace_app, &replace_ctx);
    assert!(replace_app.pins.open);
    assert_eq!(replace_app.pins.pending, Some(formula("y")));

    click_footer_pin_button(&mut replace_app, &replace_ctx);
    assert!(!replace_app.pins.open);
    assert!(replace_app.pins.pending.is_none());
    assert_eq!(replace_app.pins.store.slots, replace_snapshot);
    assert_eq!(replace_app.document.editor.math(), replace_equation);
    full_frame(&mut replace_app, &replace_ctx, vec![]);
    assert!(replace_ctx.memory(|memory| memory.has_focus(egui::Id::unique("equation-canvas"))));

    // Keyboard move mode.
    let mut move_app = app();
    move_app.pins.store.slots[0] = Some(formula("x"));
    move_app.pins.store.slots[1] = Some(formula("z"));
    let move_equation = move_app.document.editor.math();
    let move_snapshot = move_app.pins.store.slots.clone();
    let move_ctx = egui::Context::default();
    full_frame(&mut move_app, &move_ctx, vec![]);
    click_footer_pin_button(&mut move_app, &move_ctx);
    assert!(move_app.pins.open);
    full_frame(
        &mut move_app,
        &move_ctx,
        vec![egui::Event::Key {
            key: egui::Key::M,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
    );
    assert_eq!(move_app.pins.moving, Some(0));

    click_footer_pin_button(&mut move_app, &move_ctx);
    assert!(!move_app.pins.open);
    assert!(move_app.pins.moving.is_none());
    assert_eq!(move_app.pins.store.slots, move_snapshot);
    assert_eq!(move_app.document.editor.math(), move_equation);
    full_frame(&mut move_app, &move_ctx, vec![]);
    assert!(move_ctx.memory(|memory| memory.has_focus(egui::Id::unique("equation-canvas"))));

    // Active removal confirmation dialog blocks footer toggle dismissal.
    let mut confirm_app = app();
    confirm_app.pins.store.slots[0] = Some(formula("x"));
    let confirm_ctx = egui::Context::default();
    full_frame(&mut confirm_app, &confirm_ctx, vec![]);
    click_footer_pin_button(&mut confirm_app, &confirm_ctx);
    full_frame(
        &mut confirm_app,
        &confirm_ctx,
        vec![key_event(egui::Key::Delete)],
    );
    assert!(confirm_app.pins.open);
    assert!(confirm_app.has_pin_removal_confirmation());

    click_footer_pin_button(&mut confirm_app, &confirm_ctx);
    assert!(confirm_app.pins.open);
    assert!(confirm_app.has_pin_removal_confirmation());
    assert!(confirm_app.pins.store.slots[0].is_some());
}
