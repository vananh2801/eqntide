use super::*;
use crate::app::AppTab;
use crate::i18n::{self, Language, TextKey};

fn run_tall_frame(
    ctx: &egui::Context,
    app: &mut App,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(MIN_WINDOW_SIZE[0], 1800.0),
            )),
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

#[test]
fn language_card_sits_after_appearance_switches_live_and_persists() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    assert_eq!(app.persisted.language, Language::En);
    app.navigation.tab = AppTab::Settings;

    let _ = run_tall_frame(&ctx, &mut app, vec![]);
    let en_settings = run_tall_frame(&ctx, &mut app, vec![]);

    // Language card is directly after Appearance and before Icon style.
    let appearance_pos = find_text_center(&en_settings, |text| text == "Appearance");
    let language_pos = find_text_center(&en_settings, |text| text == "Language");
    let icon_style_pos = find_text_center(&en_settings, |text| text == "Icon style");
    assert!(appearance_pos.y < language_pos.y && language_pos.y < icon_style_pos.y);

    // Click "Tiếng Việt" to switch live without restart.
    let vi_pos = find_text_center(&en_settings, |text| text == "Tiếng Việt");
    let switch_out = run_tall_frame(&ctx, &mut app, click_events(vi_pos));
    assert_eq!(app.persisted.language, Language::Vi);
    assert_eq!(app.persisted.language, Language::Vi);
    let expected_vi_title = i18n::text(Language::Vi, TextKey::StartupWindowTitle);
    assert!(switch_out
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter())
        .any(|command| matches!(
            command,
            egui::ViewportCommand::Title(title) if title == expected_vi_title
        )));

    // Persistence wrote "vi" atomically and restores on restart.
    let persisted = crate::settings::Settings::load_from_path(&settings_path);
    assert_eq!(persisted.language, Language::Vi);

    // Verify Settings view renders Vietnamese immediately.
    let vi_settings = run_tall_frame(&ctx, &mut app, vec![]);
    let vi_settings_texts = painted_texts(&vi_settings);
    assert!(vi_settings_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::SettingsAppearanceTitle)));
    assert!(vi_settings_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::SettingsLanguageTitle)));
    assert!(vi_settings_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::ShortcutsTitle)));

    // Verify Editor shell, palette group names, status bar controls, and LaTeX placeholder render in Vietnamese.
    app.navigation.tab = AppTab::Editor;
    let vi_editor = run_tall_frame(&ctx, &mut app, vec![]);
    let vi_editor_texts = painted_texts(&vi_editor);
    assert!(vi_editor_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::ShellZoom)));
    assert!(vi_editor_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::ShellFontSize)));
    assert!(vi_editor_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::SessionSavePng)));
    assert!(vi_editor_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::CanvasLatexPlaceholder)));
    assert!(vi_editor_texts
        .iter()
        .any(|text| text == i18n::palette_group_label(Language::Vi, "Fractions", "Fractions")));
    assert!(vi_editor_texts
        .iter()
        .any(|text| text == i18n::palette_group_label(Language::Vi, "Integrals", "Integrals")));

    // Verify Batch DOCX view renders in Vietnamese.
    app.navigation.tab = AppTab::Batch;
    let vi_batch = run_tall_frame(&ctx, &mut app, vec![]);
    let vi_batch_texts = painted_texts(&vi_batch);
    assert!(vi_batch_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::BatchAddFiles)));
    assert!(vi_batch_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::BatchOverwrite)));

    // Verify About view renders in Vietnamese.
    app.navigation.tab = AppTab::About;
    let vi_about = run_tall_frame(&ctx, &mut app, vec![]);
    let vi_about_texts = painted_texts(&vi_about);
    assert!(vi_about_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::AboutCheckUpdates)));
    assert!(vi_about_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::AboutIncludePrerelease)));

    // Restarting from the same settings file restores Vietnamese cleanly.
    let restart_ctx = egui::Context::default();
    ThemeTokens::apply_style(&restart_ctx);
    let restored = crate::app::tests::helpers::app()
        .with_settings_path(settings_path.clone(), Some(&restart_ctx));
    assert_eq!(restored.persisted.language, Language::Vi);

    // Switching back to English restores English immediately and persists "en".
    app.navigation.tab = AppTab::Settings;
    let back_settings = run_tall_frame(&ctx, &mut app, vec![]);
    let en_btn_pos = find_text_center(&back_settings, |text| text == "English");
    let en_switch_out = run_tall_frame(&ctx, &mut app, click_events(en_btn_pos));
    assert_eq!(app.persisted.language, Language::En);
    assert_eq!(
        crate::settings::Settings::load_from_path(&settings_path).language,
        Language::En
    );
    let expected_en_title = i18n::text(Language::En, TextKey::StartupWindowTitle);
    assert!(en_switch_out
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter())
        .any(|command| matches!(
            command,
            egui::ViewportCommand::Title(title) if title == expected_en_title
        )));
}

#[test]
fn vietnamese_and_russian_shortcut_search_matches_localized_english_and_latex_queries() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Settings;

    for (language, queries) in [
        (Language::Vi, ["Phân số", "phân số", "Fraction", r"\frac"]),
        (Language::Ru, ["Дробь", "дробь", "Fraction", r"\frac"]),
    ] {
        app.persisted.language = language;
        for query in queries {
            app.shortcut_ui.shortcut_search = query.into();
            let out = run_tall_frame(&ctx, &mut app, vec![]);
            let texts = painted_texts(&out);
            assert!(
                texts.iter().any(|text| text.contains(r"\frac")),
                "expected \\frac row when searching {query:?} in {} mode, got {texts:?}",
                language.code()
            );
        }
    }
}

#[test]
fn russian_switches_live_translates_views_and_persists() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    app.navigation.tab = AppTab::Settings;

    let _ = run_tall_frame(&ctx, &mut app, vec![]);
    let en_settings = run_tall_frame(&ctx, &mut app, vec![]);
    let ru_pos = find_text_center(&en_settings, |text| text == "Русский");
    let switch_out = run_tall_frame(&ctx, &mut app, click_events(ru_pos));
    assert_eq!(app.persisted.language, Language::Ru);
    assert_eq!(
        crate::settings::Settings::load_from_path(&settings_path).language,
        Language::Ru
    );
    let expected_ru_title = i18n::text(Language::Ru, TextKey::StartupWindowTitle);
    assert!(switch_out
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.iter())
        .any(|command| matches!(
            command,
            egui::ViewportCommand::Title(title) if title == expected_ru_title
        )));

    let ru_settings = run_tall_frame(&ctx, &mut app, vec![]);
    let ru_settings_texts = painted_texts(&ru_settings);
    assert!(ru_settings_texts
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::SettingsAppearanceTitle)));
    assert!(ru_settings_texts
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::ShortcutsTitle)));

    app.navigation.tab = AppTab::Editor;
    let ru_editor = run_tall_frame(&ctx, &mut app, vec![]);
    let ru_editor_texts = painted_texts(&ru_editor);
    assert!(ru_editor_texts
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::CanvasLatexPlaceholder)));
    assert!(ru_editor_texts
        .iter()
        .any(|text| text == i18n::palette_group_label(Language::Ru, "Fractions", "Fractions")));

    app.navigation.tab = AppTab::Batch;
    let ru_batch = run_tall_frame(&ctx, &mut app, vec![]);
    assert!(painted_texts(&ru_batch)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::BatchAddFiles)));

    app.navigation.tab = AppTab::About;
    let ru_about = run_tall_frame(&ctx, &mut app, vec![]);
    assert!(painted_texts(&ru_about)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::AboutCheckUpdates)));
}

#[test]
fn language_startup_and_saves_sync_only_to_explicit_temporary_targets() {
    let directory = tempfile::tempdir().unwrap();
    let config_dir = directory.path().join("config");
    let data_dir = directory.path().join("data");
    std::fs::create_dir(&config_dir).unwrap();
    let initial = crate::settings::Settings {
        language: Language::Vi,
        ..Default::default()
    };
    initial
        .save_to_path(&config_dir.join("settings.json"))
        .unwrap();

    let mut app = crate::app::tests::helpers::app();
    assert!(app.preferences.ui_language_sync_target.is_none());
    app.preferences.ui_language_sync_target = Some(crate::app::UiLanguageSyncTarget::Directory(
        data_dir.clone(),
    ));
    let mut app = app.with_settings_in_dir(&config_dir, eqntide::version::release_version(), None);
    assert_eq!(app.persisted.language, Language::Vi);
    assert_language_indicator_file(&data_dir, "vi");

    for language in [Language::En, Language::Vi, Language::Ru, Language::En] {
        app.persisted.language = language;
        app.preferences.settings_dirty = true;
        app.flush_settings();
        assert_language_indicator_file(&data_dir, language.code());
        assert_eq!(
            crate::settings::Settings::load_from_path(
                app.preferences.settings_path.as_ref().unwrap()
            )
            .language,
            language
        );
    }

    let mut isolated = crate::app::tests::helpers::app()
        .with_settings_path(app.preferences.settings_path.clone().unwrap(), None);
    assert!(isolated.preferences.ui_language_sync_target.is_none());
    isolated.persisted.language = Language::Ru;
    isolated.preferences.settings_dirty = true;
    isolated.flush_settings();
    assert_language_indicator_file(&data_dir, "en");
}

fn assert_language_indicator_file(data_dir: &std::path::Path, language_code: &str) {
    assert_eq!(
        std::fs::read_to_string(data_dir.join("ui.language")).unwrap(),
        format!("{language_code}\n")
    );
    assert_eq!(std::fs::read_dir(data_dir).unwrap().count(), 1);
}

#[test]
fn russian_views_render_cleanly_at_minimum_window_size() {
    use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

    let capture_dir = std::env::var_os("EQNTIDE_RU_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).unwrap();
    }

    let width = MIN_WINDOW_SIZE[0].round() as usize;
    let height = MIN_WINDOW_SIZE[1].round() as usize;

    let render_shot = |app: &mut App, events_per_frame: &[Vec<egui::Event>], name: &str| {
        let ctx = egui::Context::default();
        crate::app::gpu::register_fonts(&ctx);
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(egui::Theme::Light);
        ctx.set_pixels_per_point(1.0);
        app.gpu_profile = GpuProfile::Software;
        app.canvas_render.render_key += 1;

        let mut pixels = vec![[0_u8; 4]; width * height];
        let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
        let mut last_output = None;
        for events in events_per_frame {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                    focused: true,
                    events: events.clone(),
                    ..Default::default()
                },
                |ui| app.draw_ui(ui),
            );
            let primitives = ctx.tessellate(output.shapes.clone(), output.pixels_per_point);
            renderer.render(
                &mut BufferMutRef::new(&mut pixels, width, height),
                &primitives,
                &output.textures_delta,
                output.pixels_per_point,
            );
            output.textures_delta.clear();
            last_output = Some(output);
        }
        assert!(pixels.iter().any(|pixel| *pixel != [0, 0, 0, 0]));
        if let Some(dir) = &capture_dir {
            let raw: Vec<u8> = pixels.into_iter().flatten().collect();
            let img = image::RgbaImage::from_raw(width as u32, height as u32, raw).unwrap();
            img.save(dir.join(name)).unwrap();
        }
        last_output.unwrap()
    };

    // 1. Equation view with Cyrillic formula + Accents & Bars palette + standalone footer.
    let mut eq_app = crate::app::tests::helpers::app();
    eq_app.persisted.language = Language::Ru;
    eq_app.office.bridge_ready = true;
    eq_app.persisted.category = "AccentsAndBars".into();
    let formula = r"x\text{ Шаг 1}+\numrange[range-phrase={\text{ до }}]{1}{2}+\numlist[list-pair-separator={\text{ и }}]{1;2}";
    let parsed_math = eqntide::latex::parse_latex_to_mathml(formula).unwrap();
    assert!(eq_app.load_math(&parsed_math.to_xml(), Some(formula), None));
    eq_app.persisted.zoom = 1.5;
    let eq_out = render_shot(
        &mut eq_app,
        &[vec![], vec![], vec![]],
        "ru-equation-accents.png",
    );
    let sidebar_right_limit = SIDEBAR_WIDTH - theme::SPACE_LG;
    for group in palette::UI_GROUPS {
        let label = i18n::palette_group_label(Language::Ru, group.id, group.label);
        let (clip, bounds) = eq_out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == label => {
                    Some((clipped.clip_rect, text_shape.visual_bounding_rect()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing Russian sidebar label {label:?}"));
        assert!(
            bounds.right() <= sidebar_right_limit + 1.0,
            "Russian sidebar label {label:?} overflows button right edge ({} > {sidebar_right_limit})",
            bounds.right()
        );
        assert!(
            clip.expand(1.0).contains_rect(bounds),
            "Russian sidebar label {label:?} clipped: {bounds:?} vs {clip:?}"
        );
    }

    // 2. Equation view with Fractions palette + Office session footer ("Сохранить и вернуться в документ").
    let mut office_app = crate::app::tests::helpers::app();
    office_app.persisted.language = Language::Ru;
    office_app.office.bridge_ready = true;
    office_app.office.session = Some("ru-office-session".into());
    office_app.persisted.category = "Fractions".into();
    assert!(office_app.load_math(&parsed_math.to_xml(), Some(formula), None));
    office_app.persisted.zoom = 1.5;
    let office_out = render_shot(
        &mut office_app,
        &[vec![], vec![], vec![]],
        "ru-equation-office-footer.png",
    );
    assert!(painted_texts(&office_out)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::SessionSaveReturn)));

    // 3. Settings view (top and scrolled).
    let mut settings_app = crate::app::tests::helpers::app();
    settings_app.persisted.language = Language::Ru;
    settings_app.office.bridge_ready = true;
    settings_app.navigation.tab = AppTab::Settings;
    let settings_out = render_shot(
        &mut settings_app,
        &[vec![], vec![], vec![]],
        "ru-settings.png",
    );
    assert!(painted_texts(&settings_out)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::SettingsAppearanceTitle)));

    let mut settings_scrolled_app = crate::app::tests::helpers::app();
    settings_scrolled_app.persisted.language = Language::Ru;
    settings_scrolled_app.office.bridge_ready = true;
    settings_scrolled_app.navigation.tab = AppTab::Settings;
    let scroll_events = vec![
        egui::Event::PointerMoved(Pos2::new(500.0, 300.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            delta: Vec2::new(0.0, -520.0),
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let _ = render_shot(
        &mut settings_scrolled_app,
        &[vec![], scroll_events, vec![], vec![]],
        "ru-settings-scrolled.png",
    );

    // 4. Batch DOCX view with sample items (MathType target + fixed font size to stress widths).
    let mut batch_app = crate::app::tests::helpers::app();
    batch_app.persisted.language = Language::Ru;
    batch_app.office.bridge_ready = true;
    batch_app.navigation.tab = AppTab::Batch;
    batch_app.persisted.batch_target = 1;
    batch_app.persisted.batch_font_pt = Some(14.0);
    batch_app.push_batch_item(batch::BatchItem::file(PathBuf::from("Лекция_01.docx")));
    batch_app.push_batch_item(batch::BatchItem::file(PathBuf::from("Практика_02.docx")));
    let batch_out = render_shot(&mut batch_app, &[vec![], vec![], vec![]], "ru-batch.png");
    assert!(painted_texts(&batch_out)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::BatchAddFiles)));

    // 5. TikZ view.
    let mut tikz_app = crate::app::tests::helpers::app();
    tikz_app.persisted.language = Language::Ru;
    tikz_app.office.bridge_ready = true;
    tikz_app.navigation.tab = AppTab::Tikz;
    let tikz_out = render_shot(&mut tikz_app, &[vec![], vec![], vec![]], "ru-tikz.png");
    assert!(painted_texts(&tikz_out)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::TikzPreview)));
}
