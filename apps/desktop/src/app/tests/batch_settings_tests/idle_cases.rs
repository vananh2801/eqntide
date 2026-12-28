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

#[test]
fn versioned_startup_migration_and_matching_relaunch_preserve_idle_zero_write_invariance() {
    let directory = tempfile::tempdir().unwrap();
    let legacy_path = directory.path().join("settings.json");
    std::fs::write(
        &legacy_path,
        r#"{
            "zoom": 2.75,
            "theme": "dark",
            "category": "Scripts",
            "caret_underline": true,
            "recent_palette": ["\\alpha"]
        }"#,
    )
    .unwrap();

    // First launch of 1.10.0 renames legacy settings.json -> settings.1.9.0.json and creates settings.1.10.0.json.
    let ctx = egui::Context::default();
    let first_app = crate::app::tests::helpers::app().with_settings_in_dir(
        directory.path(),
        "1.10.0",
        Some(&ctx),
    );
    let active_path = directory.path().join("settings.1.10.0.json");
    assert!(!legacy_path.exists());
    assert!(directory.path().join("settings.1.9.0.json").is_file());
    assert!(active_path.is_file());
    assert_eq!(first_app.persisted.zoom, 2.75);
    assert_eq!(first_app.persisted.category, "Scripts");
    assert!(first_app.persisted.caret_underline);
    assert!(!first_app.preferences.settings_dirty);

    // Relaunching 1.10.0 and running idle UI frames performs zero disk writes to settings.1.10.0.json.
    let before_file = std::fs::File::open(&active_path).unwrap();
    let before_bytes = std::fs::read(&active_path).unwrap();
    let ctx_relaunch = egui::Context::default();
    let mut second_app = crate::app::tests::helpers::app().with_settings_in_dir(
        directory.path(),
        "1.10.0",
        Some(&ctx_relaunch),
    );
    let output = run_ui_pass_frame(&ctx_relaunch, &mut second_app, vec![]);
    let scripts_pos = category_position(&output, &second_app, "Scripts");
    run_ui_pass_frame(&ctx_relaunch, &mut second_app, click_events(scripts_pos));
    assert_eq!(std::fs::read(&active_path).unwrap(), before_bytes);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(
            std::fs::metadata(&active_path).unwrap().ino(),
            before_file.metadata().unwrap().ino()
        );
    }
    assert_eq!(
        std::fs::metadata(&active_path).unwrap().modified().unwrap(),
        before_file.metadata().unwrap().modified().unwrap()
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
