use super::*;
use crate::app::AppTab;

#[test]
fn batch_svg_checkboxes_keep_geometry_and_descendant_selection_for_all_states() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    for name in ["chapter/one.docx", "two.docx"] {
        app.push_batch_item(batch::BatchItem::from_folder(
            PathBuf::from("Documents").join(name),
            PathBuf::from("Documents"),
        ));
    }
    app.batch.batch_entries[1].state.selected = false;
    app.batch
        .batch_collapsed_dirs
        .insert("root:Documents/chapter".into());
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let partial = batch_checkbox_rect(&output, "Documents");
    assert_eq!(partial.size(), Vec2::splat(24.0));
    let partial_texture = app.palette.ui_icons.texture_id("square-minus").unwrap();
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.brush.as_ref().is_some_and(|brush|
            brush.fill_texture_id == partial_texture) && partial.contains_rect(rect.rect)
    )));
    run_ui_pass_frame(&ctx, &mut app, click_events(partial.center()));
    assert_eq!(app.selected_batch_count(), 2);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(batch_checkbox_rect(&output, "Documents"), partial);
    let checked_texture = app.palette.ui_icons.texture_id("square-check").unwrap();
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.brush.as_ref().is_some_and(|brush|
            brush.fill_texture_id == checked_texture) && partial.contains_rect(rect.rect)
    )));
    app.batch.batch_run.running = true;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, click_events(partial.center()));
    assert_eq!(app.selected_batch_count(), 2);
    app.batch.batch_run.running = false;
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
    let disclosure = egui::Id::unique(("batch-disclosure", "root:Documents"));
    ctx.memory_mut(|memory| memory.request_focus(disclosure));
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    for key in [egui::Key::Tab, egui::Key::Space] {
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    assert_eq!(app.selected_batch_count(), 0);
    assert!(app
        .batch
        .batch_collapsed_dirs
        .contains("root:Documents/chapter"));
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(batch_checkbox_rect(&output, "Documents"), partial);
    let square_texture = app.palette.ui_icons.texture_id("square").unwrap();
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.brush.as_ref().is_some_and(|brush|
            brush.fill_texture_id == square_texture) && partial.contains_rect(rect.rect)
    )));
}
