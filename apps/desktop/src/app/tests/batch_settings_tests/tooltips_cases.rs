use super::*;
use crate::app::AppTab;
use crate::i18n::{self, Language, TextKey};

fn run_settings_frame_tall(
    ctx: &egui::Context,
    app: &mut App,
    time: f64,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(MIN_WINDOW_SIZE[0], 1800.0),
            )),
            time: Some(time),
            predicted_dt: 1.0 / 60.0,
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn hover_and_collect_texts(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    pos: Pos2,
) -> Vec<String> {
    let _ = run_settings_frame_tall(ctx, app, *time, vec![egui::Event::PointerMoved(pos)]);
    *time += 0.35;
    let _ = run_settings_frame_tall(ctx, app, *time, vec![]);
    *time += 0.05;
    let out = run_settings_frame_tall(ctx, app, *time, vec![]);
    *time += 0.1;
    painted_texts(&out)
}

#[test]
fn settings_option_controls_show_tooltips_while_card_headings_remain_tooltip_free() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let bg_png = dir.path().join("bg.png");
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([120, 120, 120, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&bg_png, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app =
        crate::app::tests::helpers::app().with_settings_path(settings_path.clone(), Some(&ctx));
    app.set_background_image_from_path(&bg_png, &ctx);
    app.flush_settings();
    let before_bytes = std::fs::read(&settings_path).unwrap();
    app.navigation.tab = AppTab::Settings;

    let mut time = 1.0;
    let _ = run_settings_frame_tall(&ctx, &mut app, time, vec![]);
    time += 0.1;
    let base_out = run_settings_frame_tall(&ctx, &mut app, time, vec![]);
    time += 0.1;

    let english = Language::En;
    let active = find_text_center(&base_out, |text| text == "English");
    time += 0.1;
    let _ = run_settings_frame_tall(&ctx, &mut app, time, click_events(active));
    assert!(!app.preferences.settings_dirty);
    assert_eq!(app.persisted.language, english);
    time += 0.1;
    let option_checks: &[(&str, String)] = &[
        (
            "Light",
            i18n::text(english, TextKey::SettingsAppearanceLightTooltip).to_owned(),
        ),
        (
            "Dark",
            i18n::text(english, TextKey::SettingsAppearanceDarkTooltip).to_owned(),
        ),
        (
            "English",
            i18n::format_text(
                english,
                TextKey::SettingsLanguageOptionTooltip,
                &[("language", "English")],
            ),
        ),
        (
            "Tiếng Việt",
            i18n::format_text(
                english,
                TextKey::SettingsLanguageOptionTooltip,
                &[("language", "Tiếng Việt")],
            ),
        ),
        (
            "Русский",
            i18n::format_text(
                english,
                TextKey::SettingsLanguageOptionTooltip,
                &[("language", "Русский")],
            ),
        ),
        (
            "Math",
            i18n::text(english, TextKey::SettingsIconStyleMathTooltip).to_owned(),
        ),
        (
            "Outline",
            i18n::text(english, TextKey::SettingsIconStyleOutlineTooltip).to_owned(),
        ),
        (
            "Solid",
            i18n::text(english, TextKey::SettingsBackgroundSolidTooltip).to_owned(),
        ),
        (
            "Image",
            i18n::text(english, TextKey::SettingsBackgroundImageTooltip).to_owned(),
        ),
        (
            "Choose image…",
            i18n::text(english, TextKey::SettingsBackgroundChooseImageTooltip).to_owned(),
        ),
        (
            "Clear",
            i18n::text(english, TextKey::SettingsBackgroundClearTooltip).to_owned(),
        ),
        (
            "Match accent color to background",
            i18n::text(english, TextKey::SettingsBackgroundMatchAccentTooltip).to_owned(),
        ),
        (
            "Textbook",
            i18n::text(english, TextKey::SettingsSymbolNotationTextbookTooltip).to_owned(),
        ),
        (
            "AMS",
            i18n::text(english, TextKey::SettingsSymbolNotationAmsTooltip).to_owned(),
        ),
        (
            "Equation canvas",
            i18n::text(english, TextKey::SettingsStartupFocusCanvasTooltip).to_owned(),
        ),
        (
            "LaTeX source",
            i18n::text(english, TextKey::SettingsStartupFocusLatexTooltip).to_owned(),
        ),
        (
            "Off",
            i18n::text(english, TextKey::SettingsUnderlineOffTooltip).to_owned(),
        ),
        (
            "On",
            i18n::text(english, TextKey::SettingsUnderlineOnTooltip).to_owned(),
        ),
        (
            "Reset to defaults",
            i18n::text(english, TextKey::ShortcutsResetTooltip).to_owned(),
        ),
        (
            "All categories",
            i18n::text(english, TextKey::ShortcutsCategoryFilterTooltip).to_owned(),
        ),
        (
            "Set shortcut",
            i18n::text(english, TextKey::ShortcutsCaptureTooltip).to_owned(),
        ),
    ];

    for (control_label, expected_tooltip) in option_checks {
        let pos = find_text_center(&base_out, |text| text == *control_label);
        let texts = hover_and_collect_texts(&ctx, &mut app, &mut time, pos);
        assert!(
            texts.iter().any(|text| text == expected_tooltip),
            "expected tooltip {expected_tooltip:?} when hovering {control_label:?}, got {texts:?}"
        );
    }

    let texture = app.background.background_texture.take().unwrap();
    for background in [None, Some(texture)] {
        app.background.background_texture = background;
        let enabled = app.is_image_background_active();
        let frame = run_settings_frame_tall(&ctx, &mut app, time, vec![]);
        time += 0.1;
        for (percentage, key) in [
            ("81%", TextKey::SettingsBackgroundOverlayOpacityTooltip),
            ("100%", TextKey::SettingsBackgroundCanvasOpacityTooltip),
        ] {
            let pos = find_text_center(&frame, |text| text == percentage);
            let texts = hover_and_collect_texts(&ctx, &mut app, &mut time, pos);
            let expected = i18n::text(english, key);
            assert_eq!(
                texts
                    .iter()
                    .filter(|text| text.as_str() == expected)
                    .count(),
                1,
                "expected exactly one tooltip when hovering {percentage} (enabled={enabled})"
            );
        }
    }

    // Card headings must NOT display any tooltip on hover.
    let heading_labels = [
        "Appearance",
        "Language",
        "Icon style",
        "App background",
        "Symbol notation",
        "Startup focus",
        "Active region underline",
        "Keyboard Shortcuts",
    ];
    let all_known_tooltips: Vec<String> = option_checks
        .iter()
        .map(|(_, tip)| tip.clone())
        .chain([
            i18n::text(english, TextKey::SettingsBackgroundOverlayOpacityTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsBackgroundCanvasOpacityTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsAppearanceTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsLanguageTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsIconStyleTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsBackgroundTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsSymbolNotationTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsStartupFocusTooltip).to_owned(),
            i18n::text(english, TextKey::SettingsUnderlineTooltip).to_owned(),
            i18n::text(english, TextKey::ShortcutsTooltip).to_owned(),
        ])
        .collect();
    for heading in heading_labels {
        let pos = find_text_center(&base_out, |text| text == heading);
        let texts = hover_and_collect_texts(&ctx, &mut app, &mut time, pos);
        for tooltip in &all_known_tooltips {
            assert!(
                !texts.iter().any(|text| text == tooltip),
                "unexpected tooltip {tooltip:?} while hovering Settings heading {heading:?}"
            );
        }
    }

    let _ = run_settings_frame_tall(&ctx, &mut app, time, vec![egui::Event::PointerGone]);
    for _ in 0..5 {
        time += 0.5;
        let _ = run_settings_frame_tall(&ctx, &mut app, time, vec![]);
    }
    let idle = run_settings_frame_tall(&ctx, &mut app, time + 0.5, vec![]);
    assert!(!idle.viewport_output[&egui::ViewportId::ROOT]
        .repaint_delay
        .is_zero());

    // Passive hovering must never mark settings dirty or rewrite settings.json.
    assert!(!app.preferences.settings_dirty);
    app.flush_settings();
    assert_eq!(std::fs::read(&settings_path).unwrap(), before_bytes);
}

#[test]
fn language_options_wrap_in_narrow_cards() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.set_width(190.0);
        app.draw_settings_tab(ui);
    });
    output.textures_delta.clear();
    let first = find_text_center(&output, |text| text == "English");
    let last = find_text_center(&output, |text| text == "Русский");
    assert!(last.y > first.y);
    assert!(!app.preferences.settings_dirty);
}
