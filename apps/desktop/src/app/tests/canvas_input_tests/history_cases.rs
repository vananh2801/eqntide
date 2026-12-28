use super::*;

#[test]
fn canvas_history_shortcuts_restore_equations_and_synchronize_source() {
    for (redo_key, shift) in [(egui::Key::Y, false), (egui::Key::Z, true)] {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        let mut time = 0.0;
        history_frame(&ctx, &mut app, &mut time, vec![]);
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text("x".into())],
        );
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text("y".into())],
        );
        let edited = app.document.editor.math();

        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(egui::Key::Z, false)],
        );
        assert_eq!(app.document.editor.math().to_latex(), "x");
        assert_eq!(app.source.latex, "x");
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(redo_key, shift)],
        );
        assert_eq!(app.document.editor.math(), edited);
        assert_eq!(app.source.latex, edited.to_latex());
        assert!(ctx.memory(|memory| memory.has_focus(App::editor_focus_id(StartupFocus::Canvas))));
    }
}

#[test]
fn source_history_shortcuts_preserve_drafts_and_follow_focus_switches() {
    for (redo_key, shift) in [(egui::Key::Y, false), (egui::Key::Z, true)] {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        let mut time = 0.0;
        history_frame(&ctx, &mut app, &mut time, vec![]);
        let latex_id = App::editor_focus_id(StartupFocus::Latex);
        ctx.memory_mut(|memory| memory.request_focus(latex_id));
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text("x".into())],
        );
        parse_current_source(&mut app);
        let original = app.document.editor.math();
        let revision = app.document.editor.revision();
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![key_press_event(egui::Key::End)],
        );

        // Whitespace changes text history without adding an equation transaction.
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text(" ".into())],
        );
        assert_eq!(app.source.latex, "x ");
        parse_current_source(&mut app);
        assert_eq!(app.document.editor.revision(), revision);
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(egui::Key::Z, false)],
        );
        assert_eq!(app.source.latex, "x");
        assert_eq!(app.document.editor.math(), original);
        parse_current_source(&mut app);
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(redo_key, shift)],
        );
        assert_eq!(app.source.latex, "x ");
        parse_current_source(&mut app);

        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text(r"\frac{".into())],
        );
        let invalid_source = app.source.latex.clone();
        parse_current_source(&mut app);
        assert!(app.source.draft_dirty);
        assert!(app.source.latex_error.is_some());
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(egui::Key::Z, false)],
        );
        assert_eq!(app.source.latex, "x ");
        parse_current_source(&mut app);
        assert!(!app.source.draft_dirty);
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(redo_key, shift)],
        );
        assert_eq!(app.source.latex, invalid_source);
        parse_current_source(&mut app);
        assert!(app.source.draft_dirty);
        assert_eq!(app.document.editor.revision(), revision);
        assert!(ctx.memory(|memory| memory.has_focus(latex_id)));

        // Resolve the draft, then switch to the independent Canvas history.
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(egui::Key::Z, false)],
        );
        parse_current_source(&mut app);
        ctx.memory_mut(|memory| memory.request_focus(App::editor_focus_id(StartupFocus::Canvas)));
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(egui::Key::Z, false)],
        );
        assert!(app.document.editor.math().children.is_empty());
        assert!(app.source.latex.is_empty());
        history_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![history_key(redo_key, shift)],
        );
        assert_eq!(app.document.editor.math(), original);
        assert_eq!(app.source.latex, "x");
    }
}

fn history_key(key: egui::Key, shift: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            command: true,
            shift,
            ..Default::default()
        },
    }
}

fn history_frame(ctx: &egui::Context, app: &mut App, time: &mut f64, events: Vec<egui::Event>) {
    // Advance the UI clock past TextEdit's grouping interval without sleeping.
    *time += 1.1;
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            time: Some(*time),
            events,
            ..Default::default()
        },
        |ui| app.draw_shell(ui),
    )
    .textures_delta
    .clear();
}

fn parse_current_source(app: &mut App) {
    let result = App::parse_desktop_latex(&app.source.latex);
    parsed(app, app.source.latex_generation, result);
}
