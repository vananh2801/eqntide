use super::*;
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
    assert_eq!(app.language, Language::En);
    app.tab = 2;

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
    assert_eq!(app.language, Language::Vi);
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
    app.tab = 0;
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
        .any(|text| text == i18n::text(Language::Vi, TextKey::SessionSaveMathml)));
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
    app.tab = 1;
    let vi_batch = run_tall_frame(&ctx, &mut app, vec![]);
    let vi_batch_texts = painted_texts(&vi_batch);
    assert!(vi_batch_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::BatchAddFiles)));
    assert!(vi_batch_texts
        .iter()
        .any(|text| text == i18n::text(Language::Vi, TextKey::BatchOverwrite)));

    // Verify About view renders in Vietnamese.
    app.tab = 3;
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
    assert_eq!(restored.language, Language::Vi);

    // Switching back to English restores English immediately and persists "en".
    app.tab = 2;
    let back_settings = run_tall_frame(&ctx, &mut app, vec![]);
    let en_btn_pos = find_text_center(&back_settings, |text| text == "English");
    let en_switch_out = run_tall_frame(&ctx, &mut app, click_events(en_btn_pos));
    assert_eq!(app.language, Language::En);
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
    app.tab = 2;

    for (language, queries) in [
        (Language::Vi, ["Phân số", "phân số", "Fraction", r"\frac"]),
        (Language::Ru, ["Дробь", "дробь", "Fraction", r"\frac"]),
    ] {
        app.language = language;
        for query in queries {
            app.shortcut_search = query.into();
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
    app.tab = 2;

    let _ = run_tall_frame(&ctx, &mut app, vec![]);
    let en_settings = run_tall_frame(&ctx, &mut app, vec![]);
    let ru_pos = find_text_center(&en_settings, |text| text == "Русский");
    let switch_out = run_tall_frame(&ctx, &mut app, click_events(ru_pos));
    assert_eq!(app.language, Language::Ru);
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

    app.tab = 0;
    let ru_editor = run_tall_frame(&ctx, &mut app, vec![]);
    let ru_editor_texts = painted_texts(&ru_editor);
    assert!(ru_editor_texts
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::CanvasLatexPlaceholder)));
    assert!(ru_editor_texts
        .iter()
        .any(|text| text == i18n::palette_group_label(Language::Ru, "Fractions", "Fractions")));

    app.tab = 1;
    let ru_batch = run_tall_frame(&ctx, &mut app, vec![]);
    assert!(painted_texts(&ru_batch)
        .iter()
        .any(|text| text == i18n::text(Language::Ru, TextKey::BatchAddFiles)));

    app.tab = 3;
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
    let wps_dirs = vec![
        directory.path().join("EqnTide"),
        directory.path().join("EqnTideSlides"),
    ];
    for target in &wps_dirs {
        std::fs::create_dir(target).unwrap();
    }
    std::fs::create_dir(&config_dir).unwrap();
    let initial = crate::settings::Settings {
        language: Language::Vi,
        ..Default::default()
    };
    initial
        .save_to_path(&config_dir.join("settings.json"))
        .unwrap();

    let mut app = crate::app::tests::helpers::app();
    assert!(app.ui_language_sync_target.is_none());
    app.ui_language_sync_target = Some(crate::app::UiLanguageSyncTarget::Directories {
        data_dir: data_dir.clone(),
        wps_dirs: wps_dirs.clone(),
    });
    let mut app = app.with_settings_in_dir(&config_dir, eqntide::version::release_version(), None);
    assert_eq!(app.persisted.language, Language::Vi);
    assert_language_indicator_files(&data_dir, &wps_dirs, "vi");

    for language in [Language::En, Language::Vi, Language::Ru, Language::En] {
        app.language = language;
        app.persisted.language = language;
        app.settings_dirty = true;
        app.flush_settings();
        assert_language_indicator_files(&data_dir, &wps_dirs, language.code());
        assert_eq!(
            crate::settings::Settings::load_from_path(app.settings_path.as_ref().unwrap()).language,
            language
        );
    }

    let mut isolated = crate::app::tests::helpers::app()
        .with_settings_path(app.settings_path.clone().unwrap(), None);
    assert!(isolated.ui_language_sync_target.is_none());
    isolated.persisted.language = Language::Ru;
    isolated.settings_dirty = true;
    isolated.flush_settings();
    assert_language_indicator_files(&data_dir, &wps_dirs, "en");
}

fn assert_language_indicator_files(
    data_dir: &std::path::Path,
    wps_dirs: &[std::path::PathBuf],
    language_code: &str,
) {
    assert_eq!(
        std::fs::read_to_string(data_dir.join("ui.language")).unwrap(),
        format!("{language_code}\n")
    );
    assert_eq!(std::fs::read_dir(data_dir).unwrap().count(), 1);
    for target in wps_dirs {
        assert_eq!(
            std::fs::read_to_string(target.join("ui-language.js")).unwrap(),
            format!("// Generated per-user EqnTide UI language\nwindow.EQNTIDE_UI_LANGUAGE = \"{language_code}\";\n")
        );
        assert_eq!(std::fs::read_dir(target).unwrap().count(), 1);
    }
}
