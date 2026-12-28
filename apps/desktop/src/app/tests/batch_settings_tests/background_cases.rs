use super::*;
use crate::app::AppTab;

#[test]
fn settings_opacity_level_controls_reflect_accent_and_interactions() {
    let dir = tempfile::tempdir().unwrap();
    let bg_png = dir.path().join("bg.png");
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([120, 120, 120, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&bg_png, image::ImageFormat::Png)
        .unwrap();

    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        let tokens = ThemeTokens::for_mode(dark_mode);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);
        let mut app = crate::app::tests::helpers::app();
        app.set_background_image_from_path(&bg_png, &ctx);
        app.persisted.background_accent_enabled = false;
        app.navigation.tab = AppTab::Settings;

        let run_tall_frame = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(MIN_WINDOW_SIZE[0], 720.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.draw_ui(ui),
            );
            output.textures_delta.clear();
            output
        };

        let _ = run_tall_frame(&ctx, &mut app, vec![]);
        let out = run_tall_frame(&ctx, &mut app, vec![]);

        let find_level_box = |frame: &egui::FullOutput,
                              row_y: f32,
                              expected_track: egui::Color32,
                              expected_fill: egui::Color32,
                              label: &str| {
            let track = frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == expected_track
                            && (rect_shape.rect.width() - 220.0).abs() <= 0.5
                            && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5
                            && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                            && (rect_shape.rect.center().y - row_y).abs() <= 2.0 =>
                    {
                        Some((rect_shape.rect, rect_shape.stroke))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label} level-fill track in {theme:?}"));
            let fill = frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == expected_fill
                            && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                            && (rect_shape.rect.left() - track.0.left()).abs() <= 0.5
                            && rect_shape.rect.top() >= track.0.top() - 0.5
                            && rect_shape.rect.bottom() <= track.0.bottom() + 0.5 =>
                    {
                        Some((
                            rect_shape.rect.intersect(clipped.clip_rect),
                            rect_shape.stroke,
                        ))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label} level-fill fill in {theme:?}"));
            (track, fill)
        };

        let overlay_label_pos = find_text_center(&out, |text| text == "Overlay opacity");
        let canvas_label_pos = find_text_center(&out, |text| text == "Canvas opacity");
        let ((overlay_track, overlay_track_stroke), (overlay_fill, overlay_fill_stroke)) =
            find_level_box(
                &out,
                overlay_label_pos.y,
                tokens.control_bg,
                tokens.soft_accent_fill(false, true),
                "Overlay opacity",
            );
        assert_eq!(overlay_track_stroke, Stroke::NONE);
        assert_eq!(overlay_fill_stroke, Stroke::NONE);
        let expected_fraction = (app.persisted.background_opacity - 0.38) / 0.62;
        assert!((overlay_fill.width() - 220.0 * expected_fraction).abs() <= 1.0);
        let overlay_pct_pos = find_text_center(&out, |text| text == "81%");
        assert!(overlay_track.contains(overlay_pct_pos));
        assert!((overlay_pct_pos.x - overlay_track.center().x).abs() <= 2.0);
        assert!(!out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) => {
                text_shape.galley.text() == "81%"
                    && clipped.shape.visual_bounding_rect().left() > overlay_track.right()
            }
            _ => false,
        }));
        assert!(!out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape) => {
                (rect_shape.rect.center().y - overlay_label_pos.y).abs() <= 2.0
                    && (rect_shape.rect.width() - rect_shape.rect.height()).abs() <= 0.5
                    && rect_shape.rect.height() >= 10.0
                    && rect_shape.rect.height() <= 18.0
            }
            _ => false,
        }));

        let ((canvas_track, canvas_track_stroke), (canvas_fill, _)) = find_level_box(
            &out,
            canvas_label_pos.y,
            tokens.control_bg,
            tokens.soft_accent_fill(false, true),
            "Canvas opacity",
        );
        assert_eq!(canvas_track_stroke, Stroke::NONE);
        assert!((canvas_fill.width() - 220.0).abs() <= 0.5);
        let canvas_pct_pos = find_text_center(&out, |text| text == "100%");
        assert!(canvas_track.contains(canvas_pct_pos));
        assert!((canvas_pct_pos.x - canvas_track.center().x).abs() <= 2.0);

        // Hovering updates track and fill tones without painting a border stroke.
        let hovered_out = run_tall_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(overlay_track.center())],
        );
        let ((_, hovered_track_stroke), (_, hovered_fill_stroke)) = find_level_box(
            &hovered_out,
            overlay_label_pos.y,
            tokens.control_hover_bg,
            tokens.soft_accent_fill(true, true),
            "hovered Overlay opacity",
        );
        assert_eq!(hovered_track_stroke, Stroke::NONE);
        assert_eq!(hovered_fill_stroke, Stroke::NONE);

        // Mouse-wheel scrolling over Settings opacity bars never alters opacity values.
        let _ = run_tall_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(overlay_track.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!((app.persisted.background_opacity - 0.81).abs() < 1e-6);
        let _ = run_tall_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(canvas_track.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, -1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!((app.persisted.canvas_opacity - 1.0).abs() < 1e-6);

        // Horizontal dragging updates Overlay opacity across 38%..=100% cleanly.
        let drag_start = overlay_track.center();
        let drag_end = Pos2::new(drag_start.x - 40.0, drag_start.y);
        let _ = run_tall_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(drag_start),
                egui::Event::PointerButton {
                    pos: drag_start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let _ = run_tall_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(drag_end)]);
        let _ = run_tall_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: drag_end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(
            app.persisted.background_opacity < 0.81 && app.persisted.background_opacity >= 0.38
        );

        // Clicking enters text-edit focus with a 1px accent border and accepts numeric entry.
        let _ = run_tall_frame(&ctx, &mut app, click_events(overlay_track.center()));
        let focused_out = run_tall_frame(&ctx, &mut app, vec![]);
        assert!(focused_out
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape) => {
                    rect_shape.rect.contains(overlay_track.center())
                        && (rect_shape.rect.width() - 220.0).abs() <= 1.0
                        && rect_shape.stroke == Stroke::new(1.0, tokens.accent)
                }
                _ => false,
            }));
        let _ = run_tall_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::Text("50".into()),
                egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!((app.persisted.background_opacity - 0.50).abs() < 1e-6);
    }
}

#[test]
fn missing_or_corrupt_background_falls_back_gracefully_and_preserves_state() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    Settings {
        zoom: 2.75,
        background_image: Some("does-not-exist.png".into()),
        ..Settings::default()
    }
    .save_to_path(&settings_path)
    .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    ctx.set_theme(egui::Theme::Light);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.background.background_texture.is_none());
    assert_eq!(app.persisted.zoom, 2.75);
    let opaque_tokens = ThemeTokens::for_mode(false);
    assert!(out.shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Rect(rect_shape) => rect_shape.fill == opaque_tokens.panel_bg,
        _ => false,
    }));

    // Importing a valid image, then attempting to import a corrupt image preserves the working background.
    let valid_png = dir.path().join("ok.png");
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([10, 20, 30, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&valid_png, image::ImageFormat::Png)
        .unwrap();
    app.set_background_image_from_path(&valid_png, &ctx);
    let active_name = app
        .persisted
        .background_image
        .clone()
        .expect("active background");
    assert!(app.background.background_texture.is_some());

    let corrupt = dir.path().join("bad.webp");
    std::fs::write(&corrupt, b"corrupt image bytes").unwrap();
    app.tx.send(Event::BackgroundImage(corrupt)).unwrap();
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(
        app.persisted.background_image.as_deref(),
        Some(active_name.as_str())
    );
    assert!(app.background.background_texture.is_some());
    assert!(app.background.background_error.is_some());
}

#[test]
fn settings_app_background_controls_persist_opacity_and_clear_managed_file() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("bg.jpg");
    let img = image::RgbaImage::from_pixel(80, 60, image::Rgba([90, 130, 170, 255]));
    image::DynamicImage::ImageRgba8(img)
        .to_rgb8()
        .save_with_format(&img_path, image::ImageFormat::Jpeg)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    app.navigation.tab = AppTab::Settings;
    app.set_background_image_from_path(&img_path, &ctx);
    let managed_name = app.persisted.background_image.clone().unwrap();
    let managed_path =
        settings::resolve_managed_background_path(&settings_path, &managed_name).unwrap();
    assert!(managed_path.exists());

    // Adjust overlay and canvas opacity via Settings UI / persisted state.
    assert_eq!(
        app.persisted.canvas_opacity,
        settings::DEFAULT_CANVAS_OPACITY
    );
    app.persisted.background_opacity = 0.45;
    app.persisted.canvas_opacity = 0.62;
    app.preferences.settings_dirty = true;
    let out = run_ui_pass_sized(&ctx, &mut app, Vec2::new(MIN_WINDOW_SIZE[0], 900.0));
    let on_disk = Settings::load_from_path(&settings_path);
    assert!((on_disk.background_opacity - 0.45).abs() < 1e-6);
    assert!((on_disk.canvas_opacity - 0.62).abs() < 1e-6);
    assert!(find_text_center(&out, |text| text == "App background").x > 0.0);
    let overlay_pos = find_text_center(&out, |text| text == "Overlay opacity");
    let canvas_pos = find_text_center(&out, |text| text == "Canvas opacity");
    assert!(overlay_pos.x > 0.0);
    assert!(canvas_pos.x > 0.0);
    assert!(
        canvas_pos.y > overlay_pos.y,
        "Canvas opacity ({}) should render below Overlay opacity ({})",
        canvas_pos.y,
        overlay_pos.y
    );
    assert!(find_text_center(&out, |text| text == "45%").x > 0.0);
    assert!(find_text_center(&out, |text| text == "62%").x > 0.0);

    // No filename or status text is rendered beside the thumbnail.
    assert!(!out.shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Text(text_shape) => {
            let txt = text_shape.galley.text();
            txt.starts_with("Active:")
                || txt.starts_with("Saved (Solid mode):")
                || txt == "Solid background"
                || txt.contains(&managed_name)
        }
        _ => false,
    }));

    // Thumbnail, Choose image…, and Clear are vertically centered on the same row.
    let thumb_rect = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if (rect_shape.rect.width() - 72.0).abs() <= 1.0
                    && (rect_shape.rect.height() - 48.0).abs() <= 1.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("background thumbnail rect");
    let button_rect_for = |label: &str| {
        let text_pos = find_text_center(&out, |text| text == label);
        out.shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.rect.contains(text_pos)
                        && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .min_by(|first, second| first.width().total_cmp(&second.width()))
            .unwrap_or_else(|| panic!("missing button rect for {label}"))
    };
    let choose_btn_rect = button_rect_for("Choose image…");
    let clear_btn_rect = button_rect_for("Clear");
    assert!(
        (choose_btn_rect.center().y - thumb_rect.center().y).abs() <= 1.0,
        "Choose image button center y {} != thumbnail center y {}",
        choose_btn_rect.center().y,
        thumb_rect.center().y
    );
    assert!(
        (clear_btn_rect.center().y - thumb_rect.center().y).abs() <= 1.0,
        "Clear button center y {} != thumbnail center y {}",
        clear_btn_rect.center().y,
        thumb_rect.center().y
    );

    // Click "Clear" button in Settings.
    let clear_pos = find_text_center(&out, |text| text == "Clear");
    let _ = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        Vec2::new(MIN_WINDOW_SIZE[0], 900.0),
        click_events(clear_pos),
    );
    assert_eq!(app.persisted.background_image, None);
    assert!(app.background.background_texture.is_none());
    assert!(!managed_path.exists());
    let after_clear = Settings::load_from_path(&settings_path);
    assert_eq!(after_clear.background_image, None);
}

#[test]
fn async_background_import_events_apply_and_discard_stale_results() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("async-bg.png");
    let img = image::RgbaImage::from_pixel(64, 48, image::Rgba([45, 95, 160, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    app.navigation.tab = AppTab::Settings;

    // Current sequence displays importing indicator in the bottom status bar and applies result upon completion.
    app.background.background_import_seq = 1;
    app.tx.send(Event::BackgroundImportStarted(1)).unwrap();
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.background.background_importing);
    let importing_pos = find_text_center(&out, |text| text == "Importing background image…");
    assert!(
        importing_pos.y >= MIN_WINDOW_SIZE[1] - STATUS_BAR_HEIGHT,
        "Importing indicator y={} should render in the bottom status bar",
        importing_pos.y
    );

    let prepared = settings::prepare_background_import(&img_path, Some(&settings_path)).unwrap();
    let stale_path =
        settings::resolve_managed_background_path(&settings_path, &prepared.filename).unwrap();
    assert!(stale_path.exists());

    // Clearing while an import is in flight in Image mode supersedes seq=1 so late result is discarded and cleaned up.
    app.persisted.background_mode = BackgroundMode::Image;
    let image_mode_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let clear_pos = find_text_center(&image_mode_out, |text| text == "Clear");
    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(clear_pos));
    assert!(!app.background.background_importing);

    app.tx
        .send(Event::BackgroundImported(1, Ok(prepared)))
        .unwrap();
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.persisted.background_image, None);
    assert!(app.background.background_texture.is_none());
    assert!(!stale_path.exists());

    // Matching sequence applies immediately.
    let seq = app.background.background_import_seq + 1;
    app.background.background_import_seq = seq;
    let fresh = settings::prepare_background_import(&img_path, Some(&settings_path)).unwrap();
    let fresh_name = fresh.filename.clone();
    app.tx.send(Event::BackgroundImportStarted(seq)).unwrap();
    app.tx
        .send(Event::BackgroundImported(seq, Ok(fresh)))
        .unwrap();
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!app.background.background_importing);
    assert_eq!(
        app.persisted.background_image.as_deref(),
        Some(fresh_name.as_str())
    );
    assert!(app.background.background_texture.is_some());
}

#[test]
fn settings_background_mode_toggle_is_non_destructive_and_gates_accent_checkbox() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("azure-bg.png");
    let img = image::RgbaImage::from_pixel(72, 48, image::Rgba([20, 150, 230, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    app.background.native_software_background = true;
    app.navigation.tab = AppTab::Settings;

    // In Solid mode, Image-only background controls stay hidden while background_error remains visible.
    let min_out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
    let solid_toggle_pos = find_text_center(&min_out, |text| text == "Solid");
    assert!(solid_toggle_pos.x > 0.0);
    assert!(find_text_center(&min_out, |text| text == "Image").x > 0.0);
    let checkbox_label = "Match accent color to background";
    for hidden_label in [
        "Choose image…",
        "Clear",
        checkbox_label,
        "Overlay opacity",
        "Canvas opacity",
    ] {
        assert!(
            !has_rendered_text(&min_out, hidden_label),
            "{hidden_label} must be hidden when Solid mode is selected"
        );
    }
    app.background.background_error = Some("Background import failed test".into());
    let err_out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
    let err_pos = find_text_center(&err_out, |text| text == "Background import failed test");
    assert!(err_pos.y > solid_toggle_pos.y);
    app.background.background_error = None;

    // Import an image: switches to Image mode, extracts chromatic accent, and persists.
    app.set_background_image_from_path(&img_path, &ctx);
    let managed_name = app
        .persisted
        .background_image
        .clone()
        .expect("managed background name");
    let managed_path =
        settings::resolve_managed_background_path(&settings_path, &managed_name).unwrap();
    assert!(managed_path.exists());
    assert_eq!(app.persisted.background_mode, BackgroundMode::Image);
    let extracted_seed = app
        .persisted
        .background_accent
        .expect("extracted background accent");
    assert_eq!(app.active_accent_seed(), Some(extracted_seed));
    assert!(app.software_background(&egui::Visuals::dark()).is_some());

    // Switch to Solid via Settings button: non-destructive (managed file + accent seed preserved).
    let tall = Vec2::new(MIN_WINDOW_SIZE[0], 900.0);
    let image_out = run_ui_pass_sized(&ctx, &mut app, tall);
    let solid_pos = find_text_center(&image_out, |text| text == "Solid");
    let solid_out = run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(solid_pos));
    assert_eq!(app.persisted.background_mode, BackgroundMode::Solid);
    assert_eq!(
        app.persisted.background_image.as_deref(),
        Some(managed_name.as_str())
    );
    assert_eq!(app.persisted.background_accent, Some(extracted_seed));
    assert_eq!(app.active_accent_seed(), None);
    assert!(managed_path.exists());
    assert!(app.software_background(&egui::Visuals::dark()).is_none());
    assert!(
        !solid_out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) => {
                let txt = text_shape.galley.text();
                txt.starts_with("Saved (Solid mode):") || txt.starts_with("Active:")
            }
            _ => false,
        })
    );
    // Solid mode hides the thumbnail and all Image-only sub-controls while preserving saved settings.
    for hidden_label in [
        "Choose image…",
        "Clear",
        checkbox_label,
        "Overlay opacity",
        "Canvas opacity",
    ] {
        assert!(
            !has_rendered_text(&solid_out, hidden_label),
            "{hidden_label} must remain hidden after switching back to Solid"
        );
    }
    assert!(!solid_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if (rect_shape.rect.width() - 72.0).abs() <= 0.5
                && (rect_shape.rect.height() - 48.0).abs() <= 0.5
    )));

    let saved_solid = Settings::load_from_path(&settings_path);
    assert_eq!(saved_solid.background_mode, BackgroundMode::Solid);
    assert_eq!(
        saved_solid.background_image.as_deref(),
        Some(managed_name.as_str())
    );
    assert_eq!(saved_solid.background_accent, Some(extracted_seed));

    // In Image mode without a loaded texture, Image sub-controls appear disabled with muted contrast.
    let find_level_track =
        |frame: &egui::FullOutput, row_y: f32, expected_fill: egui::Color32, name: &str| {
            frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == expected_fill
                            && (rect_shape.rect.center().y - row_y).abs() <= 2.0
                            && (rect_shape.rect.width() - 220.0).abs() <= 0.5
                            && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5
                            && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS =>
                    {
                        Some((rect_shape.rect, rect_shape.stroke))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
    let saved_texture = app.background.background_texture.take();
    app.persisted.background_mode = BackgroundMode::Image;
    let no_tex_out = run_ui_pass_sized(&ctx, &mut app, tall);
    let opacity_y = find_text_center(&no_tex_out, |text| text == "Overlay opacity").y;
    let disabled_tokens = ThemeTokens::for_mode(ctx.theme() == egui::Theme::Dark);
    let (disabled_overlay_track, disabled_overlay_stroke) = find_level_track(
        &no_tex_out,
        opacity_y,
        disabled_tokens.control_disabled_bg,
        "disabled Overlay opacity track",
    );
    assert_eq!(disabled_overlay_stroke, Stroke::NONE);
    assert!(no_tex_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape.fill == disabled_tokens.soft_accent_fill(false, false)
                && (rect_shape.rect.left() - disabled_overlay_track.left()).abs() <= 0.5
                && (rect_shape.rect.center().y - opacity_y).abs() <= 2.0
    )));
    let canvas_opacity_pos = find_text_center(&no_tex_out, |text| text == "Canvas opacity");
    assert!(canvas_opacity_pos.y > opacity_y);
    let (disabled_canvas_track, disabled_canvas_stroke) = find_level_track(
        &no_tex_out,
        canvas_opacity_pos.y,
        disabled_tokens.control_disabled_bg,
        "disabled Canvas opacity track",
    );
    assert_eq!(disabled_canvas_stroke, Stroke::NONE);
    assert!(no_tex_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape.fill == disabled_tokens.soft_accent_fill(false, false)
                && (rect_shape.rect.left() - disabled_canvas_track.left()).abs() <= 0.5
                && (rect_shape.rect.center().y - canvas_opacity_pos.y).abs() <= 2.0
    )));
    let _ = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        tall,
        click_events(Pos2::new(
            disabled_canvas_track.center().x - 40.0,
            canvas_opacity_pos.y,
        )),
    );
    let _ = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        tall,
        vec![
            egui::Event::PointerMoved(disabled_canvas_track.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, -1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(
        app.persisted.canvas_opacity,
        settings::DEFAULT_CANVAS_OPACITY
    );
    let cb_pos_disabled = find_text_center(&no_tex_out, |text| text == checkbox_label);
    let _ = run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(cb_pos_disabled));
    assert!(app.persisted.background_accent_enabled);
    app.background.background_texture = saved_texture;
    app.persisted.background_mode = BackgroundMode::Solid;
    let solid_out = run_ui_pass_sized(&ctx, &mut app, tall);

    // Switch back to Image via Settings button: immediately restores image + extracted accent.
    let img_btn_pos = find_text_center(&solid_out, |text| text == "Image");
    let back_to_img_out = run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(img_btn_pos));
    // Dragging the enabled Canvas opacity level-fill box updates state and writes to disk.
    let image_tokens = ThemeTokens::for_mode_with_background_and_accent(
        ctx.theme() == egui::Theme::Dark,
        true,
        app.persisted.background_opacity,
        Some(extracted_seed),
    );
    let canvas_row_y = find_text_center(&back_to_img_out, |text| text == "Canvas opacity").y;
    let (enabled_canvas_track, _) = find_level_track(
        &back_to_img_out,
        canvas_row_y,
        image_tokens.control_bg,
        "enabled Canvas opacity track",
    );
    let enabled_canvas_center = enabled_canvas_track.center();
    let drag_end = Pos2::new(enabled_canvas_center.x - 80.0, canvas_row_y);
    let _ = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        tall,
        vec![
            egui::Event::PointerMoved(enabled_canvas_center),
            egui::Event::PointerButton {
                pos: enabled_canvas_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let _ = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        tall,
        vec![egui::Event::PointerMoved(drag_end)],
    );
    let _ = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        tall,
        vec![egui::Event::PointerButton {
            pos: drag_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(app.persisted.canvas_opacity < 0.95);
    assert!(
        (Settings::load_from_path(&settings_path).canvas_opacity - app.persisted.canvas_opacity)
            .abs()
            < 1e-6
    );
    assert_eq!(app.persisted.background_mode, BackgroundMode::Image);
    assert_eq!(app.active_accent_seed(), Some(extracted_seed));
    assert!(app.software_background(&egui::Visuals::dark()).is_some());

    // Unchecking and re-checking the accent checkbox toggles active_accent_seed and persists.
    let cb_pos_img = find_text_center(&back_to_img_out, |text| text == checkbox_label);
    let unchecked_out = run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(cb_pos_img));
    assert!(!app.persisted.background_accent_enabled);
    assert_eq!(app.active_accent_seed(), None);
    assert!(!Settings::load_from_path(&settings_path).background_accent_enabled);

    let cb_pos_recheck = find_text_center(&unchecked_out, |text| text == checkbox_label);
    let _ = run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(cb_pos_recheck));
    assert!(app.persisted.background_accent_enabled);
    assert_eq!(app.active_accent_seed(), Some(extracted_seed));
    assert!(Settings::load_from_path(&settings_path).background_accent_enabled);

    // Clicking Clear removes the managed PNG, clears accent seed, and resets mode to Solid.
    let clear_pos = find_text_center(&unchecked_out, |text| text == "Clear");
    let _ = run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(clear_pos));
    assert_eq!(app.persisted.background_mode, BackgroundMode::Solid);
    assert_eq!(app.persisted.background_image, None);
    assert_eq!(app.persisted.background_accent, None);
    assert!(!managed_path.exists());
    let cleared = Settings::load_from_path(&settings_path);
    assert_eq!(cleared.background_mode, BackgroundMode::Solid);
    assert_eq!(cleared.background_image, None);
    assert_eq!(cleared.background_accent, None);
}

#[test]
fn batch_status_combobox_and_checkboxes_use_active_accent() {
    use eframe::egui::Color32;

    fn extract_text_color(text_shape: &egui::epaint::TextShape) -> Color32 {
        text_shape
            .override_text_color
            .filter(|col| *col != Color32::PLACEHOLDER)
            .or_else(|| {
                text_shape
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color)
                    .filter(|col| *col != Color32::PLACEHOLDER)
            })
            .unwrap_or(text_shape.fallback_color)
    }

    fn text_colors_for(out: &egui::FullOutput, needle: &str) -> Vec<(Color32, Pos2)> {
        out.shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == needle => Some((
                    extract_text_color(text_shape),
                    clipped.shape.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect()
    }

    fn checkbox_box_near_y(
        out: &egui::FullOutput,
        row_y: f32,
        max_x: f32,
    ) -> (Rect, Color32, Stroke) {
        out.shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.brush.is_none()
                        && rect_shape.stroke.width > 0.0
                        && (rect_shape.rect.center().y - row_y).abs() <= 4.0
                        && rect_shape.rect.right() <= max_x + 4.0
                        && (rect_shape.rect.width() - rect_shape.rect.height()).abs() <= 0.5
                        && rect_shape.rect.height() >= 10.0
                        && rect_shape.rect.height() <= 22.0 =>
                {
                    Some((rect_shape.rect, rect_shape.fill, rect_shape.stroke))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing checkbox square near y={row_y}"))
    }

    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("cyan-bg.png");
    let img = image::RgbaImage::from_pixel(64, 48, image::Rgba([20, 150, 230, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();
    let folder = dir.path().join("course");
    std::fs::create_dir_all(&folder).unwrap();
    let doc_one = folder.join("one.docx");
    let doc_two = folder.join("two.docx");

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.persisted.background_accent.expect("cyan accent seed");
    app.batch.batch_entries = vec![
        batch::BatchItem::from_folder(doc_one, folder.clone()),
        batch::BatchItem::from_folder(doc_two, folder),
    ]
    .into_iter()
    .map(batch::BatchEntry::new)
    .collect();

    app.batch.batch_entries[1].state.selected = false;
    app.persisted.batch_overwrite = true;

    let size = Vec2::new(1056.0, 900.0);
    let mut frame_time = 0.0_f64;
    let mut run_frame = |app: &mut App, events: Vec<egui::Event>| {
        frame_time += 1.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(frame_time),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        out
    };

    for (mode, use_adaptive) in [
        (BackgroundMode::Solid, false),
        (BackgroundMode::Image, true),
    ] {
        app.persisted.background_mode = mode;
        app.persisted.background_accent_enabled = use_adaptive;
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let dark_mode = theme == egui::Theme::Dark;
            ctx.set_theme(theme);
            let expected = ThemeTokens::for_mode_with_background_and_accent(
                dark_mode,
                mode == BackgroundMode::Image,
                app.persisted.background_opacity,
                if use_adaptive { Some(seed) } else { None },
            );

            // 1. Batch status uses neutral text; checked and indeterminate boxes use accent.
            app.navigation.tab = AppTab::Batch;
            app.batch.batch_run.total = 1;
            app.batch.batch_run.completed = 0;
            let _ = run_frame(&mut app, vec![]);
            let zero_out = run_frame(&mut app, vec![]);

            let zero_summary = app.batch.batch_run.summary(app.persisted.language).unwrap();
            let zero_labels = text_colors_for(&zero_out, &zero_summary);
            assert_eq!(zero_labels.len(), 1);
            assert_eq!(zero_labels[0].0, expected.text_primary);

            // Checked overwrite checkbox keeps neutral label and accent box.
            let overwrite_label = "Overwrite originals";
            let overwrite_colors = text_colors_for(&zero_out, overwrite_label);
            assert_eq!(overwrite_colors[0].0, expected.text_primary);
            let (overwrite_box, overwrite_fill, overwrite_stroke) =
                checkbox_box_near_y(&zero_out, overwrite_colors[0].1.y, overwrite_colors[0].1.x);
            assert_eq!(overwrite_fill, expected.selected_bg);
            assert_eq!(overwrite_stroke.color, expected.selected_border);
            assert!(zero_out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Path(path) => {
                    path.stroke.color == eframe::epaint::ColorMode::Solid(expected.selected_fg)
                        && path.points.iter().any(|pt| overwrite_box.contains(*pt))
                }
                _ => false,
            }));

            // Partial batch selections use the square-minus SVG with the active accent.
            let group_y = find_text_center(&zero_out, |text| text == "course").y;
            let partial_texture = app.palette.ui_icons.texture_id("square-minus").unwrap();
            let partial_icon = zero_out
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect)
                        if rect
                            .brush
                            .as_ref()
                            .is_some_and(|brush| brush.fill_texture_id == partial_texture)
                            && (rect.rect.center().y - group_y).abs() <= 4.0 =>
                    {
                        assert_eq!(rect.fill, expected.selected_fg);
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("partial-selection square-minus SVG");
            assert_eq!(partial_icon.size(), Vec2::splat(16.0));

            // 2. Status summary remains visible as the run advances without a progress bar.
            app.batch.batch_run.total = 2;
            app.batch.batch_run.completed = 1;
            let half_out = run_frame(&mut app, vec![]);
            assert!(has_rendered_text(
                &half_out,
                &app.batch.batch_run.summary(app.persisted.language).unwrap()
            ));

            // 3. Batch target ComboBox popup highlights the selected row using selected_* tokens.
            let combo_pos = find_text_center(&half_out, |text| text == batch::TARGETS[0].1);
            let _ = run_frame(&mut app, click_events(combo_pos));
            let popup_out = run_frame(&mut app, vec![]);
            let popup_item_colors = text_colors_for(&popup_out, batch::TARGETS[0].1);
            let selected_item = popup_item_colors
                .iter()
                .find(|(col, pos)| {
                    *col == expected.selected_fg && (pos.y - combo_pos.y).abs() > 8.0
                })
                .unwrap_or_else(|| {
                    panic!(
                        "missing selected ComboBox row in {theme:?}/{mode:?}: {popup_item_colors:?}"
                    )
                });
            assert!(popup_out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape) => {
                    rect_shape.rect.contains(selected_item.1)
                        && rect_shape.fill == expected.selected_bg
                        && rect_shape.stroke == Stroke::NONE
                }
                _ => false,
            }));
            fn has_popup_container(shape: &egui::Shape, point: Pos2, fill: Color32) -> bool {
                match shape {
                    egui::Shape::Rect(rect_shape) => {
                        rect_shape.rect.contains(point)
                            && rect_shape.rect.height() > 30.0
                            && rect_shape.fill == fill
                            && rect_shape.stroke == Stroke::NONE
                    }
                    egui::Shape::Vec(shapes) => shapes
                        .iter()
                        .any(|child| has_popup_container(child, point, fill)),
                    _ => false,
                }
            }
            assert!(popup_out.shapes.iter().any(|clipped| has_popup_container(
                &clipped.shape,
                selected_item.1,
                expected.control_bg
            )));
            // Close ComboBox popup before next pass.
            let _ = run_frame(
                &mut app,
                vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );

            // 4. Settings checkbox "Match accent color to background" hides in Solid mode and styles enabled/disabled in Image mode.
            app.navigation.tab = AppTab::Settings;
            let _ = run_frame(&mut app, vec![]);
            let settings_out = run_frame(&mut app, vec![]);
            let cb_label = "Match accent color to background";
            if mode == BackgroundMode::Image {
                let cb_colors = text_colors_for(&settings_out, cb_label);
                let (_, cb_fill, cb_stroke) =
                    checkbox_box_near_y(&settings_out, cb_colors[0].1.y, cb_colors[0].1.x);
                assert_eq!(cb_colors[0].0, expected.text_primary);
                assert_eq!(cb_fill, expected.selected_bg);
                assert_eq!(cb_stroke.color, expected.selected_border);

                // Disabled + unchecked/checked in Image mode (without a loaded texture).
                let saved_tex = app.background.background_texture.take();
                app.persisted.background_accent_enabled = false;
                let unchecked_disabled_out = run_frame(&mut app, vec![]);
                let unchecked_colors = text_colors_for(&unchecked_disabled_out, cb_label);
                let (_, unchecked_fill, unchecked_stroke) = checkbox_box_near_y(
                    &unchecked_disabled_out,
                    unchecked_colors[0].1.y,
                    unchecked_colors[0].1.x,
                );
                assert_eq!(unchecked_colors[0].0, expected.text_disabled);
                assert_eq!(unchecked_fill, expected.control_disabled_bg);
                assert_eq!(unchecked_stroke.color, expected.border);

                app.persisted.background_accent_enabled = true;
                let checked_disabled_out = run_frame(&mut app, vec![]);
                let checked_colors = text_colors_for(&checked_disabled_out, cb_label);
                let (_, checked_fill, checked_stroke) = checkbox_box_near_y(
                    &checked_disabled_out,
                    checked_colors[0].1.y,
                    checked_colors[0].1.x,
                );
                let no_bg_tokens = ThemeTokens::for_mode(dark_mode);
                assert_eq!(checked_colors[0].0, no_bg_tokens.text_disabled);
                assert_eq!(checked_fill, no_bg_tokens.control_disabled_bg);
                assert_eq!(checked_stroke.color, no_bg_tokens.disabled_accent());
                app.background.background_texture = saved_tex;
                app.persisted.background_accent_enabled = use_adaptive;
            } else {
                assert!(!has_rendered_text(&settings_out, cb_label));
            }
        }
    }
}

#[test]
fn settings_opacity_level_fills_preserve_rounded_corners_at_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let bg_png = dir.path().join("bg.png");
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([120, 120, 120, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&bg_png, image::ImageFormat::Png)
        .unwrap();

    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        let tokens = ThemeTokens::for_mode(dark_mode);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);
        let mut app = crate::app::tests::helpers::app();
        app.set_background_image_from_path(&bg_png, &ctx);
        app.persisted.background_accent_enabled = false;
        app.navigation.tab = AppTab::Settings;
        let fill_color = tokens.soft_accent_fill(false, true);

        let run_tall_frame = |ctx: &egui::Context, app: &mut App| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(MIN_WINDOW_SIZE[0], 720.0),
                    )),
                    ..Default::default()
                },
                |ui| app.draw_ui(ui),
            );
            output.textures_delta.clear();
            output
        };

        let inspect_row = |frame: &egui::FullOutput, label: &str, expected_fraction: f32| {
            let row_y = find_text_center(frame, |text| text == label).y;
            let (track_rect, track_clip) = frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == tokens.control_bg
                            && (rect_shape.rect.width() - 220.0).abs() <= 0.5
                            && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5
                            && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                            && (rect_shape.rect.center().y - row_y).abs() <= 2.0 =>
                    {
                        Some((rect_shape.rect, clipped.clip_rect))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing track for {label} in {theme:?}"));
            let fill_match = frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == fill_color
                            && (rect_shape.rect.left() - track_rect.left()).abs() <= 0.5
                            && (rect_shape.rect.center().y - track_rect.center().y).abs()
                                <= 0.5 =>
                    {
                        Some((rect_shape.rect, rect_shape.corner_radius, clipped.clip_rect))
                    }
                    _ => None,
                });

            if expected_fraction <= 0.0 {
                assert!(
                    fill_match.is_none(),
                    "minimum opacity for {label} should not paint a fill sliver"
                );
                return;
            }

            let (fill_rect, fill_radius, fill_clip) =
                fill_match.unwrap_or_else(|| panic!("missing fill for {label} in {theme:?}"));
            assert_eq!(fill_rect, track_rect);
            assert_eq!(fill_radius, theme::CONTROL_CORNER_RADIUS);
            assert_eq!(fill_clip.min, track_clip.min);
            assert_eq!(fill_clip.max.y, track_clip.max.y);
            if expected_fraction >= 0.999 {
                assert_eq!(fill_clip, track_clip);
            } else {
                let expected_right = track_rect.left() + track_rect.width() * expected_fraction;
                assert!((fill_clip.max.x - expected_right).abs() <= 0.5);
                let visible = fill_rect.intersect(fill_clip);
                assert!((visible.width() - track_rect.width() * expected_fraction).abs() <= 0.5);
            }
        };

        for opacity in [0.38_f32, 0.39, 0.99, 1.0] {
            app.persisted.background_opacity = opacity;
            app.persisted.canvas_opacity = opacity;
            let _ = run_tall_frame(&ctx, &mut app);
            let out = run_tall_frame(&ctx, &mut app);
            let fraction = (opacity - 0.38) / 0.62;
            inspect_row(&out, "Overlay opacity", fraction);
            inspect_row(&out, "Canvas opacity", fraction);
        }
    }
}
