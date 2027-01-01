use super::*;

#[test]
fn typed_latex_commands_build_real_math_and_keep_source_in_sync() {
    let mut app = crate::app::tests::helpers::app();
    // Separate keystrokes exercise the buffered command input without early placeholder jumps.
    for ch in r"\lim_{x\rightarrow+\infty}".chars() {
        type_canvas(&mut app, &ch.to_string());
    }
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"lim_{x\rightarrow+\infty}")
    );
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    let xml = app.document.editor.math().to_xml();
    assert!(xml.contains("lim"), "{xml}");
    assert!(xml.contains('→') && xml.contains('∞'), "{xml}");
    assert!(
        !xml.contains('\\'),
        "commands must not become literal characters: {xml}"
    );
    assert!(app.canvas_input.command_input.is_none());
    assert_eq!(app.source.latex, app.document.editor.math().to_latex());
    assert!(eqntide::render::render_interactive(&app.document.editor.math(), 12.0).is_ok());
}

#[test]
fn dfrac_completion_inserts_fraction_slots_and_accepts_typed_arguments() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\df");
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("dfrac{}{}")
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 6);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.document.editor.math().children.is_empty());
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app
        .document
        .editor
        .math()
        .iter()
        .iter()
        .any(|node| node.tag == "mfrac"));
    type_canvas(&mut app, "{1}{2}");
    assert_eq!(app.document.editor.math().to_latex(), r"\dfrac{1}{2}");
    assert_eq!(app.source.latex, app.document.editor.math().to_latex());
}

#[test]
fn completion_navigation_cancel_and_unknown_commands_keep_existing_work() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, "x");
    let before = app.document.editor.math();
    type_canvas(&mut app, r"\l");
    app.handle_command_key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 1);
    app.handle_command_key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 0);
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.canvas_input.command_input.is_some());
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.canvas_input.command_input.is_none());
    type_canvas(&mut app, r"\alp");
    assert_eq!(app.document.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("alp"),
        "Tab must not accept a suggestion on the Equation canvas command popup"
    );
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert_eq!(app.document.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("alpha"),
        "Enter completes the command name in the buffer without committing"
    );
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert_eq!(app.document.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.document.editor.math().to_xml().contains('α'));
    let accepted = app.document.editor.math();
    type_canvas(&mut app, r"\nosuchcommand+1");
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "nosuchcommand+1"
    );
    app.finish_session(true);
    assert!(!app.office.busy);
    assert_eq!(app.document.editor.math(), accepted);
    app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "nosuchcommand+"
    );
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.canvas_input.command_input.is_none());
    assert!(
        app.office.pending.is_none(),
        "Esc must cancel completion without closing the app"
    );
    app.document.editor.undo();
    assert_eq!(
        app.document.editor.math(),
        before,
        "accepting a command is one undo transaction"
    );
}

#[test]
fn completion_accept_keys_work_through_the_focused_canvas() {
    let setup_focused = |app: &mut App, ctx: &egui::Context| {
        let input = |events| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
            events,
            ..Default::default()
        };
        ctx.run_ui(input(vec![]), |ui| {
            app.draw_shell(ui);
            ui.memory_mut(|mem| mem.request_focus(egui::Id::unique("equation-canvas")));
        })
        .textures_delta
        .clear();
    };
    let send_events = |app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        )
        .textures_delta
        .clear();
    };
    let key_event = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };

    // First Enter completes suggestion and closes list; second Enter commits buffered command.
    let mut enter_app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    setup_focused(&mut enter_app, &ctx);
    send_events(
        &mut enter_app,
        &ctx,
        vec![egui::Event::Text(r"\alp".into())],
    );
    assert!(enter_app.canvas_input.command_input.is_some());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut enter_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert_eq!(
        enter_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("alpha")
    );
    assert!(
        !enter_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    assert!(enter_app.document.editor.math().children.is_empty());
    send_events(&mut enter_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(enter_app.document.editor.math().to_xml().contains('α'));
    assert!(enter_app.canvas_input.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));
    assert_eq!(
        enter_app.source.latex,
        enter_app.document.editor.math().to_latex()
    );

    // Tab does not accept suggestions; Enter completes snippet with caret inside `{}` without committing.
    let mut tab_app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    setup_focused(&mut tab_app, &ctx);
    send_events(&mut tab_app, &ctx, vec![egui::Event::Text(r"\math".into())]);
    send_events(
        &mut tab_app,
        &ctx,
        vec![key_event(egui::Key::Tab), egui::Event::Text("\t".into())],
    );
    assert_eq!(
        tab_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("math")
    );
    assert!(
        tab_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut tab_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert_eq!(
        tab_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert_eq!(
        tab_app.canvas_input.command_input.as_ref().unwrap().cursor,
        7
    );
    assert!(
        !tab_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut tab_app, &ctx, vec![egui::Event::Text("R".into())]);
    assert_eq!(
        tab_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("mathbb{R}")
    );
    send_events(&mut tab_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(tab_app.canvas_input.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));
    assert!(tab_app
        .document
        .editor
        .math()
        .to_latex()
        .contains(r"\mathbb{R}"));

    // Space remains literal inside the command buffer until Enter commits.
    let mut space_app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    setup_focused(&mut space_app, &ctx);
    send_events(
        &mut space_app,
        &ctx,
        vec![egui::Event::Text(r"\lim_{x".into())],
    );
    send_events(
        &mut space_app,
        &ctx,
        vec![key_event(egui::Key::Space), egui::Event::Text(" ".into())],
    );
    assert_eq!(
        space_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("lim_{x ")
    );
    send_events(
        &mut space_app,
        &ctx,
        vec![egui::Event::Text(r"\to 0}".into())],
    );
    send_events(&mut space_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(space_app.canvas_input.command_input.is_none());
    let xml = space_app.document.editor.math().to_xml();
    assert!(xml.contains("lim") && xml.contains('→'), "{xml}");
}

#[test]
fn completion_buffered_latex_handles_mathbb_braces_and_integrals() {
    // \math + { stays buffered, Backspace + Enter completes \mathbb{}, then R + Enter commits.
    let mut mathbb_app = crate::app::tests::helpers::app();
    for ch in r"\math{".chars() {
        type_canvas(&mut mathbb_app, &ch.to_string());
    }
    assert_eq!(
        mathbb_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("math{")
    );
    assert!(mathbb_app.canvas_input.latex_groups.is_empty());
    assert!(mathbb_app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE));
    assert!(mathbb_app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
    assert_eq!(
        mathbb_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("math")
    );
    assert!(mathbb_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        mathbb_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert_eq!(
        mathbb_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .cursor,
        7
    );
    type_canvas(&mut mathbb_app, "R");
    assert!(mathbb_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(mathbb_app.canvas_input.command_input.is_none());
    assert!(mathbb_app
        .document
        .editor
        .math()
        .to_latex()
        .contains(r"\mathbb{R}"));

    // \int_0^1 x dx stays buffered across '_', '^', and spaces until Enter commits once.
    let mut integral_app = crate::app::tests::helpers::app();
    for ch in r"\int_0^1 x dx".chars() {
        type_canvas(&mut integral_app, &ch.to_string());
    }
    assert_eq!(
        integral_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("int_0^1 x dx")
    );
    assert!(integral_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(integral_app.canvas_input.command_input.is_none());
    let xml = integral_app.document.editor.math().to_xml();
    assert!(
        xml.contains('∫') && (xml.contains("msubsup") || xml.contains("munderover")),
        "{xml}"
    );
    integral_app.document.editor.undo();
    assert!(integral_app.document.editor.math().children.is_empty());
}

#[test]
fn completion_buffer_supports_cursor_navigation_and_mid_string_editing() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\frac{1}{2}");
    assert!(app.handle_command_key(egui::Key::ArrowLeft, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::ArrowLeft, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::ArrowLeft, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::ArrowLeft, egui::Modifiers::NONE));
    type_canvas(&mut app, "0");
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{10}{2}")
    );
    assert!(app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{1}{2}")
    );

    assert!(app.handle_command_key(egui::Key::Home, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{1}{2}")
    );
    assert!(app.handle_command_key(egui::Key::Delete, egui::Modifiers::NONE));
    type_canvas(&mut app, "d");
    assert!(app.handle_command_key(egui::Key::ArrowRight, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::End, egui::Modifiers::NONE));
    type_canvas(&mut app, "+x");
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("drac{1}{2}+x")
    );
    assert!(app.handle_command_key(egui::Key::Home, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::Delete, egui::Modifiers::NONE));
    type_canvas(&mut app, "f");
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.canvas_input.command_input.is_none());
    assert_eq!(app.document.editor.math().to_latex(), r"\frac{1}{2}+x");
}

#[test]
fn completion_popup_textbox_supports_arrow_navigation_and_editing() {
    let send_events = |app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };
    let key_event = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let canvas_id = egui::Id::unique("equation-canvas");
    let cmd_id = egui::Id::unique("canvas-command-input");

    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    send_events(&mut app, &ctx, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Open popup with \frac{1}{2}, move left 4 times, insert 0 -> frac{10}{2}, backspace -> frac{1}{2}.
    send_events(
        &mut app,
        &ctx,
        vec![egui::Event::Text(r"\frac{1}{2}".into())],
    );
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    for _ in 0..4 {
        send_events(&mut app, &ctx, vec![key_event(egui::Key::ArrowLeft)]);
    }
    send_events(&mut app, &ctx, vec![egui::Event::Text("0".into())]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{10}{2}")
    );
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Backspace)]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{1}{2}")
    );

    // Home, Delete, insert 'd', End, insert '+x', Home, Delete, insert 'f', Enter -> \frac{1}{2}+x.
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Home)]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Delete)]);
    send_events(&mut app, &ctx, vec![egui::Event::Text("d".into())]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::End)]);
    send_events(&mut app, &ctx, vec![egui::Event::Text("+x".into())]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("drac{1}{2}+x")
    );
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Home)]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Delete)]);
    send_events(&mut app, &ctx, vec![egui::Event::Text("f".into())]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(app.canvas_input.command_input.is_none());
    assert_eq!(app.document.editor.math().to_latex(), r"\frac{1}{2}+x");
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Bare command name ignores Space; Backspace on empty closes popup and restores canvas focus.
    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\text".into())]);
    send_events(
        &mut app,
        &ctx,
        vec![key_event(egui::Key::Space), egui::Event::Text(" ".into())],
    );
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("text")
    );
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Escape)]);
    assert!(app.canvas_input.command_input.is_some());
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Escape)]);
    assert!(app.canvas_input.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\".into())]);
    assert!(app.canvas_input.command_input.is_some());
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Backspace)]);
    assert!(app.canvas_input.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
}

#[test]
fn completion_popup_textbox_pointer_click_positions_cursor() {
    let send_events = |app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };
    let canvas_id = egui::Id::unique("equation-canvas");
    let cmd_id = egui::Id::unique("canvas-command-input");
    let latex_id = egui::Id::unique("latex-source");

    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    send_events(&mut app, &ctx, vec![]);
    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\int_0^1".into())]);
    let out = send_events(&mut app, &ctx, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));

    fn find_galley_click(shape: &egui::Shape) -> Option<Pos2> {
        match shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == "int_0^1" => {
                let cpos = text_shape
                    .galley
                    .pos_from_cursor(egui::text::CCursor::new(4));
                Some(text_shape.pos + Vec2::new(cpos.min.x, cpos.center().y))
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(find_galley_click),
            _ => None,
        }
    }

    // Find the rendered galley for "int_0^1" inside the popup textbox and click between '_' and '0'.
    let click_pos = out
        .shapes
        .iter()
        .find_map(|clipped| find_galley_click(&clipped.shape))
        .expect("popup command textbox galley must be visible");

    send_events(&mut app, &ctx, click_events(click_pos));
    assert!(app.canvas_input.command_input.is_some());
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    send_events(&mut app, &ctx, vec![egui::Event::Text("a".into())]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("int_a0^1")
    );

    // Clicking outside onto the Equation Canvas closes the popup without committing.
    let canvas_rect = ctx.read_response(canvas_id).unwrap().rect;
    send_events(
        &mut app,
        &ctx,
        click_events(Pos2::new(
            canvas_rect.right() - 20.0,
            canvas_rect.bottom() - 20.0,
        )),
    );
    assert!(app.canvas_input.command_input.is_none());
    assert!(app.document.editor.math().children.is_empty());

    // Clicking into LaTeX source while popup is open also dismisses the popup.
    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\alp".into())]);
    assert!(app.canvas_input.command_input.is_some());
    let latex_rect = ctx.read_response(latex_id).unwrap().rect;
    send_events(&mut app, &ctx, click_events(latex_rect.center()));
    assert!(app.canvas_input.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));
}

#[test]
fn completion_popup_accepts_mouse_selection() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\al");
    let ctx = egui::Context::default();
    let mut choice = None;
    for _ in 0..2 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                ..Default::default()
            },
            |ui| {
                app.draw_command_popup(
                    ui,
                    Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(1.0, 24.0)),
                )
            },
        );
        choice = output.shapes.iter().find_map(|clipped| {
            if let egui::Shape::Text(text_shape) = &clipped.shape {
                if text_shape.galley.text().starts_with(r"\alpha ") {
                    return Some(clipped.shape.visual_bounding_rect().center());
                }
            }
            None
        });
        output.textures_delta.clear();
    }
    let pos = choice.expect("completion item must be visible");
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ui| {
            app.draw_command_popup(
                ui,
                Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(1.0, 24.0)),
            )
        },
    )
    .textures_delta
    .clear();
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("alpha")
    );
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.document.editor.math().children.is_empty());
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.canvas_input.command_input.is_none());
    assert!(app.document.editor.math().to_xml().contains('α'));
    assert_eq!(app.source.latex, app.document.editor.math().to_latex());
}

#[test]
fn argument_requiring_commands_block_bare_or_empty_enter_and_show_status_error() {
    use egui::Key;

    // Prefix auto-completes on Enter without committing and shows error in the bottom status bar.
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let setup_focused = |app: &mut App, ctx: &egui::Context| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                ..Default::default()
            },
            |ui| {
                app.draw_shell(ui);
                ui.memory_mut(|mem| mem.request_focus(egui::Id::unique("equation-canvas")));
            },
        )
        .textures_delta
        .clear();
    };
    let send_events = |app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };
    let key_event = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let has_shape_text = |out: &egui::FullOutput, needle: &str| -> bool {
        fn visit(shape: &egui::Shape, needle: &str) -> bool {
            match shape {
                egui::Shape::Text(text_shape) => text_shape.galley.text().contains(needle),
                egui::Shape::Vec(shapes) => shapes.iter().any(|child| visit(child, needle)),
                _ => false,
            }
        }
        out.shapes
            .iter()
            .any(|clipped| visit(&clipped.shape, needle))
    };

    let popup_has_text = |app: &mut App, needle: &str| -> bool {
        let pctx = egui::Context::default();
        let mut found = false;
        for _ in 0..2 {
            let mut pout = pctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                    ..Default::default()
                },
                |ui| {
                    app.draw_command_popup(
                        ui,
                        Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(1.0, 24.0)),
                    )
                },
            );
            found = has_shape_text(&pout, needle);
            pout.textures_delta.clear();
        }
        found
    };

    setup_focused(&mut app, &ctx);
    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\math".into())]);
    send_events(&mut app, &ctx, vec![key_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.canvas_input.command_error.is_none());
    assert!(app.status.is_empty());

    // Second Enter on empty `mathbb{}` blocks commit and shows error in status bar.
    send_events(&mut app, &ctx, vec![key_event(Key::Enter)]);
    let out = send_events(&mut app, &ctx, Vec::new());
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert!(app.document.editor.math().children.is_empty());
    assert!(app.status_text().contains("Invalid LaTeX command"));
    assert!(app.status_text().contains(r"\mathbb{...}"));
    assert!(app.canvas_input.command_error.as_deref() == Some(app.status_text().as_str()));
    assert!(has_shape_text(&out, "LaTeX error: Invalid LaTeX command"));
    assert!(has_shape_text(&out, r"\mathbb{...}"));
    assert!(!popup_has_text(&mut app, "Invalid LaTeX command"));

    // Editing inside `{}` clears command_error, and valid R + Enter commits cleanly.
    send_events(&mut app, &ctx, vec![egui::Event::Text("R".into())]);
    assert!(app.canvas_input.command_error.is_none());
    assert!(!popup_has_text(&mut app, "Invalid LaTeX command"));
    send_events(&mut app, &ctx, vec![key_event(Key::Enter)]);
    assert!(app.canvas_input.command_input.is_none());
    assert!(app
        .document
        .editor
        .math()
        .to_latex()
        .contains(r"\mathbb{R}"));

    // Bare and empty forms for all 15 argument-requiring commands block Enter when list is closed.
    for bare in [
        r"\text",
        r"\mathbb",
        r"\mathfrak",
        r"\mathcal",
        r"\mathscr",
        r"\mathrm",
        r"\mathbf",
        r"\mathit",
        r"\boldsymbol",
        r"\operatorname",
        r"\mathord",
        r"\hspace",
        r"\textstyle",
        r"\displaystyle",
        r"\enclose",
        r"\text{}",
        r"\mathbb{}",
        r"\mathbb{ }",
        r"\mathord{}",
        r"\operatorname{}",
        r"\enclose{box}",
        r"\enclose{box}{}",
    ] {
        let mut case_app = crate::app::tests::helpers::app();
        type_canvas(&mut case_app, bare);
        let before = case_app.document.editor.math();
        if case_app
            .canvas_input
            .command_input
            .as_ref()
            .is_some_and(|input| input.suggestions_open)
        {
            case_app.handle_command_key(Key::Escape, egui::Modifiers::NONE);
        }
        case_app.handle_command_key(Key::Enter, egui::Modifiers::NONE);
        assert_eq!(
            case_app.document.editor.math(),
            before,
            "should not commit `{bare}`"
        );
        assert!(
            case_app.canvas_input.command_input.is_some(),
            "popup should stay open for `{bare}`"
        );
        assert!(
            case_app.status_text().contains("Invalid LaTeX command"),
            "unexpected status for `{bare}`: {}",
            case_app.status
        );
    }

    // \text{ } remains valid and commits a space-only mtext node.
    let mut space_text = crate::app::tests::helpers::app();
    type_canvas(&mut space_text, r"\text{ }");
    assert!(space_text.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(space_text.canvas_input.command_input.is_none());
    assert_eq!(
        space_text.document.editor.math().find_all("mtext")[0].text,
        " "
    );

    // Structural templates still support bare-Enter placeholder boxes on second Enter.
    for structural in [r"\frac", r"\sqrt", r"\boxed", r"\overset", r"\pmatrix"] {
        let mut structural_app = crate::app::tests::helpers::app();
        type_canvas(&mut structural_app, structural);
        assert!(structural_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
        assert!(structural_app.canvas_input.command_input.is_some());
        assert!(structural_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
        assert!(
            structural_app.canvas_input.command_input.is_none(),
            "structural `{structural}` should commit"
        );
        assert!(
            !structural_app.document.editor.math().children.is_empty(),
            "{structural}"
        );
    }
}

#[test]
fn specialized_alphabet_validation_and_general_style_modifiers_in_command_popup() {
    use egui::Key;

    for invalid in [
        r"\mathbb{1^2}",
        r"\mathbb{1}",
        r"\mathbb{a}",
        r"\mathcal{1}",
        r"\mathcal{a}",
        r"\mathscr{1}",
        r"\mathfrak{1+2}",
    ] {
        let mut canvas_app = crate::app::tests::helpers::app();
        type_canvas(&mut canvas_app, invalid);
        canvas_app.handle_command_key(Key::Enter, egui::Modifiers::NONE);
        assert!(
            canvas_app.document.editor.math().children.is_empty(),
            "{invalid}"
        );
        assert_eq!(
            canvas_app
                .canvas_input
                .command_input
                .as_ref()
                .map(|cmd| cmd.name.as_str()),
            Some(&invalid[1..])
        );
        assert!(
            canvas_app.status_text().contains("Invalid LaTeX command"),
            "{invalid}: {}",
            canvas_app.status
        );
        assert!(
            canvas_app.status_text().contains("^2"),
            "{invalid}: {}",
            canvas_app.status
        );
        assert_eq!(
            canvas_app.canvas_input.command_error.as_deref(),
            Some(canvas_app.status_text().as_str())
        );

        // Verify Equation Canvas renders the exact same status bar error prefix and color as LaTeX source.
        let mut src_app = crate::app::tests::helpers::app();
        src_app.source.latex = invalid.into();
        src_app.mark_source_changed(Instant::now() - Duration::from_secs(1));
        src_app.request_latex_parse(&egui::Context::default());
        let parsed_res = src_app.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        src_app.tx.send(parsed_res).unwrap();
        src_app.process_events(&egui::Context::default());
        assert_eq!(
            canvas_app.canvas_input.command_error, src_app.source.latex_error,
            "{invalid}"
        );

        let rctx = egui::Context::default();
        let mut canvas_out = rctx.run_ui(egui::RawInput::default(), |ui| {
            canvas_app.draw_status_bar(ui)
        });
        canvas_out.textures_delta.clear();
        let mut source_out =
            rctx.run_ui(egui::RawInput::default(), |ui| src_app.draw_status_bar(ui));
        source_out.textures_delta.clear();
        let status_text_and_color = |out: &egui::FullOutput| {
            out.shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape)
                    if text_shape.galley.text().contains("LaTeX error:") =>
                {
                    let color = text_shape
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|sec| sec.format.color)
                        .unwrap_or(text_shape.override_text_color.unwrap_or_default());
                    Some((text_shape.galley.text().to_owned(), color))
                }
                _ => None,
            })
        };
        assert_eq!(
            status_text_and_color(&canvas_out),
            status_text_and_color(&source_out),
            "status bar output must match between canvas and latex box for `{invalid}`"
        );
    }

    // General style modifiers accept compound expressions and export to OMML and MTEF.
    for valid in [
        r"\mathbf{x^2}",
        r"\mathrm{H_2O}",
        r"\mathrm{m/s^2}",
        r"\mathit{AB}",
        r"\boldsymbol{\alpha}",
    ] {
        let mut valid_app = crate::app::tests::helpers::app();
        type_canvas(&mut valid_app, valid);
        assert!(valid_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
        assert!(valid_app.canvas_input.command_input.is_none(), "{valid}");
        let math = valid_app.document.editor.math();
        assert!(!math.children.is_empty(), "{valid}");
        assert!(
            eqntide::mathml_to_omml_xml(&math)
                .unwrap()
                .contains("oMath"),
            "omml failed for `{valid}`"
        );
        assert!(
            !eqntide::mathml_to_mtef_bytes(&math).unwrap().is_empty(),
            "mtef failed for `{valid}`"
        );
    }
}

#[test]
fn scoped_style_snippets_reject_empty_bodies_and_commit_styled_math() {
    assert_inline_snippet_commits(
        r"\tex",
        r"{\textstyle }",
        r"\frac{1}{2}",
        r#"<mstyle displaystyle="false">"#,
        true,
    );
    assert_inline_snippet_commits(
        r"\disp",
        r"{\displaystyle }",
        "x",
        r#"<mstyle displaystyle="true">"#,
        false,
    );
}

#[test]
fn named_operator_and_spacing_snippets_require_arguments_before_commit() {
    assert_inline_snippet_commits(r"\oper", "operatorname{}", "foo", ">foo</mi>", false);
    assert_inline_snippet_commits(r"\hsp", "hspace{}", "1em", r#"<mspace width="1em""#, false);
}

fn assert_inline_snippet_commits(
    prefix: &str,
    buffer: &str,
    argument: &str,
    expected_math: &str,
    select_next: bool,
) {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    ctx.memory_mut(|mem| mem.request_focus(App::editor_focus_id(StartupFocus::Canvas)));
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(prefix.into())]);
    if select_next {
        run_ui_pass_frame(&ctx, &mut app, vec![key_press_event(egui::Key::ArrowDown)]);
    }
    let enter = || vec![key_press_event(egui::Key::Enter)];
    run_ui_pass_frame(&ctx, &mut app, enter());
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let input = app.canvas_input.command_input.as_ref().unwrap();
    assert_eq!(input.name, buffer);
    assert_eq!(input.cursor, buffer.len() - 1);
    assert!(!input.suggestions_open);
    find_text_center(&output, |text| text == buffer);
    let has_prefix = output.shapes.iter().any(
        |clipped| matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == r"\"),
    );
    assert_eq!(has_prefix, !buffer.starts_with('{'), "{buffer}");

    run_ui_pass_frame(&ctx, &mut app, enter());
    let error = app.canvas_input.command_error.as_ref().unwrap();
    assert!(error.contains("Invalid LaTeX command"), "{error}");
    assert_eq!(app.status, error.clone().into());
    assert!(app.document.editor.math().children.is_empty());

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(argument.into())]);
    let input = app.canvas_input.command_input.as_ref().unwrap();
    let filled = format!("{}{argument}}}", &buffer[..buffer.len() - 1]);
    assert_eq!(input.name, filled);
    assert!(app.canvas_input.command_error.is_none());
    run_ui_pass_frame(&ctx, &mut app, enter());
    assert!(app.canvas_input.command_input.is_none(), "{filled}");

    let math = app.document.editor.math();
    let xml = math.to_xml();
    assert!(xml.contains(expected_math), "{xml}");
    let source = if buffer.starts_with('{') {
        filled
    } else {
        format!(r"\{filled}")
    };
    assert_eq!(
        app.source.latex,
        App::parse_desktop_latex(&source).unwrap().to_latex()
    );
}

#[test]
fn full_box_palette_tile_inserts_an_editable_box() {
    let mut app = crate::app::tests::helpers::app();
    let entry = eqntide::catalog::ENTRIES
        .iter()
        .find(|entry| entry.id == "Boxes-box")
        .unwrap();
    assert_eq!(entry.source, r"\boxed{#?}");

    app.persisted.category = "MatricesAndBoxes".into();
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ThemeTokens::apply_style(&ctx);
    let frame = |app: &mut App, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1800.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
        output
    };
    let output = frame(&mut app, vec![]);
    let tile = accessible_button_rect(&output, "Full box");
    frame(&mut app, click_events(tile.center()));
    assert_eq!(app.source.latex, r"\boxed{}");
    frame(&mut app, vec![egui::Event::Text("x".into())]);
    assert_eq!(app.source.latex, r"\boxed{x}");
    let xml = app.document.editor.math().to_xml();
    assert!(xml.contains(r#"<menclose notation="box">"#), "{xml}");
}

#[test]
fn canvas_style_and_argument_commands_serialize_without_splitting_tokens() {
    for (typed, expected_latex) in [
        (r"\mathbf{x^2 + 2x - 1 = 0}", r"\mathbf{x^{2}+2x-1=0}"),
        (
            r"\boldsymbol{x^2 + 2x - 1 = 0}",
            r"\boldsymbol{x^{2}+2x-1=0}",
        ),
        (r"\mathrm{H_2O + m/s^2}", r"\mathrm{H_{2}O+m/s^{2}}"),
        (r"\mathit{x^2 + 2x}", r"\mathit{x^{2}+2x}"),
        (r"\mathbb{RZ}", r"\mathbb{RZ}"),
        (r"\mathfrak{Ag}", r"\mathfrak{Ag}"),
        (r"\mathcal{AL}", r"\mathcal{AL}"),
        (r"\mathscr{Aa}", r"\mathscr{Aa}"),
        (r"\text{hello world}", r"\text{hello world}"),
        (r"\operatorname{sgn}", r"\operatorname{sgn}"),
        (r"\textstyle{\frac{a}{b}}", r"{\textstyle \frac{a}{b}}"),
        (
            r"\displaystyle{\frac{a}{b}}",
            r"{\displaystyle \frac{a}{b}}",
        ),
        (r"\enclose{roundedbox}{x+y}", r"\enclose{roundedbox}{x+y}"),
        (r"\hspace{12pt}", r"\hspace{12pt}"),
    ] {
        let mut app = crate::app::tests::helpers::app();
        type_canvas(&mut app, typed);
        assert!(
            app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE),
            "{typed}"
        );
        assert!(app.canvas_input.command_input.is_none(), "{typed}");
        assert_eq!(app.source.latex, expected_latex, "typed `{typed}`");
        assert!(
            commands::validate_desktop_latex(&app.source.latex).is_ok(),
            "invalid serialized latex for `{typed}`: {}",
            app.source.latex
        );
        assert!(
            eqntide::latex::parse_latex_to_mathml(&app.source.latex).is_ok(),
            "re-parse failed for `{typed}`: {}",
            app.source.latex
        );
    }
}

#[test]
fn command_template_wraps_selection_without_reparsing_existing_math() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi mathvariant=\"bold\">x</mi></math>", None, None);
    let before = app.document.editor.math();
    app.document.editor.select_all();
    type_canvas(&mut app, r"\frac");
    app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE);
    app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE);
    let xml = app.document.editor.math().to_xml();
    assert!(
        xml.contains("mfrac") && xml.contains("mathvariant=\"bold\""),
        "{xml}"
    );
    app.document.editor.undo();
    assert_eq!(app.document.editor.math(), before);
}

#[test]
fn enter_on_canvas_inserts_or_promotes_system_rows_and_preserves_command_commit() {
    let ctx = egui::Context::default();
    let enter_input = |modifiers: egui::Modifiers| egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };

    // 1. Inside a single-slot left brace `{□`, Enter promotes to a 2x1 left-aligned system.
    let mut app = crate::app::tests::helpers::app();
    app.insert_template(r"\left\{ #? \right.");
    app.handle_canvas_text("x+2=1");
    app.mark_canvas_changed();
    let before_promote = app.document.editor.math();
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    let promoted = app.document.editor.math();
    let table = promoted
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .unwrap();
    assert_eq!(table.children.len(), 2);
    assert_eq!(table.attr("columnalign"), Some("left"));
    assert_eq!(app.source.latex, promoted.to_latex());

    // 2. Pressing Enter inside row 2 inserts row 3 right below and moves the caret there.
    app.handle_canvas_text("y=3");
    app.mark_canvas_changed();
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    let grown = app.document.editor.math();
    let table = grown
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .unwrap();
    assert_eq!(table.children.len(), 3);
    assert_eq!(app.source.latex, grown.to_latex());

    // Undo steps back cleanly.
    app.document.editor.undo();
    assert_eq!(
        app.document
            .editor
            .math()
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap()
            .children
            .len(),
        2
    );
    // Undo typing `y=3`, then undo promotion.
    app.document.editor.undo();
    app.document.editor.undo();
    app.document.editor.undo();
    app.document.editor.undo();
    assert_eq!(app.document.editor.math(), before_promote);

    // 3. Active `\` command buffer commits on Enter (after accepting suggestion) without adding a table row.
    let mut cmd_app = crate::app::tests::helpers::app();
    cmd_app.insert_template(r"\left\{ \begin{array}{l} #? \\ #? \end{array} \right.");
    cmd_app.handle_canvas_text(r"\alpha");
    assert!(cmd_app.canvas_input.command_input.is_some());
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        cmd_app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert!(cmd_app.canvas_input.command_input.is_some());
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        cmd_app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert!(cmd_app.canvas_input.command_input.is_none());
    let math_b = cmd_app.document.editor.math();
    assert_eq!(
        math_b
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap()
            .children
            .len(),
        2
    );
    assert!(math_b.to_xml().contains("α"));

    // 4. At the root row, Enter is a no-op.
    let mut root_app = crate::app::tests::helpers::app();
    root_app.handle_canvas_text("x+1");
    root_app.mark_canvas_changed();
    let before_root = root_app.document.editor.math();
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        root_app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(root_app.document.editor.math(), before_root);
}

#[test]
fn command_error_clears_when_backspacing_or_canceling_out_of_popup() {
    use egui::Key;

    // 1) Focused command popup TextEdit flow: \text + Enter -> error, then Backspace to empty -> clean.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
            ..Default::default()
        },
        |ui| {
            app.draw_shell(ui);
            ui.memory_mut(|mem| mem.request_focus(egui::Id::unique("equation-canvas")));
        },
    )
    .textures_delta
    .clear();

    let send = |app: &mut App, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };
    let key_ev = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };

    send(&mut app, vec![egui::Event::Text(r"\text{}".into())]);
    send(&mut app, Vec::new());
    send(&mut app, vec![key_ev(Key::Enter)]);
    assert!(app.canvas_input.command_input.is_some());
    assert!(app.canvas_input.command_error.is_some());
    assert!(app.status_text().contains("Invalid LaTeX command"));

    // First Backspace inside popup clears both command_error and status immediately.
    send(&mut app, vec![key_ev(Key::Backspace)]);
    assert!(app.canvas_input.command_input.is_some());
    assert!(app.canvas_input.command_error.is_none());
    assert!(app.status.is_empty(), "status leaked: {:?}", app.status);

    // Remaining Backspaces close the popup and keep status empty.
    for _ in 0..6 {
        send(&mut app, vec![key_ev(Key::Backspace)]);
    }
    assert!(app.canvas_input.command_input.is_none());
    assert!(app.canvas_input.command_error.is_none());
    assert!(
        app.status.is_empty(),
        "status leaked after close: {:?}",
        app.status
    );

    // 2) Pressing Escape right after an invalid command error also clears status.
    send(&mut app, vec![egui::Event::Text(r"\text{}".into())]);
    send(&mut app, Vec::new());
    send(&mut app, vec![key_ev(Key::Enter)]);
    assert!(app.status_text().contains("Invalid LaTeX command"));
    send(&mut app, vec![key_ev(Key::Escape)]);
    assert!(app.canvas_input.command_input.is_none());
    assert!(app.canvas_input.command_error.is_none());
    assert!(
        app.status.is_empty(),
        "status leaked after Esc: {:?}",
        app.status
    );

    // 3) Direct handle_command_key Backspace flow also clears status.
    let mut direct_app = crate::app::tests::helpers::app();
    type_canvas(&mut direct_app, r"\text{}");
    canvas_key(&mut direct_app, Key::Enter);
    assert!(direct_app.status_text().contains("Invalid LaTeX command"));
    for _ in 0..7 {
        canvas_key(&mut direct_app, Key::Backspace);
    }
    assert!(direct_app.canvas_input.command_input.is_none());
    assert!(direct_app.canvas_input.command_error.is_none());
    assert!(
        direct_app.status.is_empty(),
        "status leaked in handle_command_key: {:?}",
        direct_app.status
    );
}

#[test]
fn command_popup_backslash_prefix_aligns_with_input_and_uses_active_accent() {
    fn find_text_shape(shape: &egui::Shape, target: &str) -> Option<(Pos2, Rect, Color32)> {
        match shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == target => {
                let color = text_shape
                    .override_text_color
                    .filter(|col| *col != Color32::PLACEHOLDER)
                    .or_else(|| {
                        text_shape
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|sec| sec.format.color)
                    })
                    .unwrap_or_default();
                Some((text_shape.pos, shape.visual_bounding_rect(), color))
            }
            egui::Shape::Vec(shapes) => shapes
                .iter()
                .find_map(|child| find_text_shape(child, target)),
            _ => None,
        }
    }

    fn has_borderless_input_box(
        shape: &egui::Shape,
        control_bg: Color32,
        prefix_center: Pos2,
        input_center: Pos2,
    ) -> bool {
        match shape {
            egui::Shape::Rect(rect_shape) => {
                rect_shape.fill == control_bg
                    && rect_shape.stroke == Stroke::NONE
                    && rect_shape.rect.contains(prefix_center)
                    && rect_shape.rect.contains(input_center)
            }
            egui::Shape::Vec(shapes) => shapes.iter().any(|child| {
                has_borderless_input_box(child, control_bg, prefix_center, input_center)
            }),
            _ => false,
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("cyan-bg.png");
    let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([20, 140, 220, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.persisted.background_accent.expect("cyan accent seed");
    let canvas_id = egui::Id::unique("equation-canvas");

    let mut frame_time = 0.0_f64;
    let mut send = |app: &mut App, mut events: Vec<egui::Event>| {
        if events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::ArrowDown,
                    pressed: true,
                    ..
                }
            )
        }) {
            events.push(egui::Event::Key {
                key: egui::Key::ArrowDown,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        frame_time += 1.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                time: Some(frame_time),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };

    for (mode, use_adaptive) in [
        (crate::settings::BackgroundMode::Solid, false),
        (crate::settings::BackgroundMode::Image, true),
    ] {
        app.persisted.background_mode = mode;
        app.persisted.background_accent_enabled = use_adaptive;
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let dark_mode = theme == egui::Theme::Dark;
            ctx.set_theme(theme);
            let expected_tokens = ThemeTokens::for_mode_with_accent(
                dark_mode,
                if use_adaptive { Some(seed) } else { None },
            );

            app.dismiss_command_input();
            ctx.memory_mut(|mem| mem.request_focus(canvas_id));
            send(&mut app, vec![]);
            send(&mut app, vec![egui::Event::Text(r"\int_a^b".into())]);
            let out = send(&mut app, vec![]);

            let (prefix_pos, prefix_rect, prefix_color) = out
                .shapes
                .iter()
                .find_map(|clipped| find_text_shape(&clipped.shape, r"\"))
                .expect("leading backslash shape must be visible");
            let (input_pos, input_rect, _) = out
                .shapes
                .iter()
                .find_map(|clipped| find_text_shape(&clipped.shape, "int_a^b"))
                .expect("command input text shape must be visible");

            assert_eq!(
                prefix_color, expected_tokens.accent,
                "leading backslash must use active accent color"
            );
            assert!(
                (prefix_pos.y - input_pos.y).abs() <= 0.1,
                "backslash y ({}) must align with input y ({})",
                prefix_pos.y,
                input_pos.y
            );
            assert!(
                (prefix_rect.center().y - input_rect.center().y).abs() <= 0.5,
                "backslash center y ({}) must align with input center y ({})",
                prefix_rect.center().y,
                input_rect.center().y
            );
            assert!(
                out.shapes.iter().any(|clipped| has_borderless_input_box(
                    &clipped.shape,
                    expected_tokens.control_bg,
                    prefix_rect.center(),
                    input_rect.center()
                )),
                "command popup input box must render borderless with control_bg surface"
            );
        }
    }
}

#[test]
fn command_popup_selected_suggestion_uses_active_selection_tokens() {
    fn find_prefix_text(shape: &egui::Shape, prefix: &str) -> Option<(Rect, Color32)> {
        match shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text().starts_with(prefix) => {
                let color = text_shape
                    .override_text_color
                    .filter(|col| *col != Color32::PLACEHOLDER)
                    .or_else(|| {
                        text_shape
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|sec| sec.format.color)
                            .filter(|col| *col != Color32::PLACEHOLDER)
                    })
                    .unwrap_or(text_shape.fallback_color);
                Some((shape.visual_bounding_rect(), color))
            }
            egui::Shape::Vec(shapes) => shapes
                .iter()
                .find_map(|child| find_prefix_text(child, prefix)),
            _ => None,
        }
    }

    fn has_selected_row_rect(
        shape: &egui::Shape,
        point: Pos2,
        expected: crate::theme::ThemeTokens,
    ) -> bool {
        match shape {
            egui::Shape::Rect(rect_shape) => {
                rect_shape.rect.contains(point)
                    && rect_shape.fill == expected.selected_bg
                    && rect_shape.stroke == Stroke::NONE
            }
            egui::Shape::Vec(shapes) => shapes
                .iter()
                .any(|child| has_selected_row_rect(child, point, expected)),
            _ => false,
        }
    }

    let suggestions = commands::suggestions("al");
    assert!(suggestions.len() >= 2);
    let first_prefix = format!(r"\{}   ", suggestions[0].name);
    let second_prefix = format!(r"\{}   ", suggestions[1].name);

    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("cyan-bg.png");
    let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([20, 140, 220, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.persisted.background_accent.expect("cyan accent seed");
    let canvas_id = egui::Id::unique("equation-canvas");

    let mut frame_time = 0.0_f64;
    let mut send = |app: &mut App, mut events: Vec<egui::Event>| {
        if events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::ArrowDown,
                    pressed: true,
                    ..
                }
            )
        }) {
            events.push(egui::Event::Key {
                key: egui::Key::ArrowDown,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        frame_time += 1.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                time: Some(frame_time),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };

    for (mode, use_adaptive) in [
        (crate::settings::BackgroundMode::Solid, false),
        (crate::settings::BackgroundMode::Image, true),
    ] {
        app.persisted.background_mode = mode;
        app.persisted.background_accent_enabled = use_adaptive;
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let dark_mode = theme == egui::Theme::Dark;
            ctx.set_theme(theme);
            let expected = ThemeTokens::for_mode_with_background_and_accent(
                dark_mode,
                mode == crate::settings::BackgroundMode::Image,
                app.persisted.background_opacity,
                if use_adaptive { Some(seed) } else { None },
            );

            app.dismiss_command_input();
            ctx.memory_mut(|mem| mem.request_focus(canvas_id));
            send(&mut app, vec![]);
            send(&mut app, vec![egui::Event::Text(r"\al".into())]);
            let first_out = send(&mut app, vec![]);

            let (first_rect, first_color) = first_out
                .shapes
                .iter()
                .find_map(|clipped| find_prefix_text(&clipped.shape, &first_prefix))
                .expect("first command suggestion row");
            assert_eq!(first_color, expected.selected_fg);
            assert!(first_color != expected.accent);
            assert!(first_out.shapes.iter().any(|clipped| {
                has_selected_row_rect(&clipped.shape, first_rect.center(), expected)
            }));

            // ArrowDown moves selection highlight to the second suggestion row.
            let down_out = send(
                &mut app,
                vec![egui::Event::Key {
                    key: egui::Key::ArrowDown,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            let (second_rect, second_color) = down_out
                .shapes
                .iter()
                .find_map(|clipped| find_prefix_text(&clipped.shape, &second_prefix))
                .expect("second command suggestion row");
            assert_eq!(second_color, expected.selected_fg);
            assert!(down_out.shapes.iter().any(|clipped| {
                has_selected_row_rect(&clipped.shape, second_rect.center(), expected)
            }));
        }
    }
}

#[test]
fn left_command_completion_suggests_all_fences_and_places_caret_inside_slot() {
    use egui::Key;

    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\left");
    let command_list = commands::suggestions(
        &app.canvas_input
            .command_input
            .as_ref()
            .expect("open command input")
            .name,
    );
    assert_eq!(command_list[0].name, r"left( \right)");
    assert!(command_list.iter().any(|cmd| cmd.name == r"left[ \right]"));
    assert!(command_list
        .iter()
        .any(|cmd| cmd.name == r"left\{ \right\}"));

    // First Enter inserts `left(  \right)` with caret inside; second Enter commits empty fence slot.
    assert!(app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"left(  \right)")
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 6);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(app.canvas_input.command_input.is_none());
    type_canvas(&mut app, "x");
    assert_eq!(app.source.latex, r"\left( x \right)");

    // ArrowDown on `\left` picks `\left[ \right]` and places caret inside the bracket slot.
    let mut bracket_app = crate::app::tests::helpers::app();
    type_canvas(&mut bracket_app, r"\left");
    assert!(bracket_app.handle_command_key(Key::ArrowDown, egui::Modifiers::NONE));
    assert!(bracket_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        bracket_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"left[  \right]")
    );
    assert!(bracket_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    type_canvas(&mut bracket_app, "z");
    assert_eq!(bracket_app.source.latex, r"\left[ z \right]");

    // Typing `\left(` still keeps fence suggestions and places caret inside the new fence slot.
    let mut paren_app = crate::app::tests::helpers::app();
    type_canvas(&mut paren_app, r"\left(");
    assert!(paren_app
        .canvas_input
        .command_input
        .as_ref()
        .is_some_and(|input| input.active_token().is_some()));
    assert!(paren_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(paren_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    type_canvas(&mut paren_app, "y");
    assert_eq!(paren_app.source.latex, r"\left( y \right)");

    // Typing a full custom `\left(x+1\right)` expression parses as raw LaTeX rather than empty template.
    let mut custom_app = crate::app::tests::helpers::app();
    type_canvas(&mut custom_app, r"\left(x+1\right)");
    assert!(custom_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(custom_app.canvas_input.command_input.is_none());
    assert_eq!(custom_app.source.latex, r"\left( x+1 \right)");

    // Rendering the scrollable `\left` suggestion popup works cleanly.
    let ctx = egui::Context::default();
    let mut ui_app = crate::app::tests::helpers::app();
    type_canvas(&mut ui_app, r"\left");
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 500.0))),
            ..Default::default()
        },
        |ui| {
            ui_app.draw_command_popup(
                ui,
                Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::new(1.0, 24.0)),
            )
        },
    );
    out.textures_delta.clear();
}

#[test]
fn command_popup_preserves_manual_wheel_scroll_and_auto_scrolls_only_on_open_edit_or_arrows() {
    use egui::Key;

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;

    // Initial frames focus the Equation Canvas.
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\left".into())],
    );
    let open_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(
        suggestion_visible_y(&open_out, "Parentheses").is_some(),
        "initial popup should show the first suggestion"
    );

    let list_pos = find_text_center(&open_out, |text| text.contains("Square brackets"));
    let scrolled_out = wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(
        suggestion_visible_y(&scrolled_out, "Parentheses").is_none(),
        "wheel-scrolling down should move the first suggestion out of the viewport"
    );
    let last_label = commands::suggestions("left")
        .last()
        .expect("non-empty left suggestions")
        .label;
    let scrolled_last_y = suggestion_visible_y(&scrolled_out, last_label)
        .expect("expected bottom suggestion to be visible after wheeling down");

    // Idle frames must NOT snap the scrollbar back to the focused row.
    let idle_out = settle_popup_frames(&ctx, &mut app, &mut time, 15);
    assert!(
        suggestion_visible_y(&idle_out, "Parentheses").is_none(),
        "idle frames after wheel scroll must not snap back to focused row"
    );
    let idle_last_y = suggestion_visible_y(&idle_out, last_label)
        .expect("bottom suggestion should remain visible after idle frames");
    assert!(
        (idle_last_y - scrolled_last_y).abs() < 1.0,
        "scroll offset should stay unchanged after wheeling ({scrolled_last_y} vs {idle_last_y})"
    );

    // Non-editing cursor motion inside the textbox keeps the manual scroll offset.
    for nav_key in [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End] {
        let nav_out = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(nav_key)]);
        assert!(
            suggestion_visible_y(&nav_out, "Parentheses").is_none(),
            "cursor key {nav_key:?} must not auto-scroll back to focused row"
        );
        let nav_last_y = suggestion_visible_y(&nav_out, last_label)
            .expect("bottom suggestion should stay visible after cursor navigation");
        assert!(
            (nav_last_y - scrolled_last_y).abs() < 1.0,
            "cursor key {nav_key:?} should preserve scroll offset ({scrolled_last_y} vs {nav_last_y})"
        );
    }

    // Pressing ArrowDown scrolls the newly focused suggestion back into view.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::ArrowDown)],
    );
    let after_down = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&after_down, "Square brackets").is_some(),
        "ArrowDown should scroll the newly highlighted suggestion into view"
    );

    // Wheel down again, then press ArrowUp to return to row 0 and verify it scrolls back into view.
    let scrolled_again = wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(suggestion_visible_y(&scrolled_again, "Parentheses").is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::ArrowUp)],
    );
    let after_up = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&after_up, "Parentheses").is_some(),
        "ArrowUp should scroll the newly highlighted suggestion into view"
    );

    // Wheel down again, then edit textbox content (`(` then Backspace) and verify auto-scroll.
    let scrolled_before_edit = wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(suggestion_visible_y(&scrolled_before_edit, "Parentheses").is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text("(".into())],
    );
    let after_type = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&after_type, "Parentheses").is_some(),
        "typing into popup textbox should scroll back to focused row"
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Backspace)],
    );
    let after_backspace = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&after_backspace, "Parentheses").is_some(),
        "backspace in popup textbox should keep focused row visible"
    );

    // Wheel down, confirm Tab does not complete, then press Enter to complete selected snippet and hide suggestions.
    let scrolled_before_tab = wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(suggestion_visible_y(&scrolled_before_tab, "Parentheses").is_none());
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Tab)]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("left")
    );
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"left(  \right)")
    );
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // Close popup, reopen `\left`, wheel down, hide with Esc, reopen with Ctrl+Space,
    // and verify it scrolls back to the focused row.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\left".into())],
    );
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let scrolled_before_esc = wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(suggestion_visible_y(&scrolled_before_esc, "Parentheses").is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.canvas_input.command_input.is_some());
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                ..Default::default()
            },
        }],
    );
    let after_reopen = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&after_reopen, "Parentheses").is_some(),
        "Ctrl+Space reopen should scroll back to focused row"
    );

    // Wheel down, close list with Esc, close popup with second Esc, reopen with `\left`,
    // and verify stale scroll offset resets.
    let scrolled_before_second_esc =
        wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(suggestion_visible_y(&scrolled_before_second_esc, "Parentheses").is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.canvas_input.command_input.is_some());
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\left".into())],
    );
    let reopened_out = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&reopened_out, "Parentheses").is_some(),
        "reopening the command popup should reset scroll to the initial selection"
    );
}

#[test]
fn broad_command_prefixes_reach_the_last_match_without_growing_the_popup() {
    for prefix in ["lef", "l"] {
        let context = egui::Context::default();
        ThemeTokens::apply_style(&context);
        let mut app = crate::app::tests::helpers::app();
        let mut time = 0.0;
        let _ = step_popup_frame(&context, &mut app, &mut time, vec![]);
        let _ = step_popup_frame(
            &context,
            &mut app,
            &mut time,
            vec![egui::Event::Text(format!("\\{prefix}"))],
        );
        let output = settle_popup_frames(&context, &mut app, &mut time, 3);
        let candidates = commands::suggestions(prefix);
        assert!(candidates.len() > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS);
        let position = find_text_center(&output, |text| text.contains(candidates[1].label));
        let scrolled = wheel_suggestion_list(&context, &mut app, &mut time, position, -10000.0);
        assert!(suggestion_visible_y(&scrolled, candidates.last().unwrap().label).is_some());
        assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 0);
        assert!(app.document.editor.math().children.is_empty());
    }
}

#[test]
fn control_symbol_completion_completes_on_enter_then_commits_the_existing_spacing_meaning() {
    for name in [",", ":", ";", "!", "thinspace", "negthinspace"] {
        let mut app = crate::app::tests::helpers::app();
        type_canvas(&mut app, &format!("\\{name}"));
        assert!(app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
        assert!(
            app.canvas_input
                .command_input
                .as_ref()
                .unwrap()
                .suggestions_open
        );
        assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
        assert_eq!(app.canvas_input.command_input.as_ref().unwrap().name, name);
        assert!(
            !app.canvas_input
                .command_input
                .as_ref()
                .unwrap()
                .suggestions_open
        );
        assert!(app.document.editor.math().children.is_empty());
        assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
        assert_eq!(
            app.document.editor.math().children,
            eqntide::latex::parse_latex_to_mathml(&format!("\\{name}"))
                .unwrap()
                .children
        );
    }
}

#[test]
fn nested_token_completion_replaces_only_active_token_and_gates_contextual_commands() {
    use egui::Key;

    // 1. Nested `\to` inside `\lim_{x \to` completes to `\rightarrow` without overwriting `\lim_{x `.
    let mut lim_app = crate::app::tests::helpers::app();
    for ch in r"\lim_{x \to".chars() {
        type_canvas(&mut lim_app, &ch.to_string());
    }
    let input = lim_app.canvas_input.command_input.as_ref().unwrap();
    assert!(input.suggestions_open);
    let token = input.active_token().unwrap();
    assert_eq!(token.prefix, "to");
    assert!(!token.is_leading);

    // First Enter completes `\to` -> `\rightarrow` and closes suggestions without committing.
    assert!(lim_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    let input = lim_app.canvas_input.command_input.as_ref().unwrap();
    assert_eq!(input.name, r"lim_{x \rightarrow");
    assert!(!input.suggestions_open);
    assert!(lim_app.document.editor.math().children.is_empty());

    // Finish the expression and commit with Enter.
    for ch in " 0}".chars() {
        type_canvas(&mut lim_app, &ch.to_string());
    }
    assert!(lim_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(lim_app.canvas_input.command_input.is_none());
    let xml = lim_app.document.editor.math().to_xml();
    assert!(xml.contains("lim") && xml.contains('→'), "{xml}");

    // 2. Nested `\al` inside `\frac{\al` completes via click without committing.
    let mut frac_app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut time = 0.0;
    let _ = step_popup_frame(&ctx, &mut frac_app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut frac_app,
        &mut time,
        vec![egui::Event::Text(r"\frac{\al".into())],
    );
    let out = settle_popup_frames(&ctx, &mut frac_app, &mut time, 2);
    let alpha_pos = find_text_center(&out, |text| text.starts_with(r"\alpha "));
    let _ = step_popup_frame(&ctx, &mut frac_app, &mut time, click_events(alpha_pos));
    let cmd_id = egui::Id::unique("canvas-command-input");
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    assert_eq!(
        frac_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"frac{\alpha")
    );
    assert!(
        !frac_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(frac_app.document.editor.math().children.is_empty());

    let _ = step_popup_frame(
        &ctx,
        &mut frac_app,
        &mut time,
        vec![egui::Event::Text(r"}{\beta}".into())],
    );
    let _ = step_popup_frame(
        &ctx,
        &mut frac_app,
        &mut time,
        vec![key_press_event(Key::Enter)],
    );
    assert!(frac_app.canvas_input.command_input.is_none());
    assert_eq!(frac_app.source.latex, r"\frac{\alpha}{\beta}");

    // 3. Contextual commands (`limits`, `nolimits`, `right`, `middle`) are excluded on leading
    // canvas tokens and offered on nested canvas tokens.
    let mut leading_app = crate::app::tests::helpers::app();
    type_canvas(&mut leading_app, r"\nol");
    let leading_tok = leading_app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .active_token()
        .unwrap();
    assert!(leading_tok.is_leading);
    assert!(
        commands::suggestions_for_context(&leading_tok.prefix, !leading_tok.is_leading).is_empty()
    );

    let mut nested_app = crate::app::tests::helpers::app();
    for ch in r"\sum_{i=1} \nol".chars() {
        type_canvas(&mut nested_app, &ch.to_string());
    }
    let nested_tok = nested_app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .active_token()
        .unwrap();
    assert!(!nested_tok.is_leading);
    let nested_suggestions =
        commands::suggestions_for_context(&nested_tok.prefix, !nested_tok.is_leading);
    assert!(nested_suggestions.iter().any(|cmd| cmd.name == "nolimits"));
    assert!(nested_app.handle_command_key(Key::Tab, egui::Modifiers::NONE));
    assert_eq!(
        nested_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"sum_{i=1} \nol")
    );
    assert!(
        nested_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(nested_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        nested_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"sum_{i=1} \nolimits")
    );
}

#[test]
fn canvas_completion_consumes_ctrl_space_text_on_press_and_release() {
    for (name, cursor, on_token) in [("int{1}", 6, false), ("int_{}^{}", 5, true)] {
        let mut app = crate::app::tests::helpers::app();
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut time = 0.0;
        step_popup_frame(&ctx, &mut app, &mut time, vec![]);
        step_popup_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text(format!(r"\{name}"))],
        );
        let input = app.canvas_input.command_input.as_mut().unwrap();
        input.cursor = cursor;
        input.sync_cursor = true;
        input.suggestions_open = false;
        settle_popup_frames(&ctx, &mut app, &mut time, 2);
        assert!(
            !app.canvas_input
                .command_input
                .as_ref()
                .unwrap()
                .suggestions_open
        );
        assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));

        for (pressed, modifiers) in [
            (true, egui::Modifiers::CTRL),
            (false, egui::Modifiers::CTRL),
            (true, egui::Modifiers::CTRL),
            (false, egui::Modifiers::NONE),
        ] {
            step_popup_frame(
                &ctx,
                &mut app,
                &mut time,
                vec![
                    egui::Event::Key {
                        key: egui::Key::Space,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    },
                    egui::Event::Text(" ".into()),
                ],
            );
            let input = app.canvas_input.command_input.as_ref().unwrap();
            assert_eq!(input.name, name, "pressed={pressed}");
            assert_eq!(input.cursor, cursor, "pressed={pressed}");
            assert_eq!(input.suggestions_open, on_token, "pressed={pressed}");
        }
    }
}

#[test]
fn ctrl_arrow_left_refreshes_open_canvas_suggestions_for_the_previous_slot() {
    use egui::Key;

    for via_text_edit in [true, false] {
        let mut app = crate::app::tests::helpers::app();
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut time = 0.0;
        step_popup_frame(&ctx, &mut app, &mut time, vec![]);

        // Start in the superscript with its completion candidates already cached.
        let mut input = commands::Input::opened();
        input.set_name_end("int_{}^{}");
        input.cursor = 8;
        app.canvas_input.command_input = Some(input);
        let before = settle_popup_frames(&ctx, &mut app, &mut time, 2);
        assert!(suggestion_visible_y(&before, r"\int_{}^{}   ").is_some());
        assert!(suggestion_visible_y(&before, r"\int_{}   ").is_none());

        if via_text_edit {
            step_popup_frame(
                &ctx,
                &mut app,
                &mut time,
                vec![egui::Event::Key {
                    key: Key::ArrowLeft,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::CTRL,
                }],
            );
        } else {
            assert!(app.handle_command_key(Key::ArrowLeft, egui::Modifiers::CTRL));
        }

        let after = settle_popup_frames(&ctx, &mut app, &mut time, 2);
        let input = app.canvas_input.command_input.as_ref().unwrap();
        assert_eq!(input.name, "int_{}^{}");
        assert_eq!(input.cursor, 5);
        assert!(input.suggestions_open);
        assert!(
            suggestion_visible_y(&after, r"\int_{}   ").is_some(),
            "expected the subscript-only suggestion after jumping to the subscript, via_text_edit={via_text_edit}"
        );
    }
}

#[test]
fn canvas_completion_excludes_reserved_pin_commands_and_keeps_pi() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
    let caret = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(1.0, 24.0));

    let draw = |app: &mut App| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                // Disable pin actions to inspect the command popup directly.
                ui.add_enabled_ui(false, |ui| app.sync_pin_availability(ui));
                app.draw_command_popup(ui, caret);
            },
        );
        output.textures_delta.clear();
        output
    };

    for name in [
        "pin", "pin0", "pin1", "pin2", "pin3", "pin4", "pin5", "pin6", "pin7", "pin8", "pin9",
    ] {
        for cursor in [name.len(), 2] {
            let mut input = commands::Input::opened();
            input.set_name_end(name);
            input.cursor = cursor;
            app.canvas_input.command_input = Some(input);
            draw(&mut app);
            let output = draw(&mut app);
            assert!(
                !app.canvas_input
                    .command_input
                    .as_ref()
                    .unwrap()
                    .suggestions_open,
                "{name}"
            );
            assert!(
                collect_command_suggestion_galleys(&output).is_empty(),
                "{name}"
            );
            assert!(app.handle_command_key(egui::Key::Space, egui::Modifiers::CTRL));
            assert!(
                !app.canvas_input
                    .command_input
                    .as_ref()
                    .unwrap()
                    .suggestions_open,
                "{name}"
            );
        }
    }

    let mut input = commands::Input::opened();
    input.set_name_end("pi");
    app.canvas_input.command_input = Some(input);
    draw(&mut app);
    let output = draw(&mut app);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&output, r"\pi   ").is_some());
}

#[test]
fn ctrl_space_reopens_only_on_token_while_caret_moves_clicks_and_paste_stay_closed() {
    use egui::Key;

    let ctrl_space = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    };
    let ctrl_modifiers = egui::Modifiers {
        ctrl: true,
        ..Default::default()
    };

    // 1. Unit key flow: Ctrl+Space reopens on `\int`, does not reopen on `\frac{1}` (off token),
    // and never inserts a space or dismisses the popup.
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\int");
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.handle_command_key(Key::Escape, egui::Modifiers::NONE));
    assert!(app.canvas_input.command_input.is_some());
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // Caret moves keep suggestions closed.
    for nav_key in [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End] {
        assert!(app.handle_command_key(nav_key, egui::Modifiers::NONE));
        assert!(
            !app.canvas_input
                .command_input
                .as_ref()
                .unwrap()
                .suggestions_open
        );
    }

    // Ctrl+Space on `\int` reopens without inserting space.
    assert!(app.handle_command_key(Key::Space, ctrl_modifiers));
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("int")
    );
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // Moving cursor off a valid token closes an open suggestion list.
    for ch in "{1}".chars() {
        type_canvas(&mut app, &ch.to_string());
    }
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.handle_command_key(Key::Home, egui::Modifiers::NONE));
    assert!(app.handle_command_key(Key::Space, ctrl_modifiers));
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(app.handle_command_key(Key::End, egui::Modifiers::NONE));
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open,
        "moving cursor off token must close suggestions"
    );

    // Ctrl+Space off token (`int{1}|`) keeps suggestions closed and does not dismiss popup.
    assert!(app.handle_command_key(Key::Space, ctrl_modifiers));
    assert!(app.canvas_input.command_input.is_some());
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("int{1}")
    );

    // 2. Full UI flow: pointer click inside textbox never reopens, Ctrl+Space reopens on `\int`,
    // and pasting `\al` into the command textbox does not auto-open suggestions.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut ui_app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(r"\int".into())],
    );
    let open_out = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(suggestion_visible_y(&open_out, r"\int   Integral").is_some());
    assert!(suggestion_visible_y(&open_out, "Enter complete · Esc hide").is_some());
    assert!(suggestion_visible_y(&open_out, "Tab/Enter complete · Esc hide").is_none());

    // First Esc hides suggestions while keeping textbox focused and footer showing insert hint.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    let hidden_out = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(ui_app.canvas_input.command_input.is_some());
    assert!(
        !ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&hidden_out, r"\int   Integral").is_none());
    assert!(suggestion_visible_y(&hidden_out, "Enter insert · Esc cancel").is_some());

    // Clicking inside the command textbox keeps suggestions closed.
    let input_pos = find_text_center(&hidden_out, |text| text == "int");
    let after_click = step_popup_frame(&ctx, &mut ui_app, &mut time, click_events(input_pos));
    assert!(
        !ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&after_click, r"\int   Integral").is_none());

    // Ctrl+Space reopens suggestions on `\int` without inserting a space.
    let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, vec![ctrl_space]);
    let reopened_out = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(
        ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert_eq!(
        ui_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("int")
    );
    assert!(suggestion_visible_y(&reopened_out, r"\int   Integral").is_some());

    // Paste `\al` into a fresh command textbox: suggestions stay closed.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(ui_app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(r"\".into())],
    );
    let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Paste(r"\al".into())],
    );
    assert_eq!(
        ui_app
            .canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("al")
    );
    assert!(
        !ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
}

#[test]
fn empty_structural_template_snippets_commit_with_placeholders_and_wrap_selection() {
    use egui::Key;

    for (typed, expected_latex) in [
        (r"\frac{}{}", r"\frac{}{}"),
        (r"\sqrt{}", r"\sqrt{}"),
        (r"\sqrt[]{}", r"\sqrt[]{}"),
        (r"\left(  \right)", r"\left( \right)"),
        (
            r"\begin{pmatrix}  &  \\  &  \end{pmatrix}",
            r"\left( \begin{matrix} & \\ & \end{matrix} \right)",
        ),
        (r"\int_{}^{}", r"\int_{}^{}"),
        (r"\lim_{ \rightarrow }", r"\lim_{ \rightarrow }"),
    ] {
        let mut app = crate::app::tests::helpers::app();
        type_canvas(&mut app, typed);
        assert!(
            !app.canvas_input
                .command_input
                .as_ref()
                .unwrap()
                .suggestions_open
        );
        assert!(
            app.handle_command_key(Key::Enter, egui::Modifiers::NONE),
            "expected structural template `{typed}` to commit"
        );
        assert!(app.canvas_input.command_input.is_none(), "{typed}");
        assert!(app.status.is_empty(), "{typed}: {}", app.status);
        assert_eq!(app.source.latex, expected_latex, "{typed}");
    }

    // Empty `\frac{}{}` snippet wraps an active selection cleanly.
    let mut wrap_app = crate::app::tests::helpers::app();
    wrap_app.load_math("<math><mi>x</mi></math>", None, None);
    wrap_app.document.editor.select_all();
    type_canvas(&mut wrap_app, r"\frac{}{}");
    assert!(wrap_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(wrap_app.canvas_input.command_input.is_none());
    assert_eq!(wrap_app.source.latex, r"\frac{x}{}");
}

#[test]
fn canvas_command_popup_ctrl_arrow_cycles_empty_placeholders_and_locks_tab_as_noop() {
    use egui::Key;

    let cmd_id = egui::Id::unique("canvas-command-input");
    let key_with = |key: Key, modifiers: egui::Modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };

    // 1. Unit key handler: Ctrl+ArrowRight / Ctrl+ArrowLeft cycle across `sqrt[|]{} + \frac{1}{}`
    // with wraparound and never dismiss the popup.
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\sqrt[]{} + \frac{1}{}");
    let input = app.canvas_input.command_input.as_mut().unwrap();
    input.cursor = 5; // `sqrt[|]{} + \frac{1}{}`
    input.sync_cursor = true;

    assert!(app.handle_command_key(Key::ArrowRight, egui::Modifiers::CTRL));
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 7); // `sqrt[]{|}`
    assert!(app.handle_command_key(Key::ArrowRight, egui::Modifiers::CTRL));
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 20); // `\frac{1}{|}`
    assert!(app.handle_command_key(Key::ArrowRight, egui::Modifiers::CTRL));
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 5); // wraps back to `sqrt[|]{}`
    assert!(app.handle_command_key(Key::ArrowLeft, egui::Modifiers::CTRL));
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 20); // wraps to `\frac{1}{|}`

    // Unit key handler: Tab / Shift+Tab are locked no-ops even when empty slots exist.
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        assert!(app.handle_command_key(Key::Tab, modifiers));
        assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 20);
    }

    // Unit key handler: escaped delimiters and `\text{ }` stay put on Ctrl+Arrow* and Tab/Shift+Tab.
    let mut no_slots_app = crate::app::tests::helpers::app();
    type_canvas(&mut no_slots_app, r"\{\} + \[\] + \text{ } + \frac{1}{2}");
    no_slots_app
        .canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .cursor = 4;
    for (key, modifiers) in [
        (Key::ArrowRight, egui::Modifiers::CTRL),
        (Key::ArrowLeft, egui::Modifiers::CTRL),
        (Key::Tab, egui::Modifiers::NONE),
        (Key::Tab, egui::Modifiers::SHIFT),
    ] {
        assert!(no_slots_app.handle_command_key(key, modifiers));
        let cmd = no_slots_app.canvas_input.command_input.as_ref().unwrap();
        assert_eq!(cmd.cursor, 4);
        assert!(!cmd.name.contains('\t'));
    }

    // 2. Full UI popup flow: Ctrl+ArrowRight/Left jump forward/backward across empty slots,
    // keep focus in `cmd_id`, and Tab/Shift+Tab stay locked no-ops without inserting `\t`.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut ui_app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(r"\sqrt[]{} + \frac{1}{}".into())],
    );
    ui_app.canvas_input.command_input.as_mut().unwrap().cursor = 5;
    ui_app
        .canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);

    let text_cursor = |context: &egui::Context| -> usize {
        egui::TextEdit::load_state(context, cmd_id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| usize::from(range.primary.index))
            .expect("canvas-command-input cursor range")
    };

    // Tab / Shift+Tab are locked no-ops even with empty slots present.
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        let _ = step_popup_frame(
            &ctx,
            &mut ui_app,
            &mut time,
            vec![
                key_with(Key::Tab, modifiers),
                egui::Event::Text("\t".into()),
            ],
        );
        assert_eq!(
            ui_app.canvas_input.command_input.as_ref().unwrap().cursor,
            5
        );
        assert_eq!(text_cursor(&ctx), 5);
        assert!(!ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .name
            .contains('\t'));
        assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    }

    // Ctrl+ArrowRight -> `sqrt[]{|}` (index 7)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_with(Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(
        ui_app.canvas_input.command_input.as_ref().unwrap().cursor,
        7
    );
    assert_eq!(text_cursor(&ctx), 7);
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));

    // Ctrl+ArrowRight -> `\frac{1}{|}` (index 20)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_with(Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(
        ui_app.canvas_input.command_input.as_ref().unwrap().cursor,
        20
    );
    assert_eq!(text_cursor(&ctx), 20);

    // Ctrl+ArrowRight -> wraps back to `sqrt[|]{}` (index 5)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_with(Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(
        ui_app.canvas_input.command_input.as_ref().unwrap().cursor,
        5
    );
    assert_eq!(text_cursor(&ctx), 5);

    // Ctrl+ArrowLeft -> wraps back to `\frac{1}{|}` (index 20)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_with(Key::ArrowLeft, egui::Modifiers::CTRL)],
    );
    assert_eq!(
        ui_app.canvas_input.command_input.as_ref().unwrap().cursor,
        20
    );
    assert_eq!(text_cursor(&ctx), 20);
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));

    // Jumping off an open `\token` (`\frac{\al|}{}`) closes suggestions and lands in `{}`.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(ui_app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(r"\frac{\al}{}".into())],
    );
    ui_app.canvas_input.command_input.as_mut().unwrap().cursor = 8; // `frac{\al|}{}`
    ui_app
        .canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .sync_cursor = true;
    ui_app
        .canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .suggestions_open = true;
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(
        ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_with(Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    let jumped_cmd = ui_app.canvas_input.command_input.as_ref().unwrap();
    assert_eq!(jumped_cmd.cursor, 10);
    assert_eq!(text_cursor(&ctx), 10);
    assert!(!jumped_cmd.suggestions_open);
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));

    // When suggestions are open on a prefix with no empty slots, Tab/Shift+Tab and Ctrl+Arrow*
    // do not accept, word-jump, dismiss the popup, or lose focus.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(ui_app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(r"\alp".into())],
    );
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(
        ui_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    for (key, modifiers, extra_text) in [
        (Key::Tab, egui::Modifiers::NONE, Some("\t")),
        (Key::Tab, egui::Modifiers::SHIFT, Some("\t")),
        (Key::ArrowLeft, egui::Modifiers::CTRL, None),
        (Key::ArrowRight, egui::Modifiers::CTRL, None),
    ] {
        let mut events = vec![key_with(key, modifiers)];
        if let Some(tab_text) = extra_text {
            events.push(egui::Event::Text(tab_text.into()));
        }
        let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, events);
        let cmd = ui_app.canvas_input.command_input.as_ref().unwrap();
        assert_eq!(cmd.name, "alp");
        assert_eq!(cmd.cursor, 3);
        assert_eq!(text_cursor(&ctx), 3);
        assert!(cmd.suggestions_open);
        assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    }

    // Ctrl+Shift+ArrowLeft selects the word normally rather than being swallowed.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_with(
            Key::ArrowLeft,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
        )],
    );
    let sel_range = egui::TextEdit::load_state(&ctx, cmd_id)
        .and_then(|state| state.cursor.char_range())
        .expect("selection range");
    assert_ne!(sel_range.primary.index, sel_range.secondary.index);

    // Escaped delimiters and `\text{ }` in UI popup stay put without word-jumping, `\t`, or focus loss.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    let escaped_expr = r"\{\} + \[\] + \text{ } + \frac{1}{2}";
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(escaped_expr.into())],
    );
    ui_app.canvas_input.command_input.as_mut().unwrap().cursor = 4;
    ui_app
        .canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    for (key, modifiers, extra_text) in [
        (Key::Tab, egui::Modifiers::NONE, Some("\t")),
        (Key::Tab, egui::Modifiers::SHIFT, Some("\t")),
        (Key::ArrowRight, egui::Modifiers::CTRL, None),
        (Key::ArrowLeft, egui::Modifiers::CTRL, None),
    ] {
        let mut events = vec![key_with(key, modifiers)];
        if let Some(tab_text) = extra_text {
            events.push(egui::Event::Text(tab_text.into()));
        }
        let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, events);
        let cmd = ui_app.canvas_input.command_input.as_ref().unwrap();
        assert_eq!(cmd.name, &escaped_expr[1..]);
        assert_eq!(cmd.cursor, 4);
        assert_eq!(text_cursor(&ctx), 4);
        assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    }
}

#[test]
fn midword_ctrl_space_replaces_entire_control_word_and_preserves_trailing_braces() {
    use egui::Key;

    let ctrl_space = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    };
    let cmd_id = egui::Id::unique("canvas-command-input");
    let text_cursor = |context: &egui::Context| -> usize {
        egui::TextEdit::load_state(context, cmd_id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| usize::from(range.primary.index))
            .expect("canvas-command-input cursor range")
    };

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![]);

    // 1. `\to|k` -> Ctrl+Space -> select `\top` -> Enter => `top|` (no trailing `k`).
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\tok".into())],
    );
    app.canvas_input.command_input.as_mut().unwrap().cursor = 2;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let top_index = commands::suggestions("to")
        .iter()
        .position(|cmd| cmd.name == "top")
        .expect("expected top suggestion");
    for _ in 0..top_index {
        let _ = step_popup_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![key_press_event(Key::ArrowDown)],
        );
    }
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().name, "top");
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 3);
    assert_eq!(text_cursor(&ctx), 3);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // 2. `\in|t` -> Ctrl+Space -> select `\infty` -> Enter => `infty|` (no trailing `t`).
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\int".into())],
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    app.canvas_input.command_input.as_mut().unwrap().cursor = 2;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let infty_index = commands::suggestions("in")
        .iter()
        .position(|cmd| cmd.name == "infty")
        .expect("expected infty suggestion");
    for _ in 0..infty_index {
        let _ = step_popup_frame(
            &ctx,
            &mut app,
            &mut time,
            vec![key_press_event(Key::ArrowDown)],
        );
    }
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "infty"
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // 3. `\|frac{1}{2}` -> Ctrl+Space -> select `\dfrac` -> Enter => `dfrac|{1}{2}` (preserves `{1}{2}`).
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.canvas_input.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\frac{1}{2}".into())],
    );
    app.canvas_input.command_input.as_mut().unwrap().cursor = 0;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let dfrac_tok = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .active_token()
        .unwrap();
    app.canvas_input.command_input.as_mut().unwrap().selected =
        commands::suggestions_for_token(&dfrac_tok, !dfrac_tok.is_leading)
            .iter()
            .position(|cmd| cmd.name == "dfrac")
            .expect("expected dfrac suggestion");
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "dfrac{1}{2}"
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // 4. `\fra|c{1}{2}` -> Ctrl+Space -> accept `\frac` => `frac|{1}{2}` (no duplicate `{}{}`).
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("frac{1}{2}");
    app.canvas_input.command_input.as_mut().unwrap().cursor = 3;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "frac{1}{2}"
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 4);
    assert_eq!(text_cursor(&ctx), 4);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
}

#[test]
fn ctrl_space_empty_frame_replacement_and_trailing_context_filtering() {
    use egui::Key;

    let ctrl_space = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    };
    let cmd_id = egui::Id::unique("canvas-command-input");
    let text_cursor = |context: &egui::Context| -> usize {
        egui::TextEdit::load_state(context, cmd_id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| usize::from(range.primary.index))
            .expect("canvas-command-input cursor range")
    };

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![]);

    // 1. `\int_{|}^{}` -> Ctrl+Space -> pick `\int_{}` -> `int_{|}` (full frame replaced).
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\int_{}^{}".into())],
    );
    app.canvas_input.command_input.as_mut().unwrap().cursor = 5;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let open_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(suggestion_visible_y(&open_out, r"\int_{}   ").is_some());
    assert!(suggestion_visible_y(&open_out, r"\int_{}^{}   ").is_some());
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "int_{}"
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    // 2. `\in|t_{1}^{2}` -> Ctrl+Space hides bound templates and keeps `\int` / `\iint`.
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("int_{1}^{2}");
    app.canvas_input.command_input.as_mut().unwrap().cursor = 2;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .suggestions_open = false;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    let script_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&script_out, r"\int   Integral").is_some());
    assert!(suggestion_visible_y(&script_out, r"\int_{}   ").is_none());
    assert!(suggestion_visible_y(&script_out, r"\int_{}^{}   ").is_none());
    assert!(suggestion_visible_y(&script_out, r"\int\nolimits_{}^{}   ").is_none());
    let token = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .active_token()
        .unwrap();
    let int_index = commands::suggestions_for_token(&token, !token.is_leading)
        .iter()
        .position(|cmd| cmd.name == "int")
        .expect("expected plain int suggestion");
    app.canvas_input.command_input.as_mut().unwrap().selected = int_index;
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "int_{1}^{2}"
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 3);
    assert_eq!(text_cursor(&ctx), 3);

    // 3. `\sq|rt[3]{x}` -> Ctrl+Space hides `sqrt[]{}`, keeps `sqrt`, yields `sqrt|[3]{x}`.
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("sqrt[3]{x}");
    app.canvas_input.command_input.as_mut().unwrap().cursor = 2;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .suggestions_open = false;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space]);
    let delim_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&delim_out, r"\sqrt   Square root").is_some());
    assert!(suggestion_visible_y(&delim_out, r"\sqrt[]{}   ").is_none());
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "sqrt[3]{x}"
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 4);
    assert_eq!(text_cursor(&ctx), 4);
}

#[test]
fn canvas_space_after_accepting_bare_command_and_midword_edit_stay_functional() {
    use egui::Key;

    let ctrl_space = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    };
    let space_press = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };

    // 1. Accepting `\int` closes suggestions, and subsequent ` x dx` + Enter commits `\int x dx`.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\int".into())],
    );
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().name, "int");
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );

    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![space_press.clone(), egui::Event::Text(" ".into())],
    );
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "int "
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text("x dx".into())],
    );
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "int x dx"
    );
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert!(app.canvas_input.command_input.is_none());
    assert!(app.document.editor.math().to_xml().contains('∫'));
    assert!(app.document.editor.math().to_latex().contains(r"\int"));

    // 2. Mid-word Ctrl+Space keeps suggestions open across Backspace and re-typing.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\frac{1}{2}".into())],
    );
    app.canvas_input.command_input.as_mut().unwrap().cursor = 3;
    app.canvas_input.command_input.as_mut().unwrap().sync_cursor = true;
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .suggestions_open = false;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Backspace)],
    );
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "frc{1}{2}"
    );
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text("a".into())],
    );
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "frac{1}{2}"
    );
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "frac{1}{2}"
    );
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
}

#[test]
fn whitespace_edited_empty_structural_templates_commit_as_placeholder_templates() {
    for (edited, expected_latex, expected_after_x) in [
        (r"\left(\right)", r"\left( \right)", r"\left( x \right)"),
        (
            r"\begin{pmatrix} & \\ & \end{pmatrix}",
            r"\left( \begin{matrix} & \\ & \end{matrix} \right)",
            r"\left( \begin{matrix} x & \\ & \end{matrix} \right)",
        ),
        (r"\frac{ }{ }", r"\frac{}{}", r"\frac{x}{}"),
    ] {
        let mut app = crate::app::tests::helpers::app();
        type_canvas(&mut app, edited);
        if app
            .canvas_input
            .command_input
            .as_ref()
            .is_some_and(|input| input.suggestions_open)
        {
            app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
        }
        assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
        assert!(app.canvas_input.command_input.is_none(), "{edited}");
        assert!(app.status.is_empty(), "{edited}: {}", app.status);
        assert_eq!(app.source.latex, expected_latex, "{edited}");
        type_canvas(&mut app, "x");
        assert_eq!(app.source.latex, expected_after_x, "{edited}");
    }
}

#[test]
fn canvas_popup_claims_full_height_on_frame_zero_after_frac_and_wraps_scroll_cleanly() {
    use egui::Key;

    let scroll_clip_height = |output: &egui::FullOutput| -> Option<f32> {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text().contains("   ") => {
                    Some(clipped.clip_rect.height())
                }
                _ => None,
            })
    };

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;

    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\frac".into())],
    );
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{}{}")
    );

    // Typing `\` inside `\frac{\|}{}` jumps from 0/1 suggestions to 550; Frame 0 must claim full 5-row height immediately.
    let probe_ctx = egui::Context::default();
    ThemeTokens::apply_style(&probe_ctx);
    let mut expected_list_height = None;
    let mut probe_out = probe_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
            ..Default::default()
        },
        |ui| {
            let row_height = crate::ui::scroll::button_row_height(ui);
            expected_list_height = Some(crate::ui::popup::latex_popup_list_max_height(
                row_height,
                ui.spacing().item_spacing.y,
            ));
        },
    );
    probe_out.textures_delta.clear();
    let expected_list_height = expected_list_height.expect("list height");
    let frame0 = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\".into())],
    );
    let height0 = scroll_clip_height(&frame0).expect("expected suggestion rows on Frame 0");
    assert!(
        (height0 - expected_list_height).abs() < 1.0,
        "expected {expected_list_height}px (5-row) scroll viewport on Frame 0, got {height0}"
    );
    let frame1 = step_popup_frame(&ctx, &mut app, &mut time, vec![]);
    let height1 = scroll_clip_height(&frame1).expect("expected suggestion rows on Frame 1");
    assert!(
        (height1 - height0).abs() < 1.0,
        "popup height must not ratchet across frames ({height0} -> {height1})"
    );

    // Wraparound ArrowUp (0 -> last) scrolls the last virtualized row into view and persists on idle frames.
    let token = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .active_token()
        .unwrap();
    let candidates = commands::suggestions_for_token(&token, !token.is_leading);
    assert!(candidates.len() > 500);
    let first_prefix = format!("\\{}   ", candidates[0].name);
    let last_prefix = format!("\\{}   ", candidates.last().unwrap().name);

    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::ArrowUp)],
    );
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().selected,
        candidates.len() - 1
    );
    let after_wrap_up = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    let wrapped_last_y = suggestion_visible_y(&after_wrap_up, &last_prefix)
        .expect("expected last candidate visible after ArrowUp wraparound");
    assert!(suggestion_visible_y(&after_wrap_up, &first_prefix).is_none());

    let idle_after_wrap = settle_popup_frames(&ctx, &mut app, &mut time, 10);
    let idle_last_y = suggestion_visible_y(&idle_after_wrap, &last_prefix)
        .expect("expected last candidate to stay visible across idle frames");
    assert!((idle_last_y - wrapped_last_y).abs() < 1.0);

    // Wraparound ArrowDown (last -> 0) scrolls the first virtualized row back into view.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::ArrowDown)],
    );
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 0);
    let after_wrap_down = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(suggestion_visible_y(&after_wrap_down, &first_prefix).is_some());
    assert!(suggestion_visible_y(&after_wrap_down, &last_prefix).is_none());
}

#[test]
fn canvas_popup_invalidates_cached_token_on_ctrl_arrow_jump_and_cursor_exit() {
    use egui::Key;

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;

    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![]);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\frac".into())],
    );
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.canvas_input
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("frac{}{}")
    );

    // Type `\al` inside the first slot -> suggestions open for `\al`.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\al".into())],
    );
    let open_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&open_out, r"\alpha   ").is_some());

    // Tab stays a no-op and keeps suggestions open.
    let after_tab = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Tab)]);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&after_tab, r"\alpha   ").is_some());

    // Ctrl+ArrowRight jumps to the second empty `{}` slot, invalidates cached token, and closes suggestions.
    let after_jump = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
    );
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&after_jump, r"\alpha   ").is_none());

    // Type `\al` in the second slot, then move `End` past `}` to exit the token.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\al".into())],
    );
    let second_open = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(
        app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&second_open, r"\alpha   ").is_some());

    let after_exit = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::End)]);
    assert!(
        !app.canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .suggestions_open
    );
    assert!(suggestion_visible_y(&after_exit, r"\alpha   ").is_none());
}

#[test]
fn command_popup_textbox_stays_fixed_below_and_above_caret_across_list_transitions() {
    use egui::Key;

    let step_sized = |ctx: &egui::Context,
                      app: &mut App,
                      time: &mut f64,
                      size: Vec2,
                      events: Vec<egui::Event>| {
        *time += 1.0 / 60.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(*time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        out
    };
    let assert_rect_eq = |actual: Rect, expected: Rect, context: &str| {
        assert!(
            (actual.min.x - expected.min.x).abs() <= 0.5
                && (actual.max.x - expected.max.x).abs() <= 0.5
                && (actual.min.y - expected.min.y).abs() <= 0.5
                && (actual.max.y - expected.max.y).abs() <= 0.5,
            "{context}: textbox shifted from {expected:?} to {actual:?}"
        );
    };

    // 1. Below-caret placement in a tall window: textbox stays fixed across tall/short/zero/Esc/reopen.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let expected_popup_width = crate::ui::popup::LATEX_POPUP_WIDTH
        + egui::Frame::popup(&ctx.global_style())
            .total_margin()
            .sum()
            .x;
    let mut below_app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let tall_size = Vec2::new(MIN_WINDOW_SIZE[0], 820.0);
    let _ = step_sized(&ctx, &mut below_app, &mut time, tall_size, vec![]);
    let focused_out = step_sized(&ctx, &mut below_app, &mut time, tall_size, vec![]);
    let caret = focused_out
        .platform_output
        .ime
        .expect("canvas ime cursor_rect")
        .cursor_rect;
    let _ = step_sized(
        &ctx,
        &mut below_app,
        &mut time,
        tall_size,
        vec![egui::Event::Text(r"\".into())],
    );
    let _ = step_sized(&ctx, &mut below_app, &mut time, tall_size, vec![]);
    let below_open_popup = below_app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_rect
        .expect("expected popup_rect when open");
    let below_open_box = below_app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_textbox_rect
        .expect("expected popup_textbox_rect when open");
    assert!(
        caret.height() <= crate::ui::popup::TALL_CARET_HEIGHT_THRESHOLD,
        "expected normal inline caret <= 44 DIP, got {caret:?}"
    );
    assert!(
        below_open_popup.top() >= caret.bottom() + crate::ui::popup::CARET_GAP - 1.0,
        "expected normal caret popup below caret ({:?}), got {below_open_popup:?}",
        caret
    );
    assert!(
        (below_open_popup.left() - caret.left()).abs() <= 1.0,
        "expected normal caret popup aligned to caret.left() ({:?}), got {below_open_popup:?}",
        caret
    );
    assert!(
        (below_open_popup.width() - expected_popup_width).abs() <= 1.0,
        "expected fixed popup width {expected_popup_width}, got {below_open_popup:?}"
    );

    for (label, events) in [
        ("narrow to fr", vec![egui::Event::Text("fr".into())]),
        ("narrow to frac", vec![egui::Event::Text("ac".into())]),
        ("zero matches fracz", vec![egui::Event::Text("z".into())]),
        ("backspace to frac", vec![key_press_event(Key::Backspace)]),
        ("esc hides list", vec![key_press_event(Key::Escape)]),
        (
            "backspace reopens list",
            vec![key_press_event(Key::Backspace)],
        ),
        ("backspace to fr", vec![key_press_event(Key::Backspace)]),
        ("backspace to f", vec![key_press_event(Key::Backspace)]),
    ] {
        let _ = step_sized(&ctx, &mut below_app, &mut time, tall_size, events);
        let _ = step_sized(&ctx, &mut below_app, &mut time, tall_size, vec![]);
        let current_popup = below_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .popup_rect
            .unwrap();
        let current_box = below_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .popup_textbox_rect
            .unwrap();
        assert!(
            (current_popup.width() - below_open_popup.width()).abs() <= 0.5,
            "{label}: popup width changed from {} to {}",
            below_open_popup.width(),
            current_popup.width()
        );
        assert_rect_eq(current_box, below_open_box, label);
    }

    // 2. Near-bottom caret placement: tall matrix puts caret near bottom of canvas; popup opens
    //    above caret at max-height top edge and textbox never moves across list/Esc/zero transitions.
    let ctx_above = egui::Context::default();
    ThemeTokens::apply_style(&ctx_above);
    let mut above_app = crate::app::tests::helpers::app();
    let mut time_above = 0.0;
    let compact_size = Vec2::from(MIN_WINDOW_SIZE);
    let _ = step_sized(
        &ctx_above,
        &mut above_app,
        &mut time_above,
        compact_size,
        vec![],
    );
    let matrix =
        App::parse_desktop_latex(r"\begin{matrix} a \\ b \\ c \\ d \\ e \\ f \end{matrix}")
            .expect("parse matrix");
    above_app.document.editor.insert_math(&matrix);
    // Enter the bottom-right matrix cell (`f`) so a normal-height caret sits near the bottom of the canvas.
    above_app
        .document
        .editor
        .move_caret(eqntide_editor::Move::Left, false);
    above_app.persisted.zoom = 2.0;
    above_app.mark_canvas_changed();
    let bottom_out = step_sized(
        &ctx_above,
        &mut above_app,
        &mut time_above,
        compact_size,
        vec![],
    );
    let bottom_caret = bottom_out
        .platform_output
        .ime
        .expect("bottom ime cursor_rect")
        .cursor_rect;
    assert!(
        bottom_caret.top() > 300.0
            && bottom_caret.height() <= crate::ui::popup::TALL_CARET_HEIGHT_THRESHOLD,
        "expected normal-height caret inside bottom cell near bottom of canvas, got {bottom_caret:?}"
    );
    let _ = step_sized(
        &ctx_above,
        &mut above_app,
        &mut time_above,
        compact_size,
        vec![egui::Event::Text(r"\".into())],
    );
    let _ = step_sized(
        &ctx_above,
        &mut above_app,
        &mut time_above,
        compact_size,
        vec![],
    );
    let above_open_popup = above_app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_rect
        .expect("expected popup_rect above caret");
    let above_open_box = above_app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_textbox_rect
        .expect("expected popup_textbox_rect above caret");
    assert!(
        above_open_popup.bottom() <= bottom_caret.top() - crate::ui::popup::CARET_GAP + 1.0,
        "expected near-bottom normal caret popup above caret ({:?}), got {above_open_popup:?}",
        bottom_caret
    );
    assert!(
        (above_open_popup.left() - bottom_caret.left()).abs() <= 1.0,
        "expected near-bottom popup aligned to caret.left() ({:?}), got {above_open_popup:?}",
        bottom_caret
    );
    assert!(
        above_open_popup.bottom() <= compact_size.y - crate::ui::popup::VIEWPORT_MARGIN + 1.0,
        "expected near-bottom popup clamped inside viewport ({:?}): {above_open_popup:?}",
        compact_size
    );

    for (label, events) in [
        ("above narrow to fr", vec![egui::Event::Text("fr".into())]),
        ("above esc hides", vec![key_press_event(Key::Escape)]),
        (
            "above backspace to f",
            vec![key_press_event(Key::Backspace)],
        ),
        ("above zero match fzz", vec![egui::Event::Text("zz".into())]),
        (
            "above backspace to f",
            vec![key_press_event(Key::Backspace)],
        ),
    ] {
        let _ = step_sized(
            &ctx_above,
            &mut above_app,
            &mut time_above,
            compact_size,
            events,
        );
        let _ = step_sized(
            &ctx_above,
            &mut above_app,
            &mut time_above,
            compact_size,
            vec![],
        );
        let current_popup = above_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .popup_rect
            .unwrap();
        let current_box = above_app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .popup_textbox_rect
            .unwrap();
        assert_rect_eq(current_box, above_open_box, label);
        assert!(
            current_popup.bottom() <= compact_size.y - crate::ui::popup::VIEWPORT_MARGIN + 1.0,
            "{label}: popup exceeded bottom viewport margin: {current_popup:?}",
        );
    }
}

#[test]
fn command_popup_caps_width_near_right_edge_and_reclamps_on_viewport_shrink() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.canvas_input.command_input = Some(commands::Input::opened());

    let viewport = Vec2::new(900.0, 620.0);
    let right_caret = Rect::from_min_size(Pos2::new(840.0, 120.0), Vec2::new(1.0, 24.0));
    let draw_at = |app: &mut App, size: Vec2, caret: Rect| {
        for _ in 0..2 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| app.draw_command_popup(ui, caret),
            );
            out.textures_delta.clear();
        }
        let input = app.canvas_input.command_input.as_ref().unwrap();
        (
            input.popup_rect.expect("popup_rect"),
            input.popup_textbox_rect.expect("popup_textbox_rect"),
        )
    };

    let expected_popup_width = crate::ui::popup::LATEX_POPUP_WIDTH
        + egui::Frame::popup(&ctx.global_style())
            .total_margin()
            .sum()
            .x;

    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("fr");
    let (short_popup, short_box) = draw_at(&mut app, viewport, right_caret);
    assert!(
        (short_popup.width() - expected_popup_width).abs() <= 1.0,
        "expected fixed popup width {expected_popup_width}, got {short_popup:?}"
    );
    assert!(
        short_popup.right() <= viewport.x - 8.0 + 1.0,
        "short popup exceeded right viewport margin: {short_popup:?}"
    );

    // Wide suggestion labels like `\int\nolimits_{}^{}` truncate within the fixed width rather than shifting textbox left.
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("int");
    let (wide_popup, wide_box) = draw_at(&mut app, viewport, right_caret);
    assert!(
        (wide_popup.width() - short_popup.width()).abs() <= 0.5
            && (wide_box.width() - short_box.width()).abs() <= 0.5,
        "popup or textbox width changed on wide labels: {short_popup:?} -> {wide_popup:?}, {short_box:?} -> {wide_box:?}"
    );
    assert!(
        wide_popup.right() <= viewport.x - 8.0 + 1.0,
        "wide popup exceeded right viewport margin: {wide_popup:?}"
    );
    assert!(
        (wide_box.left() - short_box.left()).abs() <= 0.5
            && (wide_box.top() - short_box.top()).abs() <= 0.5,
        "textbox shifted horizontally/vertically on wide labels: {short_box:?} -> {wide_box:?}"
    );

    // Shrinking the viewport re-clamps the locked anchor cleanly inside the new bounds,
    // and narrowing past LATEX_POPUP_WIDTH clamps the popup width inside the viewport.
    for shrunk in [Vec2::new(720.0, 420.0), Vec2::new(360.0, 420.0)] {
        let (shrunk_popup, _) = draw_at(&mut app, shrunk, right_caret);
        assert!(
            shrunk_popup.left() >= 8.0 - 1.0
                && shrunk_popup.right() <= shrunk.x - 8.0 + 1.0
                && shrunk_popup.bottom() <= shrunk.y - 8.0 + 1.0,
            "shrunk popup exceeded new viewport bounds {shrunk:?}: {shrunk_popup:?}"
        );
    }
}

#[test]
fn command_popup_keeps_constant_width_across_suggestions_esc_zero_matches_and_scroll() {
    use egui::Key;

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let size = Vec2::new(1100.0, 760.0);
    let step = |ctx: &egui::Context, app: &mut App, time: &mut f64, events: Vec<egui::Event>| {
        *time += 1.0 / 60.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(*time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        out
    };

    let expected_popup_width = crate::ui::popup::LATEX_POPUP_WIDTH
        + egui::Frame::popup(&ctx.global_style())
            .total_margin()
            .sum()
            .x;

    let _ = step(&ctx, &mut app, &mut time, vec![]);
    let _ = step(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\".into())],
    );
    let _ = step(&ctx, &mut app, &mut time, vec![]);
    let base_popup = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_rect
        .unwrap();
    let base_box = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_textbox_rect
        .unwrap();
    assert!(
        (base_popup.width() - expected_popup_width).abs() <= 1.0,
        "expected fixed popup width {expected_popup_width}, got {}",
        base_popup.width()
    );

    let transitions: Vec<(&str, Vec<egui::Event>)> = vec![
        ("arrow down scroll", vec![key_press_event(Key::ArrowDown)]),
        ("arrow up scroll", vec![key_press_event(Key::ArrowUp)]),
        ("type int", vec![egui::Event::Text("int".into())]),
        (
            "clear to backslash",
            vec![
                key_press_event(Key::Backspace),
                key_press_event(Key::Backspace),
                key_press_event(Key::Backspace),
            ],
        ),
        ("type fr", vec![egui::Event::Text("fr".into())]),
        ("esc hides list", vec![key_press_event(Key::Escape)]),
        ("zero matches frzz", vec![egui::Event::Text("zz".into())]),
        (
            "long buffer text",
            vec![egui::Event::Text(
                "_{x\\rightarrow+\\infty}+a+b+c+d+e+f+g+h+i+j+k".into(),
            )],
        ),
    ];

    for (label, events) in transitions {
        let _ = step(&ctx, &mut app, &mut time, events);
        let _ = step(&ctx, &mut app, &mut time, vec![]);
        let input = app.canvas_input.command_input.as_ref().expect(label);
        let popup = input.popup_rect.expect(label);
        let textbox = input.popup_textbox_rect.expect(label);
        assert!(
            (popup.width() - base_popup.width()).abs() <= 0.5,
            "{label}: popup width changed from {} to {}",
            base_popup.width(),
            popup.width()
        );
        assert!(
            (textbox.width() - base_box.width()).abs() <= 0.5,
            "{label}: textbox width changed from {} to {}",
            base_box.width(),
            textbox.width()
        );
    }
}

#[test]
fn command_popup_typing_and_navigation_do_not_scroll_outer_equation_canvas() {
    use egui::Key;

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let size = Vec2::from(MIN_WINDOW_SIZE);
    let step = |ctx: &egui::Context, app: &mut App, time: &mut f64, events: Vec<egui::Event>| {
        *time += 1.0 / 60.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(*time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };

    let _ = step(&ctx, &mut app, &mut time, vec![]);
    let nested = App::parse_desktop_latex(r"\int_{\int_{\int_{\int_{\int_{\int_{}}}}}}")
        .expect("parse nested integrals");
    app.document.editor.insert_math(&nested);
    app.mark_canvas_changed();
    let _ = step(&ctx, &mut app, &mut time, vec![]);

    let canvas_id = egui::Id::unique("equation-canvas");
    let initial_rect = ctx.read_response(canvas_id).expect("canvas response").rect;
    let initial_top = initial_rect.top();

    // Scroll the outer equation canvas down via mouse wheel so formula-scroll has non-zero offset.
    let hover = initial_rect.center();
    for _ in 0..8 {
        let _ = step(
            &ctx,
            &mut app,
            &mut time,
            vec![
                egui::Event::PointerMoved(hover),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -80.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    for _ in 0..20 {
        let _ = step(&ctx, &mut app, &mut time, vec![]);
    }
    let scrolled_rect = ctx.read_response(canvas_id).expect("canvas response").rect;
    let scrolled_top = scrolled_rect.top();
    assert!(
        scrolled_top < initial_top - 40.0,
        "expected formula-scroll to scroll down ({initial_top} -> {scrolled_top})"
    );

    // Click into the lowest/innermost placeholder on the scrolled canvas.
    let scale = app.persisted.zoom * 96.0 / 72.0;
    let origin = scrolled_rect.min + Vec2::new(4.0, 8.0);
    let slot = app
        .canvas_render
        .rendered
        .as_ref()
        .expect("rendered nested integrals")
        .placeholders
        .iter()
        .max_by(|left, right| left.y.total_cmp(&right.y))
        .expect("at least one placeholder");
    let slot_center =
        origin + Vec2::new(slot.x + slot.width * 0.5, slot.y + slot.height * 0.5) * scale;
    let _ = step(&ctx, &mut app, &mut time, click_events(slot_center));
    let _ = step(&ctx, &mut app, &mut time, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    let baseline_top = ctx
        .read_response(canvas_id)
        .expect("canvas response")
        .rect
        .top();
    assert!(
        (baseline_top - scrolled_top).abs() < 0.5,
        "clicking placeholder should not drift scroll ({scrolled_top} -> {baseline_top})"
    );

    // Type `\`, `f`, Backspace, `f`, Backspace, `fr`, Backspace, Backspace, Down, Up —
    // canvas scroll offset must stay unchanged across both `<= 5` and `> 5` candidate lists.
    for (label, events) in [
        ("open backslash", vec![egui::Event::Text(r"\".into())]),
        ("type f (1)", vec![egui::Event::Text("f".into())]),
        ("backspace (1)", vec![key_press_event(Key::Backspace)]),
        ("type f (2)", vec![egui::Event::Text("f".into())]),
        ("backspace (2)", vec![key_press_event(Key::Backspace)]),
        ("type fr", vec![egui::Event::Text("fr".into())]),
        ("arrow down (<= 5)", vec![key_press_event(Key::ArrowDown)]),
        ("arrow up (<= 5)", vec![key_press_event(Key::ArrowUp)]),
        ("backspace r", vec![key_press_event(Key::Backspace)]),
        ("backspace f", vec![key_press_event(Key::Backspace)]),
        ("arrow down (> 5)", vec![key_press_event(Key::ArrowDown)]),
        ("arrow up (> 5)", vec![key_press_event(Key::ArrowUp)]),
    ] {
        let _ = step(&ctx, &mut app, &mut time, events);
        for _ in 0..5 {
            let _ = step(&ctx, &mut app, &mut time, vec![]);
        }
        let current_top = ctx
            .read_response(canvas_id)
            .expect("canvas response")
            .rect
            .top();
        assert!(
            (current_top - baseline_top).abs() < 0.5,
            "{label}: formula-scroll drifted from {baseline_top} to {current_top}"
        );
    }
}

fn collect_command_suggestion_galleys(
    output: &egui::FullOutput,
) -> Vec<(Rect, Rect, std::sync::Arc<egui::epaint::Galley>)> {
    fn visit(
        shape: &egui::Shape,
        clip_rect: Rect,
        rows: &mut Vec<(Rect, Rect, std::sync::Arc<egui::epaint::Galley>)>,
    ) {
        match shape {
            egui::Shape::Text(text_shape)
                if text_shape.galley.text().starts_with('\\')
                    && text_shape.galley.text().contains("   ") =>
            {
                rows.push((
                    shape.visual_bounding_rect(),
                    clip_rect,
                    std::sync::Arc::clone(&text_shape.galley),
                ));
            }
            egui::Shape::Vec(children) => {
                for child in children {
                    visit(child, clip_rect, rows);
                }
            }
            _ => {}
        }
    }
    let mut rows = Vec::new();
    for clipped in &output.shapes {
        visit(&clipped.shape, clipped.clip_rect, &mut rows);
    }
    rows
}

#[test]
fn command_popup_truncates_long_rows_single_line_and_caps_visible_rows_at_five() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut row_height = 0.0;
    let mut item_spacing_y = 0.0;
    let mut expected_list_height = 0.0;
    let mut probe = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
            ..Default::default()
        },
        |ui| {
            row_height = crate::ui::scroll::button_row_height(ui);
            item_spacing_y = ui.spacing().item_spacing.y;
            expected_list_height =
                crate::ui::popup::latex_popup_list_max_height(row_height, item_spacing_y);
        },
    );
    probe.textures_delta.clear();

    let caret = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(1.0, 24.0));
    let render_popup = |app: &mut App, size: Vec2| -> egui::FullOutput {
        let mut out = egui::FullOutput::default();
        for _ in 0..2 {
            out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| app.draw_command_popup(ui, caret),
            );
            out.textures_delta.clear();
        }
        out
    };

    let mut app = crate::app::tests::helpers::app();
    let tokens = ThemeTokens::for_mode(false);
    let scroll_inactive = tokens.scrollbar_colors().inactive;

    // 1. Long command rows (\begin, \int, and \varoint) render strictly on 1 line with ellipsis
    //    when overflowing, keep uniform row height, and never overlap the scrollbar gutter.
    for (prefix, must_elide_at_default_width) in
        [("begin", false), ("int", false), ("varoint", true)]
    {
        app.canvas_input.command_input = Some(commands::Input::opened());
        app.canvas_input
            .command_input
            .as_mut()
            .unwrap()
            .set_name_end(prefix);
        let output = render_popup(&mut app, Vec2::new(1100.0, 650.0));
        let popup_rect = app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .popup_rect
            .unwrap();
        let rows = collect_command_suggestion_galleys(&output);
        assert!(!rows.is_empty(), "expected rows for {prefix}");
        assert!(
            rows.len() <= crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS,
            "{prefix}: expected at most 5 visible rows, got {}",
            rows.len()
        );
        let scrollbar_x = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == scroll_inactive
                        && popup_rect.contains_rect(rect_shape.rect)
                        && (rect_shape.rect.width() - theme::EDITOR_SCROLLBAR_WIDTH).abs()
                            <= 0.5 =>
                {
                    Some(rect_shape.rect.left())
                }
                _ => None,
            });
        for (bounds, _, galley) in &rows {
            assert_eq!(
                galley.rows.len(),
                1,
                "{prefix} row wrapped onto {} lines: {:?}",
                galley.rows.len(),
                galley.text()
            );
            assert!(
                galley.rect.height() <= row_height + 0.5,
                "{prefix} row height {} exceeded {row_height}",
                galley.rect.height()
            );
            if let Some(bar_left) = scrollbar_x {
                assert!(
                    bounds.right() <= bar_left - theme::CONTENT_SCROLLBAR_GAP + 1.0,
                    "{prefix} row text {:?} overlapped scrollbar gutter ({} > {})",
                    galley.text(),
                    bounds.right(),
                    bar_left - theme::CONTENT_SCROLLBAR_GAP
                );
            }
            if galley.elided {
                assert_eq!(
                    galley.rows[0].glyphs.last().map(|glyph| glyph.chr),
                    Some('…'),
                    "elided row {:?} must end with ellipsis",
                    galley.text()
                );
            }
        }
        if must_elide_at_default_width {
            assert!(
                rows.iter().any(|(_, _, galley)| galley.elided),
                "expected at least one long {prefix} row to truncate with ellipsis at fixed width"
            );
        }
    }

    // 2. Narrow viewport truncates rows (\begin), hints, and no-matches label to single lines without wrapping.
    app.canvas_input.command_input = Some(commands::Input::opened());
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("begin");
    let narrow_out = render_popup(&mut app, Vec2::new(220.0, 500.0));
    let narrow_rows = collect_command_suggestion_galleys(&narrow_out);
    assert_eq!(
        narrow_rows.len(),
        crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS
    );
    assert!(narrow_rows
        .iter()
        .all(|(_, _, galley)| galley.rows.len() == 1));
    assert!(narrow_rows.iter().any(|(_, _, galley)| {
        galley.elided && galley.rows[0].glyphs.last().map(|glyph| glyph.chr) == Some('…')
    }));
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("frzz");
    let no_match_out = render_popup(&mut app, Vec2::new(260.0, 500.0));
    let no_match_text = app.tr(crate::i18n::TextKey::CompletionNoMatches);
    let insert_hint_text = app.tr(crate::i18n::TextKey::CompletionInsertHint);
    for expected in [no_match_text, insert_hint_text] {
        let galley = no_match_out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == expected => {
                    Some(&text_shape.galley)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected label {expected:?}"));
        assert_eq!(galley.rows.len(), 1, "label {expected:?} must stay 1 line");
    }

    // 3. > 5 candidates (empty / \) renders 5 visible rows in a 5-row scroll viewport
    //    with zero row-5 clipping and zero row-6 peeking;
    //    <= 5 candidates (fr) renders all rows without scrolling and keeps the same anchor.
    let tall_candidates = commands::suggestions("");
    assert!(tall_candidates.len() > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS);
    app.canvas_input.command_input = Some(commands::Input::opened());
    let tall_out = render_popup(&mut app, Vec2::new(1100.0, 650.0));
    let tall_rows = collect_command_suggestion_galleys(&tall_out);
    assert_eq!(
        tall_rows.len(),
        crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS
    );
    assert!((tall_rows[0].1.height() - expected_list_height).abs() < 1.0);
    assert!(
        tall_rows.last().unwrap().0.bottom() <= tall_rows[0].1.bottom() + 0.5,
        "row 5 clipped by scroll viewport: {:?} vs {:?}",
        tall_rows.last().unwrap().0,
        tall_rows[0].1
    );
    let expected_stride = row_height + item_spacing_y;
    for pair in tall_rows.windows(2) {
        let actual_stride = pair[1].0.center().y - pair[0].0.center().y;
        assert!(
            (actual_stride - expected_stride).abs() <= 0.5,
            "expected standard stride {expected_stride}, got {actual_stride}"
        );
    }
    let tall_box = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_textbox_rect
        .unwrap();

    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("fr");
    let short_out = render_popup(&mut app, Vec2::new(1100.0, 650.0));
    let short_candidates = commands::suggestions("fr");
    assert!(short_candidates.len() <= crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS);
    let short_rows = collect_command_suggestion_galleys(&short_out);
    assert_eq!(short_rows.len(), short_candidates.len());
    assert!(
        !short_out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape) => {
                rect_shape.fill == scroll_inactive
                    && (rect_shape.rect.width() - theme::EDITOR_SCROLLBAR_WIDTH).abs() <= 0.5
            }
            _ => false,
        })
    );
    let short_box = app
        .canvas_input
        .command_input
        .as_ref()
        .unwrap()
        .popup_textbox_rect
        .unwrap();
    assert!((short_box.min.y - tall_box.min.y).abs() <= 0.5);
    assert!((short_box.min.x - tall_box.min.x).abs() <= 0.5);
}

#[test]
fn command_popup_aligns_textbox_center_with_visible_caret_across_dpi_and_canvas_crop() {
    use egui::Key;

    // 1. Normal inline and empty placeholder carets (<= 44.0 DIP) across DPI scales:
    //    popup opens strictly below caret at caret.left() without covering the placeholder/caret.
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        ThemeTokens::apply_style(&ctx);
        let mut app = crate::app::tests::helpers::app();
        let mut time = 0.0;
        let size = Vec2::new(1100.0, 760.0);
        let step =
            |ctx: &egui::Context, app: &mut App, time: &mut f64, events: Vec<egui::Event>| {
                *time += 1.0 / 60.0;
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        time: Some(*time),
                        predicted_dt: 1.0 / 60.0,
                        events,
                        ..Default::default()
                    },
                    |ui| app.draw_ui(ui),
                );
                out.textures_delta.clear();
                out
            };

        let _ = step(&ctx, &mut app, &mut time, vec![]);
        let frac = App::parse_desktop_latex(r"\frac{}{}").expect("parse empty frac");
        app.document.editor.insert_template(&frac);
        app.mark_canvas_changed();
        let caret_out = step(&ctx, &mut app, &mut time, vec![]);
        let caret = caret_out
            .platform_output
            .ime
            .expect("canvas ime cursor_rect")
            .cursor_rect;
        assert!(
            caret.height() <= crate::ui::popup::TALL_CARET_HEIGHT_THRESHOLD,
            "scale {scale}: expected normal placeholder caret <= 44 DIP, got {caret:?}"
        );
        let _ = step(
            &ctx,
            &mut app,
            &mut time,
            vec![egui::Event::Text(r"\".into())],
        );
        let _ = step(&ctx, &mut app, &mut time, vec![]);
        let input = app
            .canvas_input
            .command_input
            .as_ref()
            .expect("command_input");
        let popup_rect = input.popup_rect.expect("popup_rect");
        assert!(
            popup_rect.top() >= caret.bottom() + crate::ui::popup::CARET_GAP - 1.0,
            "scale {scale}: expected normal/placeholder popup below caret ({caret:?}), got {popup_rect:?}"
        );
        assert!(
            (popup_rect.left() - caret.left()).abs() <= 1.0,
            "scale {scale}: expected popup left ({}) to match caret left ({})",
            popup_rect.left(),
            caret.left()
        );
        assert!(
            !popup_rect.intersects(caret),
            "scale {scale}: popup {popup_rect:?} must never overlap placeholder caret {caret:?}"
        );
    }

    // 2. Tall caret cropped by Equation canvas border (top edge of formula-scroll):
    //    visible_caret = caret.intersect(canvas_viewport) is used, textbox aligns with
    //    visible_caret.center().y, and remains locked across edits and Esc.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut time = 0.0;
    let size = Vec2::new(1100.0, 720.0);
    let step = |ctx: &egui::Context, app: &mut App, time: &mut f64, events: Vec<egui::Event>| {
        *time += 1.0 / 60.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(*time),
                predicted_dt: 1.0 / 60.0,
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();
        out
    };

    let _ = step(&ctx, &mut app, &mut time, vec![]);
    let tall_matrix = App::parse_desktop_latex(
        r"\begin{pmatrix} a \\ b \\ c \\ d \\ e \\ f \\ g \\ h \end{pmatrix}",
    )
    .expect("parse tall pmatrix");
    app.document.editor.insert_math(&tall_matrix);
    // Caret sits on the root row right after the tall matrix so caret spans the full matrix height.
    app.persisted.zoom = 2.8;
    app.mark_canvas_changed();
    let _ = step(&ctx, &mut app, &mut time, vec![]);

    let canvas_id = egui::Id::unique("equation-canvas");
    let canvas_rect = ctx.read_response(canvas_id).expect("canvas response").rect;

    // Scroll down slightly so the top half of the tall caret is cropped by the canvas top border
    // while the bottom half remains inside the visible canvas viewport.
    let hover = canvas_rect.center();
    for _ in 0..3 {
        let _ = step(
            &ctx,
            &mut app,
            &mut time,
            vec![
                egui::Event::PointerMoved(hover),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -40.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    for _ in 0..20 {
        let _ = step(&ctx, &mut app, &mut time, vec![]);
    }
    let settled = step(&ctx, &mut app, &mut time, vec![]);
    let full_caret = settled
        .platform_output
        .ime
        .expect("tall matrix caret")
        .cursor_rect;
    let visible_caret = app
        .pins
        .canvas_caret()
        .expect("expected visible_caret recorded from canvas viewport");
    assert!(
        visible_caret.top() > full_caret.top() + 10.0
            && visible_caret.bottom() <= full_caret.bottom() + 0.5,
        "expected tall caret cropped at canvas top border: full={full_caret:?}, visible={visible_caret:?}"
    );
    assert!(
        visible_caret.center().y > full_caret.center().y + 5.0,
        "expected visible midpoint below unclipped midpoint: full={full_caret:?}, visible={visible_caret:?}"
    );

    let _ = step(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\".into())],
    );
    let _ = step(&ctx, &mut app, &mut time, vec![]);
    let open_input = app
        .canvas_input
        .command_input
        .as_ref()
        .expect("command_input");
    let open_popup = open_input.popup_rect.expect("popup_rect");
    let open_box = open_input.popup_textbox_rect.expect("popup_textbox_rect");
    assert!(
        (open_box.center().y - visible_caret.center().y).abs() <= 1.0,
        "expected textbox center y ({}) to match clipped visible_caret center y ({}) rather than unclipped ({})",
        open_box.center().y,
        visible_caret.center().y,
        full_caret.center().y
    );
    assert!(
        open_popup.left() >= visible_caret.right() + crate::ui::popup::CARET_GAP - 1.0,
        "expected popup right of visible_caret ({:?}), got {open_popup:?}",
        visible_caret
    );

    // Edits and Esc preserve the locked textbox position.
    for (label, events) in [
        ("cropped narrow to fr", vec![egui::Event::Text("fr".into())]),
        ("cropped esc hides list", vec![key_press_event(Key::Escape)]),
        (
            "cropped backspace reopens",
            vec![key_press_event(Key::Backspace)],
        ),
    ] {
        let _ = step(&ctx, &mut app, &mut time, events);
        let _ = step(&ctx, &mut app, &mut time, vec![]);
        let current_box = app
            .canvas_input
            .command_input
            .as_ref()
            .unwrap()
            .popup_textbox_rect
            .unwrap();
        assert!(
            (current_box.min.x - open_box.min.x).abs() <= 0.5
                && (current_box.min.y - open_box.min.y).abs() <= 0.5,
            "{label}: cropped textbox shifted from {open_box:?} to {current_box:?}"
        );
    }
}

#[test]
fn physics_quantity_can_be_corrected_before_commit() {
    use egui::{Key, Modifiers};
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\qt");
    app.handle_command_key(Key::Enter, Modifiers::NONE);
    let input = app.canvas_input.command_input.as_ref().unwrap();
    assert_eq!(input.name, "qty{}{}");
    assert_eq!(input.cursor, 4);
    type_canvas(&mut app, "5");
    app.handle_command_key(Key::ArrowRight, Modifiers::CTRL);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().cursor, 7);
    app.handle_command_key(Key::Enter, Modifiers::NONE);
    assert!(app.document.editor.math().children.is_empty());
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "qty{5}{}"
    );
    let error = App::parse_desktop_latex(r"\qty{5}{}").unwrap_err();
    assert!(
        app.status_text().contains(&error),
        "{} vs {error}",
        app.status_text()
    );
    type_canvas(&mut app, r"\metre");
    app.handle_command_key(Key::Enter, Modifiers::NONE);
    if app.canvas_input.command_input.is_some() {
        app.handle_command_key(Key::Enter, Modifiers::NONE);
    }
    assert!(
        app.canvas_input.command_input.is_none(),
        "{}",
        app.status_text()
    );
    assert_eq!(app.source.latex, r"\qty{5}{\metre}");
    assert_eq!(
        app.document.editor.math().to_latex(),
        App::parse_desktop_latex(r"\qty{5}{\metre}")
            .unwrap()
            .to_latex()
    );
}

#[test]
fn physics_canvas_measurement_input() {
    use egui::{Key, Modifiers};
    for source in [
        r"\unit[per-mode=symbol]{\per\second}",
        r"\unit[per-mode=symbol]{\joule\per\mole\per\kelvin}",
        r"\ang{;30;15}",
        r"\ang{;;45}",
    ] {
        let mut app = crate::app::tests::helpers::app();
        type_canvas(&mut app, source);
        app.handle_command_key(Key::Enter, Modifiers::NONE);
        if app.canvas_input.command_input.is_some() {
            app.handle_command_key(Key::Enter, Modifiers::NONE);
        }
        assert_eq!(
            app.document.editor.math().children,
            App::parse_desktop_latex(source).unwrap().children,
            "{source}"
        );
    }
}

#[test]
fn physics_canvas_alias_completion_canonicalizes_only_after_commit() {
    use egui::{Key, Modifiers};
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\SI");
    app.handle_command_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "SI{}{}"
    );
    type_canvas(&mut app, "5");
    app.handle_command_key(Key::ArrowRight, Modifiers::CTRL);
    type_canvas(&mut app, r"\meter");
    app.handle_command_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        r"SI{5}{\meter}"
    );
    app.handle_command_key(Key::Enter, Modifiers::NONE);
    assert_eq!(app.source.latex, r"\qty{5}{\metre}");
}
