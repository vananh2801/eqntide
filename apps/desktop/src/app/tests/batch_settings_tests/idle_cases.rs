use super::*;

#[test]
fn idle_hover_and_reselecting_category_do_not_create_or_replace_preferences() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let fractions = category_position(&output, &app, "Fractions");
    run_ui_pass_frame(&ctx, &mut app, click_events(fractions));
    assert!(
        !path.exists(),
        "an unchanged selection must not create settings"
    );

    let scripts = category_position(&output, &app, "Scripts");
    run_ui_pass_frame(&ctx, &mut app, click_events(scripts));
    assert_eq!(Settings::load_from_path(&path).category, "Scripts");
    let original = std::fs::File::open(&path).unwrap();
    let original_bytes = std::fs::read(&path).unwrap();
    run_ui_pass_frame(&ctx, &mut app, click_events(scripts));
    for index in 0..4 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                time: Some(f64::from(index) + 10.0),
                focused: index % 2 == 0,
                events: vec![egui::Event::PointerMoved(fractions)],
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
    }
    assert_eq!(std::fs::read(&path).unwrap(), original_bytes);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().ino(),
            original.metadata().unwrap().ino()
        );
    }
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        original.metadata().unwrap().modified().unwrap()
    );
}

fn category_position(output: &egui::FullOutput, app: &App, category: &str) -> Pos2 {
    let texture = app
        .ui_icon_texture_id(palette::ui_group(category).unwrap().icons[0])
        .unwrap();
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rectangle)
                if rectangle
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == texture) =>
            {
                Some(rectangle.rect.center())
            }
            _ => None,
        })
        .unwrap()
}
