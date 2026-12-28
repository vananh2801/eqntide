use super::*;
use crate::app::AppTab;

#[test]
fn batch_tree_aligns_mixed_siblings_and_uses_quiet_guides() {
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        for scale in [1.0, 1.25] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(mode);
            ctx.set_pixels_per_point(scale);
            let tokens = ThemeTokens::for_mode(mode == egui::Theme::Dark);
            let mut app = crate::app::tests::helpers::app();
            app.navigation.tab = AppTab::Batch;
            for name in ["chapter/lesson.docx", "intro.docx"] {
                app.push_batch_item(batch::BatchItem::from_folder(
                    PathBuf::from("Documents").join(name),
                    PathBuf::from("Documents"),
                ));
            }
            run_ui_pass_frame(&ctx, &mut app, vec![]);
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let text_left = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos),
                        _ => None,
                    })
                    .unwrap()
            };
            let folder = text_left("chapter");
            let file = text_left("intro.docx");
            assert!((folder.x - file.x).abs() < 0.1);
            let file_center = find_text_center(&output, |text| text == "intro.docx");
            let root_toggle = accessible_button_rect(&output, "Collapse Documents");
            let child_toggle = accessible_button_rect(&output, "Collapse chapter");
            let root_check = batch_checkbox_rect(&output, "Documents");
            let child_check = batch_checkbox_rect(&output, "chapter");
            let file_check = batch_checkbox_rect(&output, "intro.docx");
            assert_eq!(child_check.left(), file_check.left());
            assert_eq!(root_check.width(), 24.0);
            assert_eq!(root_check.center().x - root_toggle.center().x, 24.0);
            assert_eq!(child_toggle.center().x, root_check.center().x);
            let folder_texture = app.palette.ui_icons.texture_id("folder-open").unwrap();
            let folder_center = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect
                            .brush
                            .as_ref()
                            .is_some_and(|brush| brush.fill_texture_id == folder_texture)
                            && (rect.rect.center().y - root_toggle.center().y).abs() < 1.0 =>
                    {
                        Some(rect.rect.center())
                    }
                    _ => None,
                })
                .unwrap();
            assert!((folder_center.x - root_check.center().x - 24.0).abs() < 0.5);
            assert!((child_check.center().x - folder_center.x).abs() < 0.5);
            assert!((folder_center.y - root_toggle.center().y).abs() < 0.5);
            let guides: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::LineSegment { points, stroke }
                        if stroke.color == tokens.border_hover.gamma_multiply(0.5) =>
                    {
                        assert_eq!(stroke.width, 1.0);
                        Some(*points)
                    }
                    _ => None,
                })
                .collect();
            assert!(!guides.is_empty());
            assert!(guides
                .iter()
                .filter(|points| points[0].y == points[1].y)
                .all(|points| points[1].x - points[0].x < 24.0));
            assert!(guides
                .iter()
                .any(|points| points[0].x == points[1].x
                    && (points[1].y - file_center.y).abs() <= 2.0));
            assert!(app.palette.ui_icons.get("folder-open").is_some());
            assert_eq!(
                app.palette.ui_icons.get("chevron-down").unwrap().size(),
                [(16.0 * scale).round() as usize; 2]
            );
            let icon = app.palette.ui_icons.get("file").unwrap();
            assert_eq!(icon.size(), [(16.0 * scale).round() as usize; 2]);
        }
    }
}

#[test]
fn batch_tree_chevrons_support_pointer_keyboard_and_active_runs() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.push_batch_item(batch::BatchItem::from_folder(
        PathBuf::from("Documents/lesson.docx"),
        PathBuf::from("Documents"),
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let disclosure = accessible_button_rect(&output, "Collapse Documents");
    assert_eq!(disclosure.size(), Vec2::splat(24.0));
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.rect == disclosure && rect.fill.a() > 0
    )));
    run_ui_pass_frame(&ctx, &mut app, click_events(disclosure.center()));
    assert!(app.batch.batch_collapsed_dirs.contains("root:Documents"));
    assert_eq!(app.selected_batch_count(), 1);
    let disclosure_id = egui::Id::unique(("batch-disclosure", "root:Documents"));
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(
        accessible_button_rect(&output, "Expand Documents"),
        disclosure
    );
    assert_ne!(ctx.memory(|memory| memory.focused()), Some(disclosure_id));
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.rect == disclosure
            && (rect.fill.a() > 0 || rect.stroke.width > 0.0)
    )));
    ctx.memory_mut(|memory| memory.request_focus(disclosure_id));
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.palette.ui_icons.get("folder").is_some());
    assert_eq!(
        app.palette.ui_icons.get("chevron-right").unwrap().size(),
        [16; 2]
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.rect == disclosure && rect.stroke.width > 0.0
    )));
    app.batch.batch_run.running = true;
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(app.batch.batch_collapsed_dirs.is_empty());
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(disclosure_id));
    assert_eq!(app.selected_batch_count(), 1);
    run_ui_pass_frame(&ctx, &mut app, click_events(disclosure.center()));
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_ne!(ctx.memory(|memory| memory.focused()), Some(disclosure_id));
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Rect(rect) if rect.rect == disclosure
            && (rect.fill.a() > 0 || rect.stroke.width > 0.0)
    )));
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let checkbox = batch_checkbox_rect(&output, "Documents");
    run_ui_pass_frame(&ctx, &mut app, click_events(checkbox.center()));
    assert_eq!(app.selected_batch_count(), 1);
}

#[test]
fn batch_tree_row_hover_does_not_capture_selection_or_expansion() {
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(mode);
        let tokens = ThemeTokens::for_mode(mode == egui::Theme::Dark);
        let mut app = crate::app::tests::helpers::app();
        app.navigation.tab = AppTab::Batch;
        app.push_batch_item(batch::BatchItem::file(PathBuf::from("lesson.docx")));
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let label = find_text_center(&output, |text| text.ends_with("lesson.docx"));
        for position in [label, Pos2::new(600.0, label.y)] {
            run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(position)]);
            let output = run_ui_pass_frame(&ctx, &mut app, click_events(position));
            assert_eq!(app.selected_batch_count(), 1);
            assert!(app.batch.batch_collapsed_dirs.is_empty());
            assert_eq!(
                find_text_center(&output, |text| text.ends_with("lesson.docx")),
                label
            );
            let hover_index = output
                .shapes
                .iter()
                .position(|shape| {
                    matches!(&shape.shape,
                        egui::Shape::Rect(rect) if rect.rect.contains(position)
                            && rect.fill == tokens.control_hover_bg.gamma_multiply(0.35)
                    )
                })
                .unwrap();
            let text_index = output
                .shapes
                .iter()
                .position(|shape| {
                    matches!(&shape.shape,
                        egui::Shape::Text(text) if text.galley.text().ends_with("lesson.docx")
                    )
                })
                .unwrap();
            assert!(hover_index < text_index);
        }
    }
}
