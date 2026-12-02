use super::super::*;
use super::helpers::*;
use crate::theme;
use eframe::egui::{Color32, Stroke};
use eqntide::MathNode;
use eqntide_editor::Move;
use std::time::Duration;

#[test]
fn canvas_inserts_text_only_when_enter_confirms_a_complete_argument() {
    use egui::Key;
    let mut app = super::helpers::app();
    type_canvas(&mut app, "x + 1");
    let before = app.editor.math();

    type_canvas(&mut app, r"\text ");
    canvas_key(&mut app, Key::Enter);
    assert!(app.status.contains("Invalid LaTeX command"));
    assert_eq!(app.editor.math(), before);

    type_canvas(&mut app, "{5 cm ");
    assert_eq!(app.editor.math(), before);
    type_canvas(&mut app, "} ");
    assert_eq!(app.editor.math(), before);
    assert!(app.command_input.is_some());
    canvas_key(&mut app, Key::Enter);
    assert!(app.command_input.is_none());
    assert!(!app.is_caret_in_text());
    assert_eq!(app.editor.math().find_all("mtext")[0].text, "5 cm ");

    let before = app.editor.math();
    type_canvas(&mut app, r"\text+");
    canvas_key(&mut app, Key::Enter);
    assert!(app.status.contains("Invalid LaTeX command"));
    assert_eq!(app.editor.math(), before);
}

#[test]
fn canvas_arrows_and_space_distinguish_text_and_math_at_both_edges() {
    use egui::Key;
    let mut app = super::helpers::app();
    type_canvas(&mut app, r"\text{cm}");
    canvas_key(&mut app, Key::Enter);
    type_canvas(&mut app, "x");
    canvas_key(&mut app, Key::ArrowLeft);
    assert!(!app.is_caret_in_text());
    type_canvas(&mut app, " ");
    assert_eq!(app.editor.math().to_latex(), r"\text{cm}x");
    canvas_key(&mut app, Key::ArrowLeft);
    assert!(app.is_caret_in_text());
    assert_eq!(app.editor.caret().offset, 2);
    canvas_key(&mut app, Key::ArrowLeft);
    assert_eq!(app.editor.caret().offset, 1);
    canvas_key(&mut app, Key::ArrowRight);
    assert!(app.is_caret_in_text());
    assert_eq!(app.editor.caret().offset, 2);
    canvas_key(&mut app, Key::ArrowRight);
    assert!(!app.is_caret_in_text());
    canvas_key(&mut app, Key::ArrowLeft);
    type_canvas(&mut app, " ");
    assert_eq!(app.editor.math().to_latex(), r"\text{cm }x");

    canvas_key(&mut app, Key::Home);
    assert!(!app.is_caret_in_text());
    canvas_key(&mut app, Key::ArrowRight);
    assert!(app.is_caret_in_text());
    assert_eq!(app.editor.caret().offset, 0);
    canvas_key(&mut app, Key::ArrowLeft);
    assert!(!app.is_caret_in_text());
    type_canvas(&mut app, " ");
    assert_eq!(app.editor.math().find_all("mtext")[0].text, "cm ");
    canvas_key(&mut app, Key::ArrowRight);
    type_canvas(&mut app, r" \/_^");
    assert!(app.command_input.is_none());
    assert_eq!(app.editor.math().find_all("mtext")[0].text, r" \/_^cm ");
}

#[test]
fn enter_leaves_canvas_text_and_resumes_math_input() {
    use egui::Key;
    let mut app = super::helpers::app();
    type_canvas(&mut app, r"\text{ngày mà em đến}");
    canvas_key(&mut app, Key::Enter);
    canvas_key(&mut app, Key::ArrowLeft);
    assert!(app.is_caret_in_text());
    let before = app.editor.math();

    canvas_key(&mut app, Key::Enter);
    assert_eq!(app.editor.math(), before);
    assert!(!app.is_caret_in_text());
    type_canvas(&mut app, "x+1");
    assert_eq!(app.editor.math().to_latex(), r"\text{ngày mà em đến}x+1");
}

#[test]
fn canvas_arrows_keep_decomposed_vietnamese_letters_together() {
    use egui::Key;
    let mut app = super::helpers::app();
    type_canvas(&mut app, "\\text{e\u{0302}\u{0301}x}");
    canvas_key(&mut app, Key::Enter);
    canvas_key(&mut app, Key::ArrowLeft);
    assert_eq!(app.editor.caret().offset, 4);
    canvas_key(&mut app, Key::ArrowLeft);
    assert_eq!(app.editor.caret().offset, 3);
    canvas_key(&mut app, Key::ArrowLeft);
    assert_eq!(app.editor.caret().offset, 0);
    assert!(app.is_caret_in_text());
}

#[test]
fn canvas_caret_switches_to_the_active_text_color_without_moving() {
    let mut app = super::helpers::app();
    type_canvas(&mut app, r"\text{ngày đến}");
    canvas_key(&mut app, egui::Key::Enter);
    type_canvas(&mut app, "=x");
    let text = app.editor.root().children[0].id;
    let math_caret = Caret {
        node: app.editor.root().id,
        offset: 1,
    };
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        let ctx = egui::Context::default();
        ctx.set_theme(theme);
        let pal = app.active_canvas_palette(dark);
        let mut ends = Vec::new();
        for (caret, ink) in [
            (math_caret, pal.caret),
            (
                Caret {
                    node: text,
                    offset: 8,
                },
                pal.text_caret,
            ),
        ] {
            app.editor.set_caret(caret, false);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.memory_mut(|mem| mem.request_focus(App::editor_focus_id(StartupFocus::Canvas)));
                app.draw_canvas(ui);
            });
            output.textures_delta.clear();
            let caret_x = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == ink && points[0].x == points[1].x =>
                {
                    Some(points[0].x)
                }
                _ => None,
            });
            ends.push(caret_x.expect("a visible caret with the active palette color"));
        }
        assert_eq!(ends[0], ends[1]);
    }
}

#[test]
fn canvas_exit_from_text_in_fraction_stays_in_the_same_slot() {
    let mut app = super::helpers::app();
    assert!(app.load_math(
        "<math><mfrac><mtext>cm</mtext><mn>2</mn></mfrac></math>",
        None,
        None
    ));
    let id = app.editor.root().children[0].children[0].children[0].id;
    app.editor.set_caret(
        Caret {
            node: id,
            offset: 2,
        },
        false,
    );
    canvas_key(&mut app, egui::Key::ArrowRight);
    assert!(!app.is_caret_in_text());
    type_canvas(&mut app, "x");
    assert_eq!(app.editor.math().to_latex(), r"\frac{\text{cm}x}{2}");
}

#[test]
fn typed_latex_commands_build_real_math_and_keep_source_in_sync() {
    let mut app = super::helpers::app();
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
fn typed_fraction_groups_fill_slots_and_exit_back_to_the_outer_equation() {
    let mut app = super::helpers::app();
    type_canvas(&mut app, r"\frac{1}{\sqrt{2}}");
    assert!(app.command_input.is_some());
    assert!(app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    type_canvas(&mut app, "+x");
    assert_eq!(app.editor.math().to_latex(), r"\frac{1}{\sqrt{2}}+x");
    assert!(app.command_input.is_none());
    assert!(app.latex_groups.is_empty());
    type_canvas(&mut app, "{y}");
    assert!(
        app.editor.math().to_xml().contains('{'),
        "literal braces still work outside LaTeX groups"
    );
}

#[test]
fn dfrac_completion_inserts_fraction_slots_and_accepts_typed_arguments() {
    let mut app = super::helpers::app();
    type_canvas(&mut app, r"\df");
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
    let mut app = super::helpers::app();
    type_canvas(&mut app, "x");
    let before = app.editor.math();
    type_canvas(&mut app, r"\l");
    app.handle_command_key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.command_input.as_ref().unwrap().selected, 1);
    app.handle_command_key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(app.command_input.as_ref().unwrap().selected, 0);
    app.handle_command_key(egui::Key::Escape, egui::Modifiers::NONE);
    type_canvas(&mut app, r"\alp");
    assert_eq!(app.editor.math(), before);
    assert!(app.handle_command_key(egui::Key::Tab, egui::Modifiers::NONE));
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("alpha"),
        "Tab only completes the command name in the buffer without committing"
    );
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

    // Enter commits buffered command.
    let mut enter_app = super::helpers::app();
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
    assert!(enter_app.editor.math().to_xml().contains('α'));
    assert!(enter_app.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));
    assert_eq!(enter_app.latex, enter_app.editor.math().to_latex());

    // Tab completes command name without committing; Enter commits afterwards.
    let mut tab_app = super::helpers::app();
    let ctx = egui::Context::default();
    setup_focused(&mut tab_app, &ctx);
    send_events(&mut tab_app, &ctx, vec![egui::Event::Text(r"\math".into())]);
    send_events(&mut tab_app, &ctx, vec![key_event(egui::Key::Tab)]);
    assert_eq!(
        tab_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb")
    );
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("canvas-command-input"))));
    send_events(&mut tab_app, &ctx, vec![egui::Event::Text("{R}".into())]);
    assert_eq!(
        tab_app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb{R}")
    );
    send_events(&mut tab_app, &ctx, vec![key_event(egui::Key::Enter)]);
    assert!(tab_app.command_input.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));
    assert!(tab_app.editor.math().to_latex().contains(r"\mathbb{R}"));

    // Space remains literal inside the command buffer until Enter commits.
    let mut space_app = super::helpers::app();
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
    // \math + { stays buffered, Backspace + Tab completes \mathbb, then {R} + Enter commits.
    let mut mathbb_app = super::helpers::app();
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
        Some("mathbb")
    );
    for ch in "{R}".chars() {
        type_canvas(&mut mathbb_app, &ch.to_string());
    }
    assert!(mathbb_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(mathbb_app.command_input.is_none());
    assert!(mathbb_app.editor.math().to_latex().contains(r"\mathbb{R}"));

    // \int_0^1 x dx stays buffered across '_', '^', and spaces until Enter commits once.
    let mut integral_app = super::helpers::app();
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
    let mut app = super::helpers::app();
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

    let mut app = super::helpers::app();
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

    let mut app = super::helpers::app();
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
    let mut app = super::helpers::app();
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
    assert!(app.command_input.is_none());
    assert!(app.editor.math().to_xml().contains('α'));
    assert_eq!(app.latex, app.editor.math().to_latex());
}

#[test]
fn argument_requiring_commands_block_bare_or_empty_enter_and_show_status_error() {
    use egui::Key;

    // Prefix auto-completes on Enter without committing and shows error in the bottom status bar.
    let mut app = super::helpers::app();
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
    let out = send_events(&mut app, &ctx, Vec::new());
    assert_eq!(
        app.command_input.as_ref().map(|cmd| cmd.name.as_str()),
        Some("mathbb")
    );
    assert!(app.editor.math().children.is_empty());
    assert!(app.status.contains("Invalid LaTeX command"));
    assert!(app.status.contains(r"\mathbb{...}"));
    assert!(app.command_error.as_deref() == Some(app.status.as_str()));
    assert!(has_shape_text(&out, "LaTeX error: Invalid LaTeX command"));
    assert!(has_shape_text(&out, r"\mathbb{...}"));
    assert!(!popup_has_text(&mut app, "Invalid LaTeX command"));

    // Editing clears command_error, and valid {R} + Enter commits cleanly.
    send_events(&mut app, &ctx, vec![egui::Event::Text("{R}".into())]);
    assert!(app.command_error.is_none());
    assert!(!popup_has_text(&mut app, "Invalid LaTeX command"));
    send_events(&mut app, &ctx, vec![key_event(Key::Enter)]);
    assert!(app.command_input.is_none());
    assert!(app.editor.math().to_latex().contains(r"\mathbb{R}"));

    // Bare and empty forms for all 14 argument-requiring commands block Enter.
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
        r"\hspace",
        r"\textstyle",
        r"\displaystyle",
        r"\enclose",
        r"\text{}",
        r"\mathbb{}",
        r"\mathbb{ }",
        r"\operatorname{}",
        r"\enclose{box}",
        r"\enclose{box}{}",
    ] {
        let mut case_app = super::helpers::app();
        type_canvas(&mut case_app, bare);
        let before = case_app.editor.math();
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
    let mut space_text = super::helpers::app();
    type_canvas(&mut space_text, r"\text{ }");
    assert!(space_text.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(space_text.command_input.is_none());
    assert_eq!(space_text.editor.math().find_all("mtext")[0].text, " ");

    // Structural templates still support bare-Enter placeholder boxes.
    for structural in [r"\frac", r"\sqrt", r"\boxed", r"\overset", r"\pmatrix"] {
        let mut structural_app = super::helpers::app();
        type_canvas(&mut structural_app, structural);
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
        let mut canvas_app = super::helpers::app();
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
        let mut src_app = super::helpers::app();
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
        let mut valid_app = super::helpers::app();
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
fn standardized_latex_roundtrip_on_desktop_editor() {
    let mut app = super::helpers::app();
    assert!(app.load_math("<math><mi>A</mi><mo>\\</mo><mi>B</mi></math>", None, None));
    assert_eq!(app.latex, r"A \setminus B");

    let mut second_app = super::helpers::app();
    type_canvas(&mut second_app, r"90\degree");
    assert!(second_app.handle_command_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert_eq!(second_app.latex, r"90^\circ");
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
        let mut app = super::helpers::app();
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
            eqntide::service::parse_latex_to_mathml(&app.latex).is_ok(),
            "re-parse failed for `{typed}`: {}",
            app.latex
        );
    }
}

#[test]
fn command_template_wraps_selection_without_reparsing_existing_math() {
    let mut app = super::helpers::app();
    app.load_math("<math><mi mathvariant=\"bold\">x</mi></math>", None, None);
    let before = app.editor.math();
    app.editor.select_all();
    type_canvas(&mut app, r"\frac");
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
fn custom_matrix_dialog_cancels_without_changes_and_inserts_one_transaction() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    app.editor.insert_text("x");
    app.mark_canvas_changed();
    let before = app.editor.math();
    app.matrix_dialog = Some(MatrixDialog::default());
    assert!(!app.can_save());
    for _ in 0..2 {
        ctx.run_ui(egui::RawInput::default(), |ui| {
            app.draw_matrix_dialog(ui.ctx())
        })
        .textures_delta
        .clear();
    }
    ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| app.draw_matrix_dialog(ui.ctx()),
    )
    .textures_delta
    .clear();
    assert!(app.matrix_dialog.is_none());
    assert_eq!(app.editor.math(), before);
    assert!(app.can_save());
    app.insert_custom_matrix(&MatrixDialog {
        rows: 3,
        columns: 4,
        fence: "brackets",
    });
    let math = app.editor.math();
    let table = math
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .unwrap();
    assert_eq!(table.children.len(), 3);
    assert!(table.children.iter().all(|row| row.children.len() == 4));
    assert_eq!(table.attr("columnalign"), None);
    assert_eq!(app.latex, math.to_latex());
    assert!(
        app.latex.contains(r"\begin{matrix}") && !app.latex.contains(r"\begin{array}"),
        "expected matrix environment, got {}",
        app.latex
    );
    app.editor.undo();
    assert_eq!(app.editor.math(), before);
    app.editor.redo();
    assert_eq!(app.editor.math(), math);

    for (fence, open_ch) in [("left-brace", "{"), ("left-bracket", "[")] {
        let mut fence_app = super::helpers::app();
        fence_app.matrix_dialog = Some(MatrixDialog {
            rows: 4,
            columns: 1,
            fence,
        });
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                fence_app.draw_matrix_dialog(ui.ctx())
            })
            .textures_delta
            .clear();
        }
        assert!(
            fence_app.matrix_dialog.is_some(),
            "dialog should remain open before clicking Save"
        );
        fence_app.insert_custom_matrix(&MatrixDialog {
            rows: 4,
            columns: 1,
            fence,
        });
        let sys = fence_app.editor.math();
        let row = &sys.children[0].children;
        assert_eq!(row[0].text, open_ch);
        assert_eq!(row[1].tag, "mtable");
        assert_eq!(row[1].children.len(), 4);
        assert!(row[1].children.iter().all(|cell| cell.children.len() == 1));
        assert_eq!(row[1].attr("columnalign"), Some("left"));
        assert_eq!(row[2].text, "");
        assert_eq!(fence_app.latex, sys.to_latex());
        assert!(
            fence_app.latex.contains(r"\begin{aligned}") && fence_app.latex.ends_with(r"\right."),
            "expected aligned system latex, got {}",
            fence_app.latex
        );

        let mut multi_app = super::helpers::app();
        multi_app.insert_custom_matrix(&MatrixDialog {
            rows: 2,
            columns: 2,
            fence,
        });
        let multi_sys = multi_app.editor.math();
        assert_eq!(
            multi_sys.children[0].children[1].attr("columnalign"),
            Some("left")
        );
        assert!(
            multi_app.latex.contains(r"\begin{aligned}")
                && multi_app.latex.contains(" & ")
                && multi_app.latex.ends_with(r"\right."),
            "expected multi-column aligned latex, got {}",
            multi_app.latex
        );
    }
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
    let mut app = super::helpers::app();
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

    // 3. Active `\` command buffer still commits on Enter without adding a table row.
    let mut cmd_app = super::helpers::app();
    cmd_app.insert_template(r"\left\{ \begin{array}{l} #? \\ #? \end{array} \right.");
    cmd_app.handle_canvas_text(r"\alpha");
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
    let mut root_app = super::helpers::app();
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
fn backspace_and_delete_on_canvas_remove_empty_system_rows() {
    let ctx = egui::Context::default();
    let key_input = |key: egui::Key| egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };

    let mut app = super::helpers::app();
    app.insert_template(r"\left\{ \begin{array}{l} #? \\ #? \end{array} \right.");
    app.handle_canvas_text("x=1");
    // Insert an extra empty row in the middle, then fill row 3.
    ctx.run_ui(key_input(egui::Key::Enter), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    app.editor
        .move_caret(eqntide_editor::Move::NextPlaceholder, false);
    app.handle_canvas_text("y=2");
    app.mark_canvas_changed();
    assert_eq!(
        app.editor
            .math()
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap()
            .children
            .len(),
        3
    );

    // Move caret into the empty middle row (row 1) and press Backspace.
    let row1_cell = app.editor.root().children[0].children[1].children[1].children[0].id;
    app.editor.set_caret(
        eqntide_editor::Caret {
            node: row1_cell,
            offset: 0,
        },
        false,
    );
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    let after_bs = app.editor.math();
    assert_eq!(
        after_bs
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap()
            .children
            .len(),
        2
    );
    assert_eq!(app.latex, after_bs.to_latex());

    // Undo restores the empty middle row, then Delete removes it as well.
    app.editor.undo();
    app.mark_canvas_changed();
    assert_eq!(
        app.editor
            .math()
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap()
            .children
            .len(),
        3
    );
    ctx.run_ui(key_input(egui::Key::Delete), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    let after_del = app.editor.math();
    assert_eq!(
        after_del
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap()
            .children
            .len(),
        2
    );
    assert_eq!(app.latex, after_del.to_latex());
}

#[test]
fn canvas_arrow_navigation_a2_fraction_deletion_and_table_row_selection() {
    let ctx = egui::Context::default();
    let key_input = |key: egui::Key| egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };

    // 1) \frac{1}{} with caret in empty denominator: Backspace selects fraction, 2nd deletes it.
    let mut app = super::helpers::app();
    app.insert_template(r"\frac{#?}{#?}");
    app.handle_canvas_text("1");
    app.editor
        .move_caret(eqntide_editor::Move::NextPlaceholder, false);
    app.mark_canvas_changed();
    let frac_id = app.editor.root().children[0].id;
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.editor.selected_ids(), vec![frac_id]);
    assert_eq!(app.editor.math().children.len(), 1);
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert!(app.editor.math().children.is_empty());
    assert_eq!(app.latex, "");

    // 2) Single-press ArrowRight traverses `\frac{1}{2}` and `(x)` without duplicate stalls.
    app.load_math(
        "<math><mfrac><mrow><mn>1</mn></mrow><mrow><mn>2</mn></mrow></mfrac><mrow><mo stretchy=\"true\" form=\"prefix\">(</mo><mrow><mi>x</mi></mrow><mo stretchy=\"true\" form=\"postfix\">)</mo></mrow></math>",
        None,
        None,
    );
    app.editor.move_caret(eqntide_editor::Move::Home, false);
    let num_mn = app.editor.root().children[0].children[0].children[0].id;
    let den_mn = app.editor.root().children[0].children[1].children[0].id;
    let fence_x = app.editor.root().children[1].children[1].children[0].id;
    let expected = [
        Caret {
            node: num_mn,
            offset: 0,
        },
        Caret {
            node: num_mn,
            offset: 1,
        },
        Caret {
            node: den_mn,
            offset: 0,
        },
        Caret {
            node: den_mn,
            offset: 1,
        },
        Caret {
            node: app.editor.root().id,
            offset: 1,
        },
        Caret {
            node: fence_x,
            offset: 0,
        },
        Caret {
            node: fence_x,
            offset: 1,
        },
        Caret {
            node: app.editor.root().id,
            offset: 2,
        },
    ];
    for caret in expected {
        ctx.run_ui(key_input(egui::Key::ArrowRight), |ui| {
            app.handle_canvas_keyboard(ui)
        })
        .textures_delta
        .clear();
        assert_eq!(app.editor.caret(), caret);
    }

    // 3) Partially filled 2x2 matrix row selects row first, then deletes; drag-selecting an
    // empty 2x2 row removes the <mtr> cleanly and updates LaTeX.
    app.load_math(
        "<math><mtable><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr><mtr><mtd/><mtd><mi>z</mi></mtd></mtr></mtable></math>",
        None,
        None,
    );
    let r1_c0 = app.editor.root().children[0].children[1].children[0].id;
    let r1_c1 = app.editor.root().children[0].children[1].children[1].id;
    app.editor.set_caret(
        Caret {
            node: r1_c0,
            offset: 0,
        },
        false,
    );
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.editor.selected_ids(), vec![r1_c0, r1_c1]);
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.editor.math().children[0].children.len(), 1);
    assert_eq!(app.latex, r"\begin{matrix} x & y \end{matrix}");

    app.load_math(
        "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd/><mtd/></mtr></mtable></math>",
        None,
        None,
    );
    let empty_c0 = app.editor.root().children[0].children[1].children[0].id;
    let empty_c1 = app.editor.root().children[0].children[1].children[1].id;
    app.editor.set_caret(
        Caret {
            node: empty_c0,
            offset: 0,
        },
        false,
    );
    app.editor.set_caret(
        Caret {
            node: empty_c1,
            offset: 0,
        },
        true,
    );
    ctx.run_ui(key_input(egui::Key::Delete), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.editor.math().children[0].children.len(), 1);
    assert_eq!(app.latex, r"\begin{matrix} a & b \end{matrix}");
}

#[test]
fn palette_accents_take_previous_expression_in_one_undo_step() {
    for (source, expected_latex) in [
        (r"\widehat{#?}", r"\widehat{x}"),
        (r"\hat{#?}", r"\widehat{x}"),
        (r"\underline{#?}", r"\underline{x}"),
        (r"\boxed{#?}", r"\boxed{x}"),
    ] {
        let mut app = super::helpers::app();
        app.editor.insert_text("x");
        let before = app.editor.math();
        app.insert_template(source);
        let math = app.editor.math();
        assert_eq!(math.children.len(), 1, "{source}");
        assert!(math.to_xml().contains("<mi>x</mi>"));
        assert_eq!(app.latex, expected_latex, "{source}");
        assert_eq!(app.latex, math.to_latex());
        app.editor.undo();
        assert_eq!(app.editor.math(), before, "{source}");
    }
}

#[test]
fn placeholder_decoration_uses_render_geometry_without_changing_equations() {
    for (xml, slots) in [
        ("<math/>", 1),
        ("<math><mfrac><mrow/><mrow/></mfrac></math>", 2),
        ("<math><msqrt><mrow/></msqrt></math>", 1),
        ("<math><mi>□</mi></math>", 0),
    ] {
        let mut app = super::helpers::app();
        app.load_math(xml, None, None);
        let before = app.editor.math();
        let ctx = egui::Context::default();
        app.request_render(&ctx);
        let Event::Render(_, result) = app.rx.recv_timeout(Duration::from_secs(5)).unwrap() else {
            panic!("expected equation render")
        };
        let rendered = result.unwrap();
        assert_eq!(rendered.placeholders.len(), slots, "{xml}");
        assert!(rendered
            .placeholders
            .iter()
            .all(|rect| rect.width > 0.0 && rect.height > 0.0));
        assert_eq!(app.editor.math(), before);
        assert!(!app.editor.math().to_xml().contains(PLACEHOLDER_ATTR));
    }
}

#[test]
fn canvas_does_not_underline_text_runs() {
    let mut app = super::helpers::app();
    let xml = r#"<math><mi>x</mi><mi mathvariant="normal">d</mi><mtext>với </mtext><mtext> </mtext><mtext/></math>"#;
    app.load_math(xml, None, None);
    let original = app.editor.math();
    let ctx = egui::Context::default();
    let mut color = Color32::TRANSPARENT;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        color = app.active_canvas_palette(ui.visuals().dark_mode).text_caret;
        app.draw_canvas(ui);
    });
    output.textures_delta.clear();
    let underlines = output.shapes.iter().filter(|shape| {
        matches!(&shape.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == color)
    });
    assert_eq!(underlines.count(), 0);
    assert_eq!(app.editor.math(), original);
}

#[test]
fn vertical_navigation_moves_between_fraction_slots_instead_of_the_root() {
    let mut app = super::helpers::app();
    app.load_math(
        "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>",
        None,
        None,
    );
    let preview = eqntide::render::render_interactive(&app.editor.math(), 12.0).unwrap();
    app.rendered = Some(Rendered {
        placeholders: vec![],
        preview,
        image: egui::ColorImage::filled([1, 1], Color32::WHITE),
    });
    let numerator = app.editor.root().children[0].children[0].id;
    let denominator = app.editor.root().children[0].children[1].id;
    app.editor.set_caret(
        Caret {
            node: numerator,
            offset: 0,
        },
        false,
    );
    app.move_caret_vertically(true, false);
    assert_eq!(app.editor.caret().node, denominator);
    app.move_caret_vertically(false, false);
    assert_eq!(app.editor.caret().node, numerator);
}

#[test]
fn selected_token_exports_as_a_renderable_math_equation() {
    let mut app = super::helpers::app();
    app.load_math("<math><mi>xyz</mi></math>", None, None);
    let id = app.editor.root().children[0].id;
    app.editor.set_caret(
        Caret {
            node: id,
            offset: 0,
        },
        false,
    );
    app.editor.set_caret(
        Caret {
            node: id,
            offset: 1,
        },
        true,
    );
    let math = app.selected_equation();
    assert_eq!(math.tag, "math");
    assert_eq!(math.children[0].text, "x");
    assert!(eqntide::render::measure(&math, 12.0).unwrap().0 > 0.0);
}

#[test]
fn editor_controls_preserve_active_focus_for_canvas_and_latex() {
    let canvas_id = egui::Id::unique("equation-canvas");
    let latex_id = egui::Id::unique("latex-source");

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Click a sidebar category tile ("Symbols") -> Equation Canvas retains focus.
    let symbols_pos = out
        .shapes
        .iter()
        .find_map(|clipped| {
            let rect = clipped.shape.visual_bounding_rect();
            if rect.min.x < SIDEBAR_WIDTH
                && rect.min.y > 40.0
                && rect.min.y < 360.0
                && (rect.height() - SIDEBAR_BUTTON_HEIGHT).abs() <= 1.0
            {
                Some(rect.center())
            } else {
                None
            }
        })
        .expect("sidebar category rect");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(symbols_pos));
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Click Undo and MathType radio -> Equation Canvas retains focus.
    let undo_tex = app.ui_icon_texture_id("arrow-back-up").expect("undo icon");
    let undo_pos = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == undo_tex) =>
            {
                Some(rect_shape.rect.center())
            }
            _ => None,
        })
        .expect("undo icon rect");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(undo_pos));
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    let mt_pos = find_text_center(&out, |text| text == "MathType");
    let _out = run_ui_pass_frame(&ctx, &mut app, click_events(mt_pos));
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Click into LaTeX source box to switch active focus there.
    let latex_rect = ctx.read_response(latex_id).unwrap().rect;
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(latex_rect.center()));
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));

    // Click palette button, Undo, Redo, and OMML radio -> focus stays on LaTeX source.
    let palette_pos = out
        .shapes
        .iter()
        .find_map(|clipped| {
            let rect = clipped.shape.visual_bounding_rect();
            if rect.min.x > SIDEBAR_WIDTH
                && rect.min.y < 140.0
                && (rect.width() - PALETTE_BUTTON_SIZE.x).abs() <= 1.0
                && (rect.height() - PALETTE_BUTTON_SIZE.y).abs() <= 1.0
            {
                Some(rect.center())
            } else {
                None
            }
        })
        .expect("palette button rect");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(palette_pos));
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));

    let undo_pos = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == undo_tex) =>
            {
                Some(rect_shape.rect.center())
            }
            _ => None,
        })
        .expect("undo icon rect");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(undo_pos));
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));

    let omml_pos = find_text_center(&out, |text| text == "OMML");
    run_ui_pass_frame(&ctx, &mut app, click_events(omml_pos));
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));
}

#[test]
fn canvas_caret_blinks_when_idle_and_resets_on_activity() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    let caret_stroke = theme::CanvasPalette::for_mode(ctx.theme() == egui::Theme::Dark).caret;
    let run_at = |app: &mut App, time: f64, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        out.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::LineSegment { stroke, .. }
                if stroke.color == caret_stroke && (stroke.width - 1.5).abs() <= 0.1)
        })
    };

    // Initial frame focuses canvas and shows caret ON.
    assert!(run_at(&mut app, 0.0, vec![]));
    let cursor_style = ctx.style_of(ctx.theme()).visuals.text_cursor.clone();
    let (on_dur, off_dur) = (
        f64::from(cursor_style.on_duration),
        f64::from(cursor_style.off_duration),
    );
    // Midway through OFF phase -> caret hidden.
    assert!(!run_at(&mut app, on_dur + off_dur * 0.5, vec![]));
    // Typing resets blink phase immediately to ON even inside what was OFF window.
    assert!(run_at(
        &mut app,
        on_dur + off_dur * 0.6,
        vec![egui::Event::Text("x".into())]
    ));
    // After full on + off period from the activity timestamp -> ON again.
    assert!(run_at(
        &mut app,
        on_dur + off_dur * 0.6 + on_dur + off_dur + 0.05,
        vec![]
    ));
}

#[test]
fn caret_rect_aligns_consistently_across_tokens_and_row_stops() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    let math = MathNode::with_children(
        "math",
        vec![
            MathNode::leaf("mi", "x"),
            MathNode::leaf("mo", "+"),
            MathNode::leaf("mn", "1"),
        ],
    );
    app.editor.replace(&math);
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let origin = Pos2::new(20.0, 40.0);
    let scale = 2.0 * 96.0 / 72.0;

    let root_id = app.editor.root().id;
    let x_id = app.editor.root().children[0].id;
    let plus_id = app.editor.root().children[1].id;
    let one_id = app.editor.root().children[2].id;

    let mut rects = Vec::new();
    for caret in [
        Caret {
            node: root_id,
            offset: 0,
        },
        Caret {
            node: x_id,
            offset: 0,
        },
        Caret {
            node: x_id,
            offset: 1,
        },
        Caret {
            node: plus_id,
            offset: 0,
        },
        Caret {
            node: plus_id,
            offset: 1,
        },
        Caret {
            node: one_id,
            offset: 0,
        },
        Caret {
            node: one_id,
            offset: 1,
        },
        Caret {
            node: root_id,
            offset: 3,
        },
    ] {
        app.editor.set_caret(caret, false);
        rects.push(app.caret_rect(origin, scale).expect("caret rect"));
    }

    let first = rects[0];
    for rect in &rects[1..] {
        assert!((rect.top() - first.top()).abs() < 0.01);
        assert!((rect.bottom() - first.bottom()).abs() < 0.01);
    }
    // End of <mn>1</mn> and end of <math> share the exact same X and Y coordinates.
    let end_of_one = rects[6];
    let end_of_root = rects[7];
    assert!((end_of_one.left() - end_of_root.left()).abs() < 0.01);
    assert!((end_of_one.top() - end_of_root.top()).abs() < 0.01);
    assert!((end_of_one.bottom() - end_of_root.bottom()).abs() < 0.01);

    // Subscript caret scales down proportionally to script size.
    let sub_math = eqntide::service::parse_latex_to_mathml("x_2").unwrap();
    app.editor.replace(&sub_math);
    app.mark_canvas_changed();
    app.sync_render(&ctx);
    app.editor.move_caret(Move::Left, false);
    let sub_rect = app.caret_rect(origin, scale).expect("subscript caret rect");
    assert!(sub_rect.height() < first.height() * 0.8);
}

#[test]
fn command_error_clears_when_backspacing_or_canceling_out_of_popup() {
    use egui::Key;

    // 1) Focused command popup TextEdit flow: \text + Enter -> error, then Backspace to empty -> clean.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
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

    send(&mut app, vec![egui::Event::Text(r"\text".into())]);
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
    for _ in 0..4 {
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
    send(&mut app, vec![egui::Event::Text(r"\text".into())]);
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
    let mut direct_app = super::helpers::app();
    type_canvas(&mut direct_app, r"\text");
    canvas_key(&mut direct_app, Key::Enter);
    assert!(direct_app.status.contains("Invalid LaTeX command"));
    for _ in 0..5 {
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
fn placeholder_paint_uses_light_radius_dashed_stroke_and_transparent_interior() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    app.load_math("<math><mfrac><mrow/><mrow/></mfrac></math>", None, None);

    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_theme(theme);
        let pal = app.active_canvas_palette(dark);
        assert_eq!(pal.placeholder_bg, Color32::TRANSPARENT);

        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                app.draw_canvas(ui);
            },
        );
        output.textures_delta.clear();

        let dashed_strokes = output
            .shapes
            .iter()
            .filter(|clipped| {
                matches!(
                    &clipped.shape,
                    egui::Shape::LineSegment { stroke, .. }
                        if stroke.color == pal.placeholder_stroke
                )
            })
            .count();
        assert!(
            dashed_strokes >= 8,
            "expected dashed placeholder segments, got {dashed_strokes}"
        );

        let rounded_rects_with_fill = output
            .shapes
            .iter()
            .filter(|clipped| {
                matches!(
                    &clipped.shape,
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                            && rect_shape.rect.width() < 100.0
                            && rect_shape.rect.height() < 100.0
                )
            })
            .count();
        assert_eq!(
            rounded_rects_with_fill, 0,
            "placeholders must not paint 6px-rounded filled boxes"
        );
    }
}

#[test]
fn canvas_selection_renders_contiguous_lightly_rounded_highlight() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    app.load_math(
        "<math><mfrac><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>2</mn><mi>x</mi><mo>-</mo><mn>1</mn><mo>=</mo><mn>0</mn></math>",
        None,
        None,
    );
    app.sync_render(&ctx);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);

    // 1) Selecting the full multi-term expression renders one contiguous 2px-rounded selection rect.
    app.editor.select_all();
    let mut all_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
            ..Default::default()
        },
        |ui| {
            app.draw_canvas(ui);
        },
    );
    all_out.textures_delta.clear();

    let sel_rects: Vec<_> = all_out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape) if rect_shape.fill == pal.selection_bg => {
                Some(rect_shape.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(sel_rects.len(), 1, "expected 1 contiguous selection rect");
    assert_eq!(
        sel_rects[0].corner_radius,
        theme::CANVAS_OVERLAY_CORNER_RADIUS
    );

    // 2) Selecting `-` alone uses baseline line-height bounds instead of hanging downward.
    let minus_id = app.editor.root().children[5].id;
    let minus_region = app.hit_region(minus_id).unwrap();
    let scale = app.zoom * 96.0 / 72.0;
    app.editor.select_node(minus_id);
    let minus_rect = app.selection_rect(Pos2::ZERO, scale).unwrap();
    let expected_top = (minus_region.baseline - 0.72 * CANVAS_FONT_PT) * scale;
    let expected_bottom = (minus_region.baseline + 0.22 * CANVAS_FONT_PT) * scale;
    assert!((minus_rect.top() - expected_top).abs() < 0.1);
    assert!((minus_rect.bottom() - expected_bottom).abs() < 0.1);
    assert!(minus_rect.top() < minus_region.y * scale);

    // 3) Selecting a substring inside a token highlights only the [start..end] caret span.
    app.load_math("<math><mi>abc</mi></math>", None, None);
    app.sync_render(&ctx);
    let token_id = app.editor.root().children[0].id;
    let token_region = app.hit_region(token_id).unwrap();
    app.editor.set_caret(
        Caret {
            node: token_id,
            offset: 0,
        },
        false,
    );
    app.editor.set_caret(
        Caret {
            node: token_id,
            offset: 2,
        },
        true,
    );
    let sub_rect = app.selection_rect(Pos2::ZERO, scale).unwrap();
    let expected_width = (token_region.carets[2] - token_region.carets[0]) * scale;
    assert!((sub_rect.width() - expected_width).abs() < 0.1);
    assert!(sub_rect.width() < token_region.width * scale);
}

#[test]
fn canvas_drag_selection_excludes_character_before_midpoint() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    app.load_math(
        "<math><mfrac><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mn>2</mn></msup><mo>-</mo><mn>2</mn><mi>x</mi><mo>+</mo><mn>1</mn><mo>=</mo><mn>0</mn></math>",
        None,
        None,
    );
    app.sync_render(&ctx);

    let msup_id = app.editor.root().children[1].id;
    let base_x_id = app.editor.root().children[1].children[0].id;
    let minus_id = app.editor.root().children[2].id;
    let two_id = app.editor.root().children[3].id;

    let x_region = app.hit_region(base_x_id).unwrap();
    let two_region = app.hit_region(two_id).unwrap();
    let scale = app.zoom * 96.0 / 72.0;

    // Initial pass registers the canvas widget and its origin.
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
            ..Default::default()
        },
        |ui| {
            app.draw_canvas(ui);
        },
    )
    .textures_delta
    .clear();
    let canvas_rect = ctx
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let origin = canvas_rect.min + Vec2::new(4.0, 8.0);

    let press_pos = origin
        + Vec2::new(
            (x_region.x + x_region.width * 0.2) * scale,
            (x_region.y + x_region.height * 0.5) * scale,
        );
    let drag_before_half = origin
        + Vec2::new(
            (two_region.x + two_region.width * 0.25) * scale,
            (two_region.y + two_region.height * 0.5) * scale,
        );
    let drag_after_half = origin
        + Vec2::new(
            (two_region.x + two_region.width * 0.75) * scale,
            (two_region.y + two_region.height * 0.5) * scale,
        );

    let run_pointer = |app: &mut App, events: Vec<egui::Event>| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                app.draw_canvas(ui);
            },
        )
        .textures_delta
        .clear();
    };

    // Press in left half of `x` and drag into left half of `2` -> caret sits before `2`,
    // and `2` is NOT included in the selection highlight.
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(press_pos),
            egui::Event::PointerButton {
                pos: press_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    run_pointer(&mut app, vec![egui::Event::PointerMoved(drag_before_half)]);
    assert_eq!(
        app.editor.caret(),
        Caret {
            node: two_id,
            offset: 0,
        }
    );
    assert_eq!(app.editor.selected_ids(), vec![msup_id, minus_id]);
    let selection_before = app.selection_rect(origin, scale).unwrap();
    assert!(selection_before.right() < origin.x + two_region.x * scale);

    // Continue dragging past the midpoint of `2` -> caret moves after `2` and `2` is included.
    run_pointer(&mut app, vec![egui::Event::PointerMoved(drag_after_half)]);
    assert_eq!(
        app.editor.caret(),
        Caret {
            node: two_id,
            offset: 1,
        }
    );
    assert_eq!(app.editor.selected_ids(), vec![msup_id, minus_id, two_id]);
    let selection_after = app.selection_rect(origin, scale).unwrap();
    assert!(selection_after.right() >= origin.x + (two_region.x + two_region.width) * scale - 0.5);
}

#[test]
fn canvas_drag_selection_caret_stays_locked_to_selection_edge_across_operator_gap() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    app.load_math(
        "<math><mfrac><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mn>2</mn></msup><mo>-</mo><mn>2</mn><mi>x</mi><mo>+</mo><mn>1</mn><mo>=</mo><mn>0</mn></math>",
        None,
        None,
    );
    app.sync_render(&ctx);

    let msup_id = app.editor.root().children[1].id;
    let base_x_id = app.editor.root().children[1].children[0].id;
    let minus_id = app.editor.root().children[2].id;
    let two_id = app.editor.root().children[3].id;
    let var_x_id = app.editor.root().children[4].id;
    let plus_id = app.editor.root().children[5].id;
    let one_id = app.editor.root().children[6].id;

    let base_x_region = app.hit_region(base_x_id).unwrap();
    let var_x_region = app.hit_region(var_x_id).unwrap();
    let plus_region = app.hit_region(plus_id).unwrap();
    let one_region = app.hit_region(one_id).unwrap();
    let scale = app.zoom * 96.0 / 72.0;

    let run_pointer = |app: &mut App, events: Vec<egui::Event>| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                app.draw_canvas(ui);
            },
        )
        .textures_delta
        .clear();
    };
    run_pointer(&mut app, vec![]);

    let canvas_rect = ctx
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let origin = canvas_rect.min + Vec2::new(4.0, 8.0);
    let midpoint_y = (var_x_region.y + var_x_region.height * 0.5) * scale;
    let var_x_right_pt = var_x_region.x + var_x_region.width;
    assert!(plus_region.x - var_x_right_pt > 2.5);

    // Clicking inside the left half of the inter-token gap keeps the caret on `x` instead of jumping to `+`.
    let gap_left_pos = origin + Vec2::new((var_x_right_pt + 1.2) * scale, midpoint_y);
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(gap_left_pos),
            egui::Event::PointerButton {
                pos: gap_left_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: gap_left_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(
        app.editor.caret(),
        Caret {
            node: var_x_id,
            offset: 1,
        }
    );

    // Dragging across `x^2 - 2x` into the gap and left quarter of `+` keeps both the selection
    // and the caret bar locked to the right edge of `x`.
    let press_pos = origin
        + Vec2::new(
            (base_x_region.x + base_x_region.width * 0.2) * scale,
            (base_x_region.y + base_x_region.height * 0.5) * scale,
        );
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(press_pos),
            egui::Event::PointerButton {
                pos: press_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let mut locked_right: Option<f32> = None;
    for point_x in [
        var_x_region.x + var_x_region.width * 0.85,
        var_x_right_pt + 1.2,
        (var_x_right_pt + plus_region.x) * 0.5 + 0.3,
        plus_region.x + plus_region.width * 0.25,
    ] {
        let drag_pos = origin + Vec2::new(point_x * scale, midpoint_y);
        run_pointer(&mut app, vec![egui::Event::PointerMoved(drag_pos)]);
        assert_eq!(
            app.editor.selected_ids(),
            vec![msup_id, minus_id, two_id, var_x_id]
        );
        let selection_rect = app.selection_rect(origin, scale).unwrap();
        let caret_rect = app.caret_rect(origin, scale).unwrap();
        assert!((caret_rect.left() - selection_rect.right()).abs() < 0.01);
        if let Some(expected) = locked_right {
            assert!((caret_rect.left() - expected).abs() < 0.01);
        } else {
            locked_right = Some(caret_rect.left());
        }
    }
    run_pointer(
        &mut app,
        vec![egui::Event::PointerButton {
            pos: origin
                + Vec2::new(
                    (plus_region.x + plus_region.width * 0.25) * scale,
                    midpoint_y,
                ),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );

    // Dragging backward from `1` across `+` locks the caret bar to the left edge of `+`.
    let back_press =
        origin + Vec2::new((one_region.x + one_region.width * 0.8) * scale, midpoint_y);
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(back_press),
            egui::Event::PointerButton {
                pos: back_press,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let mut locked_left: Option<f32> = None;
    for point_x in [
        plus_region.x + plus_region.width * 0.2,
        var_x_right_pt + 1.2,
        var_x_region.x + var_x_region.width * 0.85,
    ] {
        let drag_pos = origin + Vec2::new(point_x * scale, midpoint_y);
        run_pointer(&mut app, vec![egui::Event::PointerMoved(drag_pos)]);
        assert_eq!(app.editor.selected_ids(), vec![plus_id, one_id]);
        let selection_rect = app.selection_rect(origin, scale).unwrap();
        let caret_rect = app.caret_rect(origin, scale).unwrap();
        assert!((caret_rect.left() - selection_rect.left()).abs() < 0.01);
        if let Some(expected) = locked_left {
            assert!((caret_rect.left() - expected).abs() < 0.01);
        } else {
            locked_left = Some(caret_rect.left());
        }
    }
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
    let mut app = super::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.background_accent.expect("cyan accent seed");
    let canvas_id = egui::Id::unique("equation-canvas");

    let mut frame_time = 0.0_f64;
    let mut send = |app: &mut App, events: Vec<egui::Event>| {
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
    let mut app = super::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.background_accent.expect("cyan accent seed");
    let canvas_id = egui::Id::unique("equation-canvas");

    let mut frame_time = 0.0_f64;
    let mut send = |app: &mut App, events: Vec<egui::Event>| {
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
fn translucent_canvas_renders_placeholders_without_opaque_cover_or_baked_square() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    let bg_img = egui::ColorImage::filled([32, 32], Color32::from_rgb(50, 90, 140));
    app.background_texture =
        Some(ctx.load_texture("bg-ph-test", bg_img, egui::TextureOptions::LINEAR));
    app.background_mode = crate::settings::BackgroundMode::Image;
    app.canvas_opacity = 0.38;
    app.load_math("<math><mfrac><mrow/><mrow/></mfrac></math>", None, None);
    app.sync_render(&ctx);

    let rendered = app
        .rendered
        .as_ref()
        .expect("rendered fraction placeholders");
    assert_eq!(rendered.placeholders.len(), 2);
    let img_w = rendered.image.width();
    let img_h = rendered.image.height();
    let scale_x = img_w as f32 / rendered.preview.preview.width_pt;
    let scale_y = img_h as f32 / rendered.preview.preview.height_pt;
    for slot in &rendered.placeholders {
        let min_x = ((slot.x * scale_x).floor().max(0.0) as usize).min(img_w);
        let max_x = ((slot.x + slot.width) * scale_x)
            .ceil()
            .clamp(0.0, img_w as f32) as usize;
        let min_y = ((slot.y * scale_y).floor().max(0.0) as usize).min(img_h);
        let max_y = ((slot.y + slot.height) * scale_y)
            .ceil()
            .clamp(0.0, img_h as f32) as usize;
        for y in min_y..max_y {
            for x in min_x..max_x {
                assert_eq!(
                    rendered.image.pixels[y * img_w + x].a(),
                    0,
                    "placeholder slot pixel ({x}, {y}) must be cleared from alpha texture"
                );
            }
        }
    }

    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_theme(theme);
        let pal = app.active_canvas_palette(dark);
        assert!(pal.bg.a() < 255);

        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                app.draw_canvas(ui);
            },
        );
        output.textures_delta.clear();

        let pal_bg_rects: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape) if rect_shape.fill == pal.bg => Some(rect_shape),
                _ => None,
            })
            .collect();
        assert_eq!(
            pal_bg_rects.len(),
            1,
            "only the outer canvas Frame should fill with pal.bg (no placeholder cover rects)"
        );
    }
}

fn matrix_modal_key_event(key: egui::Key, shift: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            shift,
            ..Default::default()
        },
    }
}

#[test]
fn custom_matrix_dialog_ignores_backdrop_clicks_and_supports_keyboard_navigation() {
    // 1. Backdrop click does nothing; ArrowRight -> Cancel + Enter closes without changes.
    {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app = super::helpers::app();
        app.editor.insert_text("x");
        app.mark_canvas_changed();
        let before = app.editor.math();
        app.matrix_dialog = Some(MatrixDialog::default());

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let matrix_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(
            !matrix_out
                .shapes
                .iter()
                .any(|clipped| match &clipped.shape {
                    egui::Shape::Text(text_shape) => text_shape.galley.text() == "Alignment",
                    _ => false,
                }),
            "Custom matrix dialog must not render Alignment selector"
        );
        let heading_center = find_text_center(&matrix_out, |text| text == "Custom matrix");
        let cancel_center = find_text_center(&matrix_out, |text| text == "Cancel");
        let save_center = find_text_center(&matrix_out, |text| text == "Save");
        assert!(save_center.x < cancel_center.x);
        fn find_matrix_modal_rect(
            shape: &egui::Shape,
            heading: Pos2,
            button: Pos2,
            max_width: f32,
        ) -> Option<Rect> {
            match shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.rect.width() < max_width
                        && rect_shape.rect.width() < 500.0
                        && rect_shape.blur_width == 0.0
                        && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.stroke == Stroke::NONE
                        && rect_shape.rect.contains(heading)
                        && rect_shape.rect.contains(button) =>
                {
                    Some(rect_shape.rect)
                }
                egui::Shape::Vec(inner) => inner
                    .iter()
                    .find_map(|child| find_matrix_modal_rect(child, heading, button, max_width)),
                _ => None,
            }
        }
        let matrix_rect = matrix_out
            .shapes
            .iter()
            .find_map(|clipped| {
                find_matrix_modal_rect(
                    &clipped.shape,
                    heading_center,
                    cancel_center,
                    MIN_WINDOW_SIZE[0],
                )
            })
            .unwrap_or_else(|| panic!("Custom matrix modal rect missing: heading={heading_center:?}, save={save_center:?}, cancel={cancel_center:?}"));
        assert!(
            (heading_center.x - matrix_rect.center().x).abs() < 4.0,
            "expected centered Custom matrix heading near {}, got {} (rect={matrix_rect:?})",
            matrix_rect.center().x,
            heading_center.x
        );
        fn find_matrix_button_rect(shape: &egui::Shape, point: Pos2) -> Option<Rect> {
            match shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.rect.height() < 45.0
                        && rect_shape.rect.width() < 200.0
                        && rect_shape.rect.contains(point) =>
                {
                    Some(rect_shape.rect)
                }
                egui::Shape::Vec(inner) => inner
                    .iter()
                    .find_map(|child| find_matrix_button_rect(child, point)),
                _ => None,
            }
        }
        let save_rect = matrix_out
            .shapes
            .iter()
            .find_map(|clipped| find_matrix_button_rect(&clipped.shape, save_center))
            .expect("Save button rect");
        let cancel_rect = matrix_out
            .shapes
            .iter()
            .find_map(|clipped| find_matrix_button_rect(&clipped.shape, cancel_center))
            .expect("Cancel button rect");
        assert_eq!(
            (save_rect.height(), cancel_rect.height()),
            (theme::BUTTON_HEIGHT, theme::BUTTON_HEIGHT)
        );
        assert_eq!(save_rect.min.y, cancel_rect.min.y);
        assert!(
            matrix_rect.width() >= 270.0 && matrix_rect.width() < 330.0,
            "expected balanced Custom matrix modal width (270..330px), got {}",
            matrix_rect.width()
        );
        let rows_rect = matrix_out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == "Rows" => {
                    Some(clipped.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("Rows label rect");
        let matrix_heading_rect = matrix_out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == "Custom matrix" => {
                    Some(clipped.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("Custom matrix heading rect");
        let left_pad = rows_rect.left() - matrix_rect.left();
        let right_pad = matrix_rect.right() - cancel_rect.right();
        let bottom_pad = matrix_rect.bottom() - cancel_rect.bottom();
        let top_pad = matrix_heading_rect.top() - matrix_rect.top();
        assert!(
            (left_pad - right_pad).abs() <= 2.0,
            "left={left_pad}, right={right_pad}"
        );
        assert!(
            (right_pad - bottom_pad).abs() <= 1.0,
            "right={right_pad}, bottom={bottom_pad}"
        );
        assert!(
            right_pad >= 18.0 && top_pad >= 18.0,
            "right={right_pad}, top={top_pad}"
        );
        let _ = run_ui_pass_frame(&ctx, &mut app, click_events(Pos2::new(10.0, 10.0)));
        assert!(
            app.matrix_dialog.is_some(),
            "clicking outside Custom matrix backdrop must do nothing"
        );

        let save_id = ctx.memory(|mem| mem.focused()).expect("Save initial focus");
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::ArrowRight, false)],
        );
        let cancel_id = ctx.memory(|mem| mem.focused()).expect("Cancel focus");
        assert_ne!(cancel_id, save_id);

        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Enter, false)],
        );
        assert!(app.matrix_dialog.is_none());
        assert_eq!(app.editor.math(), before);
    }

    // 2. Pressing Enter right after opening inserts the default 2x2 matrix.
    {
        let ctx = egui::Context::default();
        let mut app = super::helpers::app();
        app.matrix_dialog = Some(MatrixDialog::default());

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Enter, false)],
        );
        assert!(app.matrix_dialog.is_none());
        let math = app.editor.math();
        let table = math
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap();
        assert_eq!(table.children.len(), 2);
        assert_eq!(table.children[0].children.len(), 2);
        assert_eq!(table.attr("columnalign"), None);
        assert!(app.latex.contains(r"\begin{matrix}") && !app.latex.contains(r"\begin{array}"));
    }

    // 3. Tab cycles into DragValue where ArrowUp adjusts rows, then Shift+Tab + ArrowLeft + Enter inserts 3x2.
    {
        let ctx = egui::Context::default();
        let mut app = super::helpers::app();
        app.matrix_dialog = Some(MatrixDialog::default());

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        // Tab from Save -> Cancel -> Rows
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Tab, false)],
        );
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Tab, false)],
        );
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("3".into())]);
        // Moving focus out of DragValue via Shift+Tab commits the edited value.
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Tab, true)],
        );
        assert_eq!(app.matrix_dialog.as_ref().unwrap().rows, 3);

        // Verify 5-control Tab loop from Cancel -> Rows -> Columns -> Delimiters -> Save.
        let cancel_focus = ctx.memory(|mem| mem.focused()).expect("Cancel focus");
        let mut tab_cycle = Vec::new();
        for _ in 0..4 {
            let _ = run_ui_pass_frame(
                &ctx,
                &mut app,
                vec![matrix_modal_key_event(egui::Key::Tab, false)],
            );
            tab_cycle.push(ctx.memory(|mem| mem.focused()).expect("Tab focus"));
        }
        assert_ne!(tab_cycle[0], cancel_focus);
        assert_ne!(tab_cycle[1], tab_cycle[0]);
        assert_ne!(tab_cycle[2], tab_cycle[1]);
        assert_ne!(tab_cycle[3], cancel_focus);

        // Tab moves from Save -> Cancel, then ArrowLeft moves back to Save and Enter inserts 3x2.
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Tab, false)],
        );
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(cancel_focus));
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::ArrowLeft, false)],
        );
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![matrix_modal_key_event(egui::Key::Enter, false)],
        );
        assert!(app.matrix_dialog.is_none());
        let math = app.editor.math();
        let table = math
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap();
        assert_eq!(table.children.len(), 3);
        assert_eq!(table.children[0].children.len(), 2);
    }
}

#[test]
fn trailing_empty_canvas_click_stays_in_active_non_fence_row_and_exits_closed_fence() {
    let ctx = egui::Context::default();
    let mut app = super::helpers::app();
    app.insert_template(r"\sum\limits_{#?}^{#?} #?");
    app.handle_canvas_text("i=1");
    app.editor.move_caret(Move::NextPlaceholder, false);
    app.handle_canvas_text("n");
    app.editor.move_caret(Move::NextPlaceholder, false);
    app.handle_canvas_text("f(x_n");
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let rendered = app.rendered.as_ref().expect("rendered sum equation");
    let scale = app.zoom * 96.0 / 72.0;
    let origin = Pos2::new(40.0, 40.0);
    let empty_right_pos = origin
        + Vec2::new(
            (rendered.preview.preview.width_pt + 24.0) * scale,
            rendered.preview.preview.height_pt * 0.5 * scale,
        );
    let caret = app
        .hit_test_caret(empty_right_pos, origin, scale)
        .expect("trailing caret");
    let body_id = app.editor.root().children[0].children[1].id;
    assert_eq!(caret.node, body_id);
    app.editor.set_caret(caret, false);
    app.handle_canvas_text(")");
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let body = &app.editor.math().children[0].children[1];
    assert_eq!(
        body.children
            .iter()
            .map(|child| child.tag.as_str())
            .collect::<Vec<_>>(),
        vec!["mi", "mo", "msub", "mo"]
    );
    assert_eq!(body.children[1].text, "(");
    assert_eq!(body.children[3].text, ")");

    let open_id = app.editor.root().children[0].children[1].children[1].id;
    let close_id = app.editor.root().children[0].children[1].children[3].id;
    let open_region = app.hit_region(open_id).expect("open paren hit");
    let close_region = app.hit_region(close_id).expect("close paren hit");
    assert!(
        (open_region.height - close_region.height).abs() < 0.05,
        "expected matching '(' and ')' heights, got open={}, close={}",
        open_region.height,
        close_region.height
    );

    // Clicking empty space to the right of a closed `\left(...\right)` places caret outside the fence.
    app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">(</mo><mrow><mi>x</mi></mrow><mo stretchy="true" form="postfix">)</mo></mrow></math>"#,
        None,
        None,
    );
    app.sync_render(&ctx);
    let fence_rendered = app.rendered.as_ref().expect("rendered fence");
    let after_fence_pos = origin
        + Vec2::new(
            (fence_rendered.preview.preview.width_pt + 24.0) * scale,
            fence_rendered.preview.preview.height_pt * 0.5 * scale,
        );
    let outside_caret = app
        .hit_test_caret(after_fence_pos, origin, scale)
        .expect("caret after closed fence");
    assert_eq!(
        outside_caret,
        Caret {
            node: app.editor.root().id,
            offset: 1,
        }
    );
}

#[test]
fn left_command_completion_suggests_all_fences_and_places_caret_inside_slot() {
    use egui::Key;

    let mut app = super::helpers::app();
    type_canvas(&mut app, r"\left");
    let command_list =
        commands::suggestions(&app.command_input.as_ref().expect("open command input").name);
    assert_eq!(command_list[0].name, r"left( \right)");
    assert!(command_list.iter().any(|cmd| cmd.name == r"left[ \right]"));
    assert!(command_list
        .iter()
        .any(|cmd| cmd.name == r"left\{ \right\}"));

    // Pressing Enter on `\left` inserts `\left( #? \right)` and places caret inside the placeholder.
    assert!(app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    assert!(app.command_input.is_none());
    type_canvas(&mut app, "x");
    assert_eq!(app.latex, r"\left( x \right)");

    // ArrowDown on `\left` picks `\left[ \right]` and places caret inside the bracket slot.
    let mut bracket_app = super::helpers::app();
    type_canvas(&mut bracket_app, r"\left");
    assert!(bracket_app.handle_command_key(Key::ArrowDown, egui::Modifiers::NONE));
    assert!(bracket_app.handle_command_key(Key::Enter, egui::Modifiers::NONE));
    type_canvas(&mut bracket_app, "z");
    assert_eq!(bracket_app.latex, r"\left[ z \right]");

    // Typing `\left(` still keeps fence suggestions and places caret inside the new fence slot on Enter.
    let mut paren_app = super::helpers::app();
    type_canvas(&mut paren_app, r"\left(");
    assert!(paren_app
        .command_input
        .as_ref()
        .is_some_and(|input| input.is_command_prefix()));
    assert!(paren_app.commit_command(true));
    type_canvas(&mut paren_app, "y");
    assert_eq!(paren_app.latex, r"\left( y \right)");

    // Typing a full custom `\left(x+1\right)` expression parses as raw LaTeX rather than empty template.
    let mut custom_app = super::helpers::app();
    type_canvas(&mut custom_app, r"\left(x+1\right)");
    assert!(custom_app.commit_command(true));
    assert_eq!(custom_app.latex, r"\left( x+1 \right)");

    // Rendering the scrollable `\left` suggestion popup works cleanly.
    let ctx = egui::Context::default();
    let mut ui_app = super::helpers::app();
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

fn step_popup_frame(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    *time += 1.0 / 60.0;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            time: Some(*time),
            predicted_dt: 1.0 / 60.0,
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn settle_popup_frames(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    frames: usize,
) -> egui::FullOutput {
    let mut out = step_popup_frame(ctx, app, time, vec![]);
    for _ in 1..frames {
        out = step_popup_frame(ctx, app, time, vec![]);
    }
    out
}

fn suggestion_visible_y(output: &egui::FullOutput, needle: &str) -> Option<f32> {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text().contains(needle) => {
                let rect = clipped.shape.visual_bounding_rect();
                if rect.bottom() > clipped.clip_rect.top() + 1.0
                    && rect.top() < clipped.clip_rect.bottom() - 1.0
                {
                    Some(rect.center().y)
                } else {
                    None
                }
            }
            _ => None,
        })
}

fn wheel_suggestion_list(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    list_pos: Pos2,
    delta_y: f32,
) -> egui::FullOutput {
    let mut out = step_popup_frame(
        ctx,
        app,
        time,
        vec![
            egui::Event::PointerMoved(list_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, delta_y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    for _ in 0..25 {
        out = step_popup_frame(ctx, app, time, vec![egui::Event::PointerMoved(list_pos)]);
    }
    out
}

fn key_press_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn command_popup_preserves_manual_wheel_scroll_and_auto_scrolls_only_on_open_edit_or_arrows() {
    use egui::Key;

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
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

    // Wheel down, press Tab to complete selected suggestion, and verify auto-scroll.
    let scrolled_before_tab = wheel_suggestion_list(&ctx, &mut app, &mut time, list_pos, -2000.0);
    assert!(suggestion_visible_y(&scrolled_before_tab, "Parentheses").is_none());
    let _ = step_popup_frame(&ctx, &mut app, &mut time, vec![key_press_event(Key::Tab)]);
    let after_tab = settle_popup_frames(&ctx, &mut app, &mut time, 25);
    assert!(
        suggestion_visible_y(&after_tab, "Parentheses").is_some(),
        "Tab completion should scroll back to focused row"
    );

    // Wheel down, close popup with Esc, reopen with `\left`, and verify stale scroll offset resets.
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
fn canvas_preview_and_geometry_ignore_output_font_size() {
    let ctx = egui::Context::default();
    let xml = "<math><mfrac><msup><mi>x</mi><mn>2</mn></msup><mrow/></mfrac></math>";
    for session in [None, Some("office".to_owned())] {
        for zoom in [1.5, 2.0, 4.0] {
            let mut app = super::helpers::app();
            app.session = session.clone();
            app.zoom = zoom;
            assert!(app.load_math(xml, None, Some(12.0)));
            app.sync_render(&ctx);
            let rendered = app.rendered.as_ref().unwrap();
            let before = Rendered {
                image: rendered.image.clone(),
                preview: rendered.preview.clone(),
                placeholders: rendered.placeholders.clone(),
            };
            let origin = Pos2::new(20.0, 30.0);
            let scale = zoom * 96.0 / 72.0;
            let caret_before = app.caret_rect(origin, scale);
            let caret_font_before = app.caret_font_pt(app.editor.caret().node);
            assert!(!before.placeholders.is_empty());
            app.font_pt = 36.0;
            app.mark_canvas_changed();
            app.sync_render(&ctx);
            assert!(app.is_dirty());
            assert_eq!(app.font_pt, 36.0);
            let after = app.rendered.as_ref().unwrap();
            assert_eq!(before.image, after.image);
            assert_eq!(
                before.preview.preview.width_pt,
                after.preview.preview.width_pt
            );
            assert_eq!(
                before.preview.preview.height_pt,
                after.preview.preview.height_pt
            );
            assert_eq!(caret_before, app.caret_rect(origin, scale));
            assert_eq!(
                caret_font_before,
                app.caret_font_pt(app.editor.caret().node)
            );
            for (previous, current) in before.preview.regions.iter().zip(&after.preview.regions) {
                assert_eq!(previous.carets, current.carets);
                assert_eq!(
                    (previous.x, previous.y, previous.width, previous.height),
                    (current.x, current.y, current.width, current.height)
                );
            }
            assert!(app.load_math(xml, None, Some(36.0)));
            app.sync_render(&ctx);
            assert_eq!(before.image, app.rendered.as_ref().unwrap().image);
        }
    }
}

#[test]
fn caret_after_wrapped_dfrac_stays_on_main_baseline_across_omml_and_mtef_roundtrips() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);
    let parsed = eqntide::service::parse_latex_to_mathml(r"\dfrac{1}{2}").unwrap();
    let direct_wrapped = MathNode::parse(
        r#"<math><mrow><mfrac displaystyle="true"><mn>1</mn><mn>2</mn></mfrac></mrow></math>"#,
    )
    .unwrap();
    let omml_roundtrip =
        eqntide::omml::omml_to_mathml(&eqntide::omml::mathml_to_omml(&parsed).unwrap()).unwrap();
    let mtef_bytes = eqntide::mathml_to_mtef_bytes(&parsed).unwrap();
    let mtef_roundtrip = eqntide::mtef_to_mathml(&eqntide::mtef::build_mtef(&mtef_bytes))
        .expect("decode MTEF dfrac");

    for (label, math) in [
        ("direct wrapped <math><mrow><mfrac>", direct_wrapped),
        ("OMML round-trip", omml_roundtrip),
        ("MTEF round-trip", mtef_roundtrip),
    ] {
        let mut app = super::helpers::app();
        assert!(app.load_math(&math.to_xml(), None, None), "{label}");
        app.sync_render(&ctx);
        let scale = app.zoom * 96.0 / 72.0;

        // Navigate right past the fraction to the trailing stop.
        app.editor.move_caret(Move::End, false);
        let caret_rect = app
            .caret_rect(origin, scale)
            .unwrap_or_else(|| panic!("{label}: missing trailing caret_rect"));

        let root_region = app
            .hit_region(app.editor.root().id)
            .expect("root HitRegion");
        fn find_tag<'a>(
            node: &'a eqntide_editor::Node,
            tag: &str,
        ) -> Option<&'a eqntide_editor::Node> {
            if node.tag == tag {
                return Some(node);
            }
            node.children.iter().find_map(|child| find_tag(child, tag))
        }
        let frac_node = find_tag(app.editor.root(), "mfrac").unwrap_or_else(|| {
            panic!(
                "{label}: missing <mfrac> node in {}",
                app.editor.math().to_xml()
            )
        });
        let num_region = app
            .hit_region(frac_node.children[0].id)
            .expect("numerator HitRegion");
        let den_region = app
            .hit_region(frac_node.children[1].id)
            .expect("denominator HitRegion");

        let main_baseline_screen = origin.y + root_region.baseline * scale;
        let num_baseline_screen = origin.y + num_region.baseline * scale;
        let den_baseline_screen = origin.y + den_region.baseline * scale;
        let caret_mid_y = caret_rect.center().y;
        let expected_top = origin.y + (root_region.baseline - 0.85 * CANVAS_FONT_PT) * scale;
        let expected_bottom = origin.y + (root_region.baseline + 0.20 * CANVAS_FONT_PT) * scale;

        assert!(
            (caret_rect.top() - expected_top).abs() < 1.5
                && (caret_rect.bottom() - expected_bottom).abs() < 1.5,
            "{label}: trailing caret [{}, {}] must align with main baseline band [{expected_top}, {expected_bottom}] (main={main_baseline_screen}, num={num_baseline_screen}, den={den_baseline_screen})",
            caret_rect.top(),
            caret_rect.bottom()
        );
        assert!(
            caret_mid_y > num_baseline_screen && caret_mid_y < den_baseline_screen,
            "{label}: caret center y ({caret_mid_y}) must lie between numerator ({num_baseline_screen}) and denominator ({den_baseline_screen})"
        );
        let frac_region = app.hit_region(frac_node.id).expect("fraction HitRegion");
        assert!(
            caret_rect.left() >= origin.x + (frac_region.x + frac_region.width - 1.0) * scale,
            "{label}: trailing caret x ({}) must sit to the right of fraction bar ({})",
            caret_rect.left(),
            origin.x + (frac_region.x + frac_region.width) * scale
        );
    }

    // Verify `hit_region` fallback baseline merging prefers the shallowest matching descendant.
    let mut fallback_app = super::helpers::app();
    assert!(fallback_app.load_math(
        "<math><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>x</mi></mrow></math>",
        None,
        None,
    ));
    fallback_app.sync_render(&ctx);
    let mrow_id = fallback_app.editor.root().children[0].id;
    let x_id = fallback_app.editor.root().children[0].children[1].id;
    let num_id = fallback_app.editor.root().children[0].children[0].children[0].id;
    let x_baseline = fallback_app.hit_region(x_id).unwrap().baseline;
    let num_baseline = fallback_app.hit_region(num_id).unwrap().baseline;
    // Remove the exact `[0]` hit region to exercise fallback merging directly.
    fallback_app
        .rendered
        .as_mut()
        .unwrap()
        .preview
        .regions
        .retain(|region| region.path != [0]);
    let merged_mrow = fallback_app
        .hit_region(mrow_id)
        .expect("merged fallback HitRegion");
    assert!(
        (merged_mrow.baseline - x_baseline).abs() < 0.05
            && (merged_mrow.baseline - num_baseline).abs() > 2.0,
        "fallback merged baseline ({}) must pick shallowest descendant ({x_baseline}) instead of deep numerator ({num_baseline})",
        merged_mrow.baseline
    );
}

#[test]
fn caret_before_zero_hit_sibling_resolves_from_adjacent_visible_sibling() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);

    // 1. Single-sided fence `\left\{ x \right.` with empty postfix `<mo>`
    let mut fence_app = super::helpers::app();
    assert!(fence_app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">{</mo><mi>x</mi><mo stretchy="true" form="postfix"></mo></mrow></math>"#,
        None,
        None,
    ));
    fence_app.sync_render(&ctx);
    let scale = fence_app.zoom * 96.0 / 72.0;
    let fence_row_id = fence_app.editor.root().children[0].id;
    let x_id = fence_app.editor.root().children[0].children[1].id;
    let x_region = fence_app.hit_region(x_id).expect("x region");
    let fence_region = fence_app.hit_region(fence_row_id).expect("fence region");
    fence_app.editor.set_caret(
        Caret {
            node: fence_row_id,
            offset: 2,
        },
        false,
    );
    let caret_rect = fence_app.caret_rect(origin, scale).expect("caret rect");
    let caret_x_pt = (caret_rect.left() - origin.x) / scale;
    assert!(
        (caret_x_pt - (x_region.x + x_region.width)).abs() < 0.25,
        "caret before empty postfix delimiter ({caret_x_pt}) must resolve to x right edge ({}), not row left ({})",
        x_region.x + x_region.width,
        fence_region.x
    );

    // 2. `\begin{cases}` with empty postfix `<mo>` after `<mtable>`
    let mut cases_app = super::helpers::app();
    assert!(cases_app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">{</mo><mtable><mtr><mtd><mi>x</mi></mtd></mtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable><mo stretchy="true" form="postfix"></mo></mrow></math>"#,
        None,
        None,
    ));
    cases_app.sync_render(&ctx);
    let cases_scale = cases_app.zoom * 96.0 / 72.0;
    let cases_row_id = cases_app.editor.root().children[0].id;
    let table_id = cases_app.editor.root().children[0].children[1].id;
    let table_region = cases_app.hit_region(table_id).expect("table region");
    cases_app.editor.set_caret(
        Caret {
            node: cases_row_id,
            offset: 2,
        },
        false,
    );
    let cases_caret = cases_app
        .caret_rect(origin, cases_scale)
        .expect("cases caret rect");
    let cases_caret_x = (cases_caret.left() - origin.x) / cases_scale;
    assert!(
        (cases_caret_x - (table_region.x + table_region.width)).abs() < 0.25,
        "caret before empty cases delimiter ({cases_caret_x}) must resolve to table right edge ({})",
        table_region.x + table_region.width
    );

    // 3. OMML function `<mrow><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi></mrow>`
    let mut fn_app = super::helpers::app();
    assert!(fn_app.load_math(
        "<math><mrow><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi></mrow></math>",
        None,
        None,
    ));
    fn_app.sync_render(&ctx);
    let fn_scale = fn_app.zoom * 96.0 / 72.0;
    let fn_row_id = fn_app.editor.root().children[0].id;
    let sin_id = fn_app.editor.root().children[0].children[0].id;
    let sin_region = fn_app.hit_region(sin_id).expect("sin region");
    fn_app.editor.set_caret(
        Caret {
            node: fn_row_id,
            offset: 1,
        },
        false,
    );
    let fn_caret = fn_app.caret_rect(origin, fn_scale).expect("fn caret rect");
    let fn_caret_x = (fn_caret.left() - origin.x) / fn_scale;
    assert!(
        (fn_caret_x - (sin_region.x + sin_region.width)).abs() < 0.25,
        "caret before invisible U+2061 ({fn_caret_x}) must resolve to sin right edge ({}), not row left ({})",
        sin_region.x + sin_region.width,
        sin_region.x
    );
}

#[test]
fn caret_font_pt_matches_math_context_scaling_and_selection_caret_x_exempts_nested_slots() {
    let ctx = egui::Context::default();
    let constants = eqntide::render::font::fonts().constants();
    let script_pt = CANVAS_FONT_PT * constants.script_percent_scale_down;
    let script_script_pt = CANVAS_FONT_PT * constants.script_script_percent_scale_down;

    // 1. Display/text fraction stays full size (including under `\sqrt` and nested fractions).
    let mut app = super::helpers::app();
    assert!(app.load_math(
        r#"<math><msqrt><mfrac><mn>1</mn><mfrac><mn>2</mn><mn>3</mn></mfrac></mfrac></msqrt></math>"#,
        None,
        None,
    ));
    let num_one_id = app.editor.root().children[0].children[0].children[0].id;
    let nested_two_id = app.editor.root().children[0].children[0].children[1].children[0].id;
    assert!((app.caret_font_pt(num_one_id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(nested_two_id) - CANVAS_FONT_PT).abs() < 0.05);

    // 2. Inline `displaystyle="false"` fraction and fraction inside superscript scale to `Script`.
    assert!(app.load_math(
        r#"<math><mfrac displaystyle="false"><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mfrac><mn>3</mn><mn>4</mn></mfrac></msup></math>"#,
        None,
        None,
    ));
    let inline_num_id = app.editor.root().children[0].children[0].id;
    let sup_frac_num_id = app.editor.root().children[1].children[1].children[0].id;
    assert!((app.caret_font_pt(inline_num_id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(sup_frac_num_id) - script_pt).abs() < 0.05);

    // 3. `<mroot>` degree uses `ScriptScript`, radicand stays full size.
    assert!(app.load_math(
        "<math><mroot><mi>x</mi><mn>3</mn></mroot></math>",
        None,
        None
    ));
    let radicand_id = app.editor.root().children[0].children[0].id;
    let degree_id = app.editor.root().children[0].children[1].id;
    assert!((app.caret_font_pt(radicand_id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(degree_id) - script_script_pt).abs() < 0.05);

    // 4. `<mmultiscripts>` scripts scale to `Script`, base stays full size.
    assert!(app.load_math(
        "<math><mmultiscripts><mi>X</mi><mi>b</mi><mi>a</mi><mprescripts/><mi>d</mi><mi>c</mi></mmultiscripts></math>",
        None,
        None,
    ));
    let multi = &app.editor.root().children[0];
    assert!((app.caret_font_pt(multi.children[0].id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[1].id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[2].id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[4].id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[5].id) - script_pt).abs() < 0.05);

    // 5. `<mstyle scriptlevel="...">` scales appropriately.
    assert!(app.load_math(
        r#"<math><mstyle scriptlevel="1"><mi>a</mi></mstyle><mstyle scriptlevel="2"><mi>b</mi></mstyle></math>"#,
        None,
        None,
    ));
    let level1_id = app.editor.root().children[0].children[0].id;
    let level2_id = app.editor.root().children[1].children[0].id;
    assert!((app.caret_font_pt(level1_id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(level2_id) - script_script_pt).abs() < 0.05);

    // 6. `selection_caret_x` exempts nested script and table slots so inner carets stay on their slot X.
    let origin = Pos2::new(40.0, 40.0);
    assert!(app.load_math(
        "<math><msup><mi>x</mi><mn>12</mn></msup><mo>+</mo><mi>y</mi></math>",
        None,
        None,
    ));
    app.sync_render(&ctx);
    let scale = app.zoom * 96.0 / 72.0;
    let sup_id = app.editor.root().children[0].children[1].id;
    let y_id = app.editor.root().children[2].id;
    app.editor.set_caret(
        Caret {
            node: y_id,
            offset: 1,
        },
        false,
    );
    app.editor.set_caret(
        Caret {
            node: sup_id,
            offset: 1,
        },
        true,
    );
    let sup_region = app.hit_region(sup_id).expect("sup region");
    let expected_inner_x = origin.x + sup_region.carets[1] * scale;
    let active_caret = app.caret_rect(origin, scale).expect("caret rect");
    assert!(
        (active_caret.left() - expected_inner_x).abs() < 0.5,
        "selection head inside superscript must stay at inner offset x ({expected_inner_x}), got {}",
        active_caret.left()
    );

    assert!(app.load_math(
        "<math><mtable><mtr><mtd><mi>ab</mi></mtd><mtd><mi>cd</mi></mtd></mtr></mtable><mo>+</mo><mi>z</mi></math>",
        None,
        None,
    ));
    app.sync_render(&ctx);
    let cell_cd_id = app.editor.root().children[0].children[0].children[1].children[0].id;
    let z_id = app.editor.root().children[2].id;
    app.editor.set_caret(
        Caret {
            node: z_id,
            offset: 1,
        },
        false,
    );
    app.editor.set_caret(
        Caret {
            node: cell_cd_id,
            offset: 1,
        },
        true,
    );
    let cell_region = app.hit_region(cell_cd_id).expect("cell region");
    let expected_cell_x = origin.x + cell_region.carets[1] * scale;
    let table_caret = app.caret_rect(origin, scale).expect("table caret rect");
    assert!(
        (table_caret.left() - expected_cell_x).abs() < 0.5,
        "selection head inside table cell must stay at cell offset x ({expected_cell_x}), got {}",
        table_caret.left()
    );
}

#[test]
fn deleting_inside_sqrt_renders_placeholder_box_and_positions_caret_under_vinculum() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);
    let mut app = super::helpers::app();
    assert!(app.load_math("<math><msqrt><mi>x</mi></msqrt></math>", None, None));
    app.sync_render(&ctx);

    let x_id = app.editor.root().children[0].children[0].id;
    app.editor.set_caret(
        Caret {
            node: x_id,
            offset: 1,
        },
        false,
    );
    app.editor.delete(true);
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let msqrt_node = &app.editor.root().children[0];
    assert_eq!(msqrt_node.tag, "msqrt");
    assert!(msqrt_node.children.is_empty());
    let msqrt_id = msqrt_node.id;
    assert_eq!(
        app.editor.caret(),
        Caret {
            node: msqrt_id,
            offset: 0,
        }
    );

    let rendered = app.rendered.as_ref().expect("rendered empty sqrt");
    let slot = rendered
        .placeholders
        .iter()
        .find(|placeholder| placeholder.path == [0, 0])
        .expect("empty <msqrt/> must inject a dashed placeholder box at [0, 0]");
    let msqrt_region = app.hit_region(msqrt_id).expect("msqrt region");
    assert!(
        slot.x > msqrt_region.x + 2.0,
        "placeholder ({}) must sit to the right of the radical hook ({})",
        slot.x,
        msqrt_region.x
    );

    let scale = app.zoom * 96.0 / 72.0;
    let caret_rect = app
        .caret_rect(origin, scale)
        .expect("sqrt placeholder caret");
    let slot_left = origin.x + slot.x * scale;
    let slot_right = origin.x + (slot.x + slot.width) * scale;
    let slot_top = origin.y + slot.y * scale;
    let slot_bottom = origin.y + (slot.y + slot.height) * scale;
    assert!(
        caret_rect.left() >= slot_left && caret_rect.left() <= slot_right,
        "caret x ({}) must sit inside placeholder [{slot_left}, {slot_right}] rather than over radical hook",
        caret_rect.left()
    );
    assert!(
        caret_rect.top() >= slot_top && caret_rect.bottom() <= slot_bottom,
        "caret y [{}, {}] must sit inside placeholder [{slot_top}, {slot_bottom}]",
        caret_rect.top(),
        caret_rect.bottom()
    );

    // Clicking the placeholder lands inside `<msqrt>` and typing restores `\sqrt{y}`.
    let click_pos = Pos2::new(
        (slot_left + slot_right) * 0.5,
        (slot_top + slot_bottom) * 0.5,
    );
    let clicked = app
        .hit_test_caret(click_pos, origin, scale)
        .expect("click empty sqrt placeholder");
    assert_eq!(
        clicked,
        Caret {
            node: msqrt_id,
            offset: 0,
        }
    );
    app.editor.set_caret(clicked, false);
    app.handle_canvas_text("y");
    assert_eq!(app.editor.math().to_latex(), r"\sqrt{y}");
}

#[test]
fn hit_test_caret_canonicalizes_fences_structural_gaps_and_margin_clicks() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(60.0, 40.0);

    // 1. Clicking stretchy fence delimiters maps to canonical outside/inside boundary stops.
    let mut fence_app = super::helpers::app();
    assert!(fence_app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">(</mo><mi>x</mi><mo stretchy="true" form="postfix">)</mo></mrow></math>"#,
        None,
        None,
    ));
    fence_app.sync_render(&ctx);
    let scale = fence_app.zoom * 96.0 / 72.0;
    let root_id = fence_app.editor.root().id;
    let open_id = fence_app.editor.root().children[0].children[0].id;
    let x_id = fence_app.editor.root().children[0].children[1].id;
    let close_id = fence_app.editor.root().children[0].children[2].id;
    let open_region = fence_app.hit_region(open_id).expect("open paren region");
    let close_region = fence_app.hit_region(close_id).expect("close paren region");

    let click_pt = |pt_x: f32, pt_y: f32| origin + Vec2::new(pt_x * scale, pt_y * scale);
    let open_left = fence_app
        .hit_test_caret(
            click_pt(
                open_region.x + open_region.width * 0.2,
                open_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("open left");
    let open_right = fence_app
        .hit_test_caret(
            click_pt(
                open_region.x + open_region.width * 0.8,
                open_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("open right");
    let close_left = fence_app
        .hit_test_caret(
            click_pt(
                close_region.x + close_region.width * 0.2,
                close_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("close left");
    let close_right = fence_app
        .hit_test_caret(
            click_pt(
                close_region.x + close_region.width * 0.8,
                close_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("close right");

    assert_eq!(
        open_left,
        Caret {
            node: root_id,
            offset: 0
        }
    );
    assert_eq!(
        open_right,
        Caret {
            node: x_id,
            offset: 0
        }
    );
    assert_eq!(
        close_left,
        Caret {
            node: x_id,
            offset: 1
        }
    );
    assert_eq!(
        close_right,
        Caret {
            node: root_id,
            offset: 1
        }
    );
    for caret in [open_left, open_right, close_left, close_right] {
        assert!(fence_app.editor.is_canonical_caret(caret));
    }

    // 2. Clicking structural container gaps resolves to a valid canonical stop (never the container).
    let structural_cases = [
        (
            "mfrac bar",
            "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>",
            vec![0],
        ),
        (
            "mtable gutter",
            "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></math>",
            vec![0],
        ),
        (
            "mroot hook",
            "<math><mroot><mi>x</mi><mn>3</mn></mroot></math>",
            vec![0],
        ),
        (
            "msup gap",
            "<math><msup><mi>x</mi><mn>2</mn></msup></math>",
            vec![0],
        ),
        (
            "msub gap",
            "<math><msub><mi>x</mi><mn>0</mn></msub></math>",
            vec![0],
        ),
        (
            "msubsup gap",
            "<math><msubsup><mi>x</mi><mn>0</mn><mn>2</mn></msubsup></math>",
            vec![0],
        ),
        (
            "menclose border",
            r#"<math><menclose notation="box"><mi>x</mi></menclose></math>"#,
            vec![0],
        ),
        (
            "mstyle wrapper",
            r#"<math><mstyle displaystyle="true"><mi>x</mi></mstyle></math>"#,
            vec![0],
        ),
        (
            "mspace gap",
            r#"<math><mi>a</mi><mspace width="1em"/><mi>b</mi></math>"#,
            vec![1],
        ),
    ];

    for (label, xml, container_path) in structural_cases {
        let mut struct_app = super::helpers::app();
        assert!(struct_app.load_math(xml, None, None), "{label}");
        struct_app.sync_render(&ctx);
        let struct_scale = struct_app.zoom * 96.0 / 72.0;
        let container_id = struct_app
            .editor
            .id_at_path(&container_path)
            .unwrap_or_else(|| panic!("{label}: missing container id"));
        let container_region = struct_app
            .hit_region(container_id)
            .unwrap_or_else(|| panic!("{label}: missing container region"));
        // Probe multiple points across the structural box (top-left border, center, bottom-right border).
        for (fx, fy) in [(0.05, 0.5), (0.5, 0.5), (0.5, 0.05), (0.95, 0.5)] {
            let click_pos = origin
                + Vec2::new(
                    (container_region.x + container_region.width * fx) * struct_scale,
                    (container_region.y + container_region.height * fy) * struct_scale,
                );
            let caret = struct_app
                .hit_test_caret(click_pos, origin, struct_scale)
                .unwrap_or_else(|| panic!("{label}: click ({fx}, {fy}) returned None"));
            let target = struct_app.editor.node(caret.node).expect("valid node");
            assert!(
                !target.is_fence_delimiter(),
                "{label}: click must not land on fence delimiter"
            );
            assert!(
                target.is_token() || target.is_row(),
                "{label}: click must land on editable token/row, got <{}>",
                target.tag
            );
            assert_ne!(
                caret.node, container_id,
                "{label}: click must not linger on structural container <{}>",
                target.tag
            );
        }
    }

    // Clicking the evaluation bar `|` redirects to an editable stop (never `<mo>|</mo>`).
    let mut eval_app = super::helpers::app();
    assert!(eval_app.load_math(
        "<math><mi>x</mi><msubsup><mo>|</mo><mn>0</mn><mn>1</mn></msubsup></math>",
        None,
        None,
    ));
    eval_app.sync_render(&ctx);
    let eval_scale = eval_app.zoom * 96.0 / 72.0;
    let bar_id = eval_app.editor.root().children[1].children[0].id;
    let bar_region = eval_app.hit_region(bar_id).expect("eval bar region");
    let bar_click = origin
        + Vec2::new(
            (bar_region.x + bar_region.width * 0.5) * eval_scale,
            bar_region.baseline * eval_scale,
        );
    let bar_caret = eval_app
        .hit_test_caret(bar_click, origin, eval_scale)
        .expect("eval bar click");
    assert_ne!(bar_caret.node, bar_id);
    assert!(eval_app.editor.is_canonical_caret(bar_caret));

    // 3. Left-margin clicks map to the leading canonical stop; right-margin clicks map to trailing.
    let mut margin_app = super::helpers::app();
    assert!(margin_app.load_math("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>", None, None));
    margin_app.sync_render(&ctx);
    let margin_scale = margin_app.zoom * 96.0 / 72.0;
    let root_region = margin_app
        .hit_region(margin_app.editor.root().id)
        .expect("root region");
    let stops = margin_app.editor.canonical_stops();

    let left_margin = Pos2::new(
        origin.x + (root_region.x - 18.0) * margin_scale,
        origin.y + root_region.baseline * margin_scale,
    );
    let right_margin = Pos2::new(
        origin.x + (root_region.x + root_region.width + 18.0) * margin_scale,
        origin.y + root_region.baseline * margin_scale,
    );
    assert_eq!(
        margin_app.hit_test_caret(left_margin, origin, margin_scale),
        stops.first().copied(),
        "left-margin click must map to leading canonical stop"
    );
    assert_eq!(
        margin_app.hit_test_caret(right_margin, origin, margin_scale),
        stops.last().copied(),
        "right-margin click must map to trailing canonical stop"
    );

    // 4. Exact containment (`0pt`) wins over `1pt` tolerance on deeper adjacent children.
    let mut exact_app = super::helpers::app();
    assert!(exact_app.load_math(
        "<math><mi>x</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac></math>",
        None,
        None,
    ));
    exact_app.sync_render(&ctx);
    let exact_scale = exact_app.zoom * 96.0 / 72.0;
    let plus_id = exact_app.editor.root().children[1].id;
    let plus_region = exact_app.hit_region(plus_id).expect("plus region");
    let inside_plus = origin
        + Vec2::new(
            (plus_region.x + plus_region.width * 0.9) * exact_scale,
            plus_region.baseline * exact_scale,
        );
    let plus_caret = exact_app
        .hit_test_caret(inside_plus, origin, exact_scale)
        .expect("inside plus click");
    assert_eq!(plus_caret.node, plus_id);
}

#[test]
fn vertical_navigation_anchors_on_caret_x_skips_fences_and_enters_closest_nested_level() {
    let ctx = egui::Context::default();

    // 1. Caret-x anchoring preserves horizontal alignment near right and left ends.
    let mut frac_app = super::helpers::app();
    assert!(frac_app.load_math(
        "<math><mfrac><mi>abcdef</mi><mi>ghijkl</mi></mfrac></math>",
        None,
        None,
    ));
    frac_app.sync_render(&ctx);
    let num_id = frac_app.editor.root().children[0].children[0].id;
    let den_id = frac_app.editor.root().children[0].children[1].id;
    frac_app.editor.set_caret(
        Caret {
            node: num_id,
            offset: 5,
        },
        false,
    );
    frac_app.move_caret_vertically(true, false);
    assert_eq!(frac_app.editor.caret().node, den_id);
    assert!(
        frac_app.editor.caret().offset >= 4,
        "ArrowDown from right end of numerator must land near right end of denominator, got offset {}",
        frac_app.editor.caret().offset
    );

    frac_app.editor.set_caret(
        Caret {
            node: den_id,
            offset: 1,
        },
        false,
    );
    frac_app.move_caret_vertically(false, false);
    assert_eq!(frac_app.editor.caret().node, num_id);
    assert!(
        frac_app.editor.caret().offset <= 2,
        "ArrowUp from left end of denominator must land near left end of numerator, got offset {}",
        frac_app.editor.caret().offset
    );

    // 2. Nested fraction `\frac{a}{\frac{1}{2}}` enters vertically closest level first.
    let mut nested_down = super::helpers::app();
    assert!(nested_down.load_math(
        "<math><mfrac><mi>a</mi><mfrac><mn>1</mn><mn>2</mn></mfrac></mfrac></math>",
        None,
        None,
    ));
    nested_down.sync_render(&ctx);
    let top_a = nested_down.editor.root().children[0].children[0].id;
    let inner_1 = nested_down.editor.root().children[0].children[1].children[0].id;
    let inner_2 = nested_down.editor.root().children[0].children[1].children[1].id;
    nested_down.editor.set_caret(
        Caret {
            node: top_a,
            offset: 0,
        },
        false,
    );
    nested_down.move_caret_vertically(true, false);
    assert_eq!(
        nested_down.editor.caret().node,
        inner_1,
        "ArrowDown from `a` must enter vertically closer inner numerator `1`, not `2`"
    );
    nested_down.move_caret_vertically(true, false);
    assert_eq!(nested_down.editor.caret().node, inner_2);
    nested_down.move_caret_vertically(false, false);
    assert_eq!(nested_down.editor.caret().node, inner_1);
    nested_down.move_caret_vertically(false, false);
    assert_eq!(nested_down.editor.caret().node, top_a);

    // Symmetric upward entry: `\frac{\frac{1}{2}}{a}` from `a` enters `2` before `1`.
    let mut nested_up = super::helpers::app();
    assert!(nested_up.load_math(
        "<math><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>a</mi></mfrac></math>",
        None,
        None,
    ));
    nested_up.sync_render(&ctx);
    let up_inner_2 = nested_up.editor.root().children[0].children[0].children[1].id;
    let bot_a = nested_up.editor.root().children[0].children[1].id;
    nested_up.editor.set_caret(
        Caret {
            node: bot_a,
            offset: 0,
        },
        false,
    );
    nested_up.move_caret_vertically(false, false);
    assert_eq!(
        nested_up.editor.caret().node,
        up_inner_2,
        "ArrowUp from `a` must enter vertically closer inner denominator `2`, not `1`"
    );

    // 3. Vertical movement never lands on a `FenceDelimiter` token.
    let mut fenced_frac = super::helpers::app();
    assert!(fenced_frac.load_math(
        r#"<math><mfrac><mrow><mo stretchy="true" form="prefix">(</mo><mi>x</mi><mo stretchy="true" form="postfix">)</mo></mrow><mi>yyyyyy</mi></mfrac></math>"#,
        None,
        None,
    ));
    fenced_frac.sync_render(&ctx);
    let inner_x_id = fenced_frac.editor.root().children[0].children[0].children[1].id;
    let wide_den_id = fenced_frac.editor.root().children[0].children[1].id;
    fenced_frac.editor.set_caret(
        Caret {
            node: wide_den_id,
            offset: 0,
        },
        false,
    );
    fenced_frac.move_caret_vertically(false, false);
    let landed = fenced_frac.editor.caret();
    assert!(
        !fenced_frac
            .editor
            .node(landed.node)
            .unwrap()
            .is_fence_delimiter(),
        "ArrowUp must never land on a FenceDelimiter"
    );
    assert_eq!(landed.node, inner_x_id);

    // 4. `<mmultiscripts>` vertical navigation and visual selection ordering (prescripts -> base -> postscripts).
    let mut multi_app = super::helpers::app();
    assert!(multi_app.load_math(
        "<math><mmultiscripts><mi>X</mi><mi>b</mi><mi>a</mi><mprescripts/><mi>d</mi><mi>c</mi></mmultiscripts><mo>+</mo><mi>y</mi></math>",
        None,
        None,
    ));
    multi_app.sync_render(&ctx);
    let multi = &multi_app.editor.root().children[0];
    let post_sub_id = multi.children[1].id;
    let post_sup_id = multi.children[2].id;
    let pre_sub_id = multi.children[4].id;
    let pre_sup_id = multi.children[5].id;
    let origin = Pos2::new(40.0, 40.0);
    let multi_scale = multi_app.zoom * 96.0 / 72.0;

    // Selecting forward from prescript `d` to `+y` keeps the caret on the trailing right edge of `+y`,
    // and reversing from `y` into prescript `d` stays aligned with the inner prescript slot.
    let y_id = multi_app.editor.root().children[2].id;
    multi_app.editor.set_caret(
        Caret {
            node: pre_sub_id,
            offset: 0,
        },
        false,
    );
    multi_app.editor.set_caret(
        Caret {
            node: y_id,
            offset: 1,
        },
        true,
    );
    let sel_rect = multi_app
        .selection_rect(origin, multi_scale)
        .expect("selection rect from prescript to y");
    let fwd_caret = multi_app
        .caret_rect(origin, multi_scale)
        .expect("forward selection caret");
    assert!(
        (fwd_caret.left() - sel_rect.right()).abs() < 1.0,
        "forward selection from prescript to y must keep caret at selection right edge ({}), got {}",
        sel_rect.right(),
        fwd_caret.left()
    );

    multi_app.editor.set_caret(
        Caret {
            node: pre_sub_id,
            offset: 0,
        },
        false,
    );
    multi_app.move_caret_vertically(false, false);
    assert_eq!(multi_app.editor.caret().node, pre_sup_id);
    multi_app.move_caret_vertically(true, false);
    assert_eq!(multi_app.editor.caret().node, pre_sub_id);

    multi_app.editor.set_caret(
        Caret {
            node: post_sub_id,
            offset: 0,
        },
        false,
    );
    multi_app.move_caret_vertically(false, false);
    assert_eq!(multi_app.editor.caret().node, post_sup_id);
    multi_app.move_caret_vertically(true, false);
    assert_eq!(multi_app.editor.caret().node, post_sub_id);
}

#[test]
fn cross_layer_caret_invariant_sweep_across_structures_and_roundtrips() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(60.0, 50.0);

    enum CaseInput {
        Latex(&'static str),
        MathMl(&'static str),
    }

    let cases = [
        ("fraction", CaseInput::Latex(r"\frac{1}{2}")),
        ("dfrac", CaseInput::Latex(r"\dfrac{1}{2}")),
        ("nested fraction", CaseInput::Latex(r"\frac{a}{\frac{1}{2}}")),
        ("hat accent", CaseInput::Latex(r"\hat{x}")),
        ("vec accent", CaseInput::Latex(r"\vec{x}")),
        ("overline", CaseInput::Latex(r"\overline{AB}")),
        ("underbrace", CaseInput::Latex(r"\underbrace{AB}_{k}")),
        ("labeled right arrow", CaseInput::Latex(r"\xrightarrow{a}")),
        ("labeled arrow with sub/sup", CaseInput::Latex(r"\xleftarrow[b]{a}")),
        ("trailing eval bar", CaseInput::Latex(r"x|_{0}^{1}")),
        ("fenced eval bar", CaseInput::Latex(r"\left. x \right|_{0}^{1}")),
        ("function sin x", CaseInput::Latex(r"\sin x")),
        (
            "OMML function with U+2061",
            CaseInput::MathMl("<math><mrow><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi></mrow></math>"),
        ),
        ("single-sided fence", CaseInput::Latex(r"\left\{ x \right.")),
        (
            "cases environment",
            CaseInput::Latex(r"\begin{cases} x & 1 \\ y & 2 \end{cases}"),
        ),
        ("nth root", CaseInput::Latex(r"\sqrt[3]{x}")),
        (
            "mmultiscripts",
            CaseInput::MathMl(
                "<math><mmultiscripts><mi>X</mi><mi>b</mi><mi>a</mi><mprescripts/><mi>d</mi><mi>c</mi></mmultiscripts></math>",
            ),
        ),
        (
            "matrix table",
            CaseInput::Latex(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"),
        ),
        ("empty msqrt", CaseInput::MathMl("<math><msqrt/></math>")),
        (
            "empty wrapped mrow",
            CaseInput::MathMl("<math><mrow/></math>"),
        ),
        (
            "whitespace mtext",
            CaseInput::MathMl(
                "<math><mi>a</mi><mtext>\u{2009}</mtext><mtext>  </mtext><mi>b</mi></math>",
            ),
        ),
    ];

    for (label, input) in cases {
        let base_math = match input {
            CaseInput::Latex(latex) => eqntide::service::parse_latex_to_mathml(latex)
                .unwrap_or_else(|err| panic!("{label}: LaTeX parse failed: {err}")),
            CaseInput::MathMl(xml) => MathNode::parse(xml)
                .unwrap_or_else(|err| panic!("{label}: MathML parse failed: {err}")),
        };

        let mut variants: Vec<(&str, MathNode)> = vec![("direct", base_math.clone())];
        if let Ok(omml_elem) = eqntide::omml::mathml_to_omml(&base_math) {
            if let Ok(decoded) = eqntide::omml::omml_to_mathml(&omml_elem) {
                if !decoded.children.is_empty() {
                    variants.push(("OMML", decoded));
                }
            }
        }
        if let Ok(mtef_bytes) = eqntide::mathml_to_mtef_bytes(&base_math) {
            if let Some(decoded) = eqntide::mtef_to_mathml(&eqntide::mtef::build_mtef(&mtef_bytes))
            {
                if !decoded.children.is_empty() {
                    variants.push(("MTEF", decoded));
                }
            }
        }

        for (variant, math) in variants {
            let mut app = super::helpers::app();
            assert!(
                app.load_math(&math.to_xml(), None, None),
                "{label} ({variant}): load_math failed"
            );
            app.sync_render(&ctx);
            let scale = app.zoom * 96.0 / 72.0;
            let rendered = app
                .rendered
                .as_ref()
                .unwrap_or_else(|| panic!("{label} ({variant}): missing rendered preview"));
            let eq_w = rendered.preview.preview.width_pt * scale;
            let eq_h = rendered.preview.preview.height_pt * scale;

            // Initial caret must always be canonical.
            assert!(
                app.editor.is_canonical_caret(app.editor.caret()),
                "{label} ({variant}): initial caret {:?} is not canonical",
                app.editor.caret()
            );

            let stops = app.editor.canonical_stops();
            assert!(
                !stops.is_empty(),
                "{label} ({variant}): canonical_stops must not be empty"
            );

            // Forward and backward ArrowRight / ArrowLeft sweeps must traverse every stop once.
            app.editor.move_caret(Move::Home, false);
            let mut forward = vec![app.editor.caret()];
            for _ in 1..stops.len() {
                app.editor.move_caret(Move::Right, false);
                forward.push(app.editor.caret());
            }
            assert_eq!(
                forward, stops,
                "{label} ({variant}): ArrowRight sweep diverged from canonical_stops"
            );
            let mut backward = vec![app.editor.caret()];
            for _ in 1..stops.len() {
                app.editor.move_caret(Move::Left, false);
                backward.push(app.editor.caret());
            }
            backward.reverse();
            assert_eq!(
                backward, stops,
                "{label} ({variant}): ArrowLeft sweep did not reverse ArrowRight"
            );

            // Every canonical stop must have a valid HitRegion, non-origin caret_rect,
            // accurate baseline straddling, and valid click round-trip.
            for (stop_idx, &stop) in stops.iter().enumerate() {
                let stop_node = app
                    .editor
                    .node(stop.node)
                    .unwrap_or_else(|| panic!("{label} ({variant}): stop {stop_idx} missing node"));
                assert!(
                    !stop_node.is_fence_delimiter(),
                    "{label} ({variant}): canonical stop {stop_idx} landed on FenceDelimiter"
                );
                let stop_tag = stop_node.tag.clone();
                let is_placeholder = stop.node != app.editor.root().id
                    && stop_node.text.is_empty()
                    && stop_node.children.is_empty();
                let region = app.hit_region(stop.node).unwrap_or_else(|| {
                    panic!(
                        "{label} ({variant}): stop {stop_idx} ({stop:?}, <{stop_tag}>) has no HitRegion"
                    )
                });
                app.editor.set_caret(stop, false);
                let rect = app.caret_rect(origin, scale).unwrap_or_else(|| {
                    panic!("{label} ({variant}): stop {stop_idx} ({stop:?}) has no caret_rect")
                });
                assert!(
                    rect.left().is_finite()
                        && rect.top().is_finite()
                        && rect.height().is_finite()
                        && rect.height() >= 4.0,
                    "{label} ({variant}): stop {stop_idx} produced invalid caret_rect {rect:?}"
                );
                assert!(
                    rect.left() >= origin.x - 4.0 && rect.left() <= origin.x + eq_w + 6.0,
                    "{label} ({variant}): stop {stop_idx} ({stop:?}) caret x={} out of equation bounds [{}, {}]",
                    rect.left(),
                    origin.x,
                    origin.x + eq_w
                );
                assert!(
                    rect.bottom() >= origin.y - 4.0 && rect.top() <= origin.y + eq_h + 6.0,
                    "{label} ({variant}): stop {stop_idx} ({stop:?}) caret y=[{}, {}] out of equation bounds [{}, {}]",
                    rect.top(),
                    rect.bottom(),
                    origin.y,
                    origin.y + eq_h
                );
                if !is_placeholder {
                    let baseline_screen = origin.y + region.baseline * scale;
                    assert!(
                        rect.top() < baseline_screen && rect.bottom() > baseline_screen,
                        "{label} ({variant}): stop {stop_idx} ({stop:?}) caret [{}, {}] does not straddle baseline {baseline_screen}",
                        rect.top(),
                        rect.bottom()
                    );
                }
                if stop_idx > 0 && eq_w > 2.0 {
                    let dist_from_origin = (rect.min - origin).length();
                    assert!(
                        dist_from_origin > 0.5,
                        "{label} ({variant}): stop {stop_idx} ({stop:?}) teleported to canvas origin"
                    );
                }

                // Clicking at the rendered caret must always resolve to an editable token or row.
                let clicked = app
                    .hit_test_caret(rect.center(), origin, scale)
                    .unwrap_or_else(|| {
                        panic!(
                            "{label} ({variant}): hit_test_caret at stop {stop_idx} ({:?}) returned None",
                            rect.center()
                        )
                    });
                let clicked_node = app
                    .editor
                    .node(clicked.node)
                    .expect("clicked node must exist");
                assert!(
                    !clicked_node.is_fence_delimiter(),
                    "{label} ({variant}): click at stop {stop_idx} landed on FenceDelimiter"
                );
                assert!(
                    clicked_node.is_token() || clicked_node.is_row(),
                    "{label} ({variant}): click at stop {stop_idx} landed on structural <{}>",
                    clicked_node.tag
                );
                app.editor.set_caret(clicked, false);
                assert!(
                    app.caret_rect(origin, scale).is_some(),
                    "{label} ({variant}): clicked caret {clicked:?} failed to resolve caret_rect"
                );
            }
        }
    }
}

#[test]
fn embellishment_base_caret_height_fits_base_under_accent() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(60.0, 50.0);

    // 1. Over-accents (`\hat{x}`, `\vec{x}`, `\overline{AB}`): caret inside the base is strictly
    // shorter than the outside main-row caret and stays strictly below the over-accent top.
    for (label, latex) in [
        ("hat", r"\hat{x}"),
        ("vec", r"\vec{x}"),
        ("overline", r"\overline{AB}"),
    ] {
        let math = eqntide::service::parse_latex_to_mathml(latex).unwrap();
        let mut app = super::helpers::app();
        assert!(app.load_math(&math.to_xml(), None, None), "{label}");
        app.sync_render(&ctx);
        let scale = app.zoom * 96.0 / 72.0;

        app.editor.move_caret(Move::Home, false);
        let outside_before = app.caret_rect(origin, scale).expect("outside before");
        app.editor.move_caret(Move::End, false);
        let outside_after = app.caret_rect(origin, scale).expect("outside after");

        app.editor.move_caret(Move::Home, false);
        app.editor.move_caret(Move::Right, false);
        let inside_rect = app.caret_rect(origin, scale).expect("inside base");
        assert!(
            inside_rect.height() < outside_before.height() - 1.0
                && inside_rect.height() < outside_after.height() - 1.0,
            "{label}: caret height inside base ({}) must be strictly shorter than outside ({}, {})",
            inside_rect.height(),
            outside_before.height(),
            outside_after.height()
        );
        let mover_id = app.editor.root().children[0].id;
        let mover_region = app.hit_region(mover_id).expect("mover region");
        assert!(
            inside_rect.top() > origin.y + mover_region.y * scale + 0.5,
            "{label}: caret top inside base ({}) must stay strictly below over-accent top ({})",
            inside_rect.top(),
            origin.y + mover_region.y * scale
        );
    }

    // 2. Under-accents (`\underline{x}`, `\underbrace{AB}_{n}`): caret inside the base is strictly
    // shorter than outside and stays strictly above the underbar/underbrace.
    for (label, latex) in [
        ("underline", r"\underline{x}"),
        ("underbrace", r"\underbrace{AB}_{n}"),
    ] {
        let math = eqntide::service::parse_latex_to_mathml(latex).unwrap();
        let mut under_app = super::helpers::app();
        assert!(under_app.load_math(&math.to_xml(), None, None), "{label}");
        under_app.sync_render(&ctx);
        let under_scale = under_app.zoom * 96.0 / 72.0;

        under_app.editor.move_caret(Move::Home, false);
        let outside_before = under_app
            .caret_rect(origin, under_scale)
            .expect("outside before");
        under_app.editor.move_caret(Move::End, false);
        let outside_after = under_app
            .caret_rect(origin, under_scale)
            .expect("outside after");

        under_app.editor.move_caret(Move::Home, false);
        under_app.editor.move_caret(Move::Right, false);
        let inside_rect = under_app.caret_rect(origin, under_scale).expect("inside");
        let under_wrapper_id = under_app.editor.root().children[0].id;
        let under_wrapper = under_app
            .hit_region(under_wrapper_id)
            .expect("munder region");
        let base_region = under_app
            .hit_region(under_app.editor.caret().node)
            .expect("base region");
        assert!(
            inside_rect.height() < outside_before.height() - 1.0
                && inside_rect.height() < outside_after.height() - 1.0,
            "{label}: inside caret height ({}) must be strictly shorter than outside ({}, {})",
            inside_rect.height(),
            outside_before.height(),
            outside_after.height()
        );
        let underbar_top_approx =
            origin.y + (base_region.y + base_region.height + 0.05 * CANVAS_FONT_PT) * under_scale;
        assert!(
            inside_rect.bottom() < underbar_top_approx
                && inside_rect.bottom()
                    < origin.y + (under_wrapper.y + under_wrapper.height) * under_scale - 1.0,
            "{label}: inside caret bottom ({}) must stay strictly above underbar/underbrace ({underbar_top_approx})",
            inside_rect.bottom()
        );
    }

    // 3. `\widehat{ABC}` (both standalone and token-adjacent `a\widehat{ABC}b`): outside carets
    // expand vertically to cover the `\widehat` roof, while inside carets stay neatly under it.
    let widehat_math = eqntide::service::parse_latex_to_mathml(r"\widehat{ABC}").unwrap();
    let mut widehat_app = super::helpers::app();
    assert!(widehat_app.load_math(&widehat_math.to_xml(), None, None));
    widehat_app.sync_render(&ctx);
    let widehat_scale = widehat_app.zoom * 96.0 / 72.0;
    let widehat_mover_id = widehat_app.editor.root().children[0].id;
    let widehat_mover_region = widehat_app
        .hit_region(widehat_mover_id)
        .expect("widehat mover region");
    let widehat_roof_top = origin.y + widehat_mover_region.y * widehat_scale;

    widehat_app.editor.move_caret(Move::Home, false);
    let widehat_before = widehat_app
        .caret_rect(origin, widehat_scale)
        .expect("widehat before");
    widehat_app.editor.move_caret(Move::End, false);
    let widehat_after = widehat_app
        .caret_rect(origin, widehat_scale)
        .expect("widehat after");
    widehat_app.editor.move_caret(Move::Home, false);
    widehat_app.editor.move_caret(Move::Right, false);
    let widehat_inside = widehat_app
        .caret_rect(origin, widehat_scale)
        .expect("widehat inside");

    assert!(
        widehat_before.top() <= widehat_roof_top + 0.5
            && widehat_after.top() <= widehat_roof_top + 0.5,
        "outside \\widehat{{ABC}} carets ({}, {}) must reach at least the mover roof ({widehat_roof_top})",
        widehat_before.top(),
        widehat_after.top()
    );
    assert!(
        widehat_inside.top() > widehat_roof_top + 0.5
            && widehat_inside.height() < widehat_before.height() - 1.0
            && widehat_inside.height() < widehat_after.height() - 1.0,
        "inside \\widehat{{ABC}} caret (top={}, h={}) must stay below roof ({widehat_roof_top}) and shorter than outside ({}, {})",
        widehat_inside.top(),
        widehat_inside.height(),
        widehat_before.height(),
        widehat_after.height()
    );

    // Token-adjacent stops in `a\widehat{ABC}b` (`a|\widehat{ABC}b` and `a\widehat{ABC}|b`).
    let adj_math = eqntide::service::parse_latex_to_mathml(r"a\widehat{ABC}b").unwrap();
    let mut adj_app = super::helpers::app();
    assert!(adj_app.load_math(&adj_math.to_xml(), None, None));
    adj_app.sync_render(&ctx);
    let adj_scale = adj_app.zoom * 96.0 / 72.0;
    let adj_a_id = adj_app.editor.root().children[0].id;
    let adj_mover_id = adj_app.editor.root().children[1].id;
    let adj_b_id = adj_app.editor.root().children[2].id;
    let adj_mover_region = adj_app
        .hit_region(adj_mover_id)
        .expect("adj widehat mover region");
    let adj_roof_top = origin.y + adj_mover_region.y * adj_scale;

    adj_app.editor.set_caret(
        Caret {
            node: adj_a_id,
            offset: 1,
        },
        false,
    );
    let adj_before = adj_app
        .caret_rect(origin, adj_scale)
        .expect("caret after a before widehat");
    adj_app.editor.set_caret(
        Caret {
            node: adj_b_id,
            offset: 0,
        },
        false,
    );
    let adj_after = adj_app
        .caret_rect(origin, adj_scale)
        .expect("caret before b after widehat");
    assert!(
        adj_before.top() <= adj_roof_top + 0.5 && adj_after.top() <= adj_roof_top + 0.5,
        "token-adjacent carets around \\widehat{{ABC}} ({}, {}) must expand to cover roof ({adj_roof_top})",
        adj_before.top(),
        adj_after.top()
    );

    // 4. Normal flat `ABC` uses balanced `0.85 / 0.20` caret ratios (top clearly above cap height).
    let mut flat_app = super::helpers::app();
    assert!(flat_app.load_math("<math><mi>A</mi><mi>B</mi><mi>C</mi></math>", None, None));
    flat_app.sync_render(&ctx);
    let flat_scale = flat_app.zoom * 96.0 / 72.0;
    flat_app.editor.move_caret(Move::End, false);
    let flat_c_id = flat_app.editor.root().children[2].id;
    let flat_c_region = flat_app.hit_region(flat_c_id).expect("C region");
    let flat_caret = flat_app.caret_rect(origin, flat_scale).expect("flat caret");
    let flat_expected_top =
        origin.y + (flat_c_region.baseline - 0.85 * CANVAS_FONT_PT) * flat_scale;
    let flat_expected_bottom =
        origin.y + (flat_c_region.baseline + 0.20 * CANVAS_FONT_PT) * flat_scale;
    assert!(
        (flat_caret.top() - flat_expected_top).abs() < 0.5
            && (flat_caret.bottom() - flat_expected_bottom).abs() < 0.5,
        "flat ABC caret [{}, {}] must match 0.85/0.20 ratios [{flat_expected_top}, {flat_expected_bottom}]",
        flat_caret.top(),
        flat_caret.bottom()
    );
    assert!(
        flat_caret.top() < origin.y + flat_c_region.y * flat_scale - 0.5,
        "flat ABC caret top ({}) must rise clearly above cap height ({})",
        flat_caret.top(),
        origin.y + flat_c_region.y * flat_scale
    );

    // 5. Labeled arrows (`\xrightarrow{a}`) are excluded from embellishment-base shrinking
    // and retain standard script-scaled caret height inside their label.
    let arrow_math = eqntide::service::parse_latex_to_mathml(r"\xrightarrow{a}").unwrap();
    let mut arrow_app = super::helpers::app();
    assert!(arrow_app.load_math(&arrow_math.to_xml(), None, None));
    arrow_app.sync_render(&ctx);
    let arrow_scale = arrow_app.zoom * 96.0 / 72.0;
    arrow_app.editor.move_caret(Move::Home, false);
    arrow_app.editor.move_caret(Move::Right, false);
    let label_node_id = arrow_app.editor.caret().node;
    let expected_height = (0.85 + 0.20) * arrow_app.caret_font_pt(label_node_id) * arrow_scale;
    let label_caret = arrow_app
        .caret_rect(origin, arrow_scale)
        .expect("arrow label caret");
    assert!(
        (label_caret.height() - expected_height).abs() < 0.5,
        "labeled arrow label caret ({}) must keep standard script caret height ({expected_height})",
        label_caret.height()
    );
}
