use super::*;
use crate::app::AppTab;

fn drag_frame(
    ctx: &egui::Context,
    app: &mut App,
    size: Vec2,
    position: Option<Pos2>,
    hovered: bool,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            hovered_files: if hovered {
                vec![egui::HoveredFile {
                    path: Some(PathBuf::from("offer.docx")),
                    ..Default::default()
                }]
            } else {
                vec![]
            },
            events: vec![position.map_or(egui::Event::PointerGone, egui::Event::PointerMoved)],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

#[test]
fn drop_workspace_has_balanced_padding_and_identical_empty_populated_bounds() {
    for size in [Vec2::from(MIN_WINDOW_SIZE), Vec2::new(1400.0, 800.0)] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app = crate::app::tests::helpers::app();
        app.navigation.tab = AppTab::Batch;
        let mut bounds = None;
        for populated in [false, true] {
            if populated {
                app.add_files(vec![PathBuf::from("sample.docx")]);
            }
            drag_frame(&ctx, &mut app, size, None, false);
            let idle = drag_frame(&ctx, &mut app, size, None, false);
            let workspace = app.batch.file_drag.target.unwrap();
            assert_eq!(workspace.top(), 54.0);
            assert_eq!(workspace.left(), 12.0);
            assert_eq!(workspace.right(), size.x - 12.0);
            assert_eq!(workspace.bottom(), size.y - STATUS_BAR_HEIGHT - 56.0 - 12.0);
            if let Some(previous) = bounds {
                assert_eq!(workspace, previous);
            }
            bounds = Some(workspace);
            let back = find_text_center(&idle, |text| text == "Back");
            let convert = find_text_center(&idle, |text| text.starts_with("Convert "));
            assert!(!workspace.contains(back));
            assert!(!workspace.contains(convert));
            assert!(has_rendered_text(&idle, "Add files…"));
            let guiding = drag_frame(&ctx, &mut app, size, Some(back), true);
            assert!(has_rendered_text(
                &guiding,
                "Drop DOCX files or folders here"
            ));
            assert!(!has_rendered_text(&guiding, "Add files…"));
            assert!(!has_rendered_text(&guiding, "sample.docx"));
            assert!(has_rendered_text(&guiding, "Back"));
            assert!(has_rendered_text(&guiding, "Overwrite originals"));
            assert_eq!(app.batch.file_drag.target, Some(workspace));
            for position in [
                workspace.center(),
                workspace.left_top() + Vec2::splat(4.0),
                workspace.right_bottom() - Vec2::splat(4.0),
            ] {
                let ready = drag_frame(&ctx, &mut app, size, Some(position), true);
                assert!(has_rendered_text(&ready, "Release to add files"));
                assert_eq!(app.batch.file_drag.target, Some(workspace));
            }
            let ended = drag_frame(&ctx, &mut app, size, None, false);
            assert!(has_rendered_text(&ended, "Add files…"));
            assert!(!has_rendered_text(&ended, "Release to add files"));
        }
    }
}

#[test]
fn ordinary_pointer_hover_and_blocked_workspaces_do_not_invite_file_drops() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    let size = Vec2::from(MIN_WINDOW_SIZE);
    let center = Some(Pos2::new(500.0, 250.0));
    let idle = drag_frame(&ctx, &mut app, size, center, false);
    assert!(!has_rendered_text(&idle, "Release to add files"));
    for phase in [
        "running", "stopping", "modal", "busy", "editor", "settings", "about",
    ] {
        let mut app = crate::app::tests::helpers::app();
        app.navigation.tab = match phase {
            "editor" => AppTab::Editor,
            "settings" => AppTab::Settings,
            "about" => AppTab::About,
            _ => AppTab::Batch,
        };
        app.batch.batch_run.running = matches!(phase, "running" | "stopping");
        app.batch
            .batch_run
            .stop
            .store(phase == "stopping", std::sync::atomic::Ordering::Relaxed);
        app.office.busy = phase == "busy";
        app.office.pending = (phase == "modal").then_some(Intent::Close);
        let output = drag_frame(&ctx, &mut app, size, center, true);
        assert!(
            !has_rendered_text(&output, "Release to add files"),
            "{phase}"
        );
        assert!(
            !has_rendered_text(&output, "Drop DOCX files or folders here"),
            "{phase}"
        );
    }
}

#[test]
fn upload_artwork_is_visible_and_cached_at_integer_and_fractional_scales() {
    use crate::ui::svg;
    for scale in [1.0_f32, 1.25, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let mut app = crate::app::tests::helpers::app();
        app.navigation.tab = AppTab::Batch;
        let size = Vec2::from(MIN_WINDOW_SIZE);
        drag_frame(&ctx, &mut app, size, Some(Pos2::new(500.0, 250.0)), true);
        let texture = app.palette.ui_icons.get("file-upload").unwrap();
        assert_eq!(texture.size(), [(20.0 * scale).round() as usize; 2]);
        let count = svg::rasterization_count();
        drag_frame(&ctx, &mut app, size, Some(Pos2::new(30.0, 20.0)), true);
        assert_eq!(svg::rasterization_count(), count);
        let pixels = svg::rasterize(
            crate::ui::icons::tabler_icon_source("file-upload").as_bytes(),
            [25, 25],
        );
        assert!(pixels.pixels.iter().any(|pixel| pixel.a() > 0));
    }
}
