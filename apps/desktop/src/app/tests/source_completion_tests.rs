use super::super::*;
use super::helpers::{app, click_events, run_ui_pass_frame};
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

fn focus_source_with_text(app: &mut App, ctx: &egui::Context, text: &str, cursor_chars: usize) {
    run_ui_pass_frame(ctx, app, vec![]);
    app.latex = text.into();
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
fn typing_command_in_source_accepts_via_enter_tab_and_click_with_undo_redo() {
    for mode in ["enter", "tab", "click"] {
        let mut app = app();
        let ctx = egui::Context::default();
        focus_source_with_text(&mut app, &ctx, "", 0);

        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"α + \fra".into())]);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.latex, r"α + \fra");
        assert!(app.source_completion.open);
        assert!(
            find_rendered_text_center(&output, |text| text
                == "↑↓ select · Tab/Enter complete · Esc hide")
            .is_some(),
            "expected source completion hint"
        );
        let popup_rect = app
            .source_completion
            .popup_rect
            .expect("expected caret-anchored popup rect");
        let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
        assert!(viewport.contains_rect(popup_rect));

        match mode {
            "enter" => {
                run_ui_pass_frame(
                    &ctx,
                    &mut app,
                    vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
                );
            }
            "tab" => {
                run_ui_pass_frame(
                    &ctx,
                    &mut app,
                    vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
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

        assert_eq!(app.latex, r"α + \frac{}{}");
        assert!(!app.source_completion.open);
        assert!(app.draft_dirty);
        assert_eq!(source_caret_index(&ctx), r"α + \frac{".chars().count());
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

        // Ctrl+Z restores the pre-completion typed token and Ctrl+Y redoes the snippet.
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
        );
        assert_eq!(app.latex, r"α + \fra");
        assert!(!app.source_completion.open);

        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Y, egui::Modifiers::COMMAND)],
        );
        assert_eq!(app.latex, r"α + \frac{}{}");
        assert!(!app.source_completion.open);
    }
}

#[test]
fn multislot_and_environment_snippets_position_caret_at_first_slot() {
    let mut nth_app = app();
    let nth_ctx = egui::Context::default();
    focus_source_with_text(&mut nth_app, &nth_ctx, "", 0);
    run_ui_pass_frame(
        &nth_ctx,
        &mut nth_app,
        vec![egui::Event::Text(r"\sqrt[".into())],
    );
    assert!(nth_app.source_completion.open);
    run_ui_pass_frame(
        &nth_ctx,
        &mut nth_app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(nth_app.latex, r"\sqrt[]{}");
    assert_eq!(source_caret_index(&nth_ctx), r"\sqrt[".chars().count());
    assert!(!nth_app.source_completion.open);

    let mut env_app = app();
    let env_ctx = egui::Context::default();
    focus_source_with_text(&mut env_app, &env_ctx, "", 0);
    run_ui_pass_frame(
        &env_ctx,
        &mut env_app,
        vec![egui::Event::Text(r"\begin{p".into())],
    );
    assert!(env_app.source_completion.open);
    let expected = crate::commands::expand_snippet(
        crate::commands::suggestions_for_context("begin{p", true)[0].source,
        false,
    );
    run_ui_pass_frame(
        &env_ctx,
        &mut env_app,
        vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(env_app.latex, expected.text);
    assert_eq!(source_caret_index(&env_ctx), expected.cursor_char_offset);
    assert!(!env_app.source_completion.open);
}

#[test]
fn escape_closes_source_popup_preserving_text_and_multiline_editing() {
    let mut app = app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\int".into())]);
    assert!(app.source_completion.open);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.source_completion.open);
    assert_eq!(app.latex, r"\int");
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

    // Subsequent Enter inserts a newline and Up/Down move between lines normally.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, "\\int\n");
    assert!(!app.source_completion.open);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("y".into())]);
    assert_eq!(app.latex, "\\int\ny");
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert!(!app.source_completion.open);
    assert!(source_caret_index(&ctx) <= 4);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)],
    );
    assert!(!app.source_completion.open);
    assert!(source_caret_index(&ctx) >= 5);
}

#[test]
fn movement_and_clicks_never_reopen_while_ctrl_space_reopens_only_on_token() {
    let mut app = app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, r"\int + x", 4);
    assert!(!app.source_completion.open);

    // Arrow movement onto/across \int never opens suggestions.
    for key in [
        egui::Key::ArrowLeft,
        egui::Key::ArrowRight,
        egui::Key::Home,
        egui::Key::End,
    ] {
        run_ui_pass_frame(&ctx, &mut app, vec![key_event(key, egui::Modifiers::NONE)]);
        assert!(!app.source_completion.open);
    }

    // Ctrl+Space off-token at end (`\int + x|`) does nothing and inserts no space.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(!app.source_completion.open);
    assert_eq!(app.latex, r"\int + x");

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
    assert!(!app.source_completion.open);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source_completion.open);
    assert_eq!(app.latex, r"\int + x");

    // Moving the caret off the token (past ` +`) while open closes the popup.
    for _ in 0..2 {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::ArrowRight, egui::Modifiers::NONE)],
        );
    }
    assert!(!app.source_completion.open);
}

#[test]
fn paste_does_not_open_while_backspace_edits_keep_completion_active() {
    let mut app = app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Paste(r"\frac".into())]);
    assert_eq!(app.latex, r"\frac");
    assert!(!app.source_completion.open);

    // Editing the token with Backspace opens suggestions for `\fra`.
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\fra");
    assert!(app.source_completion.open);

    // Clicking outside onto the canvas closes the popup.
    run_ui_pass_frame(&ctx, &mut app, click_events(Pos2::new(400.0, 250.0)));
    assert!(!app.source_completion.open);
}

#[test]
fn contextual_commands_appear_in_source_while_pin_opens_pin_picker() {
    let mut app = app();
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
        assert!(app.source_completion.open);
        let prefix_row = format!("{expected_cmd}   ");
        assert!(
            find_rendered_text_center(&output, |text| text.starts_with(&prefix_row)).is_some(),
            "expected contextual suggestion {expected_cmd} for {prefix}"
        );
    }

    // Typing exact \pin opens the shared pin picker and dismisses source completion.
    focus_source_with_text(&mut app, &ctx, "a+", 2);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\pi".into())]);
    assert!(app.source_completion.open);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("n".into())]);
    assert!(app.is_pin_picker_open());
    assert!(!app.source_completion.open);
}

#[test]
fn source_completion_arrow_navigation_cycles_and_paces_held_arrows() {
    let mut app = app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    timed_frame(&ctx, &mut app, 0.0, vec![egui::Event::Text(r"\a".into())]);
    assert!(app.source_completion.open);
    let count = crate::commands::suggestions_for_context("a", true).len();
    assert!(count > 8);
    assert_eq!(app.source_completion.selected, 0);

    // Initial ArrowDown steps immediately; OS repeat before 350 ms is ignored.
    timed_frame(
        &ctx,
        &mut app,
        1.0,
        vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source_completion.selected, 1);
    timed_frame(&ctx, &mut app, 1.1, vec![key_repeat(egui::Key::ArrowDown)]);
    assert_eq!(app.source_completion.selected, 1);

    // Held repeat fires after 350 ms initial delay, then every 100 ms until released.
    timed_frame(&ctx, &mut app, 1.35, vec![]);
    assert_eq!(app.source_completion.selected, 2);
    timed_frame(&ctx, &mut app, 1.45, vec![]);
    assert_eq!(app.source_completion.selected, 3);
    timed_frame(
        &ctx,
        &mut app,
        1.46,
        vec![key_release(egui::Key::ArrowDown)],
    );
    timed_frame(&ctx, &mut app, 2.0, vec![]);
    assert_eq!(app.source_completion.selected, 3);

    // Pressing ArrowUp steps back; releasing and pressing ArrowUp at index 0 wraps around.
    timed_frame(
        &ctx,
        &mut app,
        2.1,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source_completion.selected, 2);
    timed_frame(&ctx, &mut app, 2.15, vec![key_release(egui::Key::ArrowUp)]);

    app.source_completion.selected = 0;
    timed_frame(
        &ctx,
        &mut app,
        2.2,
        vec![key_event(egui::Key::ArrowUp, egui::Modifiers::NONE)],
    );
    assert_eq!(app.source_completion.selected, count - 1);
    timed_frame(&ctx, &mut app, 2.25, vec![key_release(egui::Key::ArrowUp)]);
}

#[test]
fn tab_and_shift_tab_cycle_empty_placeholders_with_wraparound() {
    let mut app = app();
    let ctx = egui::Context::default();
    let source = r"\sqrt[]{} + \frac{1}{}";
    // Start inside `\sqrt[|]{}` (char index 6).
    focus_source_with_text(&mut app, &ctx, source, 6);
    assert!(!app.source_completion.open);

    // Tab -> `\sqrt[]{|}` (index 8)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(source_caret_index(&ctx), 8);
    assert_eq!(app.latex, source);

    // Tab -> `\frac{1}{|}` (index 21)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(source_caret_index(&ctx), 21);

    // Tab -> wraps back to `\sqrt[|]{}` (index 6)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(source_caret_index(&ctx), 6);

    // Shift+Tab -> wraps back to `\frac{1}{|}` (index 21)
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Tab, egui::Modifiers::SHIFT)],
    );
    assert_eq!(source_caret_index(&ctx), 21);
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));
}

#[test]
fn tab_skips_escaped_delimiters_and_text_spaces_without_inserting_tabs_or_losing_focus() {
    let mut app = app();
    let ctx = egui::Context::default();
    let source = r"\{\} + \[\] + \text{ } + \frac{1}{2}";
    focus_source_with_text(&mut app, &ctx, source, 4);

    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        run_ui_pass_frame(&ctx, &mut app, vec![key_event(egui::Key::Tab, modifiers)]);
        assert_eq!(app.latex, source);
        assert!(!app.latex.contains('\t'));
        assert_eq!(source_caret_index(&ctx), 4);
        assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));
    }
}

#[test]
fn midword_ctrl_space_replaces_control_word_preserves_braces_and_supports_undo() {
    let mut app = app();
    let ctx = egui::Context::default();

    // 1. `\to|k` -> Ctrl+Space -> select `\top` -> Enter => `\top|` and Ctrl+Z restores `\tok`.
    focus_source_with_text(&mut app, &ctx, r"\tok", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source_completion.open);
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
    assert_eq!(app.latex, r"\top");
    assert_eq!(source_caret_index(&ctx), 4);
    assert!(!app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.latex, r"\tok");

    // 2. `\in|t` -> Ctrl+Space -> select `\infty` -> Tab => `\infty|` and Ctrl+Z restores `\int`.
    focus_source_with_text(&mut app, &ctx, r"\int", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source_completion.open);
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
        vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\infty");
    assert_eq!(source_caret_index(&ctx), 6);
    assert!(!app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.latex, r"\int");

    // 3. `\|frac{1}{2}` -> Ctrl+Space -> select `\dfrac` -> Enter => `\dfrac|{1}{2}` + Ctrl+Z -> `\frac{1}{2}`.
    focus_source_with_text(&mut app, &ctx, r"\frac{1}{2}", 1);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source_completion.open);
    let dfrac_tok = crate::commands::active_command_token(&app.latex, 1, false).unwrap();
    app.source_completion.selected = crate::commands::suggestions_for_token(&dfrac_tok, true)
        .iter()
        .position(|cmd| cmd.name == "dfrac")
        .expect("expected dfrac suggestion");
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\dfrac{1}{2}");
    assert_eq!(source_caret_index(&ctx), 6);
    assert!(!app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.latex, r"\frac{1}{2}");

    // 4. `\fra|c{1}{2}` -> Ctrl+Space -> accept `\frac` -> `\frac|{1}{2}` (no duplicate `{}{}`).
    focus_source_with_text(&mut app, &ctx, r"\frac{1}{2}", 4);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    assert!(app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\frac{1}{2}");
    assert_eq!(source_caret_index(&ctx), 5);
    assert!(!app.source_completion.open);
}

#[test]
fn ctrl_space_empty_frame_replacement_and_trailing_context_filtering() {
    let mut app = app();
    let ctx = egui::Context::default();

    // 1. `\int_{|}^{}` -> Ctrl+Space -> pick `\int_{}` -> `\int_{|}` and Ctrl+Z restores `\int_{}^{}`.
    focus_source_with_text(&mut app, &ctx, r"\int_{}^{}", 6);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let open_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source_completion.open);
    assert!(find_rendered_text_center(&open_out, |text| text.starts_with(r"\int_{}   ")).is_some());
    assert!(
        find_rendered_text_center(&open_out, |text| text.starts_with(r"\int_{}^{}   ")).is_some()
    );
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\int_{}");
    assert_eq!(source_caret_index(&ctx), 6);
    assert!(!app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.latex, r"\int_{}^{}");

    // 2. `\in|t_{1}^{2}` and `\i|nt_{1}^{2}` -> Ctrl+Space hides bound templates while keeping `\int` / `\iint`.
    focus_source_with_text(&mut app, &ctx, r"\int_{1}^{2}", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let in_script_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source_completion.open);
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
    assert!(app.source_completion.open);
    let token = crate::commands::active_command_token(&app.latex, 2, false).unwrap();
    let candidates = crate::commands::suggestions_for_token(&token, true);
    assert!(candidates.iter().any(|cmd| cmd.name == "int"));
    assert!(!candidates.iter().any(|cmd| cmd.name == "int_{}"));
    assert!(!candidates.iter().any(|cmd| cmd.name == "int_{}^{}"));
    assert!(!candidates.iter().any(|cmd| cmd.name == r"int\nolimits_{}"));
    app.source_completion.selected = candidates
        .iter()
        .position(|cmd| cmd.name == "iint")
        .expect("expected iint suggestion");
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\iint_{1}^{2}");
    assert_eq!(source_caret_index(&ctx), 5);
    assert!(!app.source_completion.open);

    // 3. `\sq|rt[3]{x}` -> Ctrl+Space hides `\sqrt[]{}`, keeps `\sqrt`, yields `\sqrt|[3]{x}`.
    focus_source_with_text(&mut app, &ctx, r"\sqrt[3]{x}", 3);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
    );
    let delim_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.source_completion.open);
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
    assert_eq!(app.latex, r"\sqrt[3]{x}");
    assert_eq!(source_caret_index(&ctx), 5);
    assert!(!app.source_completion.open);
}

#[test]
fn shift_tab_does_not_accept_open_source_completion_and_default_braces_are_preserved() {
    let mut app = app();
    let ctx = egui::Context::default();
    focus_source_with_text(&mut app, &ctx, "", 0);

    // Shift+Tab must not accept `\frac` while popup is open, nor insert `\t` or lose focus.
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\fra".into())]);
    assert!(app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::Tab, egui::Modifiers::SHIFT),
            egui::Event::Text("\t".into()),
        ],
    );
    assert_eq!(app.latex, r"\fra");
    assert!(!app.latex.contains('\t'));
    assert!(app.source_completion.open);
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Latex))));

    // Nested contextual command `\int\nol` accepts `\nolimits` cleanly.
    focus_source_with_text(&mut app, &ctx, "", 0);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\int\nol".into())]);
    assert!(app.source_completion.open);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(app.latex, r"\int\nolimits");
    assert!(!app.source_completion.open);

    // Mid-word Ctrl+Space on `\opera|torname{foo}` and `\hsp|ace{2em}` does not duplicate default braces.
    for (source, cursor) in [(r"\operatorname{foo}", 6), (r"\hspace{2em}", 4)] {
        focus_source_with_text(&mut app, &ctx, source, cursor);
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Space, egui::Modifiers::CTRL)],
        );
        assert!(app.source_completion.open, "{source}");
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(app.latex, source);
        assert!(!app.source_completion.open);
    }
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

    let mut app = app();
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
    assert_eq!(app.latex, r"\frac{}{}");
    assert!(!app.source_completion.open);

    // Typing `\` inside `\frac{\|}{}` runs a one-shot sizing pass and opens at full ~220px without ratcheting or snapping.
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\".into())]);
    assert!(app.source_completion.open);
    let visible0 = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let rect0 = app
        .source_completion
        .popup_rect
        .expect("expected visible source popup rect");
    let height0 = scroll_clip_height(&visible0).expect("expected suggestion rows");
    assert!(
        (height0 - 220.0).abs() < 2.0,
        "expected ~220px scroll viewport immediately, got {height0}"
    );

    let visible1 = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let rect1 = app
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
    assert_eq!(app.source_completion.selected, candidates.len() - 1);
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
    assert_eq!(app.source_completion.selected, 0);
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

    // Narrowing an already-open popup across the `> 8` -> `<= 8` threshold (`\f` -> `\fr`)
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
