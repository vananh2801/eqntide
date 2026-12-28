use super::*;
use crate::app::AppTab;

#[test]
fn batch_footer_and_queue_fit_minimum_window_in_all_run_states_and_office() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        for office in [false, true] {
            for target in 0..batch::TARGETS.len() {
                for font in [None, Some(72.0)] {
                    let ctx = egui::Context::default();
                    ThemeTokens::apply_style(&ctx);
                    ctx.set_theme(theme);
                    let mut app = crate::app::tests::helpers::app();
                    app.navigation.tab = AppTab::Batch;
                    app.persisted.batch_target = target;
                    app.persisted.batch_font_pt = font;
                    if office {
                        app.office.session = Some("office-session".into());
                    }
                    for phase in ["empty", "ready", "running", "stopping", "completed"] {
                        if phase == "ready" {
                            app.push_batch_item(batch::BatchItem::file(PathBuf::from(
                                "a".repeat(300) + ".docx",
                            )));
                        }
                        app.batch.batch_run.running = matches!(phase, "running" | "stopping");
                        app.batch
                            .batch_run
                            .stop
                            .store(phase == "stopping", std::sync::atomic::Ordering::Relaxed);
                        if phase == "running" {
                            app.batch.batch_run.total = 1;
                        }
                        if phase == "completed" {
                            app.batch.batch_run.completed = 1;
                        }
                        run_ui_pass_frame(&ctx, &mut app, vec![]);
                        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
                        let action = match phase {
                            "running" => "Stop",
                            "stopping" => "Stopping…",
                            "empty" => "Convert 0 files",
                            _ => "Convert 1 files",
                        };
                        let back = find_text_center(&output, |text| text == "Back");
                        let add = find_text_center(&output, |text| text == "Add files…");
                        let clear = find_text_center(&output, |text| text == "Clear all");
                        let convert = find_text_center(&output, |text| text == action);
                        assert!(back.y < add.y && clear.y < convert.y);
                        assert!((add.y - clear.y).abs() < 1.0);
                        assert!(clear.x > MIN_WINDOW_SIZE[0] - 120.0);
                        for label in [
                            action,
                            "Overwrite originals",
                            batch::TARGETS[target].1,
                            "Size",
                        ] {
                            let center = find_text_center(&output, |text| text == label);
                            assert!(
                                center.x < MIN_WINDOW_SIZE[0] - theme::SPACE_LG,
                                "{label} outside viewport: {center:?}"
                            );
                            assert!(center.y < MIN_WINDOW_SIZE[1] - STATUS_BAR_HEIGHT);
                        }
                        assert!(!has_rendered_text(&output, "Save PNG"));
                        assert!(!has_rendered_text(&output, "Save & Return to Document"));
                        assert!(!has_rendered_text(&output, "Zoom"));
                        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
                            egui::Shape::Text(text) if text.galley.text() == "Batch DOCX")));
                    }
                    let math = app.document.editor.math();
                    let latex = app.source.latex.clone();
                    app.return_to_editor();
                    assert_eq!(app.document.editor.math(), math);
                    assert_eq!(app.source.latex, latex);
                    assert_eq!(app.office.session.is_some(), office);
                    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
                    assert!(has_rendered_text(&output, "Zoom"));
                }
            }
        }
    }
}

#[test]
fn batch_details_bound_long_diagnostics_and_restore_keyboard_focus() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.push_batch_item(batch::BatchItem::file(PathBuf::from(
        "source".repeat(80) + ".docx",
    )));
    app.batch.batch_entries[0].outcome =
        batch::BatchOutcome::Failed("Complete diagnostic message ".repeat(300).into());
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let details = find_text_center(&output, |text| text == "Details");
    run_ui_pass_frame(&ctx, &mut app, click_events(details));
    let (_, return_id) = app.batch.batch_details.unwrap();
    assert!(!app.can_save());
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_rendered_text(&output, "Document details"));
    assert!(has_rendered_text(&output, "Complete diagnostic message"));
    let close = find_text_center(&output, |text| text == "Close");
    assert!(close.x < MIN_WINDOW_SIZE[0] && close.y < MIN_WINDOW_SIZE[1]);
    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    run_ui_pass_frame(&ctx, &mut app, vec![escape]);
    assert!(app.batch.batch_details.is_none());
    assert!(
        crate::ui::modal::read_focus_state(&ctx, egui::Id::unique("batch-outcome-details"))
            .is_none()
    );
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(return_id));
}

#[test]
fn batch_details_actions_move_accent_from_close_to_open_folder() {
    use crate::ui::modal::tests::assert_action;
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.global_style_mut(|style| style.animation_time = 0.001);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.push_batch_item(batch::BatchItem::file(PathBuf::from("source.docx")));
    app.batch.batch_entries[0].outcome = batch::BatchOutcome::Completed {
        counts: [1, 1, 0, 0],
        output_path: PathBuf::from("output/source.docx"),
    };
    app.batch.batch_details = Some((0, egui::Id::NULL));
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let tokens = app.theme_tokens_for_mode(ctx.theme() == egui::Theme::Dark);
    let close = assert_action(&output, "Close", tokens.selected_bg, tokens.selected_fg);
    let open = assert_action(
        &output,
        "Open folder",
        tokens.control_bg,
        tokens.text_primary,
    );
    assert_eq!(close.left() - open.right(), 12.0);
    let output = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::ArrowLeft,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_action(&output, "Close", tokens.control_bg, tokens.text_primary);
    assert_action(
        &output,
        "Open folder",
        tokens.selected_bg,
        tokens.selected_fg,
    );
}
