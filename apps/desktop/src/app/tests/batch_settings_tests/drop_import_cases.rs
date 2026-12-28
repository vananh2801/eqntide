use super::*;
use crate::app::AppTab;

#[derive(Debug)]
struct LocalFile(PathBuf);

impl egui::DroppedFile for LocalFile {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

fn drop_frame(
    ctx: &egui::Context,
    app: &mut App,
    position: Option<Pos2>,
    paths: &[PathBuf],
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            events: position
                .map(|position| vec![egui::Event::PointerMoved(position)])
                .unwrap_or_default(),
            dropped_files: paths
                .iter()
                .map(|path| std::sync::Arc::new(LocalFile(path.clone())) as egui::DroppedFileHandle)
                .collect(),
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

#[test]
fn dropped_folders_share_recursive_filtering_deduplication_and_retained_row_state() {
    let directory = tempfile::tempdir().unwrap();
    let folder = directory.path().join("docs");
    std::fs::create_dir_all(folder.join("chapter")).unwrap();
    std::fs::create_dir_all(folder.join(".hidden")).unwrap();
    for relative in [
        "first.docx",
        "chapter/second.docx",
        "~$lock.docx",
        ".hidden.docx",
        ".hidden/ignored.docx",
        "image.png",
    ] {
        std::fs::write(folder.join(relative), []).unwrap();
    }
    let standalone = directory.path().join("standalone.docx");
    std::fs::write(&standalone, []).unwrap();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.add_files(vec![folder.join("first.docx")]);
    app.batch.batch_entries[0].state.selected = false;
    app.batch.batch_entries[0].outcome = batch::BatchOutcome::Failed("Retained result".into());
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let position = app.batch.file_drag.target.unwrap().center();
    drop_frame(
        &ctx,
        &mut app,
        Some(position),
        &[
            folder.clone(),
            standalone.clone(),
            folder.join("first.docx"),
        ],
    );
    assert_eq!(app.batch.batch_entries.len(), 3);
    assert!(!app.batch.batch_entries[0].state.selected);
    assert!(
        matches!(&app.batch.batch_entries[0].outcome, batch::BatchOutcome::Failed(message) if message.to_string() == "Retained result")
    );
    assert_eq!(app.batch.batch_entries[0].item.source_root, Some(folder));
    assert!(app.batch.batch_entries[1..]
        .iter()
        .all(|entry| entry.state.selected));
    drop_frame(&ctx, &mut app, None, &[]);
    assert_eq!(app.batch.batch_entries.len(), 3);
}

#[test]
fn outside_or_missing_drop_positions_are_rejected_and_never_replayed() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let workspace = app.batch.file_drag.target.unwrap();
    for position in [
        Some(Pos2::new(30.0, 25.0)),
        Some(Pos2::new(500.0, 490.0)),
        Some(Pos2::new(500.0, 550.0)),
        Some(Pos2::new(4.0, 200.0)),
        None,
    ] {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(workspace.center())],
        );
        drop_frame(&ctx, &mut app, position, &[PathBuf::from("ignored.docx")]);
        assert!(app.batch.batch_entries.is_empty());
    }
    app.navigation.tab = AppTab::Settings;
    drop_frame(
        &ctx,
        &mut app,
        Some(workspace.center()),
        &[PathBuf::from("ignored.docx")],
    );
    app.navigation.tab = AppTab::Batch;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.batch.batch_entries.is_empty());
}

#[test]
fn every_part_of_empty_and_populated_workspaces_accepts_and_empty_folders_report_feedback() {
    let directory = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let target = app.batch.file_drag.target.unwrap();
    for (index, position) in [
        target.left_top() + Vec2::splat(3.0),
        Pos2::new(500.0, target.top() + 56.0),
        target.center(),
        target.right_bottom() - Vec2::splat(3.0),
    ]
    .into_iter()
    .enumerate()
    {
        let file = directory.path().join(format!("sample-{index}.docx"));
        std::fs::write(&file, []).unwrap();
        drop_frame(&ctx, &mut app, Some(position), &[file]);
        assert_eq!(app.batch.batch_entries.len(), index + 1);
    }
    drop_frame(
        &ctx,
        &mut app,
        Some(target.center()),
        &[directory.path().join("empty.docx.png")],
    );
    assert_eq!(app.batch.batch_entries.len(), 4);
    let empty = directory.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    drop_frame(&ctx, &mut app, Some(target.center()), &[empty]);
    assert_eq!(
        app.status_text(),
        "No .docx files found in selected folder."
    );
}

#[cfg(unix)]
#[test]
fn dropped_unreadable_folder_reports_scan_failure() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let folder = directory.path().join("unreadable");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o0)).unwrap();
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let position = app.batch.file_drag.target.unwrap().center();
    drop_frame(
        &ctx,
        &mut app,
        Some(position),
        std::slice::from_ref(&folder),
    );
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        app.status_text().starts_with("Failed to scan folder "),
        "{}",
        app.status
    );
    assert!(app.batch.batch_entries.is_empty());
}
