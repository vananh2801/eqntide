use super::*;
use crate::app::AppTab;

#[test]
fn batch_statistics_survive_tab_changes_and_transient_status_updates() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    app.navigation.tab = AppTab::Batch;
    app.batch.batch_run.total = 73;
    app.batch.batch_run.completed = 73;
    app.batch.batch_run.totals = [800, 780, 18, 2];
    app.batch.batch_run.document_failures = 1;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let summary = app.batch.batch_run.summary(app.persisted.language).unwrap();
    let position = find_text_center(&output, |text| text == summary);
    assert!(position.y > MIN_WINDOW_SIZE[1] - STATUS_BAR_HEIGHT);
    for tab in [AppTab::Editor, AppTab::Settings, AppTab::About] {
        app.navigation.tab = tab;
        app.status = format!("Notice in tab {tab:?}").into();
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(!has_rendered_text(&output, &summary));
        app.navigation.tab = AppTab::Batch;
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(has_rendered_text(&output, &summary));
        assert!(!has_rendered_text(&output, "files processed"));
        assert!(!has_rendered_text(&output, "selected"));
    }
    app.clear_batch();
    assert!(app
        .batch
        .batch_run
        .summary(app.persisted.language)
        .is_none());
}

#[test]
fn clear_all_removes_finished_and_stopped_status_messages() {
    for stopped in [false, true] {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        app.navigation.tab = AppTab::Batch;
        app.office.bridge_ready = true;
        app.push_batch_item(batch::BatchItem::file(PathBuf::from("document.docx")));
        app.batch.batch_run.total = 1;
        app.batch.batch_run.completed = 1;
        app.batch
            .batch_run
            .stop
            .store(stopped, std::sync::atomic::Ordering::Relaxed);
        app.tx.send(Event::BatchDone).unwrap();
        app.process_events(&ctx);
        assert_eq!(
            app.status_text(),
            if stopped {
                "Batch stopped."
            } else {
                "Batch finished."
            }
        );
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let clear = find_text_center(&output, |text| text == "Clear all");
        run_ui_pass_frame(&ctx, &mut app, click_events(clear));
        assert!(app.batch.batch_entries.is_empty());
        assert!(app.status.is_empty());
        for tab in [AppTab::Batch, AppTab::Settings, AppTab::Batch] {
            app.navigation.tab = tab;
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            assert!(!has_rendered_text(&output, "Batch finished."));
            assert!(!has_rendered_text(&output, "Batch stopped."));
            assert!(!has_rendered_text(&output, "Equations:"));
        }
    }
}
