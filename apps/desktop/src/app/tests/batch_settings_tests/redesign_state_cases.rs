use super::*;
use crate::app::AppTab;
use std::sync::atomic::Ordering;

#[test]
fn batch_tree_preserves_selection_and_completed_run_on_imports() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let directory = tempfile::tempdir().unwrap();
    let folder = directory.path().join("documents");
    std::fs::create_dir(&folder).unwrap();
    let source = folder.join("one.docx");
    std::fs::write(&source, []).unwrap();
    std::fs::write(folder.join("two.docx"), []).unwrap();
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.add_files(vec![source.clone()]);
    app.batch.batch_entries[0].state.selected = false;
    app.batch.batch_run.total = 4;
    app.batch.batch_run.completed = 4;
    app.add_files(vec![folder.clone()]);
    assert_eq!(app.batch.batch_entries.len(), 2);
    assert!(!app.batch.batch_entries[0].state.selected);
    assert_eq!(
        app.batch.batch_entries[0].item.source_root.as_ref(),
        Some(&folder)
    );
    assert!(app.batch.batch_entries[1].state.selected);
    assert_eq!(app.batch.batch_run.total, 4);

    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!has_rendered_text(&output, "Folders"));
    assert!(!has_rendered_text(&output, "Files"));
    assert_eq!(app.selected_batch_count(), 1);
    assert_eq!(app.batch.batch_run.completed, 4);
    app.batch
        .batch_collapsed_dirs
        .insert(format!("root:{}", folder.display()));
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let checkbox = batch_checkbox_rect(&output, "documents");
    run_ui_pass_frame(&ctx, &mut app, click_events(checkbox.center()));
    assert_eq!(app.selected_batch_count(), 2);
    app.select_batch(false);
    assert_eq!(app.selected_batch_count(), 0);
    assert_eq!(app.batch.batch_run.completed, 4);
    app.select_batch(true);
    assert_eq!(app.selected_batch_count(), 2);
}

#[test]
fn batch_mixed_outcomes_and_stop_keep_snapshot_and_separate_error_units() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    for index in 0..4 {
        app.push_batch_item(batch::BatchItem::file(PathBuf::from(format!(
            "document-{index}.docx"
        ))));
        app.batch.batch_entries[index].outcome = batch::BatchOutcome::Waiting;
    }
    app.batch.batch_run.running = true;
    app.batch.batch_run.total = 4;
    app.tx
        .send(Event::Batch(
            0,
            Ok(batch::ConvertDocumentResponse {
                status: "ok".into(),
                found: 6,
                converted: 5,
                skipped: 0,
                errors: 1,
                output_path: "document-0_omml.docx".into(),
            }),
        ))
        .unwrap();
    app.tx
        .send(Event::Batch(1, Err("Cannot read document".into())))
        .unwrap();
    app.process_events(&ctx);
    assert_eq!(app.batch.batch_run.completed, 2);
    assert_eq!(app.batch.batch_run.totals, [6, 5, 0, 1]);
    assert_eq!(app.batch.batch_run.document_failures, 1);
    assert_eq!(
        app.batch.batch_entries[0].outcome.label(),
        "Completed with errors"
    );
    assert!(app.batch.batch_entries[0].outcome.has_errors());
    assert!(app.batch.batch_entries[0].state.last_output.is_some());
    assert_eq!(app.batch.batch_entries[1].outcome.label(), "Failed");

    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let stop = find_text_center(&output, |text| text == "Stop");
    run_ui_pass_frame(&ctx, &mut app, click_events(stop));
    assert!(app.batch.batch_run.stop.load(Ordering::Relaxed));
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_rendered_text(&output, "Stopping…"));
    app.select_batch(false);
    app.clear_batch();
    assert_eq!(app.batch.batch_entries.len(), 4);
    assert_eq!(app.selected_batch_count(), 4);
    app.tx
        .send(Event::Batch(
            2,
            Ok(batch::ConvertDocumentResponse {
                status: "ok".into(),
                found: 1,
                converted: 1,
                skipped: 0,
                errors: 0,
                output_path: "document-2_omml.docx".into(),
            }),
        ))
        .unwrap();
    app.tx.send(Event::BatchDone).unwrap();
    app.process_events(&ctx);
    assert!(!app.batch.batch_run.running);
    assert_eq!(app.batch.batch_entries[2].outcome.label(), "Completed");
    assert_eq!(
        app.batch.batch_entries[3].outcome,
        batch::BatchOutcome::Stopped
    );
    app.select_batch(false);
    assert_eq!(app.batch.batch_run.total, 4);
    assert_eq!(app.batch.batch_run.completed, 3);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!has_rendered_text(&output, "files processed"));
    assert!(has_rendered_text(&output, "Document failures: 1"));
    app.persisted.batch_target = 1;
    app.persisted.batch_font_pt = Some(14.0);
    app.clear_batch();
    assert!(app.batch.batch_entries.is_empty());
    assert_eq!(app.batch.batch_run.total, 0);
    assert_eq!(app.batch.batch_run.totals, [0; 4]);
    assert_eq!(app.persisted.batch_target, 1);
    assert_eq!(app.persisted.batch_font_pt, Some(14.0));
}

#[test]
fn batch_rerun_resets_only_scheduled_rows_and_clear_keeps_documents() {
    let directory = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.error_report_dir = Some(directory.path().join("reports").display().to_string());
    let output_path = directory.path().join("previous-output.docx");
    std::fs::write(&output_path, b"previous output").unwrap();
    for index in 0..2 {
        let input = directory.path().join(format!("input-{index}.docx"));
        std::fs::write(&input, b"invalid document").unwrap();
        app.push_batch_item(batch::BatchItem::file(input));
        app.batch.batch_entries[index].outcome = batch::BatchOutcome::Completed {
            counts: [1, 1, 0, 0],
            output_path: output_path.clone(),
        };
        app.batch.batch_entries[index].state.last_output = Some(batch::BatchRowOutput {
            file_dir: directory.path().to_path_buf(),
            root_output_dir: None,
        });
    }
    app.batch.batch_entries[0].state.selected = false;
    let previous = app.batch.batch_entries[0].outcome.clone();
    app.start_batch();
    assert_eq!(app.batch.batch_run.total, 1);
    assert_eq!(
        app.batch.batch_entries[1].outcome,
        batch::BatchOutcome::Waiting
    );
    assert!(app.batch.batch_entries[1].state.last_output.is_none());
    assert_eq!(app.batch.batch_entries[0].outcome, previous);
    assert!(app.batch.batch_entries[0].state.last_output.is_some());
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.batch.batch_run.running && Instant::now() < deadline {
        app.process_events(&ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!app.batch.batch_run.running);
    assert_eq!(app.batch.batch_run.completed, 1);
    assert_eq!(app.batch.batch_run.document_failures, 1);
    assert_eq!(app.batch.batch_entries[0].outcome, previous);
    app.clear_batch();
    assert_eq!(std::fs::read(&output_path).unwrap(), b"previous output");
    for index in 0..2 {
        assert_eq!(
            std::fs::read(directory.path().join(format!("input-{index}.docx"))).unwrap(),
            b"invalid document"
        );
    }
}
