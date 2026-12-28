use super::*;
use crate::app::AppTab;
use crate::settings::DocumentTarget;

#[test]
fn with_settings_path_restores_all_persisted_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let saved = Settings {
        zoom: 3.0,
        theme: ThemeMode::Dark,
        icon_style: crate::settings::IconStyle::Outline,
        symbol_notation: eqntide::SymbolNotation::Textbook,
        canvas_opacity: 0.65,
        startup_focus: StartupFocus::Latex,
        caret_underline: true,
        font_pt: 18.5,
        latex_font_pt: 21.5,
        target: DocumentTarget::Mathtype,
        category: "Scripts".into(),
        batch_target: 1,
        batch_overwrite: true,
        ..Settings::default()
    };
    saved.save_to_path(&path).unwrap();

    let isolated = crate::app::tests::helpers::app();
    assert!(isolated.preferences.settings_path.is_none());
    assert_eq!(isolated.persisted.zoom, settings::DEFAULT_ZOOM);
    assert_eq!(isolated.font_pt(), settings::DEFAULT_FONT_PT);
    assert_eq!(
        isolated.persisted.latex_font_pt,
        settings::DEFAULT_LATEX_FONT_PT
    );

    let ctx = egui::Context::default();
    let restored = crate::app::tests::helpers::app().with_settings_path(path, Some(&ctx));
    assert_eq!(restored.persisted.zoom, 3.0);
    assert!((restored.persisted.canvas_opacity - 0.65).abs() < 1e-6);
    assert_eq!(ctx.theme(), egui::Theme::Dark);
    assert_eq!(
        restored.persisted.icon_style,
        crate::settings::IconStyle::Outline
    );
    assert_eq!(
        restored.persisted.symbol_notation,
        eqntide::SymbolNotation::Textbook
    );
    assert_eq!(restored.persisted.startup_focus, StartupFocus::Latex);
    assert!(restored.persisted.caret_underline);
    assert_eq!(restored.font_pt(), 18.5);
    assert_eq!(restored.document.saved_font, 18.5);
    assert_eq!(restored.persisted.latex_font_pt, 21.5);
    assert_eq!(restored.target(), DocumentTarget::Mathtype);
    assert_eq!(restored.document.saved_mode, DocumentTarget::Mathtype);
    assert_eq!(restored.persisted.category, "Scripts");
    assert_eq!(restored.persisted.batch_target, 1);
    assert!(restored.persisted.batch_overwrite);
    assert!(!restored.is_dirty());
    assert!(!restored.preferences.settings_dirty);
}

#[test]
fn presentation_hosts_restrict_omml_only_while_their_session_is_active() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    for (id, source, restricted) in [
        ("slides", Some("wps_slides"), true),
        ("powerpoint", Some("powerpoint"), true),
        ("writer", None, false),
    ] {
        app.office.loading_session = Some(id.into());
        app.tx
            .send(Event::Session(
                id.into(),
                Ok(serde_json::json!({
                    "state": "waiting", "mathml": "<math><mi>x</mi></math>",
                    "source_app": source, "target_mode": "omml"
                })),
            ))
            .unwrap();
        app.process_events(&ctx);
        assert_eq!(app.omml_disabled_reason().is_some(), restricted);
        assert_eq!(
            app.target(),
            if restricted {
                DocumentTarget::Mathtype
            } else {
                DocumentTarget::Omml
            }
        );
        assert!(!app.preferences.settings_dirty);
        if restricted {
            app.office.output_overrides.target = Some(DocumentTarget::Omml);
            app.finish_session(true);
            assert!(!app.office.busy);
            assert!(app
                .status_text()
                .contains("OMML insertion is not supported"));
        }
    }
    app.office.session = None;
    assert!(app.omml_disabled_reason().is_none());
}

#[test]
fn office_session_overrides_do_not_overwrite_saved_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    Settings {
        font_pt: 16.0,
        latex_font_pt: 17.5,
        target: DocumentTarget::Mathtype,
        ..Settings::default()
    }
    .save_to_path(&path)
    .unwrap();

    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));

    // Standalone load_math with font=None keeps the persisted font_pt.
    assert!(app.load_math("<math><mi>y</mi></math>", None, None));
    assert_eq!(app.font_pt(), 16.0);

    // Office session overrides live font_pt and target without dirtying persisted settings.
    app.office.loading_session = Some("office-1".into());
    app.tx
        .send(Event::Session(
            "office-1".into(),
            Ok(serde_json::json!({
                "state": "waiting",
                "mathml": "<math><mi>x</mi></math>",
                "font_pt": 24.0,
                "target_mode": "omml"
            })),
        ))
        .unwrap();
    app.process_events(&ctx);

    assert_eq!(app.font_pt(), 24.0);
    assert_eq!(app.target(), DocumentTarget::Omml);
    assert_eq!(app.office.session.as_deref(), Some("office-1"));
    assert!(!app.preferences.settings_dirty);

    // Completing/closing the session leaves the saved defaults intact on disk.
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    app.tx.send(Event::Finished(Ok(()))).unwrap();
    app.process_events(&ctx);

    let on_disk = Settings::load_from_path(&path);
    assert_eq!(on_disk.font_pt, 16.0);
    assert_eq!(on_disk.latex_font_pt, 17.5);
    assert_eq!(on_disk.target, DocumentTarget::Mathtype);
}

#[test]
fn user_ui_edits_persist_atomically_and_coalesce_pointer_drag() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ctx.set_theme(egui::Theme::Dark);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    // Switch back to Dark explicitly for initial baseline via theme toggle test later.
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

    // 1. Click sidebar category "Scripts".
    let scripts_tex = app
        .ui_icon_texture_id(palette::ui_group("Scripts").unwrap().icons[0])
        .expect("Scripts sidebar texture");
    let scripts_pos = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == scripts_tex) =>
            {
                Some(rect_shape.rect.center())
            }
            _ => None,
        })
        .expect("Scripts sidebar icon");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(scripts_pos));
    assert_eq!(app.persisted.category, "Scripts");
    assert_eq!(Settings::load_from_path(&path).category, "Scripts");

    // 2. Click a palette item in "Scripts".
    let scripts_tex = app
        .palette
        .palette_atlas
        .as_ref()
        .expect("shared palette atlas")
        .texture
        .id();
    let item_pos = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == scripts_tex) =>
            {
                Some(rect_shape.rect.center())
            }
            _ => None,
        })
        .expect("Scripts palette button");
    let preferences_before_insert = std::fs::read(&path).unwrap();
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(item_pos));
    assert!(!app.document.editor.math().children.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), preferences_before_insert);

    // 3. Click footer "MathType" radio button.
    let mathtype_pos = find_text_center(&out, |text| text == "MathType");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(mathtype_pos));
    assert_eq!(app.target(), DocumentTarget::Mathtype);
    assert_eq!(
        Settings::load_from_path(&path).target,
        DocumentTarget::Mathtype
    );

    // 4. Drag footer Font size DragValue while pointer is down, then release.
    let font_pos = find_text_center(&out, |text| text.ends_with(" pt"));
    let drag_to = Pos2::new(font_pos.x + 80.0, font_pos.y);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(font_pos),
            egui::Event::PointerButton {
                pos: font_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(drag_to)]);
    assert!(app.font_pt() > settings::DEFAULT_FONT_PT);
    assert!(app.preferences.settings_dirty);
    // Disk write is deferred until pointer drag releases.
    assert_eq!(
        Settings::load_from_path(&path).font_pt,
        settings::DEFAULT_FONT_PT
    );
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::PointerButton {
            pos: drag_to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!app.preferences.settings_dirty);
    let dragged_font = app.font_pt();
    assert_eq!(Settings::load_from_path(&path).font_pt, dragged_font);

    // 5. Drag footer Zoom DragValue while pointer is down, then release.
    let zoom_pos = find_text_center(&out, |text| text == "200%");
    let zoom_drag_end = Pos2::new(zoom_pos.x + 60.0, zoom_pos.y);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(zoom_pos),
            egui::Event::PointerButton {
                pos: zoom_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::PointerMoved(zoom_drag_end)],
    );
    assert!(app.preferences.settings_dirty);
    assert_eq!(Settings::load_from_path(&path).zoom, settings::DEFAULT_ZOOM);
    let out = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::PointerButton {
            pos: zoom_drag_end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!app.preferences.settings_dirty);
    let dragged_zoom = app.persisted.zoom;
    assert!((dragged_zoom - settings::DEFAULT_ZOOM).abs() > 0.05);
    assert_eq!(Settings::load_from_path(&path).zoom, dragged_zoom);

    // Open Settings tab and toggle theme (Dark -> Light).
    let settings_pos = find_icon_center(&out, &app, "settings");
    run_ui_pass_frame(&ctx, &mut app, click_events(settings_pos));
    assert_eq!(app.navigation.tab, AppTab::Settings);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let light_pos = find_text_center(&out, |text| text == "Light");
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(light_pos));
    assert_eq!(ctx.theme(), egui::Theme::Light);
    assert_eq!(Settings::load_from_path(&path).theme, ThemeMode::Light);

    // 6. Open Batch DOCX tab, toggle overwrite and change batch target.
    let back_pos = find_text_center(&out, |text| text == "Back");
    run_ui_pass_frame(&ctx, &mut app, click_events(back_pos));
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let batch_pos = find_icon_center(&out, &app, "file-type-docx");
    run_ui_pass_frame(&ctx, &mut app, click_events(batch_pos));
    assert_eq!(app.navigation.tab, AppTab::Batch);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

    let overwrite_pos = find_text_center(&out, |text| text.starts_with("Overwrite original"));
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(overwrite_pos));
    assert!(app.persisted.batch_overwrite);
    assert!(Settings::load_from_path(&path).batch_overwrite);

    let combo_pos = find_text_center(&out, |text| text == batch::TARGETS[0].1);
    run_ui_pass_frame(&ctx, &mut app, click_events(combo_pos));
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let option_pos = find_text_center(&out, |text| text == batch::TARGETS[1].1);
    run_ui_pass_frame(&ctx, &mut app, click_events(option_pos));
    assert_eq!(app.persisted.batch_target, 1);
    assert_eq!(Settings::load_from_path(&path).batch_target, 1);

    // 7. Reload in a brand new App instance and confirm full restoration.
    let fresh_ctx = egui::Context::default();
    let mut reloaded =
        crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&fresh_ctx));
    assert_eq!(reloaded.persisted.category, "Scripts");
    assert_eq!(reloaded.target(), DocumentTarget::Mathtype);
    assert_eq!(reloaded.font_pt(), dragged_font);
    assert_eq!(reloaded.persisted.zoom, dragged_zoom);
    assert_eq!(fresh_ctx.theme(), egui::Theme::Light);
    assert!(reloaded.persisted.batch_overwrite);
    assert_eq!(reloaded.persisted.batch_target, 1);

    // 8. Verify hover wheel over footer Zoom adjusts by 10% and persists immediately.
    reloaded.navigation.tab = AppTab::Editor;
    let out = run_ui_pass_frame(&fresh_ctx, &mut reloaded, vec![]);
    let reloaded_zoom_pos = find_text_center(&out, |text| {
        text == format!("{:.0}%", (dragged_zoom * 100.0).round())
    });
    let _ = run_ui_pass_frame(
        &fresh_ctx,
        &mut reloaded,
        vec![
            egui::Event::PointerMoved(reloaded_zoom_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let expected_wheel_zoom = ((dragged_zoom + 0.1) * 10.0).round() / 10.0;
    assert_eq!(reloaded.persisted.zoom, expected_wheel_zoom);
    reloaded.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).zoom, expected_wheel_zoom);
}

#[test]
fn settings_ui_startup_focus_selector_persists_preference() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    assert_eq!(app.persisted.startup_focus, StartupFocus::Canvas);

    app.navigation.tab = AppTab::Settings;
    let tall = Vec2::new(MIN_WINDOW_SIZE[0], 900.0);
    let out = run_ui_pass_sized(&ctx, &mut app, tall);
    let latex_btn = find_text_center(&out, |text| text == "LaTeX source");
    run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(latex_btn));

    assert_eq!(app.persisted.startup_focus, StartupFocus::Latex);
    let on_disk = Settings::load_from_path(&path);
    assert_eq!(on_disk.startup_focus, StartupFocus::Latex);

    let fresh_ctx = egui::Context::default();
    let reloaded = crate::app::tests::helpers::app().with_settings_path(path, Some(&fresh_ctx));
    assert_eq!(reloaded.persisted.startup_focus, StartupFocus::Latex);
}

#[test]
fn startup_focus_applies_on_launch_and_return_to_editor() {
    let canvas_id = egui::Id::unique("equation-canvas");
    let latex_id = egui::Id::unique("latex-source");

    // Default startup focus activates Equation Canvas immediately.
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut canvas_app = crate::app::tests::helpers::app();
    run_ui_pass_frame(&ctx, &mut canvas_app, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    assert!(!ctx.memory(|mem| mem.has_focus(latex_id)));

    // Configured StartupFocus::Latex activates LaTeX source on launch and when returning from Settings.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    Settings {
        startup_focus: StartupFocus::Latex,
        caret_underline: true,
        ..Settings::default()
    }
    .save_to_path(&path)
    .unwrap();

    let latex_ctx = egui::Context::default();
    ThemeTokens::apply_style(&latex_ctx);
    let mut latex_app =
        crate::app::tests::helpers::app().with_settings_path(path, Some(&latex_ctx));
    run_ui_pass_frame(&latex_ctx, &mut latex_app, vec![]);
    assert!(latex_ctx.memory(|mem| mem.has_focus(latex_id)));
    assert!(!latex_ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Open Settings and click "Back" -> focuses LaTeX source again.
    let out = run_ui_pass_frame(&latex_ctx, &mut latex_app, vec![]);
    let settings_btn = find_icon_center(&out, &latex_app, "settings");
    run_ui_pass_frame(&latex_ctx, &mut latex_app, click_events(settings_btn));
    assert_eq!(latex_app.navigation.tab, AppTab::Settings);
    let out = run_ui_pass_frame(&latex_ctx, &mut latex_app, vec![]);
    let back_btn = find_text_center(&out, |text| text == "Back");
    run_ui_pass_frame(&latex_ctx, &mut latex_app, click_events(back_btn));
    assert_eq!(latex_app.navigation.tab, AppTab::Editor);
    run_ui_pass_frame(&latex_ctx, &mut latex_app, vec![]);
    assert!(latex_ctx.memory(|mem| mem.has_focus(latex_id)));
}

#[test]
fn settings_cards_span_full_central_panel_width() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Settings;

    for width in [MIN_WINDOW_SIZE[0], 1400.0] {
        let size = Vec2::new(width, 900.0);
        let _ = run_ui_pass_sized(&ctx, &mut app, size);
        let out = run_ui_pass_sized(&ctx, &mut app, size);
        let expected_width = width - 2.0 * theme::SPACE_LG;
        assert!(!has_rendered_text(&out, "Canvas zoom"));
        assert!(!has_rendered_text(&out, "Reset (200%)"));
        let cards = card_rects_for_section_titles(
            &out,
            tokens,
            &["Appearance", "App background", "Startup focus"],
        );
        assert!(cards[1].top() > cards[0].bottom());
        for rect in cards {
            assert!(
                rect.width() >= expected_width - 24.0 && rect.width() <= expected_width + 0.5,
                "Settings card width {} did not match panel width {} (rect={rect:?})",
                rect.width(),
                expected_width
            );
            assert!(
                (rect.left() - theme::SPACE_LG).abs() <= 1.0,
                "Settings card left {} misaligned at width {width}",
                rect.left()
            );
        }
    }
}

#[test]
fn latex_font_pt_ctrl_wheel_persists_and_restores_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    app.source.latex = "restored-latex".into();

    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let latex_rect = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == pal.bg
                    && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                    && rect_shape.stroke == Stroke::NONE
                    && rect_shape.rect.width() > 300.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("latex frame");

    for _ in 0..3 {
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(latex_rect.center()),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::CTRL,
                },
            ],
        );
    }
    assert_eq!(app.persisted.latex_font_pt, 14.5);
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).latex_font_pt, 14.5);

    let fresh_ctx = egui::Context::default();
    ThemeTokens::apply_style(&fresh_ctx);
    let mut reloaded = crate::app::tests::helpers::app().with_settings_path(path, Some(&fresh_ctx));
    reloaded.source.latex = "restored-latex".into();
    assert_eq!(reloaded.persisted.latex_font_pt, 14.5);
    let reloaded_out = run_ui_pass_frame(&fresh_ctx, &mut reloaded, vec![]);
    let rendered_font = reloaded_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape)
                if text_shape.galley.text().contains("restored-latex") =>
            {
                text_shape
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.font_id.clone())
            }
            _ => None,
        })
        .expect("reloaded latex galley");
    assert_eq!(rendered_font, egui::FontId::monospace(14.5));
}

#[test]
fn settings_ui_active_region_underline_selector_persists_preference() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    assert!(!app.persisted.caret_underline);

    app.navigation.tab = AppTab::Settings;
    let tall = Vec2::new(MIN_WINDOW_SIZE[0], 900.0);
    let out = run_ui_pass_sized(&ctx, &mut app, tall);
    let on_btn = find_text_center(&out, |text| text == "On");
    run_ui_pass_sized_events(&ctx, &mut app, tall, click_events(on_btn));

    assert!(app.persisted.caret_underline);
    let on_disk = Settings::load_from_path(&path);
    assert!(on_disk.caret_underline);

    let fresh_ctx = egui::Context::default();
    let reloaded = crate::app::tests::helpers::app().with_settings_path(path, Some(&fresh_ctx));
    assert!(reloaded.persisted.caret_underline);
}

fn emitted_window_themes(output: &egui::FullOutput) -> Vec<egui::SystemTheme> {
    output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|viewport| {
            viewport
                .commands
                .iter()
                .filter_map(|command| match command {
                    egui::ViewportCommand::SetTheme(theme) => Some(*theme),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn window_theme_command_syncs_on_startup_and_settings_clicks_without_idle_redundancy() {
    // 1. Startup apply_settings emits exactly one matching SetTheme command for each ThemeMode,
    //    and subsequent idle frames emit none.
    for (mode, expected) in [
        (ThemeMode::System, egui::SystemTheme::SystemDefault),
        (ThemeMode::Light, egui::SystemTheme::Light),
        (ThemeMode::Dark, egui::SystemTheme::Dark),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        Settings {
            theme: mode,
            ..Settings::default()
        }
        .save_to_path(&path)
        .unwrap();

        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app = crate::app::tests::helpers::app().with_settings_path(path, Some(&ctx));
        assert!(
            ctx.options(|options| !options.sync_window_theme),
            "apply_settings must keep egui's automatic sync_window_theme disabled"
        );

        let first_output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_eq!(emitted_window_themes(&first_output), vec![expected]);

        for idle_index in 0..3 {
            let mut idle_output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                    time: Some(f64::from(idle_index) + 1.0),
                    focused: idle_index % 2 == 0,
                    ..Default::default()
                },
                |ui| app.draw_ui(ui),
            );
            idle_output.textures_delta.clear();
            assert!(
                emitted_window_themes(&idle_output).is_empty(),
                "idle frame {idle_index} for {mode:?} must not emit SetTheme"
            );
        }
    }

    // 2. Switching Light/Dark in Settings emits SetTheme only when changing mode; re-clicking
    //    the active button or idling emits zero SetTheme commands.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    Settings {
        theme: ThemeMode::Light,
        ..Settings::default()
    }
    .save_to_path(&path)
    .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    let startup_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(
        emitted_window_themes(&startup_out),
        vec![egui::SystemTheme::Light]
    );

    app.navigation.tab = AppTab::Settings;
    let settings_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(emitted_window_themes(&settings_out).is_empty());

    // Clicking already-selected Light is a no-op.
    let light_pos = find_text_center(&settings_out, |text| text == "Light");
    let noop_out = run_ui_pass_frame(&ctx, &mut app, click_events(light_pos));
    assert!(emitted_window_themes(&noop_out).is_empty());
    assert!(!app.preferences.settings_dirty);

    // Clicking Dark emits SetTheme(Dark) once and persists Dark.
    let dark_pos = find_text_center(&noop_out, |text| text == "Dark");
    let dark_out = run_ui_pass_frame(&ctx, &mut app, click_events(dark_pos));
    assert_eq!(ctx.theme(), egui::Theme::Dark);
    assert_eq!(app.persisted.theme, ThemeMode::Dark);
    assert_eq!(
        emitted_window_themes(&dark_out),
        vec![egui::SystemTheme::Dark]
    );
    assert_eq!(Settings::load_from_path(&path).theme, ThemeMode::Dark);

    // Idle passes after switching emit zero SetTheme commands.
    for _ in 0..3 {
        let idle_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(emitted_window_themes(&idle_out).is_empty());
    }

    // Switching back to Light emits SetTheme(Light) once and persists Light.
    let settings_dark_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let light_back_pos = find_text_center(&settings_dark_out, |text| text == "Light");
    let light_out = run_ui_pass_frame(&ctx, &mut app, click_events(light_back_pos));
    assert_eq!(ctx.theme(), egui::Theme::Light);
    assert_eq!(app.persisted.theme, ThemeMode::Light);
    assert_eq!(
        emitted_window_themes(&light_out),
        vec![egui::SystemTheme::Light]
    );
    assert_eq!(Settings::load_from_path(&path).theme, ThemeMode::Light);
    let post_light_idle = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(emitted_window_themes(&post_light_idle).is_empty());
}

#[test]
fn window_theme_startup_command_drains_once_through_background_logic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    Settings {
        theme: ThemeMode::Dark,
        ..Settings::default()
    }
    .save_to_path(&path)
    .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path, Some(&ctx));

    let logic_output = ctx.run_logic(&egui::RawInput::default(), |logic_ctx| {
        app.process_background(logic_ctx);
    });
    let drained: Vec<_> = logic_output
        .viewport_commands
        .get(&egui::ViewportId::ROOT)
        .into_iter()
        .flatten()
        .filter_map(|command| match command {
            egui::ViewportCommand::SetTheme(theme) => Some(*theme),
            _ => None,
        })
        .collect();
    assert_eq!(drained, vec![egui::SystemTheme::Dark]);

    let first_ui_output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(emitted_window_themes(&first_ui_output).is_empty());
}

#[test]
fn symbol_notation_toggle_persists_invalidates_caches_and_updates_views() {
    fn pin_preview(ctx: &egui::Context, app: &mut App) -> (egui::TextureId, egui::ImageData) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        let preview = output
            .textures_delta
            .set
            .iter()
            .find(|(texture_id, _)| {
                ctx.tex_manager()
                    .read()
                    .meta(**texture_id)
                    .is_some_and(|meta| meta.name == "pinned-preview")
            })
            .map(|(texture_id, deltas)| (*texture_id, deltas[0].image.clone()));
        output.textures_delta.clear();
        preview.expect("new pin preview texture")
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    app.document
        .editor
        .replace(&eqntide::latex::parse_latex_to_mathml(r"A \backsim B \parallel C").unwrap());
    app.mark_canvas_changed();
    app.persisted.category = "OperatorsAndRelations".into();
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.palette.palette_atlas.is_some());
    assert_eq!(
        app.persisted.symbol_notation,
        eqntide::SymbolNotation::Textbook
    );
    app.load_pins(dir.path());
    app.document.editor.select_all();
    app.pin_selection();
    app.open_pins();
    let (textbook_pin_id, textbook_pin_image) = pin_preview(&ctx, &mut app);
    app.dismiss_pin_navigation();
    let textbook_palette_ids = app.palette_texture_ids();
    let textbook_render_key = app.canvas_render.render_key;
    let editor_math = app.document.editor.math();
    let textbook_math = eqntide::apply_symbol_notation(&editor_math, app.persisted.symbol_notation);
    let (textbook_mask, _) = eqntide::render::render_interactive_alpha_bounded(
        &textbook_math,
        CANVAS_FONT_PT,
        1.0,
        2048,
    )
    .unwrap();

    // Switch to AMS in Settings tab and verify immediate persistence + cache invalidation.
    app.navigation.tab = AppTab::Settings;
    let settings_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let ams_pos = find_text_center(&settings_out, |text| text == "AMS");
    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(ams_pos));

    assert_eq!(app.persisted.symbol_notation, eqntide::SymbolNotation::Ams);
    assert_eq!(app.persisted.symbol_notation, eqntide::SymbolNotation::Ams);
    assert!(app.canvas_render.render_key > textbook_render_key);
    assert!(app.palette.previous_palette_atlas.is_none());
    assert_eq!(
        app.palette
            .palette_atlas
            .as_ref()
            .map(|atlas| atlas.symbol_notation),
        Some(eqntide::SymbolNotation::Ams)
    );
    assert_eq!(
        Settings::load_from_path(&path).symbol_notation,
        eqntide::SymbolNotation::Ams
    );
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["symbol_notation"], "ams");
    assert!(textbook_math
        .to_xml()
        .contains("data-eqntide-textbook-backsim=\"true\""));
    // Keep canonical LaTeX unchanged.
    assert_eq!(
        app.document.editor.math().to_latex(),
        r"A \backsim B \parallel C"
    );

    // Re-rendering canvas produces different pixels under AMS notation.
    let ams_editor_math = app.document.editor.math();
    let ams_math = eqntide::apply_symbol_notation(&ams_editor_math, app.persisted.symbol_notation);
    let ams_xml = ams_math.to_xml();
    assert!(!ams_xml.contains("data-eqntide-textbook-backsim"));
    assert!(ams_xml.contains('∽'));
    assert!(!ams_xml.contains('⫽'));
    assert!(ams_xml.contains('∥'));
    let sim_math = eqntide::latex::parse_latex_to_mathml(r"A \sim B").unwrap();
    for notation in [
        eqntide::SymbolNotation::Textbook,
        eqntide::SymbolNotation::Ams,
    ] {
        assert_eq!(
            eqntide::apply_symbol_notation(&sim_math, notation).as_ref(),
            &sim_math
        );
    }
    let (ams_mask, _) =
        eqntide::render::render_interactive_alpha_bounded(&ams_math, CANVAS_FONT_PT, 1.0, 2048)
            .unwrap();
    assert_ne!(textbook_mask.alpha, ams_mask.alpha);

    // Rebuilding palette atlas records AMS notation and updates tiles.
    let atlas = app.ensure_palette_atlas(&ctx);
    assert_eq!(atlas.symbol_notation, eqntide::SymbolNotation::Ams);
    assert_ne!(app.palette_texture_ids(), textbook_palette_ids);
    app.navigation.tab = AppTab::Editor;
    app.open_pins();
    let (ams_pin_id, ams_pin_image) = pin_preview(&ctx, &mut app);
    assert_ne!(textbook_pin_id, ams_pin_id);
    assert!(textbook_pin_image != ams_pin_image);
}

#[test]
fn icon_style_setting_persists_and_hot_swaps_sidebar_palette_and_shortcuts() {
    use crate::settings::IconStyle;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));

    assert_eq!(app.persisted.icon_style, IconStyle::Math);
    let editor_math_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let math_fractions_tex = app
        .sidebar_icon_texture_id(palette::ui_group("Fractions").unwrap().icons[0])
        .expect("Math sidebar icon");
    let math_palette_ids = app.palette_texture_ids();
    assert_eq!(
        app.palette.palette_atlas.as_ref().unwrap().icon_style,
        IconStyle::Math
    );
    assert!(editor_math_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape
                .brush
                .as_ref()
                .is_some_and(|brush| brush.fill_texture_id == math_fractions_tex)
    )));

    // Open Settings in a tall viewport so Keyboard Shortcuts preview rows are visible.
    let tall_size = Vec2::new(1100.0, 960.0);
    app.navigation.tab = AppTab::Settings;
    let settings_out = run_ui_pass_sized(&ctx, &mut app, tall_size);
    let outline_pos = find_text_center(&settings_out, |text| text == "Outline");
    let after_outline_out =
        run_ui_pass_sized_events(&ctx, &mut app, tall_size, click_events(outline_pos));

    assert_eq!(app.persisted.icon_style, IconStyle::Outline);
    assert_eq!(app.persisted.icon_style, IconStyle::Outline);
    assert_eq!(
        Settings::load_from_path(&path).icon_style,
        IconStyle::Outline
    );
    // Keyboard Shortcuts preview on the same Settings frame rebuilt the atlas in Outline style.
    let outline_shortcut_atlas_ids = app.palette_texture_ids();
    assert_ne!(outline_shortcut_atlas_ids, math_palette_ids);
    assert_eq!(
        app.palette.palette_atlas.as_ref().unwrap().icon_style,
        IconStyle::Outline
    );
    assert!(after_outline_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape
                .brush
                .as_ref()
                .is_some_and(|brush| outline_shortcut_atlas_ids.contains(&brush.fill_texture_id))
    )));

    // Returning to Editor renders Outline sidebar and palette artwork.
    app.navigation.tab = AppTab::Editor;
    let editor_outline_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let outline_fractions_tex = app
        .sidebar_icon_texture_id(palette::ui_group("Fractions").unwrap().icons[0])
        .expect("Outline sidebar icon");
    assert_ne!(outline_fractions_tex, math_fractions_tex);
    assert_eq!(
        app.palette.palette_atlas.as_ref().unwrap().icon_style,
        IconStyle::Outline
    );
    assert!(editor_outline_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape
                .brush
                .as_ref()
                .is_some_and(|brush| brush.fill_texture_id == outline_fractions_tex)
    )));

    // Switching back to Math persists and restores Math sidebar + palette artwork.
    app.navigation.tab = AppTab::Settings;
    let settings_outline_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let math_pos = find_text_center(&settings_outline_out, |text| text == "Math");
    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(math_pos));
    assert_eq!(app.persisted.icon_style, IconStyle::Math);
    assert_eq!(Settings::load_from_path(&path).icon_style, IconStyle::Math);
    assert_eq!(
        app.palette.palette_atlas.as_ref().unwrap().icon_style,
        IconStyle::Math
    );
}

#[test]
fn shutdown_drains_the_last_snapshot_and_explicit_saves_win() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    for explicit in [false, true] {
        let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), None);
        for step in 0..=100 {
            app.persisted.zoom = 2.0 + step as f32 / 100.0;
            app.save_wheel_zoom();
        }
        assert!(app.zoom_writer.is_some());
        assert!(!app.preferences.settings_dirty);
        if explicit {
            app.persisted.zoom = 1.5;
            app.preferences.settings_dirty = true;
            app.flush_settings();
        }
        drop(app);
        assert_eq!(
            Settings::load_from_path(&path).zoom,
            if explicit { 1.5 } else { 3.0 }
        );
    }
}
