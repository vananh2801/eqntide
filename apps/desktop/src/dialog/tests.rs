use super::*;
use crate::{
    i18n::{self, Language, TextKey},
    theme::ThemeTokens,
};
use eframe::egui;
use eqntide_bridge::{DialogLevel, DialogNoticeStats};

#[test]
fn stdin_is_bounded_validated_and_sanitized() {
    let parsed =
        read_request(br#"{"code":"generic","message":"  Test\u0000 message  "}"#.as_slice())
            .unwrap();
    assert_eq!(parsed.message, "Test message");
    for invalid in [
        b"".as_slice(),
        b"null",
        b"[]",
        b"{",
        b"{} trailing",
        br#"{"level":"fatal"}"#,
    ] {
        assert!(read_request(invalid).is_err());
    }
    assert!(read_request(vec![b' '; MAX_PAYLOAD_BYTES + 1].as_slice()).is_err());
    let mut boundary = b"{}".to_vec();
    boundary.resize(MAX_PAYLOAD_BYTES, b' ');
    assert!(read_request(boundary.as_slice()).is_ok());
    boundary.push(b' ');
    assert!(read_request(boundary.as_slice()).is_err());
}

#[test]
fn canonical_codes_resolve_for_every_language_host_and_severity() {
    let codes = [
        "action_busy",
        "no_active_document",
        "no_active_slide",
        "toggle_nothing_found",
        "toggle_partial",
        "toggle_failed",
        "toggle_recovery_stopped",
        "toggle_unsupported_formula",
        "edit_multiple_selected",
        "edit_select_single_equation",
        "edit_select_single_tikz",
        "edit_invalid_picture_metadata",
        "omml_unsupported_in_slides",
        "insert_failed",
        "edit_failed",
        "toggle_error",
        "bridge_request_failed",
        "bridge_unavailable",
        "uri_handler_missing",
    ];
    for &language in Language::ALL {
        for host in ["word", "wps_writer", "powerpoint", "wps_slides", "unknown"] {
            for code in codes {
                for level in [DialogLevel::Info, DialogLevel::Warning, DialogLevel::Error] {
                    let notice = resolve::resolve(
                        DialogNotifyRequest {
                            code: code.into(),
                            source_app: Some(host.into()),
                            level,
                            message: "fallback".into(),
                            title: Some("fallback".into()),
                            ..Default::default()
                        },
                        language,
                    );
                    assert_eq!(
                        notice.title,
                        i18n::text(language, resolve::severity_key(level))
                    );
                    assert!(!notice.message.is_empty());
                    assert_ne!(notice.message, "fallback", "{language:?} {host} {code}");
                    assert!(!notice.message.contains(code));
                    assert!(!notice.message.contains('{'));
                    if code == "omml_unsupported_in_slides" {
                        let host_label = match host {
                            "powerpoint" => "PowerPoint",
                            "wps_slides" => "WPS Slides",
                            _ => i18n::text(language, TextKey::AddinDialogHostFallback),
                        };
                        assert!(notice.message.contains(host_label));
                    }
                    let expected = match (code, matches!(host, "powerpoint" | "wps_slides")) {
                        ("toggle_nothing_found", false) => {
                            Some(TextKey::AddinDialogToggleNothingFoundDocument)
                        }
                        ("toggle_nothing_found", true) => {
                            Some(TextKey::AddinDialogToggleNothingFoundSlides)
                        }
                        ("toggle_recovery_stopped", false) => {
                            Some(TextKey::AddinDialogToggleRecoveryStoppedDocument)
                        }
                        ("toggle_recovery_stopped", true) => {
                            Some(TextKey::AddinDialogToggleRecoveryStoppedSlides)
                        }
                        ("edit_multiple_selected", false) => {
                            Some(TextKey::AddinDialogEditMultipleSelectedDocument)
                        }
                        ("edit_multiple_selected", true) => {
                            Some(TextKey::AddinDialogEditMultipleSelectedSlides)
                        }
                        ("edit_select_single_equation", false) => {
                            Some(TextKey::AddinDialogEditSelectSingleEquationDocument)
                        }
                        ("edit_select_single_equation", true) => {
                            Some(TextKey::AddinDialogEditSelectSingleEquationSlides)
                        }
                        _ => None,
                    };
                    if let Some(key) = expected {
                        assert_eq!(notice.message, i18n::text(language, key));
                    }
                }
            }
        }
    }
}

#[test]
fn unknown_and_generic_notices_preserve_only_sanitized_fallback_and_optional_data() {
    for code in ["generic", "new_internal_notice"] {
        for &language in Language::ALL {
            let notice = resolve::resolve(
                DialogNotifyRequest {
                    code: code.into(),
                    title: Some(" English\0 title ".into()),
                    message: " English\0 message ".into(),
                    detail: Some(" details\0 ".into()),
                    stats: Some(DialogNoticeStats {
                        found: 7,
                        converted: 5,
                        skipped: 2,
                    }),
                    ..Default::default()
                },
                language,
            );
            assert_eq!(notice.title, "English title");
            assert_eq!(notice.message, "English message");
            assert_eq!(notice.detail.as_deref(), Some("details"));
            assert_eq!(notice.stats.unwrap().skipped, 2);
        }
    }
    let notice = resolve::resolve(
        DialogNotifyRequest {
            title: Some("\0 ".into()),
            detail: Some(" \n ".into()),
            ..Default::default()
        },
        Language::En,
    );
    assert_eq!(notice.title, "EqnTide");
    assert!(notice.detail.is_none());
    assert!(notice.stats.is_none());
}

fn notice() -> resolve::ResolvedDialogNotice {
    resolve::resolve(
        DialogNotifyRequest {
            code: "toggle_partial".into(),
            detail: Some("Diagnostic text".into()),
            stats: Some(DialogNoticeStats {
                found: 13,
                converted: 11,
                skipped: 2,
            }),
            ..Default::default()
        },
        Language::En,
    )
}

fn frame(
    ctx: &egui::Context,
    state: &mut ui::DialogUi,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(520.0, 440.0),
            )),
            events,
            ..Default::default()
        },
        |ui| state.draw(ui, &notice(), Language::En, ThemeTokens::for_mode(false)),
    );
    output.textures_delta.clear();
    output
}

fn rendered_text(output: &egui::FullOutput) -> Vec<String> {
    fn collect(shape: &egui::epaint::Shape, text: &mut Vec<String>) {
        match shape {
            egui::epaint::Shape::Text(shape) => text.push(shape.galley.text().to_owned()),
            egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, text);
                }
            }
            _ => {}
        }
    }
    let mut text = Vec::new();
    for shape in &output.shapes {
        collect(&shape.shape, &mut text);
    }
    text
}

fn click_label(ctx: &egui::Context, state: &mut ui::DialogUi, label: &str) -> egui::FullOutput {
    let output = frame(ctx, state, vec![]);
    let position = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::epaint::Shape::Text(shape) if shape.galley.text() == label => {
                Some(shape.pos + shape.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("Missing button: {label}"));
    frame(
        ctx,
        state,
        vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    frame(
        ctx,
        state,
        vec![egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    )
}

#[test]
fn headless_ui_renders_counts_and_copies_without_dismissal() {
    let ctx = egui::Context::default();
    let mut state = ui::DialogUi::default();
    let output = frame(&ctx, &mut state, vec![]);
    let labels = rendered_text(&output);
    for expected in [
        "Found",
        "Converted",
        "Skipped / Errors",
        "13",
        "11",
        "2",
        "Details",
        "Diagnostic text",
    ] {
        assert!(
            labels.iter().any(|label| label == expected),
            "Missing {expected}: {labels:?}"
        );
    }
    assert!(ctx.memory(|memory| memory.focused().is_some()));
    let output = click_label(&ctx, &mut state, "Copy details");
    assert!(state.copied);
    assert!(!state.closed);
    assert!(output
        .platform_output
        .commands
        .iter()
        .any(|command| matches!(command,
        egui::OutputCommand::CopyText(text) if text == "Diagnostic text")));
    assert!(rendered_text(&frame(&ctx, &mut state, vec![])).contains(&"Copied".to_owned()));
    click_label(&ctx, &mut state, "OK");
    assert!(state.closed);
}

#[test]
fn headless_enter_and_escape_dismiss_immediately() {
    for key in [egui::Key::Enter, egui::Key::Escape] {
        let ctx = egui::Context::default();
        let mut state = ui::DialogUi::default();
        frame(
            &ctx,
            &mut state,
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(state.closed);
    }
}

#[test]
fn headless_localized_ui_keeps_actions_inside_compact_window() {
    for &language in Language::ALL {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            let mut state = ui::DialogUi::default();
            let notice = resolve::resolve(
                DialogNotifyRequest {
                    code: "edit_select_single_equation".into(),
                    detail: Some("Long diagnostic line ".repeat(200)),
                    stats: Some(DialogNoticeStats::default()),
                    ..Default::default()
                },
                language,
            );
            let preferred = ui::preferred_window_size(&notice);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(preferred[0], preferred[1]),
                    )),
                    ..Default::default()
                },
                |root| state.draw(root, &notice, language, ThemeTokens::for_mode(dark)),
            );
            output.textures_delta.clear();
            let labels = rendered_text(&output);
            for key in [
                TextKey::AddinDialogDetails,
                TextKey::AddinDialogFound,
                TextKey::AddinDialogConverted,
                TextKey::AddinDialogSkipped,
                TextKey::AddinDialogOk,
                TextKey::AddinDialogCopyDetails,
            ] {
                assert!(labels
                    .iter()
                    .any(|label| label == i18n::text(language, key)));
            }
            for shape in &output.shapes {
                if let egui::epaint::Shape::Text(shape) = &shape.shape {
                    if shape.galley.text() == i18n::text(language, TextKey::AddinDialogOk) {
                        assert!(shape.pos.y + shape.galley.size().y < preferred[1]);
                    }
                }
            }
        }
    }
}

#[test]
fn preferred_window_size_fits_compact_and_detailed_notices_tightly() {
    let simple = resolve::resolve(
        DialogNotifyRequest {
            code: "action_busy".into(),
            ..Default::default()
        },
        Language::Vi,
    );
    let short_detail = resolve::resolve(
        DialogNotifyRequest {
            code: "toggle_unsupported_formula".into(),
            level: DialogLevel::Warning,
            detail: Some(
                "failed to parse input equation: malformed XML: LaTeX parsing error: unclosed group"
                    .into(),
            ),
            ..Default::default()
        },
        Language::Vi,
    );
    let with_stats = resolve::resolve(
        DialogNotifyRequest {
            code: "toggle_partial".into(),
            level: DialogLevel::Warning,
            stats: Some(DialogNoticeStats {
                found: 5,
                converted: 3,
                skipped: 2,
            }),
            detail: Some("Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6\nLine 7".into()),
            ..Default::default()
        },
        Language::Vi,
    );

    let simple_size = ui::preferred_window_size(&simple);
    let detail_size = ui::preferred_window_size(&short_detail);
    let stats_size = ui::preferred_window_size(&with_stats);
    assert!(
        simple_size[1] < 210.0,
        "simple height too tall: {simple_size:?}"
    );
    assert!(
        detail_size[1] > simple_size[1] && detail_size[1] < 320.0,
        "short detail height should stay compact: {detail_size:?}"
    );
    assert!(
        stats_size[1] > detail_size[1] && stats_size[1] <= 460.0,
        "stats+detail height should stay bounded: {stats_size:?}"
    );
}

#[test]
fn headless_detail_box_bottom_border_never_clips_against_footer() {
    for &language in Language::ALL {
        for detail in [
            "failed to parse input equation: malformed XML: unsupported or invalid LaTeX command"
                .to_owned(),
            "Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6\nLine 7\nLine 8".to_owned(),
        ] {
            let notice = resolve::resolve(
                DialogNotifyRequest {
                    code: "toggle_failed".into(),
                    level: DialogLevel::Error,
                    stats: Some(DialogNoticeStats {
                        found: 1,
                        converted: 0,
                        skipped: 1,
                    }),
                    detail: Some(detail),
                    ..Default::default()
                },
                language,
            );
            let preferred = ui::preferred_window_size(&notice);
            let ctx = egui::Context::default();
            let mut state = ui::DialogUi::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(preferred[0], preferred[1]),
                    )),
                    ..Default::default()
                },
                |root| state.draw(root, &notice, language, ThemeTokens::for_mode(true)),
            );
            output.textures_delta.clear();
            let detail_bottom = state.last_detail_bottom.expect("detail box rendered");
            let footer_top = state.last_footer_top.expect("footer rendered");
            assert!(
                detail_bottom + 4.0 <= footer_top,
                "{language:?}: detail bottom ({detail_bottom}) clipped against footer ({footer_top}) in {preferred:?}"
            );
            let measured = state.desired_height.expect("desired height measured");
            let mut resized_output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(preferred[0], measured),
                    )),
                    ..Default::default()
                },
                |root| state.draw(root, &notice, language, ThemeTokens::for_mode(true)),
            );
            resized_output.textures_delta.clear();
            let final_detail_bottom = state.last_detail_bottom.expect("detail box rendered");
            let final_footer_top = state.last_footer_top.expect("footer rendered");
            let gap = final_footer_top - final_detail_bottom;
            assert!(
                (12.0..=24.0).contains(&gap),
                "{language:?}: gap between detail box and footer ({gap}) out of balanced bounds in [{}, {measured}]",
                preferred[0]
            );
        }
    }
}

#[test]
fn dialog_theme_uses_ayu_default_and_image_accent_only_when_image_background_is_active() {
    use crate::settings::{BackgroundMode, ThemeMode};
    use winit::window::Theme as WinitTheme;

    assert!(runner::resolve_dark_mode(
        ThemeMode::Dark,
        Some(WinitTheme::Light)
    ));
    assert!(!runner::resolve_dark_mode(
        ThemeMode::Light,
        Some(WinitTheme::Dark)
    ));
    assert!(!runner::resolve_dark_mode(
        ThemeMode::System,
        Some(WinitTheme::Light)
    ));
    assert!(runner::resolve_dark_mode(
        ThemeMode::System,
        Some(WinitTheme::Dark)
    ));
    assert!(runner::resolve_dark_mode(ThemeMode::System, None));

    // Hidden windows on Windows never receive WM_PAINT from request_redraw(), so about_to_wait must render directly.
    assert!(crate::window::should_render_directly(
        false,
        Some(false),
        None
    ));
    assert!(crate::window::should_render_directly(false, None, None));
    assert!(crate::window::should_render_directly(
        false,
        Some(true),
        None
    ));
    assert!(crate::window::should_render_directly(
        true,
        Some(false),
        None
    ));
    assert!(!crate::window::should_render_directly(
        true,
        Some(true),
        None
    ));
    assert!(!crate::window::should_render_directly(true, None, None));

    let temp_dir = tempfile::tempdir().unwrap();
    let settings_path = temp_dir.path().join("settings.1.14.0.json");
    let image_name = "app-background-accent.png";
    let image_path = temp_dir.path().join(image_name);
    let teal = image::RgbaImage::from_pixel(16, 16, image::Rgba([24, 176, 196, 255]));
    teal.save(&image_path).unwrap();

    // Solid mode must ignore stale background_accent and stay pure Ayu.
    let solid = Settings {
        background_mode: BackgroundMode::Solid,
        background_image: Some(image_name.into()),
        background_accent_enabled: true,
        background_accent: Some([40, 140, 220]),
        ..Default::default()
    };
    assert_eq!(resolve_active_accent(&solid, Some(&settings_path)), None);

    // Image mode with accent enabled uses the saved seed when the image file exists.
    let image_cached = Settings {
        background_mode: BackgroundMode::Image,
        background_image: Some(image_name.into()),
        background_accent_enabled: true,
        background_accent: Some([40, 140, 220]),
        ..Default::default()
    };
    assert_eq!(
        resolve_active_accent(&image_cached, Some(&settings_path)),
        Some([40, 140, 220])
    );

    // Image mode without cached seed extracts the dominant color from the managed image file.
    let image_uncached = Settings {
        background_mode: BackgroundMode::Image,
        background_image: Some(image_name.into()),
        background_accent_enabled: true,
        background_accent: None,
        ..Default::default()
    };
    assert!(resolve_active_accent(&image_uncached, Some(&settings_path)).is_some());

    // Disabled adaptive accent or missing image file falls back to pure Ayu.
    let disabled_accent = Settings {
        background_accent_enabled: false,
        ..image_cached.clone()
    };
    assert_eq!(
        resolve_active_accent(&disabled_accent, Some(&settings_path)),
        None
    );
    let missing_image = Settings {
        background_image: Some("app-background-missing.png".into()),
        ..image_cached
    };
    assert_eq!(
        resolve_active_accent(&missing_image, Some(&settings_path)),
        None
    );
}

#[test]
fn notice_actions_move_accent_and_icon_tint_with_keyboard_focus() {
    use crate::ui::modal::tests::assert_action;
    let ctx = egui::Context::default();
    let mut state = ui::DialogUi::default();
    let tokens = ThemeTokens::for_mode(false);
    frame(&ctx, &mut state, vec![]);
    let output = frame(&ctx, &mut state, vec![]);
    let okay = assert_action(&output, "OK", tokens.selected_bg, tokens.selected_fg);
    let copy = assert_action(
        &output,
        "Copy details",
        tokens.control_bg,
        tokens.text_primary,
    );
    assert_eq!(okay.left() - copy.right(), 12.0);
    assert_eq!(okay.right(), 500.0);
    let hovered = frame(
        &ctx,
        &mut state,
        vec![egui::Event::PointerMoved(copy.center())],
    );
    assert_action(
        &hovered,
        "Copy details",
        tokens.control_hover_bg,
        tokens.text_primary,
    );
    assert_action(&hovered, "OK", tokens.selected_bg, tokens.selected_fg);
    frame(
        &ctx,
        &mut state,
        vec![
            egui::Event::PointerGone,
            egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let focused = frame(&ctx, &mut state, vec![]);
    assert_action(&focused, "OK", tokens.control_bg, tokens.text_primary);
    assert_action(
        &focused,
        "Copy details",
        tokens.selected_bg,
        tokens.selected_fg,
    );
    assert!(focused.shapes.iter().any(|item| matches!(&item.shape,
        egui::Shape::Rect(shape) if copy.contains_rect(shape.rect) && shape.stroke == egui::Stroke::new(1.5, tokens.selected_fg))));
}

#[test]
fn standalone_settings_apply_field_validation_before_rendering() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "language": "vi",
            "background_mode": "image",
            "background_image": "../wallpaper.png",
            "background_opacity": 8.0,
            "canvas_opacity": -4.0,
            "background_accent": "invalid",
            "theme": "invalid",
            "startup_focus": "invalid",
            "target": "invalid"
        }"#,
    )
    .unwrap();

    let loaded = load_settings(Some(&path));
    let defaults = Settings::default();
    assert_eq!(loaded.language, Language::Vi);
    assert_eq!(loaded.theme, defaults.theme);
    assert_eq!(loaded.startup_focus, defaults.startup_focus);
    assert_eq!(loaded.target, defaults.target);
    assert_eq!(loaded.background_mode, defaults.background_mode);
    assert_eq!(loaded.background_image, None);
    assert_eq!(loaded.background_accent, None);
    assert_eq!(loaded.background_opacity, 1.0);
    assert_eq!(
        loaded.canvas_opacity,
        *crate::settings::CANVAS_OPACITY_RANGE.start()
    );
    assert_eq!(resolve_active_accent(&loaded, Some(&path)), None);

    std::fs::write(&path, "{broken json").unwrap();
    assert_eq!(load_settings(Some(&path)), defaults);
}
