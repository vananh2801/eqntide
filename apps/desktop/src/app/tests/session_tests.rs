use super::super::*;
use super::helpers::*;
use crate::settings::DocumentTarget;
use crate::theme;
use eframe::egui::Stroke;
use std::time::Duration;

#[test]
fn dirty_equation_is_queued_without_mutating_its_target_or_tree() {
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    let before = app.document.editor.math();
    app.handle_window_request(
        request("", Some("<math><mi>y</mi></math>")),
        &egui::Context::default(),
    );
    assert_eq!(app.document.editor.math(), before);
    assert_eq!(app.target(), DocumentTarget::Omml);
    assert_eq!(app.office.queue.len(), 1);
    assert!(matches!(app.office.pending, Some(Intent::Next)));
}

#[test]
fn omml_unsupported_warning_displays_in_status_bar() {
    let cases = [
        (
            r"\enclose{longdiv}{144}",
            "Long division is not supported in OMML",
        ),
        (
            r"\enclose{roundedbox}{x}",
            "Rounded box is not supported in OMML",
        ),
        (
            r"\enclose{verticalstrike}{x}",
            "Vertical strike is not supported in OMML",
        ),
        (
            r"\underddddot{x}",
            "Quadruple underdot is not supported in OMML",
        ),
    ];

    for (latex, expected_msg) in cases {
        let mut app = crate::app::tests::helpers::app();
        let math = eqntide::latex::parse_latex_to_mathml(latex).unwrap();
        app.document.editor.replace(&math);
        app.mark_canvas_changed();
        assert_eq!(app.target(), DocumentTarget::Omml);

        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        output.textures_delta.clear();
        let has_warning = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text_shape) if text_shape.galley.text().contains(expected_msg))
        });
        assert!(
            has_warning,
            "Expected OMML warning in status bar for {latex}"
        );
    }

    for (latex, expected_msg) in [
        (
            r"\enclose{verticalstrike}{x}",
            "Vertical strike is not supported in MathType",
        ),
        (
            r"\enclose{circle}{x}",
            "Circle enclosure is not supported in MathType",
        ),
        (
            r"\enclose{phasorangle}{x}",
            "Phasor angle is not supported in MathType",
        ),
    ] {
        let mut app = crate::app::tests::helpers::app();
        app.persisted.target = DocumentTarget::Mathtype;
        let math = eqntide::latex::parse_latex_to_mathml(latex).unwrap();
        app.document.editor.replace(&math);
        app.mark_canvas_changed();

        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        output.textures_delta.clear();
        let has_warning = output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text_shape) if text_shape.galley.text().contains(expected_msg))
        });
        assert!(
            has_warning,
            "Expected MathType warning in status bar for {latex}"
        );
    }

    // OMML-only unsupported constructs stay silent in the status bar when target is MathType.
    for latex in [
        r"\enclose{longdiv}{144}",
        r"\enclose{roundedbox}{x}",
        r"\underddddot{x}",
    ] {
        let mut app = crate::app::tests::helpers::app();
        app.persisted.target = DocumentTarget::Mathtype;
        let math = eqntide::latex::parse_latex_to_mathml(latex).unwrap();
        app.document.editor.replace(&math);
        app.mark_canvas_changed();

        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        output.textures_delta.clear();
        let has_warning = output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Text(text_shape)
                    if text_shape.galley.text().contains("Warning:")
                        || text_shape.galley.text().contains("is not supported in OMML")
            )
        });
        assert!(
            !has_warning,
            "Unexpected OMML warning in status bar when MathType target is active for {latex}"
        );
    }

    // finish_session(true) in an Office session blocks unsupported constructs for the active target.
    let mut app = crate::app::tests::helpers::app();
    app.office.session = Some("sess-1".into());
    app.persisted.target = DocumentTarget::Omml;
    let math = eqntide::latex::parse_latex_to_mathml(r"\enclose{longdiv}{144}").unwrap();
    app.document.editor.replace(&math);
    app.mark_canvas_changed();
    app.finish_session(true);
    assert!(!app.office.busy);
    assert!(app.status_text().contains("not supported in OMML"));
}

#[test]
fn startup_loading_never_opens_two_sessions_concurrently() {
    let mut app = crate::app::tests::helpers::app();
    app.office.busy = true;
    app.handle_window_request(request("session-one", None), &egui::Context::default());
    app.handle_window_request(request("session-two", None), &egui::Context::default());
    assert_eq!(app.office.queue.len(), 2);
    assert!(app.office.session.is_none());
}

#[test]
fn untouched_office_session_does_not_prompt_even_while_busy() {
    for intent in [Intent::Close, Intent::Next] {
        let mut app = crate::app::tests::helpers::app();
        app.office.session = Some("office".into());
        app.office.pending = Some(intent);
        // Simulate loading/cancellation in flight; don't launch real HTTP.
        app.office.busy = true;
        assert!(!draw_dialogs(&mut app));
        assert!(app.office.pending.is_some());
        assert_eq!(app.office.session.as_deref(), Some("office"));
    }
}

#[test]
fn clean_transition_finishes_without_prompt_and_opens_next_equation() {
    let mut app = crate::app::tests::helpers::app();
    app.office.pending = Some(Intent::Next);
    app.office
        .queue
        .push_back(request("", Some("<math><mi>y</mi></math>")));
    assert!(!draw_dialogs(&mut app));
    assert!(app.office.busy);
    let finished = app.rx.recv_timeout(Duration::from_secs(2)).unwrap();
    app.tx.send(finished).unwrap();
    app.process_events(&egui::Context::default());
    assert_eq!(app.document.editor.math().to_latex(), "y");
    assert!(app.office.pending.is_none());
    assert!(app.office.queue.is_empty());
    assert!(!app.is_dirty());
}

#[test]
fn changed_office_equation_still_prompts_until_undone() {
    let mut app = crate::app::tests::helpers::app();
    app.office.session = Some("office".into());
    app.document.editor.insert_text("x");
    app.office.pending = Some(Intent::Close);
    assert!(draw_dialogs(&mut app));
    assert!(!app.office.busy);
    app.document.editor.undo();
    app.mark_canvas_changed();
    app.office.busy = true;
    assert!(!draw_dialogs(&mut app));
}

#[test]
fn invalid_source_or_changed_size_still_requires_confirmation() {
    for source_draft in [true, false] {
        let mut app = crate::app::tests::helpers::app();
        app.office.pending = Some(Intent::Close);
        if source_draft {
            app.source.latex = "\\frac{".into();
            app.mark_source_changed(Instant::now());
        } else {
            assert!(app.load_math("<math><mi>x</mi></math>", None, None));
            app.office.pending = Some(Intent::Close);
            app.persisted.font_pt += 2.0;
        }
        assert!(draw_dialogs(&mut app));
    }
}

#[test]
fn close_confirmation_respects_initial_edit_vs_insert_baseline() {
    fn close_raw_input() -> egui::RawInput {
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        input
    }

    fn has_finish_modal(output: &egui::FullOutput) -> bool {
        output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Text(text_shape)
                    if text_shape.galley.text() == "Finish current equation"
            )
        })
    }

    // 1. Insert / standalone empty closes immediately without popup even if font size or target changed.
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        app.persisted.font_pt += 2.0;
        app.persisted.target = DocumentTarget::Mathtype;
        let mut out = ctx.run_ui(close_raw_input(), |ui| app.draw_ui(ui));
        out.textures_delta.clear();
        assert!(!has_finish_modal(&out));
        assert!(app.office.allow_close);
        assert!(app.office.pending.is_none());
    }

    // 2. Insert session typed then cleared back to empty closes without popup (even during debounced LaTeX clear).
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        app.document.editor.insert_text("x");
        app.mark_canvas_changed();
        assert!(app.is_dirty());
        app.source.latex.clear();
        app.mark_source_changed(Instant::now() + Duration::from_secs(10));
        assert!(app.source.draft_dirty);
        assert!(!app.is_dirty());
        let mut out = ctx.run_ui(close_raw_input(), |ui| app.draw_ui(ui));
        out.textures_delta.clear();
        assert!(!has_finish_modal(&out));
        assert!(app.office.allow_close);
        assert!(app.office.pending.is_none());
    }

    {
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math("", None, None));
        app.office.session = Some("insert-session".into());
        app.document.editor.insert_text("x");
        app.mark_canvas_changed();
        assert!(app.is_dirty());
        app.document.editor.delete(true);
        app.mark_canvas_changed();
        assert!(!app.is_dirty());
        app.office.pending = Some(Intent::Close);
        assert!(!draw_dialogs(&mut app));
        assert!(app.office.busy);
    }

    // 3. Edit session left untouched cancels/closes without popup.
    {
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math("<math><mi>x</mi></math>", None, None));
        app.office.session = Some("edit-session".into());
        app.office.pending = Some(Intent::Close);
        assert!(!draw_dialogs(&mut app));
        assert!(app.office.busy);
    }

    // 4. Edit session whose pre-existing equation is deleted on canvas MUST prompt.
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math("<math><mi>x</mi></math>", None, None));
        app.office.session = Some("edit-session".into());
        app.document.editor.select_all();
        app.document.editor.delete(true);
        app.mark_canvas_changed();
        assert!(app.document.editor.math().children.is_empty());
        assert!(app.source.latex.is_empty());
        assert!(app.is_dirty());

        let mut out = ctx.run_ui(close_raw_input(), |ui| app.draw_ui(ui));
        out.textures_delta.clear();
        assert!(!app.office.allow_close);
        assert!(matches!(app.office.pending, Some(Intent::Close)));
        assert!(has_finish_modal(&out));
    }

    // 5. Edit session cleared in LaTeX box MUST prompt both during draft_dirty and after parse completes.
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math("<math><mi>x</mi></math>", None, None));
        app.office.session = Some("edit-session".into());
        app.source.latex.clear();
        app.mark_source_changed(Instant::now() + Duration::from_secs(10));
        let generation = app.source.latex_generation;
        assert!(app.source.draft_dirty);
        assert!(app.is_dirty());

        let mut out = ctx.run_ui(close_raw_input(), |ui| app.draw_ui(ui));
        out.textures_delta.clear();
        assert!(!app.office.allow_close);
        assert!(matches!(app.office.pending, Some(Intent::Close)));
        assert!(has_finish_modal(&out));

        app.office.pending = None;
        parsed(&mut app, generation, Ok(eqntide::MathNode::new("math")));
        assert!(app.document.editor.math().children.is_empty());
        assert!(!app.source.draft_dirty);
        assert!(app.is_dirty());

        let mut out = ctx.run_ui(close_raw_input(), |ui| app.draw_ui(ui));
        out.textures_delta.clear();
        assert!(!app.office.allow_close);
        assert!(matches!(app.office.pending, Some(Intent::Close)));
        assert!(has_finish_modal(&out));
    }
}

#[test]
fn running_batch_still_requires_confirmation_even_without_equation_edits() {
    let mut app = crate::app::tests::helpers::app();
    app.office.pending = Some(Intent::Close);
    app.batch.batch_run.running = true;
    assert!(draw_dialogs(&mut app));
}

#[test]
fn duplicate_requests_during_loading_do_not_prompt_or_queue() {
    let mut app = crate::app::tests::helpers::app();
    app.office.busy = true;
    app.office.loading_session = Some("office".into());
    app.handle_window_request(request("office", None), &egui::Context::default());
    // Both bridge callbacks and forwarded custom URIs reach handle_window_request().
    app.handle_launch_args(
        vec!["eqntide://open?session_id=office".into()],
        &egui::Context::default(),
    );
    assert!(app.office.queue.is_empty());
    assert!(app.office.pending.is_none());
    app.tx
        .send(Event::Session(
            "office".into(),
            Ok(serde_json::json!({
                "state": "waiting", "mathml": "<math><mi>x</mi></math>",
                "font_pt": 14, "target_mode": "mathtype"
            })),
        ))
        .unwrap();
    app.process_events(&egui::Context::default());
    assert_eq!(app.office.session.as_deref(), Some("office"));
    assert!(app.office.loading_session.is_none());
    assert!(!app.is_dirty());
    app.handle_window_request(request("office", None), &egui::Context::default());
    assert!(app.office.queue.is_empty());
    assert!(app.office.pending.is_none());
}

#[test]
fn duplicate_queued_session_is_not_added_twice() {
    let mut app = crate::app::tests::helpers::app();
    app.office.session = Some("current".into());
    app.handle_window_request(request("next", None), &egui::Context::default());
    app.handle_window_request(request("next", None), &egui::Context::default());
    assert_eq!(app.office.queue.len(), 1);
    assert!(matches!(app.office.pending, Some(Intent::Next)));
    assert_eq!(app.office.session.as_deref(), Some("current"));
}

#[test]
fn failed_session_load_clears_loading_marker_and_keeps_work() {
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    let before = app.document.editor.math();
    app.office.busy = true;
    app.office.loading_session = Some("office".into());
    app.tx
        .send(Event::Session("office".into(), Err("Unavailable".into())))
        .unwrap();
    app.process_events(&egui::Context::default());
    assert!(app.office.loading_session.is_none());
    assert!(!app.office.busy);
    assert!(app.office.session.is_none());
    assert_eq!(app.document.editor.math(), before);
    assert!(app.status_text().contains("Unavailable"));
}

#[test]
fn successful_office_save_closes_the_window() {
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.office.session = Some("office".into());
    app.office.busy = true;
    app.tx.send(Event::Finished(Ok(()))).unwrap();
    app.process_events(&egui::Context::default());
    assert!(app.office.session.is_none());
    assert!(!app.is_dirty());
    assert!(app.office.close_deadline.is_some());
    app.office.close_deadline = Some(Instant::now());
    app.drain_before_close(&egui::Context::default());
    assert!(app.office.allow_close);
}

#[test]
fn save_shortcut_is_global_and_consumed_once_without_stealing_sum() {
    for focus in [None, Some("equation-canvas"), Some("latex-source")] {
        let ctx = egui::Context::default();
        ctx.begin_pass(egui::RawInput {
            events: vec![save_key(false), save_key(false), save_key(true)],
            ..Default::default()
        });
        if let Some(id) = focus {
            ctx.memory_mut(|mem| mem.request_focus(egui::Id::unique(id)));
        }
        assert!(App::take_save_shortcut(&ctx));
        assert!(!App::take_save_shortcut(&ctx));
        assert_eq!(ctx.input(|input| input.events.len()), 1);
        assert!(
            ctx.input(|input| matches!(&input.events[0], egui::Event::Key {
            key: egui::Key::S, modifiers, ..
        } if modifiers.shift && modifiers.command))
        );
        ctx.end_pass().textures_delta.clear();
    }
}

#[test]
fn save_shortcut_with_a_latex_draft_keeps_the_last_valid_canvas() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);
    let before = app.document.editor.math();
    let ctx = egui::Context::default();
    // Focus the real source widget, then type and save in the same frame.
    ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.memory_mut(|mem| mem.request_focus(egui::Id::unique("latex-source")));
        app.draw_editor(ui);
    })
    .textures_delta
    .clear();
    ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Text("y".into()), save_key(false)],
            ..Default::default()
        },
        |ui| {
            let save = App::take_save_shortcut(&ctx);
            app.draw_editor(ui);
            if save && app.can_save() {
                app.finish_session(true);
            }
        },
    )
    .textures_delta
    .clear();
    assert_eq!(app.document.editor.math(), before);
    assert!(app.source.latex.contains('y'));
    assert!(app.source.draft_dirty);
    assert!(!app.office.busy);
    assert!(app.status_text().contains("valid LaTeX"));
}

#[test]
fn invalid_source_keeps_white_canvas_and_reports_error_only_in_status() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);
    let before = app.document.editor.math();
    app.source.latex = "\\frac{1}".into();
    app.mark_source_changed(Instant::now());
    app.source.latex_error = Some("incomplete fraction".into());
    let ctx = egui::Context::default();
    ctx.set_theme(egui::Theme::Dark);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(940.0, 650.0))),
            ..Default::default()
        },
        |ui| app.draw_shell(ui),
    );
    output.textures_delta.clear();
    let text_shapes: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| {
            if let egui::Shape::Text(text_shape) = &clipped.shape {
                Some(text_shape)
            } else {
                None
            }
        })
        .collect();
    assert!(!text_shapes
        .iter()
        .any(|text_shape| text_shape.galley.text() == "LaTeX"
            || text_shape.galley.text() == app.status_text()));
    let error = text_shapes
        .iter()
        .find(|text_shape| text_shape.galley.text().contains("incomplete fraction"))
        .unwrap();
    assert!(
        error.pos.y > 610.0,
        "error must be in the bottom status bar"
    );
    let pal = app.active_canvas_palette(true);
    assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.fill == pal.bg && rect_shape.rect.width() > 200.0)));
    assert_eq!(app.document.editor.math(), before);
    assert!(app.source.draft_dirty);
}

#[test]
fn invalid_import_keeps_existing_work_and_source() {
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.mark_canvas_changed();
    let before = app.document.editor.math();
    let source = app.source.latex.clone();
    assert!(!app.load_math("<math><bad>", None, None));
    assert_eq!(app.document.editor.math(), before);
    assert_eq!(app.source.latex, source);
}

#[test]
fn session_failure_does_not_clear_dirty_work() {
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.office.session = Some("gone".into());
    app.office.busy = true;
    app.tx
        .send(Event::Finished(Err("Session expired".into())))
        .unwrap();
    app.process_events(&egui::Context::default());
    assert!(app.is_dirty());
    assert_eq!(app.office.session.as_deref(), Some("gone"));
    assert!(!app.office.busy);
    assert!(!app.office.allow_close);
}

#[test]
fn cancel_finish_session_succeeds_even_when_bridge_is_unreachable() {
    let mut app = crate::app::tests::helpers::app();
    app.office.session = Some("expired-session".into());
    app.office.pending = Some(Intent::Close);
    app.finish_session(false);
    let event = app
        .rx
        .recv_timeout(Duration::from_secs(5))
        .expect("cancel finish_session must resolve promptly");
    assert!(
        matches!(event, Event::Finished(Ok(()))),
        "cancel must not trap close on bridge errors"
    );
}

#[test]
fn a_latex_draft_prevents_accidental_save() {
    let mut app = crate::app::tests::helpers::app();
    app.source.draft_dirty = true;
    app.finish_session(true);
    assert!(!app.office.busy);
    assert!(app.status_text().contains("valid LaTeX"));
}

#[test]
fn live_latex_updates_the_equation_without_rewriting_the_source() {
    let mut app = crate::app::tests::helpers::app();
    let source = r"  \frac{x + 1}{2}  ";
    let (generation, _) = source_request(&mut app, source, Instant::now());
    let key = app.canvas_render.render_key;
    parsed(
        &mut app,
        generation,
        eqntide::latex::parse_latex_to_mathml(source).map_err(|err| err.to_string()),
    );
    assert_eq!(app.source.latex, source);
    assert!(!app.source.draft_dirty);
    assert!(app.source.latex_error.is_none());
    assert!(app.canvas_render.render_key > key);
    assert!(app
        .document
        .editor
        .math()
        .iter()
        .iter()
        .any(|node| node.tag == "mfrac"));
}

#[test]
fn live_latex_debounces_until_typing_pauses() {
    let mut app = crate::app::tests::helpers::app();
    let now = Instant::now();
    app.source.latex = "x".into();
    app.mark_source_changed(now);
    assert!(app
        .take_latex_request(now + Duration::from_millis(100))
        .is_none());
    app.source.latex = "x+1".into();
    app.mark_source_changed(now + Duration::from_millis(120));
    assert!(app
        .take_latex_request(now + Duration::from_millis(180))
        .is_none());
    assert_eq!(
        app.take_latex_request(now + Duration::from_millis(300))
            .unwrap()
            .1,
        "x+1"
    );
}

#[test]
fn stale_latex_results_cannot_overwrite_newer_input() {
    let mut app = crate::app::tests::helpers::app();
    let now = Instant::now();
    let (old, _) = source_request(&mut app, "x", now);
    app.source.latex = "y".into();
    app.mark_source_changed(now);
    parsed(
        &mut app,
        old,
        eqntide::latex::parse_latex_to_mathml("x").map_err(|err| err.to_string()),
    );
    assert!(app.document.editor.math().children.is_empty());
    assert!(app.source.draft_dirty);
    assert_eq!(app.source.latex, "y");
    let (latest, source) = app
        .take_latex_request(now + Duration::from_millis(180))
        .unwrap();
    parsed(
        &mut app,
        latest,
        eqntide::latex::parse_latex_to_mathml(&source).map_err(|err| err.to_string()),
    );
    assert_eq!(app.document.editor.math().to_latex(), "y");
    assert!(!app.source.draft_dirty);
}

#[test]
fn invalid_latex_keeps_the_last_valid_equation_and_raw_draft() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);
    let before = app.document.editor.math();
    let key = app.canvas_render.render_key;
    let source = r"\unknowncommand{a}";
    let (generation, _) = source_request(&mut app, source, Instant::now());
    parsed(
        &mut app,
        generation,
        eqntide::latex::parse_latex_to_mathml(source).map_err(|err| err.to_string()),
    );
    assert_eq!(app.document.editor.math(), before);
    assert_eq!(app.canvas_render.render_key, key);
    assert_eq!(app.source.latex, source);
    assert!(app.source.draft_dirty);
    assert!(app.source.latex_error.is_some());
}

#[test]
fn canvas_change_invalidates_its_inflight_source_parse() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);
    let before = app.document.editor.math();
    let (generation, _) = source_request(&mut app, "y", Instant::now());
    app.mark_canvas_changed();
    parsed(
        &mut app,
        generation,
        eqntide::latex::parse_latex_to_mathml("y").map_err(|err| err.to_string()),
    );
    assert_eq!(app.document.editor.math(), before);
    assert_eq!(app.source.latex, "x");
    assert!(!app.source.draft_dirty);
}

#[test]
fn live_source_replacement_can_undo_to_original_mathml_attributes() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi mathvariant=\"bold\">x</mi></math>", None, None);
    let before = app.document.editor.math();
    let (generation, _) = source_request(&mut app, "y", Instant::now());
    parsed(
        &mut app,
        generation,
        eqntide::latex::parse_latex_to_mathml("y").map_err(|err| err.to_string()),
    );
    app.document.editor.undo();
    app.mark_canvas_changed();
    assert_eq!(app.document.editor.math(), before);
}

#[test]
fn clearing_latex_clears_canvas_through_the_background_worker() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);
    app.source.latex = String::new();
    app.mark_source_changed(Instant::now() - Duration::from_secs(1));
    app.request_latex_parse(&egui::Context::default());
    let result = app.rx.recv_timeout(Duration::from_secs(2)).unwrap();
    app.tx.send(result).unwrap();
    app.process_events(&egui::Context::default());
    assert!(app.document.editor.math().children.is_empty());
    assert!(!app.source.draft_dirty);
    assert!(app.source.latex.is_empty());
}

#[test]
fn live_latex_source_blocks_invalid_commands_and_keeps_valid_style_groups() {
    for invalid in [
        r"\mathbb{1^2}",
        r"\text{}",
        r"\textstyle",
        r"\mathcal{1}",
        r"\left",
        r"\left(",
        r"\left( x",
        r"x \right)",
    ] {
        let mut app = crate::app::tests::helpers::app();
        app.load_math("<math><mi>x</mi></math>", None, None);
        app.office.session = Some("sess-1".into());
        let before = app.document.editor.math();
        app.source.latex = invalid.into();
        app.mark_source_changed(Instant::now() - Duration::from_secs(1));
        app.request_latex_parse(&egui::Context::default());
        let result = app.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        app.tx.send(result).unwrap();
        app.process_events(&egui::Context::default());

        assert_eq!(app.document.editor.math(), before, "{invalid}");
        assert!(app.source.draft_dirty, "{invalid}");
        assert!(
            app.source
                .latex_error
                .as_deref()
                .is_some_and(|err| err.contains("Invalid LaTeX command")),
            "expected latex_error for `{invalid}`, got {:?}",
            app.source.latex_error
        );
        app.finish_session(true);
        assert!(!app.office.busy, "saving must stay blocked for `{invalid}`");
        assert!(
            app.status_text().contains("Wait for valid LaTeX"),
            "{}",
            app.status
        );

        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        out.textures_delta.clear();
        assert!(
            out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) => text_shape.galley.text().contains("LaTeX error:"),
                _ => false,
            }),
            "status bar should show LaTeX error for `{invalid}`"
        );
    }

    for valid in [r"\text{ }", r"{\textstyle \frac{1}{2}}", r"\mathbf{x^2}"] {
        let mut app = crate::app::tests::helpers::app();
        app.source.latex = valid.into();
        app.mark_source_changed(Instant::now() - Duration::from_secs(1));
        app.request_latex_parse(&egui::Context::default());
        let result = app.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        app.tx.send(result).unwrap();
        app.process_events(&egui::Context::default());

        assert!(!app.source.draft_dirty, "{valid}");
        assert!(
            app.source.latex_error.is_none(),
            "{valid}: {:?}",
            app.source.latex_error
        );
        assert!(!app.document.editor.math().children.is_empty(), "{valid}");
    }
}

fn modal_key_event(key: egui::Key, shift: bool) -> egui::Event {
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
fn finish_equation_modal_centers_over_backdrop_and_ignores_outside_clicks() {
    let ctx = egui::Context::default();
    crate::app::register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.global_style_mut(|style| style.animation_time = 0.001);
    use crate::ui::modal::tests::assert_action;
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.mark_canvas_changed();
    app.office.pending = Some(Intent::Close);

    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let window_size = Vec2::from(MIN_WINDOW_SIZE);
    let window_center = Pos2::new(window_size.x / 2.0, window_size.y / 2.0);
    let heading_center = find_text_center(&out, |text| text == "Finish current equation");
    let tokens = app.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
    let save_rect = assert_action(&out, "Save", tokens.selected_bg, tokens.selected_fg);
    let discard_rect = assert_action(&out, "Discard", tokens.control_bg, tokens.text_primary);
    let cancel_rect = assert_action(&out, "Cancel", tokens.control_bg, tokens.text_primary);
    let cancel_center = cancel_rect.center();
    assert_eq!(discard_rect.left() - save_rect.right(), 12.0);
    assert_eq!(cancel_rect.left() - discard_rect.right(), 12.0);
    assert_eq!(save_rect.min.y, discard_rect.min.y);
    assert_eq!(save_rect.max.y, discard_rect.max.y);
    assert_eq!(cancel_rect.min.y, discard_rect.min.y);
    assert!(save_rect.right() < discard_rect.left());
    assert!(discard_rect.right() < cancel_rect.left());
    fn find_modal_rect(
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
                    && rect_shape.corner_radius == theme::MODAL_CORNER_RADIUS
                    && rect_shape.stroke == Stroke::NONE
                    && rect_shape.rect.contains(heading)
                    && rect_shape.rect.contains(button) =>
            {
                Some(rect_shape.rect)
            }
            egui::Shape::Vec(inner) => inner
                .iter()
                .find_map(|child| find_modal_rect(child, heading, button, max_width)),
            _ => None,
        }
    }
    let modal_rect = out
        .shapes
        .iter()
        .find_map(|clipped| {
            find_modal_rect(&clipped.shape, heading_center, cancel_center, window_size.x)
        })
        .expect("centered Finish current equation modal rect");
    assert!(
        modal_rect.width() >= 250.0 && modal_rect.width() <= 325.0,
        "expected fitted Finish modal width (250..=325px), got {}",
        modal_rect.width()
    );
    assert!(
        (modal_rect.center().x - window_center.x).abs() < 4.0
            && (modal_rect.center().y - window_center.y).abs() < 4.0,
        "expected centered modal rect near {window_center:?}, got {:?}",
        modal_rect.center()
    );
    assert!(
        (heading_center.x - modal_rect.center().x).abs() < 4.0,
        "expected centered heading near modal center {}, got {}",
        modal_rect.center().x,
        heading_center.x
    );
    let left_gap = save_rect.left() - modal_rect.left();
    let right_gap = modal_rect.right() - cancel_rect.right();
    assert!(
        (left_gap - right_gap).abs() <= 2.0,
        "expected centered [Save] [Discard] [Cancel] row inside modal: left_gap={left_gap}, right_gap={right_gap}"
    );
    assert!(
        !out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Text(text_shape)
                if text_shape.galley.text() == "Save your changes, discard them, or continue editing."
        )),
        "subtitle should be omitted from Finish current equation modal"
    );
    assert!(
        out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.rect == Rect::from_min_size(Pos2::ZERO, window_size)
                    && rect_shape.fill.a() > 0
        )),
        "expected full-window modal backdrop scrim"
    );

    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(Pos2::new(10.0, 10.0)));
    assert!(
        matches!(app.office.pending, Some(Intent::Close)),
        "clicking outside modal backdrop must do nothing"
    );
}

#[test]
fn finish_equation_modal_opens_on_canvas_escape_and_closes_on_second_escape() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.mark_canvas_changed();

    // Prime canvas focus first.
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let canvas_id = App::editor_focus_id(StartupFocus::Canvas);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Pressing Escape on canvas opens the modal without immediately self-closing on the same frame.
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![modal_key_event(egui::Key::Escape, false)],
    );
    assert!(matches!(app.office.pending, Some(Intent::Close)));

    // Settle the modal sizing pass, then press Escape again to continue editing.
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![modal_key_event(egui::Key::Escape, false)],
    );
    assert!(app.office.pending.is_none());
    assert_eq!(app.document.editor.math().to_latex(), "x");

    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(
        ctx.memory(|mem| mem.has_focus(canvas_id)),
        "Escape should restore focus back to the active editor"
    );
}

#[test]
fn finish_equation_modal_keyboard_navigation_and_enter_activation() {
    // 1. Default initial focus lands on Save; Enter triggers finish_session(true).
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        app.office.session = Some("office".into());
        app.document.editor.insert_text("x");
        app.mark_canvas_changed();
        app.office.pending = Some(Intent::Close);

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::Enter, false)],
        );
        assert!(
            app.office.busy,
            "Enter on initial focus should activate Save"
        );
    }

    // 2. Tab, Shift+Tab, ArrowLeft, and ArrowRight cycle cleanly among modal buttons without escaping.
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        app.office.bridge_ready = false; // Show status bar Retry button behind modal to verify Tab traps inside modal.
        app.document.editor.insert_text("x");
        app.mark_canvas_changed();
        app.office.pending = Some(Intent::Close);

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let save_id = ctx.memory(|mem| mem.focused()).expect("Save initial focus");

        // Tab: Save -> Discard -> Cancel -> Save (wrapped)
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![modal_key_event(egui::Key::Tab, false)]);
        let discard_id = ctx.memory(|mem| mem.focused()).expect("Discard focus");
        assert_ne!(discard_id, save_id);

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![modal_key_event(egui::Key::Tab, false)]);
        let cancel_id = ctx.memory(|mem| mem.focused()).expect("Cancel focus");
        assert_ne!(cancel_id, save_id);
        assert_ne!(cancel_id, discard_id);

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![modal_key_event(egui::Key::Tab, false)]);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(save_id));

        // Shift+Tab: Save -> Cancel
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![modal_key_event(egui::Key::Tab, true)]);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(cancel_id));

        // ArrowLeft / ArrowRight: Cancel -> Discard -> Save -> Discard -> Cancel
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::ArrowLeft, false)],
        );
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(discard_id));
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::ArrowLeft, false)],
        );
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(save_id));
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::ArrowRight, false)],
        );
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(discard_id));
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::ArrowRight, false)],
        );
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(cancel_id));

        // Enter on Cancel dismisses the modal cleanly.
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::Enter, false)],
        );
        assert!(app.office.pending.is_none());
    }

    // 3. When batch_running is true, Stop batch receives initial focus and activates on Enter.
    {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        app.batch.batch_run.running = true;
        app.office.pending = Some(Intent::Close);

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        ctx.global_style_mut(|style| style.animation_time = 0.001);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let tokens = app.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
        use crate::ui::modal::tests::assert_action;
        assert_action(
            &output,
            "Stop batch",
            tokens.selected_bg,
            tokens.selected_fg,
        );
        for label in ["Save", "Discard", "Cancel"] {
            assert_action(
                &output,
                label,
                tokens.control_disabled_bg,
                tokens.text_disabled,
            );
        }
        let stop_id = ctx
            .memory(|mem| mem.focused())
            .expect("Stop batch initial focus");
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![modal_key_event(egui::Key::Tab, false)]);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(stop_id));
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![modal_key_event(egui::Key::Enter, false)],
        );
        assert!(app
            .batch
            .batch_run
            .stop
            .load(std::sync::atomic::Ordering::Relaxed));
    }
}

#[test]
fn desktop_editor_errors_group_by_session_id_and_surface_report_status_without_polluting_default() {
    let ctx = egui::Context::default();

    // 1. Without an explicit error_report_dir in cfg!(test), failures never write to real user dirs.
    let mut isolated_app = super::helpers::app();
    assert!(!isolated_app.load_math("<math><broken", None, None));
    assert!(!isolated_app.status_text().contains("Error report saved:"));

    // 2. With an explicit temp error_report_dir and active Office session, errors group into one bundle.
    let report_root = tempfile::tempdir().unwrap();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.error_report_dir = Some(report_root.path().to_string_lossy().into_owned());
    app.sync_error_report_dir();
    app.office.session = Some("sess-desktop-99".into());
    app.office.session_operation = Some("edit".into());
    app.office.session_source_app = Some("word".into());

    app.apply_render_result(&ctx, 1.0, Err("font glyph missing".into()));
    assert!(
        app.status_text().contains("Error report saved:"),
        "status={}",
        app.status
    );

    app.tx
        .send(Event::Finished(Err("bridge timeout".into())))
        .unwrap();
    app.process_events(&ctx);
    assert!(
        app.status_text().contains("Error report saved:"),
        "status={}",
        app.status
    );

    let bundles: Vec<_> = std::fs::read_dir(report_root.path())
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|ft| ft.is_dir()))
        .map(|entry| entry.path())
        .collect();
    assert_eq!(
        bundles.len(),
        1,
        "both session errors must share one bundle"
    );
    let bname = bundles[0].file_name().unwrap().to_string_lossy();
    assert!(bname.ends_with("_edit"), "{bname}");
    let md = std::fs::read_to_string(bundles[0].join(format!("{bname}.md"))).unwrap();
    assert!(md.contains("**Total Errors:** 2"));
    assert!(md.contains("font glyph missing"));
    assert!(md.contains("bridge timeout"));

    // 3. BatchReportSaved + BatchDone surfaces the saved report path in status.
    let fake_bundle = report_root
        .path()
        .join("eqntide-error_20260615_120000_convert-omml");
    app.tx
        .send(Event::BatchReportSaved(fake_bundle.clone()))
        .unwrap();
    app.tx.send(Event::BatchDone).unwrap();
    app.process_events(&ctx);
    assert!(app.status_text().contains("Batch finished."));
    assert!(app.status_text().contains("Error report saved:"));
    assert!(app
        .status_text()
        .contains("eqntide-error_20260615_120000_convert-omml"));
}

#[test]
fn desktop_error_reports_redact_ipc_secret() {
    let ctx = egui::Context::default();
    let state_dir = tempfile::tempdir().unwrap();
    let report_root = tempfile::tempdir().unwrap();
    let (raw_tx, rx) = std::sync::mpsc::channel();
    let tx = crate::EventSender::new(raw_tx);

    let instance = crate::instance::acquire_in(state_dir.path(), &[], tx.clone())
        .unwrap()
        .expect("acquire primary instance");
    let ipc_secret = instance.ipc_secret().to_owned();
    assert!(ipc_secret.len() >= 32);

    let mut app = App::from_parts(Some(instance), tx, rx, Vec::new());
    app.persisted.error_report_dir = Some(report_root.path().to_string_lossy().into_owned());
    app.sync_error_report_dir();

    // 1. Standalone desktop recorder scrubs ipc.secret from Markdown and inline payloads.
    let standalone_bundle = app
        .record_editor_error(
            "uri_launch",
            &format!("IPC launch failed for token {ipc_secret}"),
            Some("sess-ipc-standalone"),
            Some("edit"),
            Some("desktop"),
            Some("latex"),
            Some(&format!("secret={ipc_secret}")),
        )
        .expect("standalone error report written");
    let standalone_name = standalone_bundle.file_name().unwrap().to_string_lossy();
    let standalone_md =
        std::fs::read_to_string(standalone_bundle.join(format!("{standalone_name}.md"))).unwrap();
    assert!(!standalone_md.contains(&ipc_secret), "{standalone_md}");
    assert!(standalone_md.contains("<REDACTED>"), "{standalone_md}");

    // 2. Hosted bridge recorder also scrubs ipc.secret once attached via Event::Bridge.
    let server =
        eqntide_bridge::start_bridge_server(eqntide_bridge::BridgeServerConfig::new("127.0.0.1:0"))
            .expect("start test bridge");
    app.tx.send(Event::Bridge(Ok(Some(server)))).unwrap();
    app.process_events(&ctx);

    let bridge_bundle = app
        .record_editor_error(
            "session_update",
            &format!("bridge update leaked {ipc_secret}"),
            Some("sess-ipc-bridge"),
            Some("edit"),
            Some("word"),
            Some("mathml"),
            Some(&format!("<math><mi>{ipc_secret}</mi></math>")),
        )
        .expect("bridge error report written");
    let bridge_name = bridge_bundle.file_name().unwrap().to_string_lossy();
    let bridge_md =
        std::fs::read_to_string(bridge_bundle.join(format!("{bridge_name}.md"))).unwrap();
    assert!(!bridge_md.contains(&ipc_secret), "{bridge_md}");
    assert!(bridge_md.contains("<REDACTED>"), "{bridge_md}");
}

#[test]
fn unsafe_uri_session_ids_and_missing_state_payloads_are_rejected() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();

    app.handle_launch_args(
        vec![
            "eqntide://open?session_id=latest".into(),
            "eqntide://open?session_id=foo%2Fwait%3Ftimeout%3D300".into(),
        ],
        &ctx,
    );
    assert!(app.office.session.is_none());
    assert!(app.office.loading_session.is_none());
    assert!(!app.office.busy);

    app.office.loading_session = Some("sess-1".into());
    app.tx
        .send(Event::Session(
            "sess-1".into(),
            Ok(serde_json::json!({
                "status": "ok",
                "session_id": "sess-1"
            })),
        ))
        .unwrap();
    app.process_events(&ctx);
    assert!(app.office.session.is_none());
    assert!(app.office.loading_session.is_none());
    assert!(!app.office.busy);
}

#[test]
fn desktop_bridge_roundtrip_preserves_source_handles_canvas_palette_invalid_draft_and_comment_free_reopen(
) {
    let server = eqntide_bridge::start_bridge_server(eqntide_bridge::BridgeServerConfig {
        window_callback: Some(std::sync::Arc::new(|_| {})),
        ..eqntide_bridge::BridgeServerConfig::new("127.0.0.1:0")
    })
    .expect("start test bridge");
    let base_url = format!("http://{}", server.addr());
    let token = server.auth_token().to_owned();

    // 1. Typed LaTeX input with explicit scopes + bridge Insert/Edit Equation + Toggle LaTeX.
    let mut app = crate::app::tests::helpers::app();
    app.persisted.target = DocumentTarget::Mathtype;
    let initial_source = r"\mathit{ABC}+\mathbf{x^2-2x+1=0}";
    let (generation, _) = source_request(&mut app, initial_source, Instant::now());
    parsed(
        &mut app,
        generation,
        App::parse_desktop_latex(initial_source),
    );
    assert_eq!(app.document.editor.committed_source(), Some(initial_source));
    assert_eq!(app.source.latex, initial_source);

    // Invalid draft stays excluded from committed source and blocks save until cleared.
    let (bad_gen, bad_source) = source_request(&mut app, r"\frac{", Instant::now());
    assert!(app.source.draft_dirty);
    assert_eq!(app.document.editor.committed_source(), Some(initial_source));
    parsed(&mut app, bad_gen, App::parse_desktop_latex(&bad_source));
    assert!(app.source.draft_dirty);
    assert_eq!(app.document.editor.committed_source(), Some(initial_source));
    app.office.session = Some("blocked-sess".into());
    app.finish_session(true);
    assert!(!app.office.busy);
    assert!(app.status_text().contains("valid LaTeX"));

    // Canvas edit clears the invalid draft while keeping unaffected explicit `\mathit{ABC}`.
    super::helpers::canvas_key(&mut app, egui::Key::End);
    super::helpers::canvas_key(&mut app, egui::Key::Backspace);
    super::helpers::type_canvas(&mut app, "3");
    assert!(!app.source.draft_dirty);
    assert!(app.source.latex.contains(r"\mathit{ABC}"));
    assert!(app.source.latex.ends_with('3'));

    // Palette insertion appends a structured template while preserving `\mathit{ABC}`.
    super::helpers::type_canvas(&mut app, "+");
    app.insert_template(r"\alpha");
    assert!(app.source.latex.contains(r"\mathit{ABC}"));
    assert!(app.source.latex.contains(r"\alpha"));
    let expected_after_palette = app.document.editor.committed_source().unwrap().to_owned();
    assert_eq!(app.source.latex, expected_after_palette);

    let open_insert = crate::runtime::post_with_base(
        &base_url,
        "/session/open",
        &serde_json::json!({
            "data": "",
            "format": "latex",
            "target_mode": "mathtype",
            "font_pt": 12.0,
            "operation": "insert"
        }),
        &token,
    )
    .unwrap();
    let insert_id = open_insert["session_id"].as_str().unwrap();
    crate::runtime::post_with_base(
        &base_url,
        &format!("/session/{insert_id}/update"),
        &serde_json::json!({
            "mathml": app.document.editor.math().to_xml(),
            "latex": app.document.editor.committed_source(),
            "target_mode": app.target(),
            "font_pt": app.font_pt(),
            "symbol_notation": app.persisted.symbol_notation,
        }),
        &token,
    )
    .unwrap();
    let insert_wait = crate::runtime::get_with_base(
        &base_url,
        &format!("/session/{insert_id}/wait?timeout=1"),
        &token,
    )
    .unwrap();
    let saved_flat_opc = insert_wait["flat_opc"].as_str().unwrap().to_owned();
    if let Some(emf_path) = insert_wait["emf_path"].as_str() {
        let _ = std::fs::remove_file(emf_path);
    }

    // 2. Edit Equation reopen restores verified scopes even when MathML is supplied.
    let reopen_res = crate::runtime::post_with_base(
        &base_url,
        "/session/open",
        &serde_json::json!({
            "data": saved_flat_opc,
            "format": "flat_opc_mathtype",
            "target_mode": "mathtype",
            "font_pt": 12.0,
            "operation": "edit"
        }),
        &token,
    )
    .unwrap();
    let edit_id = reopen_res["session_id"].as_str().unwrap();
    let edit_state =
        crate::runtime::get_with_base(&base_url, &format!("/session/{edit_id}"), &token).unwrap();
    let mut reopened_app = super::helpers::app();
    assert!(reopened_app.load_math(
        edit_state["mathml"].as_str().unwrap(),
        edit_state["latex"].as_str(),
        edit_state["font_pt"].as_f64().map(|value| value as f32),
    ));
    assert_eq!(
        reopened_app.document.editor.committed_source(),
        Some(expected_after_palette.as_str())
    );
    assert_eq!(reopened_app.source.latex, expected_after_palette);

    // 3. Reopening and resaving a previously comment-free object produces a verified MTEF comment.
    let raw_math = eqntide::latex::parse_latex_to_mathml("a+b").unwrap();
    let raw_mtef = eqntide::mtef::build_mtef(&eqntide::mathml_to_mtef_bytes(&raw_math).unwrap());
    let raw_ole = eqntide::make_ole(&eqntide::mtef::wrap_equation_native(&raw_mtef)).unwrap();
    let cf_open = crate::runtime::post_with_base(
        &base_url,
        "/session/open",
        &serde_json::json!({
            "data": eqntide::base64_encode(&raw_ole),
            "format": "ole_base64",
            "target_mode": "mathtype",
            "font_pt": 12.0,
            "operation": "edit"
        }),
        &token,
    )
    .unwrap();
    let cf_id = cf_open["session_id"].as_str().unwrap();
    let cf_state =
        crate::runtime::get_with_base(&base_url, &format!("/session/{cf_id}"), &token).unwrap();
    let mut cf_app = super::helpers::app();
    assert!(cf_app.load_math(
        cf_state["mathml"].as_str().unwrap(),
        cf_state["latex"].as_str(),
        Some(12.0),
    ));
    super::helpers::canvas_key(&mut cf_app, egui::Key::End);
    super::helpers::type_canvas(&mut cf_app, "+c");
    crate::runtime::post_with_base(
        &base_url,
        &format!("/session/{cf_id}/update"),
        &serde_json::json!({
            "mathml": cf_app.document.editor.math().to_xml(),
            "latex": cf_app.document.editor.committed_source(),
            "target_mode": "mathtype",
            "font_pt": 12.0,
        }),
        &token,
    )
    .unwrap();
    let cf_wait = crate::runtime::get_with_base(
        &base_url,
        &format!("/session/{cf_id}/wait?timeout=1"),
        &token,
    )
    .unwrap();
    if let Some(emf_path) = cf_wait["emf_path"].as_str() {
        let _ = std::fs::remove_file(emf_path);
    }
    let decoded_cf = eqntide::flat_opc_to_decoded(cf_wait["flat_opc"].as_str().unwrap()).unwrap();
    assert_eq!(decoded_cf.verified_source.as_deref(), Some("a+b+c"));

    // 4. Insert Equation purely from canvas + palette without typing in the LaTeX box.
    let mut canvas_app = super::helpers::app();
    canvas_app.persisted.target = DocumentTarget::Mathtype;
    canvas_app.insert_template(r"\frac{#?}{#?}");
    super::helpers::type_canvas(&mut canvas_app, "1");
    super::helpers::canvas_key_with_modifiers(
        &mut canvas_app,
        egui::Key::ArrowRight,
        egui::Modifiers::CTRL,
    );
    super::helpers::type_canvas(&mut canvas_app, "2");
    assert_eq!(canvas_app.source.latex, r"\frac{1}{2}");
    assert_eq!(canvas_app.document.editor.committed_source(), None);

    let canvas_open = crate::runtime::post_with_base(
        &base_url,
        "/session/open",
        &serde_json::json!({
            "data": "",
            "format": "latex",
            "target_mode": "mathtype",
            "font_pt": 12.0,
            "operation": "insert"
        }),
        &token,
    )
    .unwrap();
    let canvas_id = canvas_open["session_id"].as_str().unwrap();
    crate::runtime::post_with_base(
        &base_url,
        &format!("/session/{canvas_id}/update"),
        &serde_json::json!({
            "mathml": canvas_app.document.editor.math().to_xml(),
            "latex": canvas_app.document.editor.committed_source(),
            "target_mode": canvas_app.target(),
            "font_pt": canvas_app.font_pt(),
            "symbol_notation": canvas_app.persisted.symbol_notation,
        }),
        &token,
    )
    .unwrap();
    let canvas_wait = crate::runtime::get_with_base(
        &base_url,
        &format!("/session/{canvas_id}/wait?timeout=1"),
        &token,
    )
    .unwrap();
    let canvas_flat_opc = canvas_wait["flat_opc"].as_str().unwrap();
    let canvas_decoded = eqntide::flat_opc_to_decoded(canvas_flat_opc).unwrap();
    assert_eq!(
        canvas_decoded.verified_source.as_deref(),
        Some(r"\frac{1}{2}")
    );
    let canvas_emf_bytes = std::fs::read(canvas_wait["emf_path"].as_str().unwrap()).unwrap();
    let _ = std::fs::remove_file(canvas_wait["emf_path"].as_str().unwrap());
    let canvas_emf_mtef = eqntide::extract_mtef_from_emf(&canvas_emf_bytes).unwrap();
    assert_eq!(
        eqntide::try_mtef_to_decoded(&canvas_emf_mtef)
            .unwrap()
            .unwrap()
            .verified_source
            .as_deref(),
        Some(r"\frac{1}{2}")
    );
}

#[test]
fn equation_canvas_navigates_placeholders_with_ctrl_arrow_and_locks_tab_as_noop() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let canvas_id = App::editor_focus_id(StartupFocus::Canvas);
    app.insert_template(r"\frac{#?}{#?}");
    let _ = super::helpers::run_ui_pass_frame(&ctx, &mut app, vec![]);
    ctx.memory_mut(|mem| mem.request_focus(canvas_id));
    let _ = super::helpers::run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    let numerator_caret = app.document.editor.caret();
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        let _ = super::helpers::run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::Key {
                    key: egui::Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                egui::Event::Text("\t".into()),
            ],
        );
        assert_eq!(app.document.editor.caret(), numerator_caret);
        assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    }

    // Ctrl+Shift+ArrowRight must not trigger placeholder navigation.
    let _ = super::helpers::run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL | egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        }],
    );
    assert_eq!(app.document.editor.caret(), numerator_caret);

    // Ctrl+ArrowRight moves to denominator; Ctrl+ArrowLeft returns to numerator.
    let _ = super::helpers::run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
    );
    let denominator_caret = app.document.editor.caret();
    assert_ne!(denominator_caret, numerator_caret);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    let _ = super::helpers::run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::ArrowLeft,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
    );
    assert_eq!(app.document.editor.caret(), numerator_caret);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
}

#[test]
fn physics_draft_keeps_committed_math_and_restores_unit_powers() {
    let mut app = crate::app::tests::helpers::app();
    let initial = r"\qty{9.81}{m/s^2}";
    let changed = r"\qty{9.81}{m/s^3}";
    for source in [initial, r"\qty{9.81}{}", changed] {
        let (generation, _) = source_request(&mut app, source, Instant::now());
        let result = App::parse_desktop_latex(source);
        parsed(&mut app, generation, result);
        if source.ends_with("{}") {
            assert!(app
                .source
                .latex_error
                .as_deref()
                .unwrap()
                .contains("unit argument"));
            assert_eq!(app.source.latex, source);
            assert_eq!(
                app.document.editor.math(),
                App::parse_desktop_latex(initial).unwrap()
            );
        } else {
            assert!(app.source.latex_error.is_none());
        }
    }
    app.document.editor.undo();
    app.mark_canvas_changed();
    assert_eq!(app.source.latex, initial);
    app.document.editor.redo();
    app.mark_canvas_changed();
    assert_eq!(app.source.latex, changed);
}
