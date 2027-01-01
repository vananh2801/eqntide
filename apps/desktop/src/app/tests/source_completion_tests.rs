use super::super::*;
use super::helpers::{click_events, run_ui_pass_frame};
use eframe::egui::{self, Pos2, Rect, Vec2};

fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn key_release(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn key_repeat(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: egui::Modifiers::NONE,
    }
}

fn timed_frame(
    ctx: &egui::Context,
    app: &mut App,
    time: f64,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn sized_frame(
    ctx: &egui::Context,
    app: &mut App,
    size: Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn focus_source_with_text(app: &mut App, ctx: &egui::Context, text: &str, cursor_chars: usize) {
    ThemeTokens::apply_style(ctx);
    run_ui_pass_frame(ctx, app, vec![]);
    app.source.latex = text.into();
    let latex_id = App::editor_focus_id(StartupFocus::Latex);
    ctx.memory_mut(|mem| mem.request_focus(latex_id));
    run_ui_pass_frame(ctx, app, vec![]);
    let mut state = egui::TextEdit::load_state(ctx, latex_id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(cursor_chars),
        )));
    state.store(ctx, latex_id);
    run_ui_pass_frame(ctx, app, vec![]);
}

fn source_caret_index(ctx: &egui::Context) -> usize {
    let latex_id = App::editor_focus_id(StartupFocus::Latex);
    egui::TextEdit::load_state(ctx, latex_id)
        .and_then(|state| state.cursor.char_range())
        .map(|range| usize::from(range.primary.index))
        .expect("expected latex-source cursor range")
}

fn find_rendered_text_center(
    output: &egui::FullOutput,
    predicate: impl Fn(&str) -> bool + Copy,
) -> Option<Pos2> {
    fn visit(shape: &egui::Shape, predicate: impl Fn(&str) -> bool + Copy) -> Option<Pos2> {
        match shape {
            egui::Shape::Text(text_shape) if predicate(text_shape.galley.text()) => {
                Some(shape.visual_bounding_rect().center())
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|child| visit(child, predicate)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .find_map(|clipped| visit(&clipped.shape, predicate))
}

#[test]
fn typing_command_in_source_accepts_via_enter_and_click_with_undo_redo() {
    for mode in ["enter", "click"] {
        let mut app = crate::app::tests::helpers::app();
        let ctx = egui::Context::default();
        focus_source_with_text(&mut app, &ctx, "", 0);

        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"α + \fra".into())]);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.source.latex, r"α + \fra");
        assert!(app.source.source_completion.open);
        assert!(
            find_rendered_text_center(&output, |text| text
                == "↑↓ select · Enter complete · Esc hide")
            .is_some(),
            "expected source completion hint"
        );
        let popup_rect = app
            .source
            .source_completion
            .popup_rect
            .expect("expected caret-anchored popup rect");
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
        assert!(viewport.contains_rect(popup_rect));

        // Tab does not accept the suggestion, insert `\t`, or leave focus.
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                key_event(egui::Key::Tab, egui::Modifiers::NONE),
                egui::Event::Text("\t".into()),
            ],
        );
        assert_eq!(app.source.latex, r"α + \fra");
        assert!(app.source.source_completion.open);
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

        match mode {
            "enter" => {
                run_ui_pass_frame(
                    &ctx,
                    &mut app,
                    vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                );
            }
            "click" => {
                let frac_center =
                    find_rendered_text_center(&output, |text| text.starts_with(r"\frac   "))
                        .expect("expected \\frac suggestion row");
                run_ui_pass_frame(&ctx, &mut app, click_events(frac_center));
            }
            _ => unreachable!(),
        }

        assert_eq!(app.source.latex, r"α + \frac{}{}");
        assert!(!app.source.source_completion.open);
        assert!(app.source.draft_dirty);
        assert_eq!(source_caret_index(&ctx), r"α + \frac{".chars().count());
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

        // Ctrl+Z restores the pre-completion typed token and Ctrl+Y redoes the snippet.
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
        );
        assert_eq!(app.source.latex, r"α + \fra");
        assert!(!app.source.source_completion.open);

        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Y, egui::Modifiers::COMMAND)],
        );
        assert_eq!(app.source.latex, r"α + \frac{}{}");
        assert!(!app.source.source_completion.open);
    }
}

#[test]
fn multislot_and_environment_snippets_position_caret_at_first_slot() {
    let mut nth_app = crate::app::tests::helpers::app();
    let nth_ctx = egui::Context::default();
    focus_source_with_text(&mut nth_app, &nth_ctx, "", 0);
    run_ui_pass_frame(
        &nth_ctx,
        &mut nth_app,
        vec![egui::Event::Text(r"\sqrt[".into())],
    );
    assert!(nth_app.source.source_completion.open);
    run_ui_pass_frame(
        &nth_ctx,
        &mut nth_app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(nth_app.source.latex, r"\sqrt[]{}");
    assert_eq!(source_caret_index(&nth_ctx), r"\sqrt[".chars().count());
    assert!(!nth_app.source.source_completion.open);

    let mut env_app = crate::app::tests::helpers::app();
    let env_ctx = egui::Context::default();
    focus_source_with_text(&mut env_app, &env_ctx, "", 0);
    run_ui_pass_frame(
        &env_ctx,
        &mut env_app,
        vec![egui::Event::Text(r"\begin{p".into())],
    );
    assert!(env_app.source.source_completion.open);
    let expected = crate::commands::expand_snippet(
        crate::commands::suggestions_for_context("begin{p", true)[0].source,
        false,
    );
    run_ui_pass_frame(
        &env_ctx,
        &mut env_app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(env_app.source.latex, expected.text);
    assert_eq!(source_caret_index(&env_ctx), expected.cursor_char_offset);
    assert!(!env_app.source.source_completion.open);
}

#[test]
fn escape_closes_source_popup_preserving_text_and_multiline_editing() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\int".into())]);
    assert!(app.source.source_completion.open);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.source.source_completion.open);
    assert_eq!(app.source.latex, r"\int");
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

    // Subsequent Enter inserts a newline and Up/Down move between lines normally.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, "\\int\n");
    assert!(!app.source.source_completion.open);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("y".into())]);
    assert_eq!(app.source.latex, "\\int\ny");
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert!(!app.source.source_completion.open);
    assert!(source_caret_index(&ctx) <= 4);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)],
    );
    assert!(!app.source.source_completion.open);
    assert!(source_caret_index(&ctx) >= 5);
}

#[test]
fn source_completion_consumes_ctrl_space_text_on_press_and_release() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    let source = r"\int + x";
    for (cursor, on_token) in [(source.len(), false), (4, true)] {
        focus_source_with_text(&mut app, &ctx, source, cursor);
        assert!(!app.source.source_completion.open);

        for (pressed, modifiers) in [
            (true, egui::Modifiers::CTRL),
            (false, egui::Modifiers::CTRL),
            (true, egui::Modifiers::CTRL),
            (false, egui::Modifiers::NONE),
        ] {
            run_ui_pass_frame(
                &ctx,
                &mut app,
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
            assert_eq!(app.source.latex, source, "pressed={pressed}");
            assert_eq!(source_caret_index(&ctx), cursor, "pressed={pressed}");
            assert_eq!(
                app.source.source_completion.open, on_token,
                "pressed={pressed}"
            );
        }
    }
}

#[test]
fn source_completion_excludes_reserved_pin_commands_and_keeps_pi() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();

    for source in [
        r"\pin", r"\pin0", r"\pin1", r"\pin2", r"\pin3", r"\pin4", r"\pin5", r"\pin6", r"\pin7",
        r"\pin8", r"\pin9",
    ] {
        for cursor in [source.len(), 3] {
            focus_source_with_text(&mut app, &ctx, source, cursor);
            run_ui_pass_frame(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
            );
            assert!(!app.source.source_completion.open, "{source}");
            assert!(
                app.source.source_completion.popup_rect.is_none(),
                "{source}"
            );
            assert_eq!(app.source.latex, source);
        }
    }

    focus_source_with_text(&mut app, &ctx, r"\pi", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    assert!(find_rendered_text_center(&output, |text| text.starts_with(r"\pi   ")).is_some());
}

#[test]
fn movement_and_clicks_never_reopen_while_ctrl_space_reopens_only_on_token() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, r"\int + x", 4);
    assert!(!app.source.source_completion.open);

    // Arrow movement onto/across \int never opens suggestions.
    for key in [
        egui::Key::ArrowLeft,
        egui::Key::ArrowRight,
        egui::Key::Home,
        egui::Key::End,
    ] {
        run_ui_pass_frame(&ctx, &mut app, vec![key_event(key, egui::Modifiers::NONE)]);
        assert!(!app.source.source_completion.open);
    }

    // Ctrl+Space off-token at end (`\int + x|`) does nothing and inserts no space.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(!app.source.source_completion.open);
    assert_eq!(app.source.latex, r"\int + x");

    // Move caret onto `\int|` and press Ctrl+Space -> reopens for `\int`.
    let latex_id = App::editor_focus_id(StartupFocus::Latex);
    let mut state = egui::TextEdit::load_state(&ctx, latex_id).unwrap();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(4),
        )));
    state.store(&ctx, latex_id);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!app.source.source_completion.open);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source.source_completion.open);
    assert_eq!(app.source.latex, r"\int + x");

    // Moving the caret off the token (past ` +`) while open closes the popup.
    for _ in 0..2 {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        );
    }
    assert!(!app.source.source_completion.open);
}

#[test]
fn paste_does_not_open_while_backspace_edits_keep_completion_active() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Paste(r"\frac".into())]);
    assert_eq!(app.source.latex, r"\frac");
    assert!(!app.source.source_completion.open);

    // Editing the token with Backspace opens suggestions for `\fra`.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\fra");
    assert!(app.source.source_completion.open);

    // Clicking outside onto the canvas closes the popup.
    run_ui_pass_frame(&ctx, &mut app, click_events(Pos2::new(400.0, 250.0)));
    assert!(!app.source.source_completion.open);
}

#[test]
fn contextual_commands_appear_in_source_while_pin_opens_pin_picker() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    for (prefix, expected_cmd) in [
        (r"\lim", r"\limits"),
        (r"\nol", r"\nolimits"),
        (r"\rig", r"\right"),
        (r"\mid", r"\middle"),
    ] {
        focus_source_with_text(&mut app, &ctx, "", 0);
        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(prefix.into())]);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(app.source.source_completion.open);
        let prefix_row = format!("{expected_cmd}   ");
        assert!(
            find_rendered_text_center(&output, |text| text.starts_with(&prefix_row)).is_some(),
            "expected contextual suggestion {expected_cmd} for {prefix}"
        );
    }

    // Typing exact \pin opens the shared pin picker and dismisses source completion.
    focus_source_with_text(&mut app, &ctx, "a+", 2);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\pi".into())]);
    assert!(app.source.source_completion.open);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("n".into())]);
    assert!(app.is_pin_picker_open());
    assert!(!app.source.source_completion.open);
}

#[test]
fn source_completion_arrow_navigation_cycles_and_paces_held_arrows() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    timed_frame(&ctx, &mut app, 0.0, vec![egui::Event::Text(r"\a".into())]);
    assert!(app.source.source_completion.open);
    let count = crate::commands::suggestions_for_context("a", true).len();
    assert!(count > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS);
    assert_eq!(app.source.source_completion.selected, 0);

    // Initial ArrowDown steps immediately; OS repeat before 350 ms is ignored.
    timed_frame(
        &ctx,
        &mut app,
        1.0,
        vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.source_completion.selected, 1);
    timed_frame(&ctx, &mut app, 1.1, vec![key_repeat(egui::Key::ArrowDown)]);
    assert_eq!(app.source.source_completion.selected, 1);

    // Held repeat fires after 350 ms initial delay, then every 100 ms until released.
    timed_frame(&ctx, &mut app, 1.35, vec![]);
    assert_eq!(app.source.source_completion.selected, 2);
    timed_frame(&ctx, &mut app, 1.45, vec![]);
    assert_eq!(app.source.source_completion.selected, 3);
    timed_frame(
        &ctx,
        &mut app,
        1.46,
        vec![key_release(egui::Key::ArrowDown)],
    );
    timed_frame(&ctx, &mut app, 2.0, vec![]);
    assert_eq!(app.source.source_completion.selected, 3);

    // Pressing ArrowUp steps back; releasing and pressing ArrowUp at index 0 wraps around.
    timed_frame(
        &ctx,
        &mut app,
        2.1,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.source_completion.selected, 2);
    timed_frame(&ctx, &mut app, 2.15, vec![key_release(egui::Key::ArrowUp)]);

    app.source.source_completion.selected = 0;
    timed_frame(
        &ctx,
        &mut app,
        2.2,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.source_completion.selected, count - 1);
    timed_frame(&ctx, &mut app, 2.25, vec![key_release(egui::Key::ArrowUp)]);
}

#[test]
fn ctrl_arrow_cycles_empty_placeholders_with_wraparound_and_locks_tab_as_noop() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    let source = r"\sqrt[]{} + \frac{1}{}";
    // Start inside `\sqrt[|]{}` (char index 6).
    focus_source_with_text(&mut app, &ctx, source, 6);
    assert!(!app.source.source_completion.open);

    // Tab and Shift+Tab stay locked no-ops without inserting `\t` or moving the caret.
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                key_event(egui::Key::Tab, modifiers),
                egui::Event::Text("\t".into()),
            ],
        );
        assert_eq!(source_caret_index(&ctx), 6);
        assert_eq!(app.source.latex, source);
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));
    }

    // Ctrl+ArrowRight -> `\sqrt[]{|}` (index 8)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(source_caret_index(&ctx), 8);
    assert_eq!(app.source.latex, source);

    // Ctrl+ArrowRight -> `\frac{1}{|}` (index 21)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(source_caret_index(&ctx), 21);

    // Ctrl+ArrowRight -> wraps back to `\sqrt[|]{}` (index 6)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(source_caret_index(&ctx), 6);

    // Ctrl+ArrowLeft -> wraps back to `\frac{1}{|}` (index 21)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowLeft, egui::Modifiers::CTRL)],
    );
    assert_eq!(source_caret_index(&ctx), 21);
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

    // Jumping off an open `\token` (`\frac{\al|}{}`) closes suggestions and lands in `{}`.
    focus_source_with_text(&mut app, &ctx, r"\frac{}{}", 6);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\al".into())]);
    assert_eq!(app.source.latex, r"\frac{\al}{}");
    assert!(app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowRight, egui::Modifiers::CTRL)],
    );
    assert_eq!(source_caret_index(&ctx), 11);
    assert!(!app.source.source_completion.open);
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));
}

#[test]
fn placeholder_nav_skips_escaped_delimiters_and_text_spaces_without_word_jump_and_preserves_ctrl_shift_selection(
) {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    let source = r"\{\} + \[\] + \text{ } + \frac{1}{2}";
    focus_source_with_text(&mut app, &ctx, source, 4);

    for (key, modifiers, extra_text) in [
        (egui::Key::Tab, egui::Modifiers::NONE, Some("\t")),
        (egui::Key::Tab, egui::Modifiers::SHIFT, Some("\t")),
        (egui::Key::ArrowRight, egui::Modifiers::CTRL, None),
        (egui::Key::ArrowLeft, egui::Modifiers::CTRL, None),
    ] {
        let mut events = vec![key_event(key, modifiers)];
        if let Some(tab_text) = extra_text {
            events.push(egui::Event::Text(tab_text.into()));
        }
        run_ui_pass_frame(&ctx, &mut app, events);
        assert_eq!(app.source.latex, source);
        assert!(!app.source.latex.contains('\t'));
        assert_eq!(source_caret_index(&ctx), 4);
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));
    }

    // Ctrl+Shift+ArrowLeft performs normal TextEdit word selection instead of being swallowed.
    focus_source_with_text(&mut app, &ctx, "alpha beta", 10);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(
            egui::Key::ArrowLeft,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
        )],
    );
    let range = egui::TextEdit::load_state(&ctx, App::editor_focus_id(StartupFocus::Latex))
        .and_then(|state| state.cursor.char_range())
        .expect("expected latex-source cursor range");
    assert_ne!(range.primary.index, range.secondary.index);
}

#[test]
fn midword_ctrl_space_replaces_control_word_preserves_braces_and_supports_undo() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();

    // 1. `\to|k` -> Ctrl+Space -> select `\top` -> Enter => `\top|` and Ctrl+Z restores `\tok`.
    focus_source_with_text(&mut app, &ctx, r"\tok", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source.source_completion.open);
    let top_index = crate::commands::suggestions_for_context("to", true)
        .iter()
        .position(|cmd| cmd.name == "top")
        .expect("expected top suggestion");
    for _ in 0..top_index {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                key_event(egui::Key::ArrowDown, egui::Modifiers::NONE),
                key_release(egui::Key::ArrowDown),
            ],
        );
    }
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\top");
    assert_eq!(source_caret_index(&ctx), 4);
    assert!(!app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.source.latex, r"\tok");

    // 2. `\in|t` -> Ctrl+Space -> select `\infty` -> Enter => `\infty|` and Ctrl+Z restores `\int`.
    focus_source_with_text(&mut app, &ctx, r"\int", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source.source_completion.open);
    let infty_index = crate::commands::suggestions_for_context("in", true)
        .iter()
        .position(|cmd| cmd.name == "infty")
        .expect("expected infty suggestion");
    for _ in 0..infty_index {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                key_event(egui::Key::ArrowDown, egui::Modifiers::NONE),
                key_release(egui::Key::ArrowDown),
            ],
        );
    }
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\infty");
    assert_eq!(source_caret_index(&ctx), 6);
    assert!(!app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.source.latex, r"\int");

    // 3. `\|frac{1}{2}` -> Ctrl+Space -> select `\dfrac` -> Enter => `\dfrac|{1}{2}` + Ctrl+Z -> `\frac{1}{2}`.
    focus_source_with_text(&mut app, &ctx, r"\frac{1}{2}", 1);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source.source_completion.open);
    let dfrac_tok = crate::commands::active_command_token(&app.source.latex, 1, false).unwrap();
    app.source.source_completion.selected =
        crate::commands::suggestions_for_token(&dfrac_tok, true)
            .iter()
            .position(|cmd| cmd.name == "dfrac")
            .expect("expected dfrac suggestion");
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\dfrac{1}{2}");
    assert_eq!(source_caret_index(&ctx), 6);
    assert!(!app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.source.latex, r"\frac{1}{2}");

    // 4. `\fra|c{1}{2}` -> Ctrl+Space -> accept `\frac` -> `\frac|{1}{2}` (no duplicate `{}{}`).
    focus_source_with_text(&mut app, &ctx, r"\frac{1}{2}", 4);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\frac{1}{2}");
    assert_eq!(source_caret_index(&ctx), 5);
    assert!(!app.source.source_completion.open);
}

#[test]
fn ctrl_space_empty_frame_replacement_and_trailing_context_filtering() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();

    // 1. `\int_{|}^{}` -> Ctrl+Space -> pick `\int_{}` -> `\int_{|}` and Ctrl+Z restores `\int_{}^{}`.
    focus_source_with_text(&mut app, &ctx, r"\int_{}^{}", 6);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let open_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    assert!(find_rendered_text_center(&open_out, |text| text.starts_with(r"\int_{}   ")).is_some());
    assert!(
        find_rendered_text_center(&open_out, |text| text.starts_with(r"\int_{}^{}   ")).is_some()
    );
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\int_{}");
    assert_eq!(source_caret_index(&ctx), 6);
    assert!(!app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.source.latex, r"\int_{}^{}");

    // 2. `\in|t_{1}^{2}` and `\i|nt_{1}^{2}` -> Ctrl+Space hides bound templates while keeping `\int` / `\iint`.
    focus_source_with_text(&mut app, &ctx, r"\int_{1}^{2}", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let in_script_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    assert!(
        find_rendered_text_center(&in_script_out, |text| text.starts_with(r"\int   Integral"))
            .is_some()
    );
    assert!(
        find_rendered_text_center(&in_script_out, |text| text.starts_with(r"\int_{}   ")).is_none()
    );
    assert!(
        find_rendered_text_center(&in_script_out, |text| text.starts_with(r"\int_{}^{}   "))
            .is_none()
    );
    assert!(find_rendered_text_center(&in_script_out, |text| text
        .starts_with(r"\int\nolimits_{}   "))
    .is_none());

    focus_source_with_text(&mut app, &ctx, r"\int_{1}^{2}", 2);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source.source_completion.open);
    let token = crate::commands::active_command_token(&app.source.latex, 2, false).unwrap();
    let candidates = crate::commands::suggestions_for_token(&token, true);
    assert!(candidates.iter().any(|cmd| cmd.name == "int"));
    assert!(!candidates.iter().any(|cmd| cmd.name == "int_{}"));
    assert!(!candidates.iter().any(|cmd| cmd.name == "int_{}^{}"));
    assert!(!candidates.iter().any(|cmd| cmd.name == r"int\nolimits_{}"));
    app.source.source_completion.selected = candidates
        .iter()
        .position(|cmd| cmd.name == "iint")
        .expect("expected iint suggestion");
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\iint_{1}^{2}");
    assert_eq!(source_caret_index(&ctx), 5);
    assert!(!app.source.source_completion.open);

    // 3. `\sq|rt[3]{x}` -> Ctrl+Space hides `\sqrt[]{}`, keeps `\sqrt`, yields `\sqrt|[3]{x}`.
    focus_source_with_text(&mut app, &ctx, r"\sqrt[3]{x}", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let delim_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    assert!(
        find_rendered_text_center(&delim_out, |text| text.starts_with(r"\sqrt   Square root"))
            .is_some()
    );
    assert!(
        find_rendered_text_center(&delim_out, |text| text.starts_with(r"\sqrt[]{}   ")).is_none()
    );
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\sqrt[3]{x}");
    assert_eq!(source_caret_index(&ctx), 5);
    assert!(!app.source.source_completion.open);
}

#[test]
fn standardized_snippets_in_source_place_the_caret_and_accept_argument_edits() {
    for (prefix, snippet, argument, select_next) in [
        (r"\tex", r"{\textstyle }", r"\frac{1}{2}", true),
        (r"\disp", r"{\displaystyle }", "x", false),
        (r"\oper", r"\operatorname{}", "foo", false),
        (r"\hsp", r"\hspace{}", "1em", false),
    ] {
        let mut app = crate::app::tests::helpers::app();
        let ctx = egui::Context::default();
        focus_source_with_text(&mut app, &ctx, "λ+", 2);
        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(prefix.into())]);
        assert!(app.source.source_completion.open, "{prefix}");
        if select_next {
            run_ui_pass_frame(
                &ctx,
                &mut app,
                vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)],
            );
        }
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        let caret = 2 + snippet.len() - 1;
        assert_eq!(app.source.latex, format!("λ+{snippet}"));
        assert_eq!(source_caret_index(&ctx), caret);
        assert!(!app.source.source_completion.open);
        assert!(App::parse_desktop_latex(&app.source.latex).is_err());

        for (arrow, jump, outside) in [
            (egui::Key::ArrowRight, egui::Key::ArrowLeft, caret + 1),
            (egui::Key::ArrowLeft, egui::Key::ArrowRight, caret - 1),
        ] {
            run_ui_pass_frame(
                &ctx,
                &mut app,
                vec![key_event(arrow, egui::Modifiers::NONE)],
            );
            assert_eq!(source_caret_index(&ctx), outside);
            run_ui_pass_frame(&ctx, &mut app, vec![key_event(jump, egui::Modifiers::CTRL)]);
            assert_eq!(source_caret_index(&ctx), caret);
        }

        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(argument.into())]);
        assert_eq!(
            app.source.latex,
            format!("λ+{}{argument}}}", &snippet[..snippet.len() - 1])
        );
        let math = App::parse_desktop_latex(&app.source.latex).unwrap();
        assert!(!math.children.is_empty());
    }
}

#[test]
fn tab_and_ctrl_arrow_keep_source_completion_open_and_existing_arguments_are_preserved() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    // Tab, Shift+Tab, and Ctrl+Arrow* (when no empty slots exist) must not accept `\frac`,
    // move the caret, insert `\t`, or lose focus while the popup is open.
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\fra".into())]);
    assert!(app.source.source_completion.open);
    for (key, modifiers, extra_text) in [
        (egui::Key::Tab, egui::Modifiers::NONE, Some("\t")),
        (egui::Key::Tab, egui::Modifiers::SHIFT, Some("\t")),
        (egui::Key::ArrowLeft, egui::Modifiers::CTRL, None),
        (egui::Key::ArrowRight, egui::Modifiers::CTRL, None),
    ] {
        let mut events = vec![key_event(key, modifiers)];
        if let Some(tab_text) = extra_text {
            events.push(egui::Event::Text(tab_text.into()));
        }
        run_ui_pass_frame(&ctx, &mut app, events);
        assert_eq!(app.source.latex, r"\fra");
        assert!(!app.source.latex.contains('\t'));
        assert_eq!(source_caret_index(&ctx), 4);
        assert!(app.source.source_completion.open);
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));
    }

    // Nested contextual command `\int\nol` accepts `\nolimits` cleanly.
    focus_source_with_text(&mut app, &ctx, "", 0);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\int\nol".into())]);
    assert!(app.source.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\int\nolimits");
    assert!(!app.source.source_completion.open);

    // Mid-word completion preserves existing braced arguments.
    for (source, cursor) in [(r"\operatorname{sgn}", 6), (r"\hspace{1em}", 4)] {
        focus_source_with_text(&mut app, &ctx, source, cursor);
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
        );
        assert!(app.source.source_completion.open, "{source}");
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(app.source.latex, source);
        assert_eq!(source_caret_index(&ctx), source.find('{').unwrap());
        assert!(!app.source.source_completion.open);
    }
}

fn expected_list_metrics() -> (f32, f32, f32) {
    let probe_ctx = egui::Context::default();
    ThemeTokens::apply_style(&probe_ctx);
    let mut metrics = None;
    let mut out = probe_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            ..Default::default()
        },
        |ui| {
            let row_height = crate::ui::scroll::button_row_height(ui);
            let item_spacing_y = ui.spacing().item_spacing.y;
            let list_height =
                crate::ui::popup::latex_popup_list_max_height(row_height, item_spacing_y);
            metrics = Some((row_height, list_height, item_spacing_y));
        },
    );
    out.textures_delta.clear();
    metrics.expect("list metrics")
}

#[test]
fn source_popup_claims_full_height_without_ratchet_after_frac_and_wraps_scroll() {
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

    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    // Accept `\frac` -> `\frac{}{}` with caret in the first slot (small popup bucket).
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\frac".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source.latex, r"\frac{}{}");
    assert!(!app.source.source_completion.open);

    // Typing `\` inside `\frac{\|}{}` runs a one-shot sizing pass and opens at the exact 5-row height without ratcheting or snapping.
    let (_, expected_list_height, _) = expected_list_metrics();
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    assert!(app.source.source_completion.open);
    let visible0 = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let rect0 = app
        .source
        .source_completion
        .popup_rect
        .expect("expected visible source popup rect");
    let height0 = scroll_clip_height(&visible0).expect("expected suggestion rows");
    assert!(
        (height0 - expected_list_height).abs() < 1.0,
        "expected {expected_list_height}px (5-row) scroll viewport immediately, got {height0}"
    );

    let visible1 = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let rect1 = app
        .source
        .source_completion
        .popup_rect
        .expect("expected settled source popup rect");
    let height1 = scroll_clip_height(&visible1).expect("expected suggestion rows");
    assert!((height1 - height0).abs() < 1.0);
    assert!(
        (rect1.top() - rect0.top()).abs() < 1.0,
        "expected no downward snap after opening ({} vs {})",
        rect0.top(),
        rect1.top()
    );

    // Wraparound ArrowUp (0 -> last) scrolls the last virtualized row into view.
    let candidates = crate::commands::suggestions_for_context("", true);
    assert!(candidates.len() > 500);
    let first_prefix = format!("\\{}   ", candidates[0].name);
    let last_prefix = format!("\\{}   ", candidates.last().unwrap().name);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::ArrowUp, egui::Modifiers::NONE),
            key_release(egui::Key::ArrowUp),
        ],
    );
    assert_eq!(app.source.source_completion.selected, candidates.len() - 1);
    let mut after_up = run_ui_pass_frame(&ctx, &mut app, vec![]);
    for _ in 0..24 {
        after_up = run_ui_pass_frame(&ctx, &mut app, vec![]);
    }
    let last_center = find_rendered_text_center(&after_up, |text| text.starts_with(&last_prefix))
        .expect("expected last candidate visible after ArrowUp wraparound");
    assert!(find_rendered_text_center(&after_up, |text| text.starts_with(&first_prefix)).is_none());

    // Manual wheel scroll persists across idle frames without snapping back.
    let mut wheeled = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(last_center),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 200.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    for _ in 0..25 {
        wheeled = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(last_center)]);
    }
    assert!(find_rendered_text_center(&wheeled, |text| text.starts_with(&last_prefix)).is_none());
    let settled_first_text = wheeled
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text().contains("   ") => Some((
                text_shape.galley.text().to_owned(),
                clipped.shape.visual_bounding_rect().center().y,
            )),
            _ => None,
        });
    let (sample_text, sample_y) = settled_first_text.expect("expected visible row after wheel");
    let idle = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let idle_y = find_rendered_text_center(&idle, |text| text == sample_text)
        .expect("expected manually scrolled row to persist")
        .y;
    assert!((idle_y - sample_y).abs() < 1.0);

    // Wraparound ArrowDown (last -> 0) scrolls the first virtualized row back into view.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::ArrowDown, egui::Modifiers::NONE),
            key_release(egui::Key::ArrowDown),
        ],
    );
    assert_eq!(app.source.source_completion.selected, 0);
    let mut after_down = run_ui_pass_frame(&ctx, &mut app, vec![]);
    for _ in 0..24 {
        after_down = run_ui_pass_frame(&ctx, &mut app, vec![]);
    }
    assert!(
        find_rendered_text_center(&after_down, |text| text.starts_with(&first_prefix)).is_some()
    );
    assert!(
        find_rendered_text_center(&after_down, |text| text.starts_with(&last_prefix)).is_none()
    );

    // Narrowing an already-open popup across the `> 5` -> `<= 5` threshold (`\f` -> `\fr`)
    // keeps rows rendered on the immediate frame without a 1-frame invisible sizing pass.
    focus_source_with_text(&mut app, &ctx, "", 0);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\f".into())]);
    let tall_f = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(find_rendered_text_center(&tall_f, |text| text.starts_with(r"\frac   ")).is_some());
    let narrowed_fr = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("r".into())]);
    assert!(
        find_rendered_text_center(&narrowed_fr, |text| text.starts_with(r"\frac   ")).is_some(),
        "narrowing \\f -> \\fr must keep rows visible on the immediate frame"
    );
}

#[test]
fn narrowing_and_backspacing_source_popup_stays_above_source_line() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    let caret_top = app
        .source
        .source_completion
        .caret_rect()
        .expect("expected caret rect")
        .top();
    let open_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected opening source popup rect");
    assert_eq!(
        app.source
            .source_completion
            .locked_placement()
            .map(|(_, pivot)| pivot),
        Some(egui::Align2::LEFT_BOTTOM)
    );
    assert!(open_rect.bottom() <= caret_top);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("fr".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    let narrow_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected narrowed source popup rect");
    assert_eq!(
        app.source
            .source_completion
            .locked_placement()
            .map(|(_, pivot)| pivot),
        Some(egui::Align2::LEFT_BOTTOM)
    );
    assert!(
        narrow_rect.bottom() <= caret_top,
        "narrowed popup must remain above source line ({} <= {caret_top})",
        narrow_rect.bottom()
    );
    assert!((narrow_rect.bottom() - open_rect.bottom()).abs() <= 1.0);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.source.latex, r"\f");
    assert!(app.source.source_completion.open);
    let back_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected widened source popup rect");
    assert_eq!(
        app.source
            .source_completion
            .locked_placement()
            .map(|(_, pivot)| pivot),
        Some(egui::Align2::LEFT_BOTTOM)
    );
    assert!(back_rect.bottom() <= caret_top);
    assert!((back_rect.bottom() - open_rect.bottom()).abs() <= 1.0);
}

#[test]
fn ctrl_space_on_short_match_in_source_opens_above_via_max_height() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, r"\frac", 5);
    assert!(!app.source.source_completion.open);
    assert!(
        crate::commands::suggestions_for_context("frac", true).len()
            <= crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS
    );

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    let caret_top = app
        .source
        .source_completion
        .caret_rect()
        .expect("expected caret rect")
        .top();
    let popup_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected source popup rect");
    assert_eq!(
        app.source
            .source_completion
            .locked_placement()
            .map(|(_, pivot)| pivot),
        Some(egui::Align2::LEFT_BOTTOM)
    );
    assert!(
        popup_rect.bottom() <= caret_top,
        "short match must still open above source line ({} <= {caret_top})",
        popup_rect.bottom()
    );
}

#[test]
fn typing_within_source_token_keeps_popup_left_edge_stationary() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let open_left = app
        .source
        .source_completion
        .popup_rect
        .expect("expected opening source popup rect")
        .left();

    for typed in ["f", "r", "a"] {
        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(typed.into())]);
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let rect = app
            .source
            .source_completion
            .popup_rect
            .expect("expected popup rect while typing within token");
        assert!(
            (rect.left() - open_left).abs() < 0.5,
            "expected stationary left edge {open_left} after typing {typed}, got {}",
            rect.left()
        );
    }
}

#[test]
fn source_popup_viewport_resize_reclamps_without_flipping_side() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    let prefix = "a + b + c + d + e + f + g + h + i + j + ";
    focus_source_with_text(&mut app, &ctx, prefix, prefix.chars().count());

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source.source_completion.open);
    let open_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected opening source popup rect");
    assert!(
        open_rect.right() > 420.0,
        "expected popup right edge past shrunk viewport width, got {}",
        open_rect.right()
    );
    assert_eq!(
        app.source
            .source_completion
            .locked_placement()
            .map(|(_, pivot)| pivot),
        Some(egui::Align2::LEFT_BOTTOM)
    );

    let shrunk_size = Vec2::new(420.0, 340.0);
    assert!(
        open_rect.bottom() > shrunk_size.y - 8.0,
        "expected opening popup bottom ({}) past shrunk viewport bounds",
        open_rect.bottom()
    );
    sized_frame(&ctx, &mut app, shrunk_size, vec![]);
    sized_frame(&ctx, &mut app, shrunk_size, vec![]);
    assert!(app.source.source_completion.open);
    let shrunk_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected re-clamped source popup rect");
    let shrunk_viewport = Rect::from_min_size(Pos2::ZERO, shrunk_size);
    assert!(
        shrunk_viewport.contains_rect(shrunk_rect),
        "expected shrunk viewport {shrunk_viewport:?} to contain {shrunk_rect:?}"
    );
    assert!(shrunk_rect.left() < open_rect.left());
    assert!(shrunk_rect.bottom() < open_rect.bottom());
    assert_eq!(
        app.source
            .source_completion
            .locked_placement()
            .map(|(_, pivot)| pivot),
        Some(egui::Align2::LEFT_BOTTOM)
    );
}

#[test]
fn source_popup_uses_fixed_width_across_list_transitions() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);
    let expected_width = crate::ui::popup::LATEX_POPUP_WIDTH
        + egui::Frame::popup(&ctx.global_style())
            .total_margin()
            .sum()
            .x;

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let base_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected source popup rect on \\");
    assert!(
        (base_rect.width() - expected_width).abs() <= 1.0,
        "expected fixed source popup width {expected_width}, got {}",
        base_rect.width()
    );

    for (label, events) in [
        (
            "arrow down",
            vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)],
        ),
        ("type int", vec![egui::Event::Text("int".into())]),
        (
            "back to backslash",
            vec![
                key_event(egui::Key::Backspace, egui::Modifiers::NONE),
                key_event(egui::Key::Backspace, egui::Modifiers::NONE),
                key_event(egui::Key::Backspace, egui::Modifiers::NONE),
            ],
        ),
        ("type fr", vec![egui::Event::Text("fr".into())]),
        (
            "back to f",
            vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
        ),
    ] {
        run_ui_pass_frame(&ctx, &mut app, events);
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let current_rect = app
            .source
            .source_completion
            .popup_rect
            .expect("expected source popup rect");
        assert!(
            (current_rect.width() - base_rect.width()).abs() <= 0.5,
            "{label}: source popup width changed from {} to {}",
            base_rect.width(),
            current_rect.width()
        );
    }

    // Narrow viewport clamps width inside viewport without overflowing.
    let narrow_size = Vec2::new(360.0, 340.0);
    sized_frame(&ctx, &mut app, narrow_size, vec![]);
    sized_frame(&ctx, &mut app, narrow_size, vec![]);
    let narrow_rect = app
        .source
        .source_completion
        .popup_rect
        .expect("expected narrow source popup rect");
    let narrow_viewport = Rect::from_min_size(Pos2::ZERO, narrow_size);
    assert!(
        narrow_viewport.contains_rect(narrow_rect),
        "expected narrow viewport {narrow_viewport:?} to contain {narrow_rect:?}"
    );
}

fn collect_source_suggestion_galleys(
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
fn source_popup_truncates_long_rows_single_line_and_caps_visible_rows_at_five() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);
    let (row_height, expected_list_height, item_spacing_y) = expected_list_metrics();
    let tokens = ThemeTokens::for_mode(false);
    let scroll_inactive = tokens.scrollbar_colors().inactive;

    // 1. Long command rows (\begin, \int, and \varoint) render strictly on 1 line with ellipsis
    //    when overflowing, never wrap, keep uniform row height, and never overlap the scrollbar gutter.
    for (prefix, must_elide_at_default_width) in
        [(r"\begin", false), (r"\int", false), (r"\varoint", true)]
    {
        focus_source_with_text(&mut app, &ctx, "", 0);
        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(prefix.into())]);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let popup_rect = app.source.source_completion.popup_rect.expect("popup_rect");
        let rows = collect_source_suggestion_galleys(&output);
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
                        && (rect_shape.rect.width() - crate::theme::EDITOR_SCROLLBAR_WIDTH)
                            .abs()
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
                    bounds.right() <= bar_left - crate::theme::CONTENT_SCROLLBAR_GAP + 1.0,
                    "{prefix} row text {:?} overlapped scrollbar gutter ({} > {})",
                    galley.text(),
                    bounds.right(),
                    bar_left - crate::theme::CONTENT_SCROLLBAR_GAP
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

    // 2. Narrow viewport forces truncation on long rows (\begin) and hints without ever wrapping to 2 lines.
    focus_source_with_text(&mut app, &ctx, "", 0);
    let narrow_size = Vec2::new(220.0, 420.0);
    sized_frame(
        &ctx,
        &mut app,
        narrow_size,
        vec![egui::Event::Text(r"\begin".into())],
    );
    let narrow_out = sized_frame(&ctx, &mut app, narrow_size, vec![]);
    let narrow_rows = collect_source_suggestion_galleys(&narrow_out);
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
    let hint_galley = narrow_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape)
                if text_shape.galley.text() == "↑↓ select · Enter complete · Esc hide" =>
            {
                Some(&text_shape.galley)
            }
            _ => None,
        })
        .expect("expected source completion hint");
    assert_eq!(hint_galley.rows.len(), 1);

    // 3. > 5 candidates (\) shows exactly 5 visible rows with 5-row scroll viewport height
    //    and exact row stride; <= 5 candidates (\fr) shows all rows without scrolling and keeps the same anchor.
    focus_source_with_text(&mut app, &ctx, "", 0);
    let tall_candidates = crate::commands::suggestions_for_context("", true);
    assert!(tall_candidates.len() > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    let tall_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let tall_rows = collect_source_suggestion_galleys(&tall_out);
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
    let tall_anchor = app.source.source_completion.locked_placement();

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("fr".into())]);
    let short_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let short_candidates = crate::commands::suggestions_for_context("fr", true);
    assert!(short_candidates.len() <= crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS);
    let short_rows = collect_source_suggestion_galleys(&short_out);
    assert_eq!(short_rows.len(), short_candidates.len());
    assert!(
        !short_out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape) => {
                rect_shape.fill == scroll_inactive
                    && (rect_shape.rect.width() - crate::theme::EDITOR_SCROLLBAR_WIDTH).abs() <= 0.5
            }
            _ => false,
        })
    );
    assert_eq!(app.source.source_completion.locked_placement(), tall_anchor);
}

#[test]
fn source_popup_clears_active_row_across_latex_font_pt_and_dpi_scales() {
    let min_pt = *crate::settings::LATEX_FONT_PT_RANGE.start();
    let max_pt = *crate::settings::LATEX_FONT_PT_RANGE.end();
    let find_active_row_bounds = |output: &egui::FullOutput, needle: &str| -> Option<Rect> {
        fn visit(shape: &egui::Shape, needle: &str) -> Option<Rect> {
            match shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text().contains(needle) => {
                    let pos = text_shape.pos.to_vec2();
                    let row = text_shape.galley.rows.last()?;
                    let mut bounds = row.rect().translate(pos);
                    if !row.visuals.mesh_bounds.is_negative() {
                        bounds = bounds
                            .union(row.visuals.mesh_bounds.translate(pos + row.pos.to_vec2()));
                    }
                    Some(bounds)
                }
                egui::Shape::Vec(children) => {
                    children.iter().find_map(|child| visit(child, needle))
                }
                _ => None,
            }
        }
        output
            .shapes
            .iter()
            .find_map(|clipped| visit(&clipped.shape, needle))
    };

    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        for font_pt in [min_pt, crate::theme::UI_FONT_SIZE, 24.0, max_pt] {
            let mut app = crate::app::tests::helpers::app();
            app.persisted.latex_font_pt = font_pt;
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(scale);
            let prefix = "line1\nline2 g y p q α ∫ ";
            focus_source_with_text(&mut app, &ctx, prefix, prefix.chars().count());

            run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            assert!(app.source.source_completion.open);

            let popup_rect = app
                .source
                .source_completion
                .popup_rect
                .expect("expected source popup rect");
            let caret_rect = app
                .source
                .source_completion
                .caret_rect()
                .expect("expected source caret rect");
            let active_row_rect = find_active_row_bounds(&output, "line2")
                .unwrap_or(caret_rect)
                .union(caret_rect);

            assert_eq!(
                app.source
                    .source_completion
                    .locked_placement()
                    .map(|(_, pivot)| pivot),
                Some(egui::Align2::LEFT_BOTTOM),
                "scale={scale} font_pt={font_pt}"
            );
            assert!(
                popup_rect.bottom() < active_row_rect.top(),
                "scale={scale} font_pt={font_pt}: popup {popup_rect:?} must strictly clear active row {active_row_rect:?}"
            );

            let open_left = popup_rect.left();
            for typed in ["f", "r", "a"] {
                run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(typed.into())]);
                run_ui_pass_frame(&ctx, &mut app, vec![]);
                let narrowed_rect = app
                    .source
                    .source_completion
                    .popup_rect
                    .expect("expected narrowed source popup rect");
                assert_eq!(
                    app.source
                        .source_completion
                        .locked_placement()
                        .map(|(_, pivot)| pivot),
                    Some(egui::Align2::LEFT_BOTTOM)
                );
                assert!(
                    (narrowed_rect.left() - open_left).abs() <= 0.5,
                    "scale={scale} font_pt={font_pt}: left edge shifted from {open_left} to {}",
                    narrowed_rect.left()
                );
                assert!(
                    narrowed_rect.bottom() < active_row_rect.top(),
                    "scale={scale} font_pt={font_pt} typed={typed}: popup {narrowed_rect:?} overlapped {active_row_rect:?}"
                );
            }
        }
    }

    // Also verify below-caret clearance when source caret has sufficient space below.
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.5);
    ThemeTokens::apply_style(&ctx);
    let mut below_rect = None;
    let line_rect = Rect::from_min_size(Pos2::new(80.0, 40.0), Vec2::new(0.0, 38.0));
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
            ..Default::default()
        },
        |ui| {
            below_rect = Some(crate::ui::popup::caret_popup_position(
                ui, line_rect, 400.0, 180.0,
            ));
        },
    );
    out.textures_delta.clear();
    let (anchor, pivot) = below_rect.expect("below placement");
    assert_eq!(pivot, egui::Align2::LEFT_TOP);
    assert!(
        anchor.y > line_rect.bottom(),
        "below source popup anchor {anchor:?} must strictly clear line bottom {}",
        line_rect.bottom()
    );
}

#[test]
fn source_popup_first_frame_and_row_transitions_align_bottom_without_sizing_pass() {
    assert!(
        crate::commands::suggestions_for_context("a", true).len()
            > crate::ui::popup::LATEX_POPUP_MAX_VISIBLE_ROWS
    );
    let al_count = crate::commands::suggestions_for_context("al", true).len();
    assert!((2..=5).contains(&al_count), "al_count={al_count}");
    assert_eq!(
        crate::commands::suggestions_for_context("alp", true).len(),
        1
    );

    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        // 1. Opening `\` in a fresh Context paints rows immediately on Frame 0 aligned to anchor.y.
        let mut app = crate::app::tests::helpers::app();
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        focus_source_with_text(&mut app, &ctx, "", 0);

        let open_frame = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
        assert!(app.source.source_completion.open);
        assert!(
            find_rendered_text_center(&open_frame, |text| text.starts_with('\\')
                && text.contains("   "))
            .is_some(),
            "scale={scale}: rows must render immediately on Frame 0 without invisible sizing pass"
        );
        let open_rect = app
            .source
            .source_completion
            .popup_rect
            .expect("open popup_rect");
        let (locked_anchor, locked_pivot) = app
            .source
            .source_completion
            .locked_placement()
            .expect("locked_placement");
        assert_eq!(locked_pivot, egui::Align2::LEFT_BOTTOM);
        assert!(
            (open_rect.bottom() - locked_anchor.y).abs() <= 1.5,
            "scale={scale}: open bottom {} != anchor {}",
            open_rect.bottom(),
            locked_anchor.y
        );
        let caret_top = app
            .source
            .source_completion
            .caret_rect()
            .expect("caret_rect")
            .top();
        assert!(open_rect.bottom() < caret_top);

        // 2. Narrowing `>5 -> <=5` (`\f` -> `\fr`) aligns immediately on the edit frame.
        focus_source_with_text(&mut app, &ctx, "", 0);
        let f_frame = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\f".into())]);
        assert!(
            find_rendered_text_center(&f_frame, |text| text.starts_with(r"\frac   ")).is_some()
        );
        let f_anchor = app.source.source_completion.locked_placement().unwrap().0;
        let fr_frame = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("r".into())]);
        assert!(
            find_rendered_text_center(&fr_frame, |text| text.starts_with(r"\frac   ")).is_some(),
            "scale={scale}: narrowing \\f -> \\fr must render rows immediately"
        );
        let fr_rect = app
            .source
            .source_completion
            .popup_rect
            .expect("fr popup_rect");
        assert!(
            (fr_rect.bottom() - f_anchor.y).abs() <= 1.5,
            "scale={scale}: fr bottom {} != anchor {}",
            fr_rect.bottom(),
            f_anchor.y
        );
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let fr_settled = app.source.source_completion.popup_rect.expect("fr settled");
        assert!((fr_rect.top() - fr_settled.top()).abs() <= 0.5);
        assert!((fr_rect.bottom() - fr_settled.bottom()).abs() <= 0.5);

        // 3. Shrinking (`<=5 -> 1`: `\al` -> `\alp`) and growing (`1 -> <=5`: Backspace `\alp` -> `\al`)
        //    both align bottom to anchor.y on the immediate edit frame without floating or overlapping.
        focus_source_with_text(&mut app, &ctx, "", 0);
        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\al".into())]);
        let (al_anchor, _) = app.source.source_completion.locked_placement().unwrap();
        let al_caret_top = app.source.source_completion.caret_rect().unwrap().top();
        let al_rect = app.source.source_completion.popup_rect.unwrap();
        assert!((al_rect.bottom() - al_anchor.y).abs() <= 1.5);

        let alp_frame = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("p".into())]);
        assert!(
            find_rendered_text_center(&alp_frame, |text| text.starts_with(r"\alpha   ")).is_some(),
            "scale={scale}: shrinking to 1 item must keep row visible immediately"
        );
        let alp_rect = app.source.source_completion.popup_rect.unwrap();
        assert!(
            (alp_rect.bottom() - al_anchor.y).abs() <= 1.5,
            "scale={scale}: 1-row popup floated: bottom {} vs anchor {}",
            alp_rect.bottom(),
            al_anchor.y
        );
        assert!(alp_rect.bottom() < al_caret_top);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let alp_settled = app.source.source_completion.popup_rect.unwrap();
        assert!((alp_rect.top() - alp_settled.top()).abs() <= 0.5);

        let back_frame = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
        );
        assert_eq!(app.source.latex, r"\al");
        assert!(
            find_rendered_text_center(&back_frame, |text| text.starts_with(r"\alpha   ")).is_some(),
            "scale={scale}: growing via Backspace must render rows immediately"
        );
        let back_rect = app.source.source_completion.popup_rect.unwrap();
        assert!(
            (back_rect.bottom() - al_anchor.y).abs() <= 1.5,
            "scale={scale}: grown popup overlapped downward: bottom {} vs anchor {}",
            back_rect.bottom(),
            al_anchor.y
        );
        assert!(back_rect.bottom() < al_caret_top);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let back_settled = app.source.source_completion.popup_rect.unwrap();
        assert!((back_rect.top() - back_settled.top()).abs() <= 0.5);
    }
}

#[test]
fn completion_popups_settle_to_zero_immediate_idle_repaints() {
    // 1. LaTeX source completion settles after fade_in without continuous repaints.
    let mut source_app = crate::app::tests::helpers::app();
    let source_ctx = egui::Context::default();
    focus_source_with_text(&mut source_app, &source_ctx, "", 0);
    let mut time = 1.0_f64;
    timed_frame(
        &source_ctx,
        &mut source_app,
        time,
        vec![egui::Event::Text(r"\a".into())],
    );
    assert!(source_app.source.source_completion.open);
    if let Some((generation, source)) = source_app
        .take_latex_request(std::time::Instant::now() + std::time::Duration::from_millis(250))
    {
        let result = App::parse_desktop_latex(&source);
        source_app
            .tx
            .send(Event::Latex(generation, result))
            .unwrap();
        source_app.process_events(&source_ctx);
    }
    for _ in 0..12 {
        time += 0.02;
        timed_frame(&source_ctx, &mut source_app, time, vec![]);
    }
    let source_idle = timed_frame(&source_ctx, &mut source_app, 2.05, vec![]);
    assert!(
        source_idle.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            >= std::time::Duration::from_millis(200),
        "unexpected immediate repaint while source completion idle: {:?}",
        source_idle.viewport_output[&egui::ViewportId::ROOT].repaint_delay
    );

    // 2. Canvas `\command` popup settles after fade_in without continuous repaints.
    let mut canvas_app = crate::app::tests::helpers::app();
    let canvas_ctx = egui::Context::default();
    ThemeTokens::apply_style(&canvas_ctx);
    let mut canvas_time = 1.0_f64;
    timed_frame(&canvas_ctx, &mut canvas_app, canvas_time, vec![]);
    canvas_ctx.memory_mut(|mem| mem.request_focus(App::editor_focus_id(StartupFocus::Canvas)));
    canvas_time += 0.02;
    timed_frame(&canvas_ctx, &mut canvas_app, canvas_time, vec![]);
    canvas_time += 0.02;
    timed_frame(
        &canvas_ctx,
        &mut canvas_app,
        canvas_time,
        vec![egui::Event::Text(r"\a".into())],
    );
    assert!(canvas_app.canvas_input.command_input.is_some());
    for _ in 0..12 {
        canvas_time += 0.02;
        timed_frame(&canvas_ctx, &mut canvas_app, canvas_time, vec![]);
    }
    let canvas_idle = timed_frame(&canvas_ctx, &mut canvas_app, 2.06, vec![]);
    assert!(
        canvas_idle.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            >= std::time::Duration::from_millis(200),
        "unexpected immediate repaint while canvas command popup idle: {:?}",
        canvas_idle.viewport_output[&egui::ViewportId::ROOT].repaint_delay
    );
}

#[test]
fn blocked_source_suggestions_stop_at_first_row() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    focus_source_with_text(&mut app, &ctx, "", 0);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup = app.source.source_completion.popup_rect.unwrap();
    super::scroll_tests::check_top(&ctx, &mut app, popup.center());
    assert!(app.source.source_completion.open);
    assert_eq!(app.source.source_completion.selected, 0);
}

#[test]
fn physics_source_matches_pasted_measurements() {
    for source in [
        r"\unit[per-mode=symbol]{\per\second}",
        r"\unit[per-mode=symbol]{\joule\per\mole\per\kelvin}",
        r"\ang{;30;15}",
        r"\ang{;;45}",
    ] {
        for event in [
            egui::Event::Text(source.into()),
            egui::Event::Paste(source.into()),
        ] {
            let mut app = crate::app::tests::helpers::app();
            let ctx = egui::Context::default();
            focus_source_with_text(&mut app, &ctx, "", 0);
            run_ui_pass_frame(&ctx, &mut app, vec![event]);
            assert_eq!(app.source.latex, source);
            assert!(App::parse_desktop_latex(&app.source.latex).is_ok());
        }
    }
}

#[test]
fn physics_source_completion_navigates_units() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);
    for event in [
        egui::Event::Text(r"\qt".into()),
        key_event(egui::Key::Enter, egui::Modifiers::NONE),
        egui::Event::Text("5".into()),
        key_event(egui::Key::ArrowRight, egui::Modifiers::CTRL),
        egui::Event::Text(r"\ki".into()),
        key_event(egui::Key::Enter, egui::Modifiers::NONE),
    ] {
        run_ui_pass_frame(&ctx, &mut app, vec![event]);
        run_ui_pass_frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(app.source.latex, r"\qty{5}{\kilo}");
}

#[test]
fn physics_source_alias_completion_keeps_the_selected_spelling() {
    for (prefix, expected) in [
        (r"\vb", r"\vb{}"),
        (r"\qtyrange", r"\qtyrange{}{}{}"),
        (r"\qtylist", r"\qtylist{}{}"),
        (r"\SIrange", r"\SIrange{}{}{}"),
        (r"\va*", r"\va*{}"),
        (r"\vu*", r"\vu*{}"),
        (r"\dv*", r"\dv*{}{}"),
        (r"\pdv*", r"\pdv*{}{}"),
        (r"\vb*", r"\vb*{}"),
        (r"\bm", r"\bm{}"),
        (r"\si", r"\si{}"),
        (r"\SI", r"\SI{}{}"),
    ] {
        let mut app = crate::app::tests::helpers::app();
        let ctx = egui::Context::default();
        focus_source_with_text(&mut app, &ctx, "", 0);
        for event in [
            egui::Event::Text(prefix.into()),
            key_event(egui::Key::Enter, egui::Modifiers::NONE),
        ] {
            run_ui_pass_frame(&ctx, &mut app, vec![event]);
            run_ui_pass_frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(app.source.latex, expected, "{prefix}");
    }
}
