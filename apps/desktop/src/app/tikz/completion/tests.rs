use super::*;
use crate::app::{
    tikz::tests::{
        new_app, press_tikz_key, run_tikz_frame, setup_tikz_zone_ctx, stable_frame, viewport,
        zone_key_event,
    },
    zone_nav::ZoneKind,
    AppTab,
};
use egui::{text::CCursor, Pos2};

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

#[test]
fn tikz_keyboard_acceptance_and_placeholder_jumps_preserve_undo_and_focus() {
    let (mut app, ctx, id) = focused_editor("Tiếng Việt ");
    type_text(&mut app, &ctx, r"\fr");
    assert!(app.tikz.completion.open);
    let before = app.tikz.source.code.clone();
    let before_cursor = cursor(&ctx, id);

    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"Tiếng Việt \frac{}{}");
    let after_cursor = cursor(&ctx, id);
    assert_eq!(
        usize::from(after_cursor.primary.index),
        r"Tiếng Việt \frac{".chars().count()
    );
    assert!(!app.tikz.completion.open);
    assert!(ctx.memory(|mem| mem.has_focus(id)));
    assert!(app.tikz.job.is_none());

    press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
    assert_eq!(app.tikz.source.code, before);
    assert_eq!(cursor(&ctx, id), before_cursor);
    press_tikz_key(&mut app, &ctx, Key::Z, CTRL | Modifiers::SHIFT);
    assert_eq!(app.tikz.source.code, r"Tiếng Việt \frac{}{}");
    assert_eq!(cursor(&ctx, id), after_cursor);

    press_tikz_key(&mut app, &ctx, Key::ArrowRight, CTRL);
    assert_eq!(
        cursor(&ctx, id).primary.index,
        after_cursor.primary.index + 2
    );
    press_tikz_key(&mut app, &ctx, Key::ArrowRight, CTRL);
    assert_eq!(cursor(&ctx, id), after_cursor);
    press_tikz_key(&mut app, &ctx, Key::ArrowLeft, CTRL);
    assert_eq!(
        cursor(&ctx, id).primary.index,
        after_cursor.primary.index + 2
    );
    assert!(!app.tikz.completion.open);
}

#[test]
fn tikz_completion_cache_refreshes_when_cancel_package_is_loaded_or_removed() {
    let code = r"\newcommand{\cancelExample}{x}\ca";
    let (mut app, ctx, id) = focused_editor(code);
    let caret = cursor(&ctx, id);
    let template = app.tikz.source.template.clone();
    let cancel_precedes_example = |context: &TikzCompletionContext| {
        let position = |title| {
            context
                .candidates
                .iter()
                .position(|item| item.display_title == title)
                .unwrap()
        };
        position(r"\cancel{}") < position(r"\cancelExample")
    };

    let unloaded = app.tikz_completion_context(caret).unwrap();
    assert!(!cancel_precedes_example(&unloaded));
    let generation = app.tikz.vocab.generation();

    app.tikz.source.template = format!("\\usepackage{{cancel}}\n{template}");
    let loaded = app.tikz_completion_context(caret).unwrap();
    assert_ne!(app.tikz.vocab.generation(), generation);
    assert!(cancel_precedes_example(&loaded));
    assert!(Arc::ptr_eq(
        &loaded,
        &app.tikz_completion_context(caret).unwrap()
    ));

    app.tikz.source.template = template;
    let unloaded_again = app.tikz_completion_context(caret).unwrap();
    assert_eq!(unloaded_again, unloaded);
    assert!(!Arc::ptr_eq(&unloaded_again, &unloaded));
}

#[test]
fn tikz_placeholder_navigation_skips_escaped_slots_and_wraps_between_group_types() {
    let code = r"\node {\{} [] {x} {}";
    let (mut app, ctx, id) = focused_editor(code);
    let bracket = code.find("[]").unwrap() + 1;
    let brace = code.rfind("{}").unwrap() + 1;
    for (key, expected) in [
        (Key::ArrowRight, bracket),
        (Key::ArrowRight, brace),
        (Key::ArrowLeft, bracket),
        (Key::ArrowLeft, brace),
    ] {
        press_tikz_key(&mut app, &ctx, key, CTRL);
        assert_eq!(usize::from(cursor(&ctx, id).primary.index), expected);
    }
    assert_eq!(app.tikz.source.code, code);
}

#[test]
fn tikz_reopen_accepts_full_command_or_key_and_preserves_following_arguments_and_values() {
    for (code, at, expected, caret) in [
        (
            r"ế \frwrong{1}{}",
            r"ế \fr",
            r"ế \frac{1}{}",
            r"ế \frac{1}{",
        ),
        (r"\frac{1}{2}", r"\fr", r"\frac{1}{2}", r"\frac"),
        (
            r"\draw[thick, line wixxx  = 2pt]",
            r"\draw[thick, line wi",
            r"\draw[thick, line width  = 2pt]",
            r"\draw[thick, line width",
        ),
        (
            r"\begin{tikjunk}[thick]",
            r"\begin{tik",
            r"\begin{tikzpicture}[thick]",
            r"\begin{tikzpicture",
        ),
    ] {
        let (mut app, ctx, id) = focused_editor(code);
        keys::set_text_cursor(&ctx, id, at.chars().count());
        reopen(&mut app, &ctx);
        assert!(app.tikz.completion.open, "{code}");
        press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
        assert_eq!(app.tikz.source.code, expected);
        assert_eq!(
            usize::from(cursor(&ctx, id).primary.index),
            caret.chars().count()
        );
    }
}

#[test]
fn tikz_ctrl_space_eats_paired_text_and_escape_keeps_editor_focus() {
    let (mut app, ctx, id) = focused_editor("1111\n\\fr");
    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            zone_key_event(Key::Space, false, Modifiers::NONE),
            Event::Text(" ".into()),
        ],
    );
    assert_eq!(app.tikz.source.code, "1111\n\\fr");
    press_tikz_key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(!app.tikz.completion.open);
    assert!(ctx.memory(|mem| mem.has_focus(id)));
    press_tikz_key(&mut app, &ctx, Key::ArrowUp, Modifiers::NONE);
    assert_eq!(usize::from(cursor(&ctx, id).primary.index), 3);
    press_tikz_key(&mut app, &ctx, Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        usize::from(cursor(&ctx, id).primary.index),
        app.tikz.source.code.chars().count()
    );
    assert!(!app.tikz.completion.open);
    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);
}

#[test]
fn tikz_popup_placement_stays_locked_while_filtering_and_caret_does_not_move_on_arrows() {
    let (mut app, ctx, id) = focused_editor("label ");
    type_text(&mut app, &ctx, "\\");
    let broad = app.tikz.completion.popup_rect.unwrap();
    let locked = app.tikz.completion.locked_placement.unwrap();
    let range = cursor(&ctx, id);
    assert_eq!(locked.token_start, "label ".len());

    frames_at(
        &mut app,
        &ctx,
        5.0,
        vec![zone_key_event(Key::ArrowDown, true, Modifiers::NONE)],
    );
    assert_eq!(app.tikz.completion.selected, 1);
    frames_at(
        &mut app,
        &ctx,
        5.20,
        vec![zone_key_event(Key::ArrowDown, true, Modifiers::NONE)],
    );
    assert_eq!(app.tikz.completion.selected, 1);
    frames_at(&mut app, &ctx, 5.35, vec![]);
    assert_eq!(app.tikz.completion.selected, 2);
    frames_at(&mut app, &ctx, 5.45, vec![]);
    assert_eq!(app.tikz.completion.selected, 3);
    frames_at(
        &mut app,
        &ctx,
        5.49,
        vec![zone_key_event(Key::ArrowDown, false, Modifiers::NONE)],
    );
    frames_at(&mut app, &ctx, 6.20, vec![]);
    assert_eq!(app.tikz.completion.selected, 3);
    assert_eq!(cursor(&ctx, id), range);

    type_text(&mut app, &ctx, "fr");
    let filtered = app.tikz.completion.popup_rect.unwrap();
    let placement = app.tikz.completion.locked_placement.unwrap();
    assert_eq!(
        (placement.anchor, placement.pivot),
        (locked.anchor, locked.pivot)
    );
    assert_eq!(filtered.left(), broad.left());
    assert!(filtered.height() < broad.height());
    assert_eq!(app.tikz.completion.selected, 0);
}

#[test]
fn tikz_virtual_popup_scrolls_to_last_row_and_click_accepts_it() {
    let (mut app, ctx, id) = focused_editor(" ");
    ctx.all_styles_mut(|style| style.scroll_animation = egui::style::ScrollAnimation::none());
    type_text(&mut app, &ctx, "\\");
    let context = app.tikz_completion_context(cursor(&ctx, id)).unwrap();
    assert!(context.candidates.len() > 5);
    let first = &context.candidates[0];
    let last = context.candidates.last().unwrap();
    let first_label = first.display_title.as_ref().to_owned();
    let last_label = last.display_title.as_ref().to_owned();
    let output = stable_frame(&mut app, &ctx);
    assert!(visible_label(&output, &first_label).is_some());
    assert!(visible_label(&output, &last_label).is_none());

    let position = app.tikz.completion.popup_rect.unwrap().center();
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(position),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -100_000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    for _ in 0..3 {
        let scrolled = stable_frame(&mut app, &ctx);
        assert!(visible_label(&scrolled, &last_label).is_some());
    }
    assert_eq!(app.tikz.completion.selected, 0);

    press_tikz_key(&mut app, &ctx, Key::ArrowUp, Modifiers::NONE);
    assert_eq!(app.tikz.completion.selected, context.candidates.len() - 1);
    let output = stable_frame(&mut app, &ctx);
    let position = visible_label(&output, &last_label).expect("last row scrolled into view");
    assert!(visible_label(&output, &first_label).is_none());
    let expected = suggestion_replacement(
        &app.tikz.source.code,
        &context,
        context.candidates.len() - 1,
    );
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(position), pointer(position, true)],
    );
    assert!(app.tikz.completion.open);
    run_tikz_frame(&mut app, &ctx, vec![pointer(position, false)]);
    assert_eq!(app.tikz.source.code, expected.0);
    assert_eq!(cursor(&ctx, id), expected.1);
    assert!(ctx.memory(|mem| mem.has_focus(id)));
    assert!(!app.tikz.completion.open);
    assert!(app.tikz.job.is_none());
}

#[test]
fn tikz_edit_commands_and_zone_transitions_take_precedence_over_suggestions() {
    for (key, modifiers, expected) in [
        (Key::Tab, Modifiers::NONE, r"    \fr"),
        (Key::Tab, Modifiers::SHIFT, r"\fr"),
        (Key::T, CTRL, r"  %\fr"),
        (Key::U, CTRL, r"  \fr"),
        (Key::Tab, CTRL, r"  \fr"),
        (Key::Tab, CTRL | Modifiers::SHIFT, r"  \fr"),
        (Key::T, Modifiers::ALT, r"  \fr"),
    ] {
        let (mut app, ctx, id) = focused_editor(r"  \fr");
        reopen(&mut app, &ctx);
        assert!(app.tikz.completion.open);
        press_tikz_key(&mut app, &ctx, key, modifiers);
        assert!(!app.tikz.completion.open, "{key:?} {modifiers:?}");
        assert_eq!(app.tikz.source.code, expected);
        if key == Key::Tab && modifiers.ctrl {
            let focused = ctx.memory(|mem| mem.focused());
            let zone = if modifiers.shift {
                ZoneKind::TikzHeader
            } else {
                ZoneKind::TikzPreview
            };
            assert_eq!(
                app.navigation.zone_nav.snapshot.zone_for_focus(focused),
                Some(zone)
            );
        } else if modifiers.alt {
            assert!(app.tikz.template_draft.is_some());
            assert!(!app.navigation.zone_nav.overlay_open);
            press_tikz_key(&mut app, &ctx, Key::T, Modifiers::ALT);
            assert!(app.tikz.template_draft.is_none());
            assert!(ctx.memory(|mem| mem.has_focus(id)));
        } else {
            assert!(ctx.memory(|mem| mem.has_focus(id)));
        }
    }
}

#[test]
fn tikz_popup_is_cleared_on_focus_loss_save_menu_tab_change_and_ime() {
    let (mut app, ctx, id) = focused_editor(r"\fr");
    reopen(&mut app, &ctx);
    ctx.memory_mut(|mem| mem.surrender_focus(id));
    stable_frame(&mut app, &ctx);
    assert!(!app.tikz.completion.open);

    ctx.memory_mut(|mem| mem.request_focus(id));
    reopen(&mut app, &ctx);
    app.tikz.save_menu_open = true;
    stable_frame(&mut app, &ctx);
    assert!(!app.tikz.completion.open);
    app.tikz.save_menu_open = false;
    stable_frame(&mut app, &ctx);

    ctx.memory_mut(|mem| mem.request_focus(id));
    reopen(&mut app, &ctx);
    app.navigation.tab = AppTab::Editor;
    stable_frame(&mut app, &ctx);
    assert!(!app.tikz.completion.open);
    assert!(!app.source.source_completion.open);

    app.activate_tikz_tab();
    stable_frame(&mut app, &ctx);
    ctx.memory_mut(|mem| mem.request_focus(id));
    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![Event::Ime(egui::ImeEvent::Preedit {
            text: "ế".into(),
            active_range_chars: None,
        })],
    );
    assert!(!app.tikz.completion.open);
    assert!(app.tikz.completion.ime_active);
    reopen(&mut app, &ctx);
    assert!(!app.tikz.completion.open);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![Event::Ime(egui::ImeEvent::Commit("ế".into()))],
    );
    assert!(!app.tikz.completion.ime_active);
    assert!(!app.tikz.completion.open);
    assert_eq!(app.tikz.source.code, r"\frế");
}

#[test]
fn tikz_popup_survives_passive_empty_ime_events_and_handles_direct_commit() {
    let (mut app, ctx, _) = focused_editor("");
    type_text(&mut app, &ctx, r"\dr");
    assert!(app.tikz.completion.open);

    for passive in [
        Event::Ime(egui::ImeEvent::Preedit {
            text: String::new(),
            active_range_chars: None,
        }),
        Event::Ime(egui::ImeEvent::Commit(String::new())),
        Event::Ime(egui::ImeEvent::DeleteSurrounding {
            before_chars: 0,
            after_chars: 0,
        }),
    ] {
        run_tikz_frame(&mut app, &ctx, vec![passive]);
        assert!(app.tikz.completion.open);
        assert!(!app.tikz.completion.ime_active);
    }

    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\draw");
    assert!(!app.tikz.completion.open);

    let (mut app, ctx, _) = focused_editor("");
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![Event::Ime(egui::ImeEvent::Commit(r"\dr".into()))],
    );
    assert_eq!(app.tikz.source.code, r"\dr");
    assert!(app.tikz.completion.open);
}

#[test]
fn tikz_new_figure_clears_old_suggestions_caret_and_undo_history() {
    let (mut app, ctx, id) = focused_editor(r"\fr");
    reopen(&mut app, &ctx);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    keys::set_text_cursor(&ctx, id, 3);
    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);

    app.load_tikz_source(&ctx, &serde_json::json!({"tikz_code": r"\draw (0,0);"}));
    press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
    assert_eq!(app.tikz.source.code, r"\draw (0,0);");
    assert!(!app.tikz.completion.open);
    assert_eq!(
        usize::from(cursor(&ctx, id).primary.index),
        app.tikz.source.code.chars().count()
    );
    type_text(&mut app, &ctx, r"\fr");
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
    assert_eq!(app.tikz.source.code, r"\draw (0,0);\fr");
}

fn focused_editor(code: &str) -> (App, egui::Context, egui::Id) {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code = code.into();
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));
    keys::set_text_cursor(&ctx, id, code.chars().count());
    stable_frame(&mut app, &ctx);
    (app, ctx, id)
}

fn reopen(app: &mut App, ctx: &egui::Context) {
    run_tikz_frame(
        app,
        ctx,
        vec![
            zone_key_event(Key::Space, true, CTRL),
            Event::Text(" ".into()),
        ],
    );
}

fn type_text(app: &mut App, ctx: &egui::Context, text: &str) {
    run_tikz_frame(app, ctx, vec![Event::Text(text.into())]);
}

fn cursor(ctx: &egui::Context, id: egui::Id) -> CCursorRange {
    egui::TextEdit::load_state(ctx, id)
        .unwrap()
        .cursor
        .char_range()
        .unwrap_or_else(|| CCursorRange::one(CCursor::new(0)))
}

fn frames_at(app: &mut App, ctx: &egui::Context, time: f64, events: Vec<Event>) {
    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            time: Some(time),
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    )
    .textures_delta
    .clear();
}

fn visible_label(output: &egui::FullOutput, label: &str) -> Option<Pos2> {
    output.shapes.iter().find_map(|clipped| {
        let egui::Shape::Text(text) = &clipped.shape else {
            return None;
        };
        let center = text.visual_bounding_rect().center();
        (text.galley.text() == label && clipped.clip_rect.contains(center)).then_some(center)
    })
}

fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn unfinished_keys_and_environments_open_before_existing_code() {
    for (typed, accepted) in [
        (r"\draw[", r"\draw[thick"),
        (r"\draw[line wi", r"\draw[line width="),
        (r"\draw[thick, ", r"\draw[thick, thick"),
        (r"\draw[thick, da", r"\draw[thick, dashed"),
        (r"\begin{tik", r"\begin{tikzpicture}"),
        (r"\end{sc", r"\end{scope}"),
    ] {
        let (mut app, ctx, id) = focused_editor("\\begin{tikzpicture}\n\n\\end{tikzpicture}");
        keys::set_text_cursor(&ctx, id, "\\begin{tikzpicture}\n".len());
        type_text(&mut app, &ctx, typed);
        assert!(app.tikz.completion.open, "{typed}");
        press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
        assert_eq!(
            app.tikz.source.code,
            format!("\\begin{{tikzpicture}}\n{accepted}\n\\end{{tikzpicture}}")
        );
    }
}

#[test]
fn typing_comma_and_ctrl_space_open_options_even_after_unclosed_outer_bracket() {
    let code = "\\begin{tikzpicture}[\n\\draw[thick] (0,0) -- (1,1);\n\\end{tikzpicture}";
    let (mut app, ctx, id) = focused_editor(code);
    let insert_at = code.find("thick]").unwrap() + "thick".len();
    keys::set_text_cursor(&ctx, id, insert_at);
    stable_frame(&mut app, &ctx);

    type_text(&mut app, &ctx, ",");
    assert!(app.tikz.completion.open);

    press_tikz_key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(!app.tikz.completion.open);

    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);

    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(
        app.tikz.source.code,
        "\\begin{tikzpicture}[\n\\draw[thick,thick] (0,0) -- (1,1);\n\\end{tikzpicture}"
    );
}

#[test]
fn environment_suggestions_chain_and_finish_outside_the_braces() {
    let (mut app, ctx, id) = focused_editor("  ");
    for (command, expected) in [
        (r"\be", r"  \begin{scope}"),
        (r"\en", "  \\begin{scope}\n  \\end{scope}"),
    ] {
        type_text(&mut app, &ctx, command);
        press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
        assert!(app.tikz.completion.open, "{command}");
        type_text(&mut app, &ctx, "sc");
        press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
        assert_eq!(app.tikz.source.code, expected);
        assert_eq!(usize::from(cursor(&ctx, id).primary.index), expected.len());
        assert!(!app.tikz.completion.open);
        press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    }
}

#[test]
fn hidden_equation_popup_cannot_take_tikz_keys() {
    let (mut app, ctx, _) = focused_editor("");
    app.canvas_input.command_input = Some(crate::commands::Input::opened());
    type_text(&mut app, &ctx, r"\d");
    assert!(app.tikz.completion.open);
    press_tikz_key(&mut app, &ctx, Key::Tab, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"  \d");
    press_tikz_key(&mut app, &ctx, Key::T, CTRL);
    assert_eq!(app.tikz.source.code, r"  %\d");
    press_tikz_key(&mut app, &ctx, Key::U, CTRL);
    assert_eq!(app.tikz.source.code, r"  \d");
}

#[test]
fn word_navigation_works_when_there_are_no_empty_slots() {
    let (mut app, ctx, id) = focused_editor("abc def");
    press_tikz_key(&mut app, &ctx, Key::ArrowLeft, CTRL);
    assert_eq!(usize::from(cursor(&ctx, id).primary.index), 4);
    press_tikz_key(&mut app, &ctx, Key::ArrowRight, CTRL);
    assert_eq!(usize::from(cursor(&ctx, id).primary.index), 7);
}

#[test]
fn fresh_figure_starts_in_the_body_and_scroll_hides_detached_suggestions() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    assert!(ctx.memory(|mem| mem.has_focus(id)));
    type_text(&mut app, &ctx, r"\dr");
    assert_eq!(
        app.tikz.source.code,
        "\\begin{tikzpicture}\n\\dr\n\\end{tikzpicture}"
    );
    assert!(app.tikz.completion.open);
    let (mut app, ctx, _) = focused_editor(&format!("\\dr\n{}", "% line\n".repeat(80)));
    keys::set_text_cursor(&ctx, app.tikz_code_input_id().unwrap(), 3);
    reopen(&mut app, &ctx);
    stable_frame(&mut app, &ctx);
    let zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzCode)
        .unwrap()
        .rect;
    let pos = zone.left_center() + egui::vec2(12.0, 0.0);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(pos),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -500.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    stable_frame(&mut app, &ctx);
    assert!(!app.tikz.completion.open);
}

#[test]
fn closing_completion_prefers_innermost_open_environment_and_skips_comments() {
    let (mut app, ctx, _) =
        focused_editor("\\begin{tikzpicture}\n  \\begin{scope}\n    % \\begin{axis}\n    ");
    type_text(&mut app, &ctx, r"\en");
    for _ in 0..2 {
        press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    }
    assert!(app.tikz.source.code.ends_with("\n  \\end{scope}"));
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    type_text(&mut app, &ctx, r"\end{");
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert!(app.tikz.source.code.ends_with(r"\end{tikzpicture}"));
}

#[test]
fn shift_enter_continues_multiline_options_without_accepting_a_suggestion() {
    let (mut app, ctx, _) = focused_editor("  ");
    type_text(&mut app, &ctx, r"\draw[");
    assert!(app.tikz.completion.open);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::SHIFT);
    assert_eq!(app.tikz.source.code, "  \\draw[\n  ");
    assert!(!app.tikz.completion.open);
    type_text(&mut app, &ctx, "line w");
    assert!(app.tikz.completion.open);
}

#[test]
fn finishing_a_pending_command_keeps_the_figure_confirmation_separate() {
    use crate::app::Intent;
    let (mut app, ctx, _) = focused_editor(r"\draw");
    app.canvas_input.command_input = Some(crate::commands::Input::opened());
    app.office.pending = Some(Intent::Close);
    app.finish_session(true);
    assert!(app.office.pending.is_none());
    assert_eq!(app.navigation.tab, AppTab::Editor);
    assert!(app.canvas_input.command_input.is_some());
    assert!(app.tikz.is_dirty());

    app.activate_tikz_tab();
    app.office.pending = Some(Intent::Close);
    app.finish_session(false);
    let event = app
        .rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(matches!(event, crate::Event::Finished(Ok(()))));
    app.tx.send(event).unwrap();
    app.process_events(&ctx);
    assert!(!app.is_equation_dirty());
    assert!(app.tikz.is_dirty());
    assert!(matches!(app.office.pending, Some(Intent::Close)));
    assert!(app.office.close_deadline.is_none());
}

#[test]
fn typing_option_prefix_inside_unclosed_bracket_before_coordinates_keeps_popup_open() {
    let source = "\\begin{tikzpicture}\n  \\draw[ (0,0) -- (1,0);\n\\end{tikzpicture}";
    let caret = "\\begin{tikzpicture}\n  \\draw[".chars().count();
    let (mut app, ctx, id) = focused_editor(source);
    crate::app::completion::keys::set_text_cursor(&ctx, id, caret);
    stable_frame(&mut app, &ctx);

    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);

    type_text(&mut app, &ctx, "d");
    assert!(app.tikz.completion.open);
    type_text(&mut app, &ctx, "a");
    assert!(
        app.tikz.completion.open,
        "typing option prefix 'da' after unclosed '[' before '(0,0)' must keep suggestions open"
    );

    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(
        app.tikz.source.code,
        "\\begin{tikzpicture}\n  \\draw[dashed (0,0) -- (1,0);\n\\end{tikzpicture}"
    );
}

#[test]
fn unchanged_query_is_shared_across_frames_and_accepts_latest_text() {
    let (mut app, ctx, id) = focused_editor("");
    ctx.all_styles_mut(|style| style.scroll_animation = egui::style::ScrollAnimation::none());
    type_text(&mut app, &ctx, r"\");
    let initial_queries = app.tikz.completion.query_count;
    assert_eq!(initial_queries, 1);
    let first = app.tikz.completion.query.as_ref().unwrap().context.clone();

    press_tikz_key(&mut app, &ctx, Key::ArrowDown, Modifiers::NONE);
    let position = app.tikz.completion.popup_rect.unwrap().center();
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(position),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    stable_frame(&mut app, &ctx);
    assert_eq!(app.tikz.completion.query_count, initial_queries);
    assert!(std::sync::Arc::ptr_eq(
        &first,
        &app.tikz.completion.query.as_ref().unwrap().context
    ));

    type_text(&mut app, &ctx, "d");
    assert_eq!(app.tikz.completion.query_count, initial_queries + 1);

    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            Event::Text("r".into()),
            crate::app::tikz::tests::zone_key_event(Key::Enter, true, Modifiers::NONE),
        ],
    );
    assert_eq!(app.tikz.active_text(), r"\draw");
    assert!(app.tikz.completion.query.is_none());

    press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
    assert_eq!(app.tikz.active_text(), r"\dr");
    assert!(!app.tikz.completion.open);
    press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
    assert_eq!(app.tikz.active_text(), r"\d");

    keys::set_text_cursor(&ctx, id, app.tikz.active_text().chars().count());
    reopen(&mut app, &ctx);
    assert!(app.tikz.completion.open);
    let after_reopen = app.tikz.completion.query_count;
    assert_eq!(after_reopen, initial_queries + 3);
    stable_frame(&mut app, &ctx);
    assert_eq!(app.tikz.completion.query_count, after_reopen);
}

#[test]
fn both_editors_preserve_one_step_undo_redo_branching_selection_direction_and_vietnamese_ime() {
    for template in [false, true] {
        let (mut app, ctx, code_id) = focused_editor("");
        if template {
            app.open_tikz_template_editor(&ctx);
            stable_frame(&mut app, &ctx);
        }
        let id = if template {
            app.tikz.template_editor_id.unwrap()
        } else {
            code_id
        };
        app.tikz.active_text_mut().clear();
        stable_frame(&mut app, &ctx);
        ctx.memory_mut(|mem| mem.request_focus(id));

        let committed = "Tiếng Việt\nHình vẽ";
        run_tikz_frame(
            &mut app,
            &ctx,
            vec![Event::Ime(egui::ImeEvent::Preedit {
                text: "Tie".into(),
                active_range_chars: None,
            })],
        );
        assert!(!app.tikz.completion.open);
        run_tikz_frame(
            &mut app,
            &ctx,
            vec![Event::Ime(egui::ImeEvent::Commit(committed.into()))],
        );
        assert_eq!(app.tikz.active_text(), committed);
        assert!(!app.tikz.completion.open);

        // Forward selection: primary > secondary.
        let forward =
            CCursorRange::two(CCursor::new(2), CCursor::new(committed.chars().count() - 1));
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(forward));
        state.store(&ctx, id);
        stable_frame(&mut app, &ctx);

        press_tikz_key(&mut app, &ctx, Key::Tab, Modifiers::NONE);
        assert_eq!(app.tikz.active_text(), "  Tiếng Việt\n  Hình vẽ");
        let indented_cursor = cursor(&ctx, id);
        assert!(indented_cursor.primary.index > indented_cursor.secondary.index);

        // Backward selection: primary < secondary.
        let backward = CCursorRange::two(
            CCursor::new(app.tikz.active_text().chars().count() - 2),
            CCursor::new(1),
        );
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(backward));
        state.store(&ctx, id);
        stable_frame(&mut app, &ctx);

        press_tikz_key(&mut app, &ctx, Key::T, CTRL);
        assert_eq!(app.tikz.active_text(), "  %Tiếng Việt\n  %Hình vẽ");
        let commented_cursor = cursor(&ctx, id);
        assert!(commented_cursor.primary.index < commented_cursor.secondary.index);

        // One-step undo restores text and exact backward selection direction.
        press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
        assert_eq!(app.tikz.active_text(), "  Tiếng Việt\n  Hình vẽ");
        assert_eq!(cursor(&ctx, id), backward);

        // Redo restores commented text and selection direction.
        press_tikz_key(&mut app, &ctx, Key::Y, CTRL);
        assert_eq!(app.tikz.active_text(), "  %Tiếng Việt\n  %Hình vẽ");
        assert_eq!(cursor(&ctx, id), commented_cursor);

        // Undo again, then branch with Outdent so the old comment branch cannot be redone.
        press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
        assert_eq!(app.tikz.active_text(), "  Tiếng Việt\n  Hình vẽ");
        press_tikz_key(&mut app, &ctx, Key::Tab, Modifiers::SHIFT);
        assert_eq!(app.tikz.active_text(), committed);
        let outdented_cursor = cursor(&ctx, id);
        assert!(outdented_cursor.primary.index < outdented_cursor.secondary.index);

        // Redo at tip does nothing (discarded old branch).
        press_tikz_key(&mut app, &ctx, Key::Y, CTRL);
        assert_eq!(app.tikz.active_text(), committed);

        // Undo + Shift+Ctrl+Z redo navigates the new branch.
        press_tikz_key(&mut app, &ctx, Key::Z, CTRL);
        assert_eq!(app.tikz.active_text(), "  Tiếng Việt\n  Hình vẽ");
        press_tikz_key(&mut app, &ctx, Key::Z, CTRL | Modifiers::SHIFT);
        assert_eq!(app.tikz.active_text(), committed);
        assert_eq!(cursor(&ctx, id), outdented_cursor);
    }
}
