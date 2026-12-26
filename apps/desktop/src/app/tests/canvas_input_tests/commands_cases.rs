use super::*;

#[test]
fn typed_latex_commands_build_real_math_and_keep_source_in_sync() {
    let mut app = crate::app::tests::helpers::app();
    // Separate keystrokes exercise the buffered command input without early placeholder jumps.
    for ch in r"\lim_{x\rightarrow+\infty}".chars() {
        type_canvas(&mut app, &ch.to_string());
    }
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some(r"lim_{x\rightarrow+\infty}")
    );
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    let xml = app.editor.math().to_xml();
    assert!(xml.contains("lim"), "{xml}");
    assert!(xml.contains('→') && xml.contains('∞'), "{xml}");
    assert!(
        !xml.contains('\\'),
        "commands must not become literal characters: {xml}"
    );
    assert!(app.command_input.is_none());
    assert_eq!(app.latex, app.editor.math().to_latex());
    assert!(eqntide::render::render_interactive(&app.editor.math(), 12.0).is_ok());
}

#[test]
fn dfrac_completion_inserts_fraction_slots_and_accepts_typed_arguments() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\df");
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("dfrac{}{}")
    );
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 6);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.editor.math().children.is_empty());
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app
        .editor
        .math()
        .iter()
        .iter()
        .any(|node| node.tag == "mfrac"));
    type_canvas(&mut app, "{1}{2}");
    assert_eq!(app.editor.math().to_latex(), r"\dfrac{1}{2}");
    assert_eq!(app.latex, app.editor.math().to_latex());
}

#[test]
fn completion_navigation_cancel_and_unknown_commands_keep_existing_work() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, "x");
    let before = app.editor.math();
    type_canvas(&mut app, r"\l");
    app.handle_command_key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.command_input.as_ref().unwrap().selected, 1);
    app.handle_command_key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(app.command_input.as_ref().unwrap().selected, 0);
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.command_input.is_some());
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.command_input.is_none());
    type_canvas(&mut app, r"\alp");
    assert_eq!(app.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("alp"),
        "Tab must not accept a suggestion on the Equation canvas command popup"
    );
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert_eq!(app.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("alpha"),
        "Enter completes the command name in the buffer without committing"
    );
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert_eq!(app.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.editor.math().to_xml().contains('α'));
    let accepted = app.editor.math();
    type_canvas(&mut app, r"\nosuchcommand+1");
    assert_eq!(app.command_input.as_ref().unwrap().name, "nosuchcommand+1");
    app.finish_session(true);
    assert!(!app.busy);
    assert_eq!(app.editor.math(), accepted);
    app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(app.command_input.as_ref().unwrap().name, "nosuchcommand+");
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.command_input.is_none());
    assert!(
        app.pending.is_none(),
        "Esc must cancel completion without closing the app"
    );
    app.editor.undo();
    assert_eq!(
        app.editor.math(),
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
    assert!(enter_app.command_input.is_some());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut enter_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert_eq!(
        enter_app
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("alpha")
    );
    assert!(!enter_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    assert!(enter_app.editor.math().children.is_empty());
    send_events(&mut enter_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(enter_app.editor.math().to_xml().contains('α'));
    assert!(enter_app.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));
    assert_eq!(enter_app.latex, enter_app.editor.math().to_latex());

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
        tab_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("math")
    );
    assert!(tab_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut tab_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert_eq!(
        tab_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert_eq!(tab_app.command_input.as_ref().unwrap().cursor, 7);
    assert!(!tab_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut tab_app, &ctx, vec![egui::Event::Text("R".into())]);
    assert_eq!(
        tab_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb{R}")
    );
    send_events(&mut tab_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(tab_app.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));
    assert!(tab_app.editor.math().to_latex().contains(r"\mathbb{R}"));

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
    assert!(space_app.command_input.is_none());
    let xml = space_app.editor.math().to_xml();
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
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("math{")
    );
    assert!(mathbb_app.latex_groups.is_empty());
    assert!(mathbb_app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE));
    assert!(mathbb_app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
    assert_eq!(
        mathbb_app
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("math")
    );
    assert!(mathbb_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        mathbb_app
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert_eq!(mathbb_app.command_input.as_ref().unwrap().cursor, 7);
    type_canvas(&mut mathbb_app, "R");
    assert!(mathbb_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(mathbb_app.command_input.is_none());
    assert!(mathbb_app.editor.math().to_latex().contains(r"\mathbb{R}"));

    // \int_0^1 x dx stays buffered across '_', '^', and spaces until Enter commits once.
    let mut integral_app = crate::app::tests::helpers::app();
    for ch in r"\int_0^1 x dx".chars() {
        type_canvas(&mut integral_app, &ch.to_string());
    }
    assert_eq!(
        integral_app
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some("int_0^1 x dx")
    );
    assert!(integral_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(integral_app.command_input.is_none());
    let xml = integral_app.editor.math().to_xml();
    assert!(
        xml.contains('∫') && (xml.contains("msubsup") || xml.contains("munderover")),
        "{xml}"
    );
    integral_app.editor.undo();
    assert!(integral_app.editor.math().children.is_empty());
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
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("frac{10}{2}")
    );
    assert!(app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("frac{1}{2}")
    );

    assert!(app.handle_command_key(egui::Key::Home, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::Backspace, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("frac{1}{2}")
    );
    assert!(app.handle_command_key(egui::Key::Delete, egui::Modifiers::NONE));
    type_canvas(&mut app, "d");
    assert!(app.handle_command_key(egui::Key::ArrowRight, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::End, egui::Modifiers::NONE));
    type_canvas(&mut app, "+x");
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("drac{1}{2}+x")
    );
    assert!(app.handle_command_key(egui::Key::Home, egui::Modifiers::NONE));
    assert!(app.handle_command_key(egui::Key::Delete, egui::Modifiers::NONE));
    type_canvas(&mut app, "f");
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.command_input.is_none());
    assert_eq!(app.editor.math().to_latex(), r"\frac{1}{2}+x");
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
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("frac{10}{2}")
    );
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Backspace)]);
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("frac{1}{2}")
    );

    // Home, Delete, insert 'd', End, insert '+x', Home, Delete, insert 'f', Enter -> \frac{1}{2}+x.
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Home)]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Delete)]);
    send_events(&mut app, &ctx, vec![egui::Event::Text("d".into())]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::End)]);
    send_events(&mut app, &ctx, vec![egui::Event::Text("+x".into())]);
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("drac{1}{2}+x")
    );
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Home)]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Delete)]);
    send_events(&mut app, &ctx, vec![egui::Event::Text("f".into())]);
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(app.command_input.is_none());
    assert_eq!(app.editor.math().to_latex(), r"\frac{1}{2}+x");
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Bare command name ignores Space; Backspace on empty closes popup and restores canvas focus.
    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\text".into())]);
    send_events(
        &mut app,
        &ctx,
        vec![key_event(egui::Key::Space), egui::Event::Text(" ".into())],
    );
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("text")
    );
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Escape)]);
    assert!(app.command_input.is_some());
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Escape)]);
    assert!(app.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\".into())]);
    assert!(app.command_input.is_some());
    send_events(&mut app, &ctx, vec![key_event(egui::Key::Backspace)]);
    assert!(app.command_input.is_none());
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
    assert!(app.command_input.is_some());
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    send_events(&mut app, &ctx, vec![egui::Event::Text("a".into())]);
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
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
    assert!(app.command_input.is_none());
    assert!(app.editor.math().children.is_empty());

    // Clicking into LaTeX source while popup is open also dismisses the popup.
    send_events(&mut app, &ctx, vec![egui::Event::Text(r"\alp".into())]);
    assert!(app.command_input.is_some());
    let latex_rect = ctx.read_response(latex_id).unwrap().rect;
    send_events(&mut app, &ctx, click_events(latex_rect.center()));
    assert!(app.command_input.is_none());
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
            |ui| app.draw_command_popup(ui, Pos2::new(100.0, 100.0)),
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
        |ui| app.draw_command_popup(ui, Pos2::new(100.0, 100.0)),
    )
    .textures_delta
    .clear();
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("alpha")
    );
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.editor.math().children.is_empty());
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.command_input.is_none());
    assert!(app.editor.math().to_xml().contains('α'));
    assert_eq!(app.latex, app.editor.math().to_latex());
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
                |ui| app.draw_command_popup(ui, Pos2::new(100.0, 100.0)),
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
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.command_error.is_none());
    assert!(app.status.is_empty());

    // Second Enter on empty `mathbb{}` blocks commit and shows error in status bar.
    send_events(&mut app, &ctx, vec![key_event(Key::Enter)]);
    let out = send_events(&mut app, &ctx, Vec::new());
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb{}")
    );
    assert!(app.editor.math().children.is_empty());
    assert!(app.status.contains("Invalid LaTeX command"));
    assert!(app.status.contains(r"\mathbb{...}"));
    assert!(app.command_error.as_deref() == Some(app.status.as_str()));
    assert!(has_shape_text(&out, "LaTeX error: Invalid LaTeX command"));
    assert!(has_shape_text(&out, r"\mathbb{...}"));
    assert!(!popup_has_text(&mut app, "Invalid LaTeX command"));

    // Editing inside `{}` clears command_error, and valid R + Enter commits cleanly.
    send_events(&mut app, &ctx, vec![egui::Event::Text("R".into())]);
    assert!(app.command_error.is_none());
    assert!(!popup_has_text(&mut app, "Invalid LaTeX command"));
    send_events(&mut app, &ctx, vec![key_event(Key::Enter)]);
    assert!(app.command_input.is_none());
    assert!(app.editor.math().to_latex().contains(r"\mathbb{R}"));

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
        let before = case_app.editor.math();
        if case_app
            .command_input
            .as_ref()
            .is_some_and(|input| input.suggestions_open)
        {
            case_app.handle_command_key(Key::Escape, egui::Modifiers::NONE);
        }
        case_app.handle_command_key(Key::Enter, egui::Modifiers::NONE);
        assert_eq!(case_app.editor.math(), before, "should not commit `{bare}`");
        assert!(
            case_app.command_input.is_some(),
            "popup should stay open for `{bare}`"
        );
        assert!(
            case_app.status.contains("Invalid LaTeX command"),
            "unexpected status for `{bare}`: {}",
            case_app.status
        );
    }

    // \text{ } remains valid and commits a space-only mtext node.
    let mut space_text = crate::app::tests::helpers::app();
    type_canvas(&mut space_text, r"\text{ }");
    assert!(space_text.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(space_text.command_input.is_none());
    assert_eq!(space_text.editor.math().find_all("mtext")[0].text, " ");

    // Structural templates still support bare-Enter placeholder boxes on second Enter.
    for structural in [r"\frac", r"\sqrt", r"\boxed", r"\overset", r"\pmatrix"] {
        let mut structural_app = crate::app::tests::helpers::app();
        type_canvas(&mut structural_app, structural);
        assert!(structural_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
        assert!(structural_app.command_input.is_some());
        assert!(structural_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
        assert!(
            structural_app.command_input.is_none(),
            "structural `{structural}` should commit"
        );
        assert!(
            !structural_app.editor.math().children.is_empty(),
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
        assert!(canvas_app.editor.math().children.is_empty(), "{invalid}");
        assert_eq!(
            canvas_app
                .command_input
                .as_ref()
                .map(|cmd| cmd.name.as_str()),
            Some(&invalid[1..])
        );
        assert!(
            canvas_app.status.contains("Invalid LaTeX command"),
            "{invalid}: {}",
            canvas_app.status
        );
        assert!(
            canvas_app.status.contains("^2"),
            "{invalid}: {}",
            canvas_app.status
        );
        assert_eq!(
            canvas_app.command_error.as_deref(),
            Some(canvas_app.status.as_str())
        );

        // Verify Equation Canvas renders the exact same status bar error prefix and color as LaTeX source.
        let mut src_app = crate::app::tests::helpers::app();
        src_app.latex = invalid.into();
        src_app.mark_source_changed(Instant::now() - Duration::from_secs(1));
        src_app.request_latex_parse(&egui::Context::default());
        let parsed_res = src_app.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        src_app.tx.send(parsed_res).unwrap();
        src_app.process_events(&egui::Context::default());
        assert_eq!(canvas_app.command_error, src_app.latex_error, "{invalid}");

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
        assert!(valid_app.command_input.is_none(), "{valid}");
        let math = valid_app.editor.math();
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
        assert!(app.command_input.is_none(), "{typed}");
        assert_eq!(app.latex, expected_latex, "typed `{typed}`");
        assert!(
            commands::validate_desktop_latex(&app.latex).is_ok(),
            "invalid serialized latex for `{typed}`: {}",
            app.latex
        );
        assert!(
            eqntide::latex::parse_latex_to_mathml(&app.latex).is_ok(),
            "re-parse failed for `{typed}`: {}",
            app.latex
        );
    }
}

#[test]
fn command_template_wraps_selection_without_reparsing_existing_math() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi mathvariant=\"bold\">x</mi></math>", None, None);
    let before = app.editor.math();
    app.editor.select_all();
    type_canvas(&mut app, r"\frac");
    app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE);
    app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE);
    let xml = app.editor.math().to_xml();
    assert!(
        xml.contains("mfrac") && xml.contains("mathvariant=\"bold\""),
        "{xml}"
    );
    app.editor.undo();
    assert_eq!(app.editor.math(), before);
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
    let before_promote = app.editor.math();
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    let promoted = app.editor.math();
    let table = promoted
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .unwrap();
    assert_eq!(table.children.len(), 2);
    assert_eq!(table.attr("columnalign"), Some("left"));
    assert_eq!(app.latex, promoted.to_latex());

    // 2. Pressing Enter inside row 2 inserts row 3 right below and moves the caret there.
    app.handle_canvas_text("y=3");
    app.mark_canvas_changed();
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    let grown = app.editor.math();
    let table = grown
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .unwrap();
    assert_eq!(table.children.len(), 3);
    assert_eq!(app.latex, grown.to_latex());

    // Undo steps back cleanly.
    app.editor.undo();
    assert_eq!(
        app.editor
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
    app.editor.undo();
    app.editor.undo();
    app.editor.undo();
    app.editor.undo();
    assert_eq!(app.editor.math(), before_promote);

    // 3. Active `\` command buffer commits on Enter (after accepting suggestion) without adding a table row.
    let mut cmd_app = crate::app::tests::helpers::app();
    cmd_app.insert_template(r"\left\{ \begin{array}{l} #? \\ #? \end{array} \right.");
    cmd_app.handle_canvas_text(r"\alpha");
    assert!(cmd_app.command_input.is_some());
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        cmd_app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert!(cmd_app.command_input.is_some());
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        cmd_app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert!(cmd_app.command_input.is_none());
    let math_b = cmd_app.editor.math();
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
    let before_root = root_app.editor.math();
    ctx.run_ui(enter_input(egui::Modifiers::NONE), |ui| {
        root_app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(root_app.editor.math(), before_root);
}

#[test]
fn command_error_clears_when_backspacing_or_canceling_out_of_popup() {
    use egui::Key;

    // 1) Focused command popup TextEdit flow: \text + Enter -> error, then Backspace to empty -> clean.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.bridge_ready = true;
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
    assert!(app.command_input.is_some());
    assert!(app.command_error.is_some());
    assert!(app.status.contains("Invalid LaTeX command"));

    // First Backspace inside popup clears both command_error and status immediately.
    send(&mut app, vec![key_ev(Key::Backspace)]);
    assert!(app.command_input.is_some());
    assert!(app.command_error.is_none());
    assert!(app.status.is_empty(), "status leaked: {:?}", app.status);

    // Remaining Backspaces close the popup and keep status empty.
    for _ in 0..6 {
        send(&mut app, vec![key_ev(Key::Backspace)]);
    }
    assert!(app.command_input.is_none());
    assert!(app.command_error.is_none());
    assert!(
        app.status.is_empty(),
        "status leaked after close: {:?}",
        app.status
    );

    // 2) Pressing Escape right after an invalid command error also clears status.
    send(&mut app, vec![egui::Event::Text(r"\text{}".into())]);
    send(&mut app, Vec::new());
    send(&mut app, vec![key_ev(Key::Enter)]);
    assert!(app.status.contains("Invalid LaTeX command"));
    send(&mut app, vec![key_ev(Key::Escape)]);
    assert!(app.command_input.is_none());
    assert!(app.command_error.is_none());
    assert!(
        app.status.is_empty(),
        "status leaked after Esc: {:?}",
        app.status
    );

    // 3) Direct handle_command_key Backspace flow also clears status.
    let mut direct_app = crate::app::tests::helpers::app();
    type_canvas(&mut direct_app, r"\text{}");
    canvas_key(&mut direct_app, Key::Enter);
    assert!(direct_app.status.contains("Invalid LaTeX command"));
    for _ in 0..7 {
        canvas_key(&mut direct_app, Key::Backspace);
    }
    assert!(direct_app.command_input.is_none());
    assert!(direct_app.command_error.is_none());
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
    let seed = app.background_accent.expect("cyan accent seed");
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
        app.background_mode = mode;
        app.background_accent_enabled = use_adaptive;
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
    let seed = app.background_accent.expect("cyan accent seed");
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
        app.background_mode = mode;
        app.background_accent_enabled = use_adaptive;
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let dark_mode = theme == egui::Theme::Dark;
            ctx.set_theme(theme);
            let expected = ThemeTokens::for_mode_with_background_and_accent(
                dark_mode,
                mode == crate::settings::BackgroundMode::Image,
                app.background_opacity,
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
    let command_list =
        commands::suggestions(&app.command_input.as_ref().expect("open command input").name);
    assert_eq!(command_list[0].name, r"left( \right)");
    assert!(command_list.iter().any(|cmd| cmd.name == r"left[ \right]"));
    assert!(command_list
        .iter()
        .any(|cmd| cmd.name == r"left\{ \right\}"));

    // First Enter inserts `left(  \right)` with caret inside; second Enter commits empty fence slot.
    assert!(app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some(r"left(  \right)")
    );
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 6);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(app.command_input.is_none());
    type_canvas(&mut app, "x");
    assert_eq!(app.latex, r"\left( x \right)");

    // ArrowDown on `\left` picks `\left[ \right]` and places caret inside the bracket slot.
    let mut bracket_app = crate::app::tests::helpers::app();
    type_canvas(&mut bracket_app, r"\left");
    assert!(bracket_app.handle_command_key(Key::ArrowDown, egui::Modifiers::NONE));
    assert!(bracket_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        bracket_app
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"left[  \right]")
    );
    assert!(bracket_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    type_canvas(&mut bracket_app, "z");
    assert_eq!(bracket_app.latex, r"\left[ z \right]");

    // Typing `\left(` still keeps fence suggestions and places caret inside the new fence slot.
    let mut paren_app = crate::app::tests::helpers::app();
    type_canvas(&mut paren_app, r"\left(");
    assert!(paren_app
        .command_input
        .as_ref()
        .is_some_and(|input| input.active_token().is_some()));
    assert!(paren_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(paren_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    type_canvas(&mut paren_app, "y");
    assert_eq!(paren_app.latex, r"\left( y \right)");

    // Typing a full custom `\left(x+1\right)` expression parses as raw LaTeX rather than empty template.
    let mut custom_app = crate::app::tests::helpers::app();
    type_canvas(&mut custom_app, r"\left(x+1\right)");
    assert!(custom_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(custom_app.command_input.is_none());
    assert_eq!(custom_app.latex, r"\left( x+1 \right)");

    // Rendering the scrollable `\left` suggestion popup works cleanly.
    let ctx = egui::Context::default();
    let mut ui_app = crate::app::tests::helpers::app();
    type_canvas(&mut ui_app, r"\left");
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 500.0))),
            ..Default::default()
        },
        |ui| ui_app.draw_command_popup(ui, Pos2::new(40.0, 40.0)),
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
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("left")
    );
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some(r"left(  \right)")
    );
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    // Close popup, reopen `\left`, wheel down, hide with Esc, reopen with Ctrl+Space,
    // and verify it scrolls back to the focused row.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.command_input.is_none());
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
    assert!(app.command_input.is_some());
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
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
    assert!(app.command_input.is_some());
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.command_input.is_none());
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
        assert!(candidates.len() > 8);
        let position = find_text_center(&output, |text| text.contains(candidates[1].label));
        let scrolled = wheel_suggestion_list(&context, &mut app, &mut time, position, -10000.0);
        assert!(suggestion_visible_y(&scrolled, candidates.last().unwrap().label).is_some());
        assert_eq!(app.command_input.as_ref().unwrap().selected, 0);
        assert!(app.editor.math().children.is_empty());
    }
}

#[test]
fn control_symbol_completion_completes_on_enter_then_commits_the_existing_spacing_meaning() {
    for name in [",", ":", ";", "!", "thinspace", "negthinspace"] {
        let mut app = crate::app::tests::helpers::app();
        type_canvas(&mut app, &format!("\\{name}"));
        assert!(app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
        assert!(app.command_input.as_ref().unwrap().suggestions_open);
        assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
        assert_eq!(app.command_input.as_ref().unwrap().name, name);
        assert!(!app.command_input.as_ref().unwrap().suggestions_open);
        assert!(app.editor.math().children.is_empty());
        assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
        assert_eq!(
            app.editor.math().children,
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
    let input = lim_app.command_input.as_ref().unwrap();
    assert!(input.suggestions_open);
    let token = input.active_token().unwrap();
    assert_eq!(token.prefix, "to");
    assert!(!token.is_leading);

    // First Enter completes `\to` -> `\rightarrow` and closes suggestions without committing.
    assert!(lim_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    let input = lim_app.command_input.as_ref().unwrap();
    assert_eq!(input.name, r"lim_{x \rightarrow");
    assert!(!input.suggestions_open);
    assert!(lim_app.editor.math().children.is_empty());

    // Finish the expression and commit with Enter.
    for ch in " 0}".chars() {
        type_canvas(&mut lim_app, &ch.to_string());
    }
    assert!(lim_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(lim_app.command_input.is_none());
    let xml = lim_app.editor.math().to_xml();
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
        frac_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some(r"frac{\alpha")
    );
    assert!(!frac_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(frac_app.editor.math().children.is_empty());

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
    assert!(frac_app.command_input.is_none());
    assert_eq!(frac_app.latex, r"\frac{\alpha}{\beta}");

    // 3. Contextual commands (`limits`, `nolimits`, `right`, `middle`) are excluded on leading
    // canvas tokens and offered on nested canvas tokens.
    let mut leading_app = crate::app::tests::helpers::app();
    type_canvas(&mut leading_app, r"\nol");
    let leading_tok = leading_app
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
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"sum_{i=1} \nol")
    );
    assert!(nested_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(nested_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert_eq!(
        nested_app
            .command_input
            .as_ref()
            .map(|cmd| cmd.name.as_str()),
        Some(r"sum_{i=1} \nolimits")
    );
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
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.handle_command_key(Key::Escape, egui::Modifiers::NONE));
    assert!(app.command_input.is_some());
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    // Caret moves keep suggestions closed.
    for nav_key in [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End] {
        assert!(app.handle_command_key(nav_key, egui::Modifiers::NONE));
        assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    }

    // Ctrl+Space on `\int` reopens without inserting space.
    assert!(app.handle_command_key(Key::Space, ctrl_modifiers));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("int")
    );
    assert!(app.command_input.as_ref().unwrap().suggestions_open);

    // Moving cursor off a valid token closes an open suggestion list.
    for ch in "{1}".chars() {
        type_canvas(&mut app, &ch.to_string());
    }
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.handle_command_key(Key::Home, egui::Modifiers::NONE));
    assert!(app.handle_command_key(Key::Space, ctrl_modifiers));
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert!(app.handle_command_key(Key::End, egui::Modifiers::NONE));
    assert!(
        !app.command_input.as_ref().unwrap().suggestions_open,
        "moving cursor off token must close suggestions"
    );

    // Ctrl+Space off token (`int{1}|`) keeps suggestions closed and does not dismiss popup.
    assert!(app.handle_command_key(Key::Space, ctrl_modifiers));
    assert!(app.command_input.is_some());
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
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
    assert!(ui_app.command_input.is_some());
    assert!(!ui_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&hidden_out, r"\int   Integral").is_none());
    assert!(suggestion_visible_y(&hidden_out, "Enter insert · Esc cancel").is_some());

    // Clicking inside the command textbox keeps suggestions closed.
    let input_pos = find_text_center(&hidden_out, |text| text == "int");
    let after_click = step_popup_frame(&ctx, &mut ui_app, &mut time, click_events(input_pos));
    assert!(!ui_app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&after_click, r"\int   Integral").is_none());

    // Ctrl+Space reopens suggestions on `\int` without inserting a space.
    let _ = step_popup_frame(&ctx, &mut ui_app, &mut time, vec![ctrl_space]);
    let reopened_out = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(ui_app.command_input.as_ref().unwrap().suggestions_open);
    assert_eq!(
        ui_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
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
    assert!(ui_app.command_input.is_none());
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
        ui_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("al")
    );
    assert!(!ui_app.command_input.as_ref().unwrap().suggestions_open);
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
        assert!(!app.command_input.as_ref().unwrap().suggestions_open);
        assert!(
            app.handle_command_key(Key::Enter, egui::Modifiers::NONE),
            "expected structural template `{typed}` to commit"
        );
        assert!(app.command_input.is_none(), "{typed}");
        assert!(app.status.is_empty(), "{typed}: {}", app.status);
        assert_eq!(app.latex, expected_latex, "{typed}");
    }

    // Empty `\frac{}{}` snippet wraps an active selection cleanly.
    let mut wrap_app = crate::app::tests::helpers::app();
    wrap_app.load_math("<math><mi>x</mi></math>", None, None);
    wrap_app.editor.select_all();
    type_canvas(&mut wrap_app, r"\frac{}{}");
    assert!(wrap_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(wrap_app.command_input.is_none());
    assert_eq!(wrap_app.latex, r"\frac{x}{}");
}

#[test]
fn canvas_command_popup_tab_and_shift_tab_cycle_empty_placeholders_without_accepting_suggestions() {
    use egui::Key;

    let cmd_id = egui::Id::unique("canvas-command-input");
    let tab_event = |modifiers: egui::Modifiers| egui::Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };

    // 1. Unit key handler: Tab / Shift+Tab cycle across `sqrt[|]{} + \frac{1}{}` with wraparound.
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\sqrt[]{} + \frac{1}{}");
    let input = app.command_input.as_mut().unwrap();
    input.cursor = 5; // `sqrt[|]{} + \frac{1}{}`
    input.sync_cursor = true;

    assert!(app.handle_command_key(Key::Tab, egui::Modifiers::NONE));
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 7); // `sqrt[]{|}`
    assert!(app.handle_command_key(Key::Tab, egui::Modifiers::NONE));
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 20); // `\frac{1}{|}`
    assert!(app.handle_command_key(Key::Tab, egui::Modifiers::NONE));
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 5); // wraps back to `sqrt[|]{}`
    assert!(app.handle_command_key(Key::Tab, egui::Modifiers::SHIFT));
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 20); // Shift+Tab wraps to `\frac{1}{|}`

    // Unit key handler: escaped delimiters and `\text{ }` are skipped without inserting `\t`.
    let mut no_slots_app = crate::app::tests::helpers::app();
    type_canvas(&mut no_slots_app, r"\{\} + \[\] + \text{ } + \frac{1}{2}");
    no_slots_app.command_input.as_mut().unwrap().cursor = 4;
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        assert!(no_slots_app.handle_command_key(Key::Tab, modifiers));
        let cmd = no_slots_app.command_input.as_ref().unwrap();
        assert_eq!(cmd.cursor, 4);
        assert!(!cmd.name.contains('\t'));
    }

    // 2. Full UI popup flow: Tab jumps forward/backward across empty slots, strips `\t`,
    // keeps focus in `cmd_id`, and never accepts suggestions.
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
    ui_app.command_input.as_mut().unwrap().cursor = 5;
    ui_app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);

    let text_cursor = |context: &egui::Context| -> usize {
        egui::TextEdit::load_state(context, cmd_id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| usize::from(range.primary.index))
            .expect("canvas-command-input cursor range")
    };

    // Tab -> `sqrt[]{|}` (index 7)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![
            tab_event(egui::Modifiers::NONE),
            egui::Event::Text("\t".into()),
        ],
    );
    assert_eq!(ui_app.command_input.as_ref().unwrap().cursor, 7);
    assert_eq!(text_cursor(&ctx), 7);
    assert!(!ui_app.command_input.as_ref().unwrap().name.contains('\t'));
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));

    // Tab -> `\frac{1}{|}` (index 20)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![tab_event(egui::Modifiers::NONE)],
    );
    assert_eq!(ui_app.command_input.as_ref().unwrap().cursor, 20);
    assert_eq!(text_cursor(&ctx), 20);

    // Tab -> wraps back to `sqrt[|]{}` (index 5)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![tab_event(egui::Modifiers::NONE)],
    );
    assert_eq!(ui_app.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);

    // Shift+Tab -> wraps back to `\frac{1}{|}` (index 20)
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![tab_event(egui::Modifiers::SHIFT)],
    );
    assert_eq!(ui_app.command_input.as_ref().unwrap().cursor, 20);
    assert_eq!(text_cursor(&ctx), 20);
    assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));

    // When suggestions are open on a prefix with no empty slots, Tab does not accept or lose focus.
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(ui_app.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut ui_app,
        &mut time,
        vec![egui::Event::Text(r"\alp".into())],
    );
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    assert!(ui_app.command_input.as_ref().unwrap().suggestions_open);
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        let _ = step_popup_frame(
            &ctx,
            &mut ui_app,
            &mut time,
            vec![tab_event(modifiers), egui::Event::Text("\t".into())],
        );
        let cmd = ui_app.command_input.as_ref().unwrap();
        assert_eq!(cmd.name, "alp");
        assert_eq!(cmd.cursor, 3);
        assert!(cmd.suggestions_open);
        assert!(ctx.memory(|mem| mem.has_focus(cmd_id)));
    }

    // Escaped delimiters and `\text{ }` in UI popup stay put without `\t` or focus loss.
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
    ui_app.command_input.as_mut().unwrap().cursor = 4;
    ui_app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut ui_app, &mut time, 2);
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        let _ = step_popup_frame(
            &ctx,
            &mut ui_app,
            &mut time,
            vec![tab_event(modifiers), egui::Event::Text("\t".into())],
        );
        let cmd = ui_app.command_input.as_ref().unwrap();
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
    app.command_input.as_mut().unwrap().cursor = 2;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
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
    assert_eq!(app.command_input.as_ref().unwrap().name, "top");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 3);
    assert_eq!(text_cursor(&ctx), 3);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    // 2. `\in|t` -> Ctrl+Space -> select `\infty` -> Enter => `infty|` (no trailing `t`).
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.command_input.is_none());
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
    app.command_input.as_mut().unwrap().cursor = 2;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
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
    assert_eq!(app.command_input.as_ref().unwrap().name, "infty");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    // 3. `\|frac{1}{2}` -> Ctrl+Space -> select `\dfrac` -> Enter => `dfrac|{1}{2}` (preserves `{1}{2}`).
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Escape)],
    );
    assert!(app.command_input.is_none());
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\frac{1}{2}".into())],
    );
    app.command_input.as_mut().unwrap().cursor = 0;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let dfrac_tok = app.command_input.as_ref().unwrap().active_token().unwrap();
    app.command_input.as_mut().unwrap().selected =
        commands::suggestions_for_token(&dfrac_tok, !dfrac_tok.is_leading)
            .iter()
            .position(|cmd| cmd.name == "dfrac")
            .expect("expected dfrac suggestion");
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "dfrac{1}{2}");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    // 4. `\fra|c{1}{2}` -> Ctrl+Space -> accept `\frac` => `frac|{1}{2}` (no duplicate `{}{}`).
    app.command_input
        .as_mut()
        .unwrap()
        .set_name_end("frac{1}{2}");
    app.command_input.as_mut().unwrap().cursor = 3;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space]);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "frac{1}{2}");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 4);
    assert_eq!(text_cursor(&ctx), 4);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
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
    app.command_input.as_mut().unwrap().cursor = 5;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let open_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(suggestion_visible_y(&open_out, r"\int_{}   ").is_some());
    assert!(suggestion_visible_y(&open_out, r"\int_{}^{}   ").is_some());
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "int_{}");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 5);
    assert_eq!(text_cursor(&ctx), 5);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    // 2. `\in|t_{1}^{2}` -> Ctrl+Space hides bound templates and keeps `\int` / `\iint`.
    app.command_input
        .as_mut()
        .unwrap()
        .set_name_end("int_{1}^{2}");
    app.command_input.as_mut().unwrap().cursor = 2;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    app.command_input.as_mut().unwrap().suggestions_open = false;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space.clone()]);
    let script_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&script_out, r"\int   Integral").is_some());
    assert!(suggestion_visible_y(&script_out, r"\int_{}   ").is_none());
    assert!(suggestion_visible_y(&script_out, r"\int_{}^{}   ").is_none());
    assert!(suggestion_visible_y(&script_out, r"\int\nolimits_{}^{}   ").is_none());
    let token = app.command_input.as_ref().unwrap().active_token().unwrap();
    let int_index = commands::suggestions_for_token(&token, !token.is_leading)
        .iter()
        .position(|cmd| cmd.name == "int")
        .expect("expected plain int suggestion");
    app.command_input.as_mut().unwrap().selected = int_index;
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "int_{1}^{2}");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 3);
    assert_eq!(text_cursor(&ctx), 3);

    // 3. `\sq|rt[3]{x}` -> Ctrl+Space hides `sqrt[]{}`, keeps `sqrt`, yields `sqrt|[3]{x}`.
    app.command_input
        .as_mut()
        .unwrap()
        .set_name_end("sqrt[3]{x}");
    app.command_input.as_mut().unwrap().cursor = 2;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    app.command_input.as_mut().unwrap().suggestions_open = false;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space]);
    let delim_out = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&delim_out, r"\sqrt   Square root").is_some());
    assert!(suggestion_visible_y(&delim_out, r"\sqrt[]{}   ").is_none());
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "sqrt[3]{x}");
    assert_eq!(app.command_input.as_ref().unwrap().cursor, 4);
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
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "int");
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);

    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![space_press.clone(), egui::Event::Text(" ".into())],
    );
    assert_eq!(app.command_input.as_ref().unwrap().name, "int ");
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text("x dx".into())],
    );
    assert_eq!(app.command_input.as_ref().unwrap().name, "int x dx");
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert!(app.command_input.is_none());
    assert!(app.editor.math().to_xml().contains('∫'));
    assert!(app.editor.math().to_latex().contains(r"\int"));

    // 2. Mid-word Ctrl+Space keeps suggestions open across Backspace and re-typing.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\frac{1}{2}".into())],
    );
    app.command_input.as_mut().unwrap().cursor = 3;
    app.command_input.as_mut().unwrap().sync_cursor = true;
    app.command_input.as_mut().unwrap().suggestions_open = false;
    let _ = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![ctrl_space]);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![key_press_event(Key::Backspace)],
    );
    assert_eq!(app.command_input.as_ref().unwrap().name, "frc{1}{2}");
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text("a".into())],
    );
    assert_eq!(app.command_input.as_ref().unwrap().name, "frac{1}{2}");
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Enter)]);
    assert_eq!(app.command_input.as_ref().unwrap().name, "frac{1}{2}");
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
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
            .command_input
            .as_ref()
            .is_some_and(|input| input.suggestions_open)
        {
            app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
        }
        assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
        assert!(app.command_input.is_none(), "{edited}");
        assert!(app.status.is_empty(), "{edited}: {}", app.status);
        assert_eq!(app.latex, expected_latex, "{edited}");
        type_canvas(&mut app, "x");
        assert_eq!(app.latex, expected_after_x, "{edited}");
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
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("frac{}{}")
    );

    // Typing `\` inside `\frac{\|}{}` jumps from 0/1 suggestions to 550; Frame 0 must claim full ~220px immediately.
    let frame0 = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\".into())],
    );
    let height0 = scroll_clip_height(&frame0).expect("expected suggestion rows on Frame 0");
    assert!(
        (height0 - 220.0).abs() < 2.0,
        "expected ~220px scroll viewport on Frame 0, got {height0}"
    );
    let frame1 = step_popup_frame(&ctx, &mut app, &mut time, vec![]);
    let height1 = scroll_clip_height(&frame1).expect("expected suggestion rows on Frame 1");
    assert!(
        (height1 - height0).abs() < 1.0,
        "popup height must not ratchet across frames ({height0} -> {height1})"
    );

    // Wraparound ArrowUp (0 -> last) scrolls the last virtualized row into view and persists on idle frames.
    let token = app.command_input.as_ref().unwrap().active_token().unwrap();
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
        app.command_input.as_ref().unwrap().selected,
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
    assert_eq!(app.command_input.as_ref().unwrap().selected, 0);
    let after_wrap_down = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(suggestion_visible_y(&after_wrap_down, &first_prefix).is_some());
    assert!(suggestion_visible_y(&after_wrap_down, &last_prefix).is_none());
}

#[test]
fn canvas_popup_invalidates_cached_token_on_tab_jump_and_cursor_exit() {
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
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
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
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&open_out, r"\alpha   ").is_some());

    // Tab jumps to the second empty `{}` slot, invalidates cached token, and closes suggestions.
    let after_tab = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Tab)]);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&after_tab, r"\alpha   ").is_none());

    // Type `\al` in the second slot, then move `End` past `}` to exit the token.
    let _ = step_popup_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![egui::Event::Text(r"\al".into())],
    );
    let second_open = settle_popup_frames(&ctx, &mut app, &mut time, 2);
    assert!(app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&second_open, r"\alpha   ").is_some());

    let after_exit = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::End)]);
    assert!(!app.command_input.as_ref().unwrap().suggestions_open);
    assert!(suggestion_visible_y(&after_exit, r"\alpha   ").is_none());
}
