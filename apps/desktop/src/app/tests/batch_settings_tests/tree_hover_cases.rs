use super::*;
use crate::app::AppTab;

#[test]
fn batch_tree_icon_hover_squares_are_uniform_and_inset_from_row_edges() {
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
            app.push_batch_item(batch::BatchItem::from_folder(
                PathBuf::from("Documents/lesson.docx"),
                PathBuf::from("Documents"),
            ));
            run_ui_pass_frame(&ctx, &mut app, vec![]);
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let disclosure = accessible_button_rect(&output, "Collapse Documents");
            let checkbox = batch_checkbox_rect(&output, "Documents");
            let folder = disclosure.translate(Vec2::new(48.0, 0.0));
            let file_checkbox = batch_checkbox_rect(&output, "lesson.docx");
            let file = file_checkbox.translate(Vec2::new(24.0, 0.0));
            for target in [disclosure, checkbox, folder, file] {
                run_ui_pass_frame(
                    &ctx,
                    &mut app,
                    vec![egui::Event::PointerMoved(target.center())],
                );
                let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
                assert!(
                    output.shapes.iter().any(|shape| matches!(&shape.shape,
                        egui::Shape::Rect(rect) if rect.rect == target
                            && rect.fill == tokens.control_hover_bg
                            && rect.corner_radius == theme::COMPACT_CORNER_RADIUS
                    )),
                    "missing 24px compact hover surface at {target:?} in {mode:?}/{scale}"
                );
                let row = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if rect.rect.contains(target.center())
                                && rect.fill == tokens.control_hover_bg.gamma_multiply(0.35) =>
                        {
                            Some(rect.rect)
                        }
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(target.size(), Vec2::splat(24.0));
                assert!(target.left() >= row.left() + 8.0);
                if target == disclosure {
                    assert_eq!(target.left() - row.left(), 8.0);
                }
            }
            for target in [folder, file] {
                run_ui_pass_frame(&ctx, &mut app, click_events(target.center()));
                assert!(app.batch.batch_collapsed_dirs.is_empty());
                assert_eq!(app.selected_batch_count(), 1);
            }
        }
    }
}
