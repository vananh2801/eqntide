use super::{
    compile::{CompileJob, CompilePurpose},
    template_modal::TemplateAction,
};
use crate::{
    app::{register_fonts, App, AppTab, MIN_WINDOW_SIZE},
    i18n::{self, Language, TextKey},
    settings::{Settings, TikzSaveFormat},
    status::StatusMessage,
    theme::ThemeTokens,
    Event, EventSender,
};
use eframe::egui::{self, Pos2, Rect, Vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use eqntide::tikz::{self, TikzBackground, TikzEngine, TikzSourceMetadata};
use std::{
    fs,
    io::Cursor,
    path::PathBuf,
    sync::{mpsc, Arc},
    time::Duration,
};

mod export_cases;
mod layout_cases;
mod performance;
mod split_cases;

const TEST_CODE: &str = r"\begin{tikzpicture}\draw (0,0) rectangle (2,1);\end{tikzpicture}";

#[test]
fn localized_tikz_controls_fit_minimum_window() {
    for &language in Language::ALL {
        for office in [false, true] {
            let ctx = egui::Context::default();
            register_fonts(&ctx);
            ThemeTokens::apply_style(&ctx);
            let mut app = new_app();
            app.persisted.language = language;
            app.office.bridge_ready = true;
            app.office.is_tikz = office;
            app.office.session = office.then(|| "tikz-session".to_owned());
            app.activate_tikz_tab();
            app.tikz.source.engine = TikzEngine::Lualatex;
            app.tikz.source.dpi = 600;
            app.persisted.tikz_zoom = 4.0;
            for compiling in [false, true] {
                app.tikz.job = compiling.then(CompileJob::pending_preview);
                let output = stable_frame(&mut app, &ctx);
                let footer = Rect::from_min_max(
                    Pos2::new(0.0, MIN_WINDOW_SIZE[1] - 96.0),
                    Pos2::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1] - 40.0),
                );
                let localized = |key| i18n::text(language, key);
                let header = Rect::from_min_size(Pos2::ZERO, Vec2::new(MIN_WINDOW_SIZE[0], 60.0));
                let heading = egui::FontId::new(
                    crate::theme::SECTION_HEADING_FONT_SIZE,
                    crate::theme::ui_medium_family(),
                );
                for key in [TextKey::TikzCode, TextKey::TikzPreview] {
                    assert!(
                        output.shapes.iter().any(|clipped| matches!(
                            &clipped.shape, egui::Shape::Text(shape)
                                if header.contains(shape.visual_bounding_rect().center())
                                    && shape.galley.text() == localized(key)
                                    && shape.galley.job.sections.first().is_some_and(|section|
                                        section.format.font_id == heading)
                        )),
                        "unexpected heading font for {}",
                        localized(key)
                    );
                }
                let mut right = 0.0;
                for label in [
                    localized(TextKey::TikzCode),
                    localized(TextKey::TikzAddCwl),
                    localized(TextKey::TikzTemplate),
                    localized(TextKey::TikzPreview),
                    "400%",
                ] {
                    let rect = assert_label_fits(&output, header, label);
                    assert!(rect.left() > right, "unexpected header order for {label}");
                    right = rect.right();
                }
                let preview_action_label = localized(if compiling {
                    TextKey::TikzStop
                } else {
                    TextKey::TikzPreview
                });
                let preview_action_area = Rect::from_min_max(
                    Pos2::new(right, header.top()),
                    Pos2::new(header.right(), header.bottom()),
                );
                let preview_action =
                    assert_label_fits(&output, preview_action_area, preview_action_label);
                assert!(
                    preview_action.left() > right,
                    "Preview/Stop button must sit right of zoom in header"
                );
                assert!(!output.shapes.iter().any(|clipped| matches!(
                    &clipped.shape, egui::Shape::Text(shape)
                        if header.contains(shape.visual_bounding_rect().center())
                            && matches!(shape.galley.text(), "−" | "-" | "+")
                )));
                let engine = assert_label_fits(&output, footer, "LuaLaTeX");
                let dpi = assert_label_fits(&output, footer, "600 DPI");
                let save = assert_label_fits(
                    &output,
                    footer,
                    localized(if office {
                        TextKey::SessionSaveReturn
                    } else {
                        TextKey::TikzSavePng
                    }),
                );
                let scale = assert_label_fits(&output, footer, localized(TextKey::TikzColumnScale));
                let ratio = assert_label_fits(&output, footer, "50/50");
                assert!(engine.right() < dpi.left() && dpi.right() < scale.left());
                assert!(scale.right() < ratio.left() && ratio.right() < save.left());
                for key in [TextKey::TikzEngine, TextKey::TikzDpi, TextKey::ShellZoom] {
                    assert!(!output.shapes.iter().any(|clipped| matches!(
                        &clipped.shape, egui::Shape::Text(shape)
                            if shape.galley.text() == localized(key)
                    )));
                }
                if office {
                    let width =
                        assert_label_fits(&output, footer, localized(TextKey::TikzImageWidth));
                    assert!(width.left() > ratio.right() && width.right() < save.left());
                } else {
                    assert!(!output.shapes.iter().any(|clipped| matches!(
                        &clipped.shape, egui::Shape::Text(shape)
                            if shape.galley.text() == localized(TextKey::TikzImageWidth)
                    )));
                }
                assert_label_fits(
                    &output,
                    viewport(),
                    localized(if compiling {
                        TextKey::TikzCompiling
                    } else {
                        TextKey::TikzEmptyPreview
                    }),
                );
                let status_bar = Rect::from_min_max(
                    Pos2::new(0.0, MIN_WINDOW_SIZE[1] - 40.0),
                    Pos2::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]),
                );
                assert!(
                    !output.shapes.iter().any(|clipped| matches!(
                        &clipped.shape,
                        egui::Shape::Text(shape) if status_bar.contains_rect(shape.visual_bounding_rect())
                    )),
                    "status bar should stay free of TikZ status text"
                );

                app.open_tikz_template_editor(&ctx);
                let output = stable_frame(&mut app, &ctx);
                let mut template_right = 0.0;
                for key in [
                    TextKey::TikzTemplateResetButton,
                    TextKey::CommonCancel,
                    TextKey::TikzTemplateSaveButton,
                ] {
                    let rect = assert_label_fits(&output, header, localized(key));
                    assert!(
                        rect.left() > template_right,
                        "unexpected template header order for {}",
                        localized(key)
                    );
                    template_right = rect.right();
                }
                for hidden in [
                    TextKey::TikzCode,
                    TextKey::TikzAddCwl,
                    TextKey::TikzTemplate,
                ] {
                    assert!(
                        !output.shapes.iter().any(|clipped| matches!(
                            &clipped.shape,
                            egui::Shape::Text(shape)
                                if header.contains(shape.visual_bounding_rect().center())
                                    && shape.galley.text() == localized(hidden)
                        )),
                        "{} should be hidden while editing template",
                        localized(hidden)
                    );
                }
                app.tikz.template_draft = None;
            }
        }
    }
}

#[test]
fn header_controls_adjust_only_preview_and_open_template() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = new_app().with_settings_path(path.clone(), None);
    app.office.bridge_ready = true;
    app.office.is_tikz = true;
    app.office.session = Some("header-test".into());
    app.activate_tikz_tab();
    app.tikz.width_pt = Some(144.0);
    app.tikz.mark_clean();
    let initial = stable_frame(&mut app, &ctx);
    let center = |label| assert_label_fits(&initial, viewport(), label).center();
    let percent = center("100%");
    let template = center(app.tr(TextKey::TikzTemplate));
    let pointer = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let click = |pos| {
        vec![
            egui::Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
        ]
    };
    let interact = |app: &mut App, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
    };
    interact(
        &mut app,
        vec![egui::Event::PointerMoved(percent), pointer(percent, true)],
    );
    let mut levels = vec![app.persisted.tikz_zoom];
    for offset in 1..=24 {
        let target = percent + egui::vec2(offset as f32, 0.0);
        interact(&mut app, vec![egui::Event::PointerMoved(target)]);
        levels.push(app.persisted.tikz_zoom);
    }
    interact(
        &mut app,
        vec![pointer(percent + egui::vec2(24.0, 0.0), false)],
    );
    levels.dedup();
    assert!(levels.starts_with(&[1.0, 1.1, 1.2]), "{levels:?}");
    app.tikz.preview_pan = egui::vec2(25.0, -4.0);
    interact(&mut app, click(percent));
    assert_eq!(app.persisted.tikz_zoom, 1.0);
    assert_eq!(app.tikz.preview_pan, Vec2::ZERO);
    let wheel = |app: &mut App, delta| {
        interact(
            app,
            vec![
                egui::Event::PointerMoved(percent),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    };
    for (start, delta, expected) in [
        (0.3, -Vec2::Y, 0.2),
        (0.2, -Vec2::Y, 0.2),
        (0.2, Vec2::Y, 0.3),
        (3.9, Vec2::Y, 4.0),
        (4.0, -Vec2::Y, 3.9),
        (4.0, Vec2::Y, 4.0),
        (1.0, -Vec2::Y, 0.9),
        (1.0, Vec2::Y, 1.1),
    ] {
        app.persisted.tikz_zoom = start;
        wheel(&mut app, delta);
        assert_eq!(app.persisted.tikz_zoom, expected);
    }
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).tikz_zoom, 1.1);
    assert_eq!(app.tikz.width_pt, Some(144.0));
    assert!(!app.tikz.is_dirty());
    app.tikz.job = Some(CompileJob::pending_preview());
    let compiling = stable_frame(&mut app, &ctx);
    let stop = assert_label_fits(&compiling, viewport(), app.tr(TextKey::TikzStop));
    interact(&mut app, click(stop.center()));
    assert!(app.is_tikz_stopping());
    app.tikz.job = None;
    interact(&mut app, click(template));
    assert_eq!(
        app.tikz.template_draft.as_ref(),
        Some(&app.tikz.source.template)
    );
}

#[test]
fn non_edit_requests_can_use_the_existing_preview() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    let original = metadata();
    let png = png_with_metadata(&original);
    let request = eqntide_bridge::DesktopWindowRequest {
        tab: Some("tikz".into()),
        tikz_code: Some(original.code.clone()),
        tikz_template: Some(original.template.clone()),
        tikz_engine: Some(original.engine.as_str().into()),
        tikz_dpi: Some(original.dpi),
        tikz_background: Some(original.background.as_str().into()),
        tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
        ..Default::default()
    };
    app.handle_window_request(request.clone(), &ctx);
    finish_tikz_worker(&mut app, &ctx);
    assert_eq!(app.navigation.tab, AppTab::Tikz);
    assert_eq!(app.tikz.source, original);
    assert!(app.tikz.matching_preview().is_some());

    let mut value = serde_json::json!({"state": "waiting", "source_app": "word", "operation": "insert", "width_pt": 120.0});
    super::merge_tikz_window_payload(&mut value, request);
    app.office.loading_session = Some("test-session".into());
    app.handle_session_event("test-session".into(), Ok(value), &ctx);
    finish_tikz_worker(&mut app, &ctx);
    assert_eq!(app.office.session.as_deref(), Some("test-session"));
    assert!(app.office.is_tikz);
    assert_eq!(app.tikz.source, original);
    let preview = app.tikz.matching_preview().unwrap();
    assert!((preview.size_pt.x - 8.0 * 72.0 / 150.0).abs() < 0.001);
    assert!((preview.size_pt.y - 4.0 * 72.0 / 150.0).abs() < 0.001);
    assert!(app.tikz.job.is_none());

    let natural = preview.size_pt;
    assert_eq!(app.tikz.width_pt, Some(120.0));
    assert!(!app.tikz.is_dirty());
    app.tikz.width_pt = Some(150.0);
    assert!(app.tikz.is_dirty());
    assert!(app.tikz.matching_preview().is_some());
    assert_eq!(app.tikz.office_size(natural), egui::vec2(150.0, 75.0));

    app.tikz.source.code.push_str("\n% updated");
    stable_frame(&mut app, &ctx);
    assert!(app.tikz.preview.is_some());
    assert!(app.tikz.matching_preview().is_none());
    assert!(app.tikz.job.is_none());
}

#[test]
fn office_edit_regenerates_preview_with_or_without_cached_png() {
    let ctx = egui::Context::default();
    let original = metadata();
    let mut legacy = original.clone();
    legacy.code = legacy.code.replace('\n', "\r");
    let cached = eqntide::base64_encode(&png_with_metadata(&legacy));
    for preview in [Some(cached), None] {
        let mut app = new_app();
        let snapshot = serde_json::json!({
            "state": "waiting", "kind": "tikz", "operation": "edit", "source_app": "word",
            "tikz_code": legacy.code, "tikz_template": original.template,
            "tikz_engine": original.engine, "tikz_dpi": original.dpi,
            "tikz_background": original.background, "tikz_preview_png_base64": preview,
        });
        app.office.loading_session = Some("edit".into());
        app.handle_session_event("edit".into(), Ok(snapshot), &ctx);
        assert_eq!(app.tikz.source, original);
        assert!(app.tikz.preview.is_none());
        assert!(!app.tikz.is_dirty());
        assert!(app.tikz.job.is_some());
        assert!(!app.is_tikz_saving());
        app.tikz.cancel_compile();
        assert!(app.is_tikz_stopping());
    }
}

#[test]
fn template_actions_save_reset_and_preserve_drafts_on_error() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path();
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    let stored = format!("% stored\n{}", tikz::DEFAULT_TIKZ_TEMPLATE);
    tikz::save_tikz_template_in(config, &stored).unwrap();
    let updated = format!("% updated\n{}", tikz::DEFAULT_TIKZ_TEMPLATE);
    app.open_tikz_template_editor(&ctx);
    app.tikz.template_draft = Some(updated.clone());
    app.apply_tikz_template_action(
        TemplateAction::Save,
        |text| Err(std::io::Error::other(format!("could not save {} bytes", text.len())).into()),
        || panic!("Save must not reset the default"),
    );
    assert_eq!(app.tikz.template_draft.as_deref(), Some(updated.as_str()));
    assert!(app.tikz.template_error.is_some());
    assert_eq!(tikz::load_tikz_template_in(config), stored);

    app.apply_tikz_template_action(
        TemplateAction::Save,
        |text| tikz::save_tikz_template_in(config, text),
        || panic!("Save must not reset the default"),
    );
    assert_eq!(app.tikz.source.template, updated);
    assert_eq!(tikz::load_tikz_template_in(config), updated);
    assert!(app.tikz.template_draft.is_none());

    app.open_tikz_template_editor(&ctx);
    app.apply_tikz_template_action(
        TemplateAction::Reset,
        |_| panic!("Reset uses the reset operation"),
        || tikz::reset_tikz_template_in(config),
    );
    assert_eq!(app.tikz.source.template, tikz::DEFAULT_TIKZ_TEMPLATE);
    assert_eq!(
        app.tikz.template_draft.as_deref(),
        Some(tikz::DEFAULT_TIKZ_TEMPLATE)
    );
    assert_eq!(
        tikz::load_tikz_template_in(config),
        tikz::DEFAULT_TIKZ_TEMPLATE
    );
}

#[test]
fn template_save_and_ctrl_s_warn_when_missing_placeholder_and_return_to_code_on_valid_save() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path();
    let image_export = config.join("should-not-export.png");
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.tikz.template_config_dir = Some(config.to_path_buf());
    app.tikz.export_path = Some(image_export.clone());
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    let _ = stable_frame(&mut app, &ctx);
    let code_id = app.tikz.code_editor_id.expect("code editor id");
    let template_id = app.tikz.template_editor_id.expect("template editor id");
    let original = app.tikz.source.template.clone();
    let missing =
        "\\documentclass[tikz]{standalone}\n\\begin{document}\n% {{TIKZ_CODE}}\n\\end{document}";

    // Open inline template editor with the built-in default: both Reset and Save start disabled.
    app.open_tikz_template_editor(&ctx);
    let _ = stable_frame(&mut app, &ctx);
    assert!(!app.tikz.can_save_template());
    assert!(!app.tikz.can_reset_template());
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(crate::app::zone_nav::ZoneKind::TikzHeader)
            .unwrap()
            .control_ids
            .len(),
        1,
        "unchanged default template disables Reset and Save (leaving Cancel in TikzHeader)"
    );
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(crate::app::zone_nav::ZoneKind::TikzCode)
            .unwrap()
            .control_ids
            .len(),
        1,
        "template editor stays in its own TikzCode zone below TikzHeader"
    );

    // Editing the draft enables both Reset and Save, and Ctrl+S with missing placeholder warns.
    app.tikz.template_draft = Some(missing.into());
    let _ = stable_frame(&mut app, &ctx);
    assert!(app.tikz.can_save_template());
    assert!(app.tikz.can_reset_template());
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(crate::app::zone_nav::ZoneKind::TikzHeader)
            .unwrap()
            .control_ids
            .len(),
        3,
        "edited template enables Reset, Cancel, and Save in TikzHeader"
    );
    assert!(ctx.memory(|mem| mem.has_focus(template_id)));

    press_tikz_key(
        &mut app,
        &ctx,
        egui::Key::S,
        egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
    );
    assert!(app.tikz.template_missing_placeholder_warning);
    assert_eq!(app.tikz.template_draft.as_deref(), Some(missing));
    assert_eq!(app.tikz.source.template, original);
    assert!(!image_export.exists());

    let output = stable_frame(&mut app, &ctx);
    assert_label_fits(
        &output,
        viewport(),
        app.tr(TextKey::TikzTemplateMissingPlaceholderTitle),
    );
    assert_label_fits(&output, viewport(), app.tr(TextKey::CommonClose));

    // Escape dismisses only the warning dialog and keeps the inline template editor focused.
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    let _ = stable_frame(&mut app, &ctx);
    assert!(!app.tikz.template_missing_placeholder_warning);
    assert_eq!(app.tikz.template_draft.as_deref(), Some(missing));
    assert!(ctx.memory(|mem| mem.has_focus(template_id)));

    // Valid template + Ctrl+S while focused in template editor persists template and returns to code.
    let valid =
        "\\documentclass[tikz]{standalone}\n\\begin{document}\n{{TIKZ_CODE}}\n\\end{document}";
    app.tikz.template_draft = Some(valid.into());
    let _ = stable_frame(&mut app, &ctx);
    assert!(ctx.memory(|mem| mem.has_focus(template_id)));
    press_tikz_key(
        &mut app,
        &ctx,
        egui::Key::S,
        egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
    );
    let _ = stable_frame(&mut app, &ctx);
    assert!(!app.tikz.template_missing_placeholder_warning);
    assert!(app.tikz.template_draft.is_none());
    assert_eq!(app.tikz.source.template, valid);
    assert_eq!(tikz::load_tikz_template_in(config), valid);
    assert!(ctx.memory(|mem| mem.has_focus(code_id)));
    assert!(
        !image_export.exists(),
        "Ctrl+S in template editor must save template instead of exporting the image"
    );
    assert!(
        app.tikz.export_path.is_some(),
        "image export path must remain untouched when Ctrl+S saves template"
    );

    // Reopening a custom saved template keeps Save disabled (no edits) while enabling Reset.
    app.open_tikz_template_editor(&ctx);
    let _ = stable_frame(&mut app, &ctx);
    assert!(!app.tikz.can_save_template());
    assert!(app.tikz.can_reset_template());
    let custom_header_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(crate::app::zone_nav::ZoneKind::TikzHeader)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(
        custom_header_ids.len(),
        2,
        "saved custom template enables Reset and Cancel in TikzHeader while keeping Save disabled"
    );

    // Modifying the draft and activating Cancel discards the unsaved edits and returns to code.
    app.tikz.template_draft = Some("% unsaved".into());
    let _ = stable_frame(&mut app, &ctx);
    ctx.memory_mut(|mem| mem.request_focus(custom_header_ids[1]));
    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    let _ = stable_frame(&mut app, &ctx);
    assert!(app.tikz.template_draft.is_none());
    assert_eq!(app.tikz.source.template, valid);
    assert!(ctx.memory(|mem| mem.has_focus(code_id)));
}

#[test]
fn standalone_save_format_round_trips_and_tex_export_composes_source() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("settings.json");
    fs::write(&path, "{}").unwrap();
    let mut app = new_app().with_settings_path(path.clone(), None);
    assert_eq!(app.persisted.tikz_save_format, TikzSaveFormat::Png);
    assert_eq!(app.persisted.tikz_engine, TikzEngine::Pdflatex);
    assert_eq!(app.persisted.tikz_dpi, 300);
    assert_eq!(app.persisted.tikz_zoom, 1.0);
    for format in [
        TikzSaveFormat::Svg,
        TikzSaveFormat::Tex,
        TikzSaveFormat::Png,
    ] {
        app.tikz.save_menu_open = true;
        app.select_tikz_save_format(format);
        assert!(!app.tikz.save_menu_open);
        assert!(app.preferences.settings_dirty);
        app.flush_settings();
        assert_eq!(Settings::load_from_path(&path).tikz_save_format, format);
    }

    app.tikz.source = metadata();
    app.export_tikz_to(directory.path().join("diagram"), TikzSaveFormat::Tex);
    let doc = fs::read_to_string(directory.path().join("diagram.tex")).unwrap();
    assert_eq!(
        doc,
        tikz::compose_tex_document(&app.tikz.source.code, &app.tikz.source.template)
    );
    assert!(app.tikz.job.is_none());
}

#[test]
fn preview_shortcut_compiles_and_png_export_reuses_the_result() {
    if !tikz::detect_available_tex_engines().contains(&TikzEngine::Pdflatex) {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.office.bridge_ready = true;
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    app.tikz.source.template = tikz::DEFAULT_TIKZ_TEMPLATE.into();
    app.tikz.source.engine = TikzEngine::Pdflatex;
    app.tikz.source.dpi = 150;
    stable_frame(&mut app, &ctx);
    assert!(app.tikz.job.is_none());

    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    assert!(app.tikz.job.is_some());
    let Event::TikzCompiled(completion) = app.rx.recv_timeout(Duration::from_secs(35)).unwrap()
    else {
        panic!("expected a TikZ worker result");
    };
    app.handle_tikz_compile(&ctx, *completion);
    let preview = app.tikz.matching_preview().expect("live TeX preview");
    let png = Arc::clone(&preview.png);
    let path = directory.path().join("preview.png");
    app.export_tikz_to(path.clone(), TikzSaveFormat::Png);
    assert!(app.tikz.job.is_none());
    assert_eq!(fs::read(path).unwrap(), png.as_ref());
    assert_eq!(
        tikz::extract_tikz_metadata_from_png(&png).unwrap().unwrap(),
        app.tikz.source
    );
}

#[test]
fn preview_ctrl_wheel_zooms_and_saves_in_background() {
    let directory = tempfile::tempdir().unwrap();
    let settings_path = directory.path().join("settings.json");
    fs::write(&settings_path, "{}").unwrap();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = new_app().with_settings_path(settings_path.clone(), None);
    app.activate_tikz_tab();
    let original = metadata();
    let png = png_with_metadata(&original);
    app.handle_window_request(
        eqntide_bridge::DesktopWindowRequest {
            tab: Some("tikz".into()),
            tikz_code: Some(original.code.clone()),
            tikz_template: Some(original.template.clone()),
            tikz_engine: Some(original.engine.as_str().into()),
            tikz_dpi: Some(original.dpi),
            tikz_background: Some(original.background.as_str().into()),
            tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
            ..Default::default()
        },
        &ctx,
    );
    finish_tikz_worker(&mut app, &ctx);
    app.preferences.settings_dirty = false;
    stable_frame(&mut app, &ctx);
    assert!(app.tikz.checker.is_some());

    let preview_center = Pos2::new(MIN_WINDOW_SIZE[0] * 0.75, MIN_WINDOW_SIZE[1] * 0.45);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            events: vec![
                egui::Event::PointerMoved(preview_center),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::CTRL,
                },
            ],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    assert!((app.persisted.tikz_zoom - 1.1).abs() < 1e-4);
    assert!(!app.preferences.settings_dirty);
    app.finish_zoom_saves();
    assert!((Settings::load_from_path(&settings_path).tikz_zoom - 1.1).abs() < 1e-4);

    // At 400% zoom, the transparency grid stays a single repeating textured quad.
    app.persisted.tikz_zoom = 4.0;
    let zoomed = stable_frame(&mut app, &ctx);
    let checker_id = app.tikz.checker.as_ref().unwrap().1.id();
    let checker_meshes = zoomed
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Mesh(mesh) if mesh.texture_id == checker_id
            )
        })
        .count();
    assert_eq!(checker_meshes, 1);
}

#[test]
fn preview_drag_pans_shows_grab_cursors_and_double_click_recenters() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = new_app();
    app.office.bridge_ready = true;
    app.activate_tikz_tab();
    let original = metadata();
    let png = png_with_metadata(&original);
    app.handle_window_request(
        eqntide_bridge::DesktopWindowRequest {
            tab: Some("tikz".into()),
            tikz_code: Some(original.code.clone()),
            tikz_template: Some(original.template.clone()),
            tikz_engine: Some(original.engine.as_str().into()),
            tikz_dpi: Some(original.dpi),
            tikz_background: Some(original.background.as_str().into()),
            tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
            ..Default::default()
        },
        &ctx,
    );
    finish_tikz_worker(&mut app, &ctx);
    stable_frame(&mut app, &ctx);

    let start = Pos2::new(MIN_WINDOW_SIZE[0] * 0.75, MIN_WINDOW_SIZE[1] * 0.45);
    let mut hover = ctx.run_ui(
        egui::RawInput {
            time: Some(0.5),
            screen_rect: Some(viewport()),
            events: vec![egui::Event::PointerMoved(start)],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    hover.textures_delta.clear();
    assert_eq!(hover.platform_output.cursor_icon, egui::CursorIcon::Grab);

    let mut press = ctx.run_ui(
        egui::RawInput {
            time: Some(0.6),
            screen_rect: Some(viewport()),
            events: vec![egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    press.textures_delta.clear();

    let dragged_to = start + Vec2::new(45.0, -30.0);
    let mut drag = ctx.run_ui(
        egui::RawInput {
            time: Some(0.7),
            screen_rect: Some(viewport()),
            events: vec![egui::Event::PointerMoved(dragged_to)],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    drag.textures_delta.clear();
    assert_eq!(drag.platform_output.cursor_icon, egui::CursorIcon::Grabbing);
    assert!((app.tikz.preview_pan.x - 45.0).abs() < 0.5);
    assert!((app.tikz.preview_pan.y + 30.0).abs() < 0.5);

    let mut release = ctx.run_ui(
        egui::RawInput {
            time: Some(0.8),
            screen_rect: Some(viewport()),
            events: vec![egui::Event::PointerButton {
                pos: dragged_to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    release.textures_delta.clear();

    // Double-clicking the preview snaps the diagram back to center.
    for (time, pressed) in [(1.5, true), (1.55, false), (1.6, true), (1.65, false)] {
        let mut click = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(viewport()),
                events: vec![egui::Event::PointerButton {
                    pos: dragged_to,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        click.textures_delta.clear();
    }
    assert_eq!(app.tikz.preview_pan, Vec2::ZERO);
}

#[test]
fn long_code_preserves_card_padding_and_bounds_at_minimum_window() {
    let ctx = egui::Context::default();
    register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let mut app = new_app();
    app.office.bridge_ready = true;
    app.activate_tikz_tab();
    app.tikz.source.code = (0..40)
        .map(|index| format!("  % line {index}: \\draw (0,0) -- (2,1);"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut output = egui::FullOutput::default();
    for step in 1..=4 {
        output = ctx.run_ui(
            egui::RawInput {
                time: Some(step as f64 * 0.25),
                screen_rect: Some(viewport()),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
    }

    let card_rects: Vec<(Rect, Rect)> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == tokens.card_bg => {
                Some((clipped.clip_rect, shape.rect))
            }
            _ => None,
        })
        .collect();
    assert_eq!(card_rects.len(), 2, "expected left and right pane cards");
    for (clip, rect) in &card_rects {
        assert!(
            clip.expand(0.5).contains_rect(*rect),
            "pane card overflowed its clip rect: rect={rect:?}, clip={clip:?}"
        );
    }
    assert!(
        (card_rects[0].1.height() - card_rects[1].1.height()).abs() <= 1.0,
        "left and right cards must share height: {:?}",
        card_rects
    );
    let well_bg = app.active_canvas_palette(true).bg;
    let well_rects: Vec<(Rect, Rect, egui::CornerRadius)> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == well_bg && shape.rect.width() > 50.0 => {
                Some((clipped.clip_rect, shape.rect, shape.corner_radius))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        well_rects.len(),
        2,
        "expected left and right recessed wells"
    );
    let scrollbar_handles: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.width() - crate::theme::EDITOR_SCROLLBAR_WIDTH).abs() < 0.5
                    && shape.rect.height() > 20.0 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect();
    assert!(
        scrollbar_handles
            .iter()
            .any(|handle| well_rects[0].1.contains_rect(*handle)),
        "vertical scrollbar must stay inside left code well: well={:?}, handles={:?}",
        well_rects[0].1,
        scrollbar_handles
    );
    assert!((well_rects[0].1.top() - well_rects[1].1.top()).abs() <= 1.0);
    assert!((well_rects[0].1.bottom() - well_rects[1].1.bottom()).abs() <= 1.0);
    for (index, (clip, rect, corner_radius)) in well_rects.iter().enumerate() {
        assert_eq!(
            *corner_radius,
            egui::CornerRadius::ZERO,
            "well {index} should have square corners"
        );
        assert!(
            clip.expand(0.5).contains_rect(*rect),
            "well {index} overflowed clip: rect={rect:?}, clip={clip:?}"
        );
        let card = card_rects[index].1;
        assert!(
            (rect.left() - card.left() - crate::theme::SPACE_LG).abs() <= 1.0,
            "well {index} lost left padding: card={card:?}, well={rect:?}"
        );
        assert!(
            (card.right() - rect.right() - crate::theme::SPACE_LG).abs() <= 1.0,
            "well {index} lost right padding: card={card:?}, well={rect:?}"
        );
        assert!(
            (card.bottom() - rect.bottom() - crate::theme::SPACE_LG).abs() <= 1.0,
            "well {index} lost bottom padding: card={card:?}, well={rect:?}"
        );
    }
}

#[test]
fn error_view_replaces_preview_and_keeps_status_bar_clean() {
    let ctx = egui::Context::default();
    register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    let mut app = new_app();
    app.office.bridge_ready = true;
    app.activate_tikz_tab();
    let original = metadata();
    let png = png_with_metadata(&original);
    app.handle_window_request(
        eqntide_bridge::DesktopWindowRequest {
            tab: Some("tikz".into()),
            tikz_code: Some(original.code.clone()),
            tikz_template: Some(original.template.clone()),
            tikz_engine: Some(original.engine.as_str().into()),
            tikz_dpi: Some(original.dpi),
            tikz_background: Some(original.background.as_str().into()),
            tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
            ..Default::default()
        },
        &ctx,
    );
    finish_tikz_worker(&mut app, &ctx);
    app.tikz.notice = Some(StatusMessage::format(
        TextKey::TikzCompileError,
        &[("error", "Undefined control sequence \\drawx")],
    ));
    app.tikz.error_log = Some("! Undefined control sequence.\nl.2 \\drawx(0,0)".into());
    let output = stable_frame(&mut app, &ctx);

    let preview_id = app.tikz.preview.as_ref().unwrap().texture.id();
    assert!(!output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Mesh(mesh) if mesh.texture_id == preview_id
    )));
    assert!(!output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(shape) if shape.galley.text() == i18n::text(Language::En, TextKey::TikzEmptyPreview)
    )));
    assert!(output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(shape) if shape.galley.text().contains("Undefined control sequence")
    )));
    let status_bar = Rect::from_min_max(
        Pos2::new(0.0, MIN_WINDOW_SIZE[1] - 40.0),
        Pos2::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]),
    );
    assert!(!output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(shape) if status_bar.contains_rect(shape.visual_bounding_rect())
    )));
}

#[test]
fn error_log_excerpt_strips_tex_package_noise_and_duplicates() {
    let redundant_raw = concat!(
        "This is pdfTeX, Version 3.141592653\n",
        "(/usr/share/texlive/texmf-dist/tex/latex/pgf/tikz.sty\n",
        "Package: tikz 2023/01/15\n",
        "! Package tikz Error: Giving up on this path. Did you forget a semicolon?.\n",
        "\n",
        "See the tikz package documentation for explanation.\n",
        "Type  H <return>  for immediate help.\n",
        " ...\n",
        "\n",
        "l.11 \\end{tikzpicture}\n",
        "\n",
        "This error message was generated by an \\errmessage\n",
        "command, so I can't give any explicit help.\n",
        "Pretend that you're Hercule Poirot: Examine all clues,\n",
        "\n",
        "Here is how much of TeX's memory you used:\n",
        " 12345 strings out of 476000\n",
    );
    let redundant_summary =
        "Package tikz Error: Giving up on this path. Did you forget a semicolon?. (l.11 \\end{tikzpicture})";
    assert_eq!(
        super::compile::extract_error_excerpt(redundant_raw, redundant_summary),
        ""
    );

    let extra_context_raw = concat!(
        "This is pdfTeX\n",
        "! Undefined control sequence.\n",
        "l.7 \\drawx\n",
        "          (0,0) -- (2,1);\n",
        "The control sequence at the end of the top line\n",
    );
    let excerpt = super::compile::extract_error_excerpt(
        extra_context_raw,
        "Undefined control sequence. (l.7 \\drawx)",
    );
    assert!(excerpt.contains("l.7 \\drawx"));
    assert!(excerpt.contains("(0,0) -- (2,1);"));
    assert!(!excerpt.contains("This is pdfTeX"));
    assert!(!excerpt.contains("The control sequence at the end"));
}

#[test]
fn tikz_workspace_renders_with_software_in_both_themes() {
    let capture_dir = std::env::var_os("EQNTIDE_TIKZ_CAPTURE").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).unwrap();
    }
    let sample_code = concat!(
        "\\begin{tikzpicture}[>=stealth, thick]\n",
        "  % Coordinate axes and parabola area\n",
        "  \\draw[->] (-0.5,0) -- (4.2,0) node[right] {$x$};\n",
        "  \\draw[->] (0,-0.5) -- (0,3.0) node[above] {$y$};\n",
        "  \\draw[blue, domain=0.2:3.6, smooth] plot (\\x, {0.22*(\\x-1.8)^2 + 0.7});\n",
        "  \\fill[orange!30, opacity=0.6] (0.8,0) -- plot[domain=0.8:3.0] (\\x, {0.22*(\\x-1.8)^2 + 0.7}) -- (3.0,0) -- cycle;\n",
        "  \\node at (2.8,2.2) {$y = f(x)$};\n",
        "  % Extra comment lines to exercise vertical scrolling at minimum window size\n",
        "  % Line 01\n  % Line 02\n  % Line 03\n  % Line 04\n  % Line 05\n",
        "  % Line 06\n  % Line 07\n  % Line 08\n  % Line 09\n  % Line 10\n",
        "  % Line 11\n  % Line 12\n  % Line 13\n  % Line 14\n  % Line 15\n",
        "  % Line 16\n  % Line 17\n  % Line 18\n  % Line 19\n  % Line 20\n",
        "\\end{tikzpicture}",
    );
    let compiled_png = if capture_dir.is_some()
        && tikz::detect_available_tex_engines().contains(&TikzEngine::Pdflatex)
    {
        tikz::compile_tikz_png(
            &tikz::TikzCompileRequest {
                code: sample_code.into(),
                template: Some(tikz::DEFAULT_TIKZ_TEMPLATE.into()),
                engine: TikzEngine::Pdflatex,
                dpi: 150,
                background: TikzBackground::Transparent,
                ..Default::default()
            },
            None,
        )
        .ok()
        .map(|output| output.png)
    } else {
        None
    };

    for (dark, theme_name) in [(false, "light"), (true, "dark")] {
        for (language, lang_name) in [(Language::En, "en"), (Language::Vi, "vi")] {
            let ctx = egui::Context::default();
            register_fonts(&ctx);
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            let width = MIN_WINDOW_SIZE[0] as usize;
            let height = MIN_WINDOW_SIZE[1] as usize;
            let mut app = new_app();
            app.persisted.language = language;
            app.office.bridge_ready = true;
            app.activate_tikz_tab();
            app.tikz.source.code = sample_code.into();
            app.tikz.mark_clean();
            let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
            let mut pixels = vec![[0_u8; 4]; width * height];
            let mut time = 0.0_f64;

            let cwl_sample_dir = tempfile::tempdir().unwrap();
            fs::write(
                cwl_sample_dir.path().join("tkz-tab.cwl"),
                r"\tkzTabInit{}{}",
            )
            .unwrap();
            fs::write(
                cwl_sample_dir.path().join("circuitikz.cwl"),
                r"\ctikzset{bipoles/length=1cm}",
            )
            .unwrap();
            app.tikz
                .vocab
                .set_cwl_dir(cwl_sample_dir.path().to_path_buf());
            let phases: &[&str] = if capture_dir.is_some() {
                &[
                    "idle", "preview", "zoomed", "error", "template", "cwl", "office",
                ]
            } else {
                &["idle", "template", "cwl"]
            };
            for phase in phases {
                app.tikz.template_draft = None;
                app.tikz.cwl_manager_open = false;
                app.tikz.error_log = None;
                app.tikz.notice = None;
                app.persisted.tikz_zoom = 1.0;
                match *phase {
                    "idle" => {
                        app.tikz.preview = None;
                    }
                    "preview" | "zoomed" | "office" => {
                        let png = compiled_png
                            .clone()
                            .unwrap_or_else(|| png_with_metadata(&app.tikz.source));
                        app.tikz.mark_clean();
                        let request = eqntide_bridge::DesktopWindowRequest {
                            tab: Some("tikz".into()),
                            tikz_code: Some(app.tikz.source.code.clone()),
                            tikz_template: Some(tikz::DEFAULT_TIKZ_TEMPLATE.into()),
                            tikz_engine: Some(TikzEngine::Pdflatex.as_str().into()),
                            tikz_dpi: Some(150),
                            tikz_background: Some("transparent".into()),
                            tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
                            ..Default::default()
                        };
                        app.handle_window_request(request, &ctx);
                        finish_tikz_worker(&mut app, &ctx);
                        if *phase == "office" {
                            app.office.is_tikz = true;
                            app.office.session = Some("capture".into());
                            app.tikz.width_pt = Some(156.0);
                            app.tikz.mark_clean();
                        }
                        if *phase == "zoomed" {
                            app.persisted.tikz_zoom = 1.8;
                            app.tikz.preview_pan = Vec2::new(-35.0, 20.0);
                        }
                    }
                    "error" => {
                        app.tikz.notice = Some(StatusMessage::format(
                            TextKey::TikzCompileError,
                            &[("error", "Undefined control sequence \\drawx")],
                        ));
                        app.tikz.error_log = Some(
                            "! Undefined control sequence.\nl.7 \\drawx (0,0) -- (2,1);\n? \n! Emergency stop.\nNo pages of output."
                                .into(),
                        );
                    }
                    "template" => {
                        app.open_tikz_template_editor(&ctx);
                    }
                    "cwl" => {
                        app.open_tikz_cwl_manager(&ctx);
                    }
                    _ => {}
                }
                for _ in 0..4 {
                    time += 0.5;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            time: Some(time),
                            screen_rect: Some(viewport()),
                            ..Default::default()
                        },
                        |ui| app.draw_ui(ui),
                    );
                    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
                    let mut buffer = BufferMutRef::new(&mut pixels, width, height);
                    renderer.render(
                        &mut buffer,
                        &primitives,
                        &output.textures_delta,
                        output.pixels_per_point,
                    );
                    output.textures_delta.clear();
                }
                assert!(pixels.iter().any(|pixel| pixel[0] != pixels[0][0]));
                if let Some(dir) = &capture_dir {
                    image::save_buffer(
                        dir.join(format!("tikz-{theme_name}-{lang_name}-{phase}.png")),
                        bytemuck::cast_slice(&pixels),
                        width as u32,
                        height as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                }
            }
        }
    }
}

pub(super) fn new_app() -> App {
    let (tx, rx) = mpsc::channel();
    App::from_parts(None, EventSender::new(tx), rx, vec![])
}

pub(super) fn finish_tikz_worker(app: &mut App, ctx: &egui::Context) {
    let Event::TikzCompiled(result) = app.rx.recv_timeout(Duration::from_secs(35)).unwrap() else {
        panic!("expected TikZ worker completion");
    };
    app.handle_tikz_compile(ctx, *result);
}

fn metadata() -> TikzSourceMetadata {
    TikzSourceMetadata {
        v: tikz::TIKZ_METADATA_VERSION,
        code: format!("{TEST_CODE}\n% Hình chữ nhật"),
        template: format!("% Mẫu\n{}", tikz::DEFAULT_TIKZ_TEMPLATE),
        engine: TikzEngine::Xelatex,
        dpi: 150,
        background: TikzBackground::White,
    }
}

fn png_with_metadata(source: &TikzSourceMetadata) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::RgbaImage::new(8, 4)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    tikz::embed_tikz_metadata_in_png(&bytes.into_inner(), source).unwrap()
}

pub(super) fn viewport() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))
}

pub(super) fn stable_frame(app: &mut App, ctx: &egui::Context) -> egui::FullOutput {
    let mut output = egui::FullOutput::default();
    for _ in 0..2 {
        output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
    }
    output
}

fn assert_label_fits(output: &egui::FullOutput, region: Rect, label: &str) -> Rect {
    let bounds = output.shapes.iter().find_map(|clipped| {
        if let egui::Shape::Text(shape) = &clipped.shape {
            let bounds = shape.visual_bounding_rect();
            if shape.galley.text() == label && region.contains_rect(bounds) {
                assert!(
                    clipped.clip_rect.expand(1.0).contains_rect(bounds),
                    "clipped {label}: {bounds:?}"
                );
                return Some(bounds);
            }
        }
        None
    });
    bounds.unwrap_or_else(|| panic!("missing {label:?} in {region:?}"))
}

pub(super) fn zone_key_event(
    key: egui::Key,
    pressed: bool,
    modifiers: egui::Modifiers,
) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

pub(super) fn run_tikz_frame(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn tap_tikz_alt(app: &mut App, ctx: &egui::Context, key: egui::Key) -> egui::FullOutput {
    run_tikz_frame(
        app,
        ctx,
        vec![
            egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            zone_key_event(key, true, egui::Modifiers::ALT),
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            zone_key_event(key, false, egui::Modifiers::NONE),
        ],
    )
}

pub(super) fn press_tikz_key(
    app: &mut App,
    ctx: &egui::Context,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> egui::FullOutput {
    run_tikz_frame(app, ctx, vec![zone_key_event(key, true, modifiers)])
}

pub(super) fn setup_tikz_zone_ctx(dark_mode: bool) -> egui::Context {
    let ctx = egui::Context::default();
    register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

#[test]
fn tikz_five_zones_alt_overlay_ctrl_tab_and_default_code_entry() {
    use crate::app::zone_nav::ZoneKind;

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    let _ = stable_frame(&mut app, &ctx);

    let zones: Vec<(usize, ZoneKind)> = app
        .navigation
        .zone_nav
        .snapshot
        .zones
        .iter()
        .map(|entry| (entry.number, entry.kind))
        .collect();
    assert_eq!(
        zones,
        vec![
            (1, ZoneKind::TikzHeader),
            (2, ZoneKind::TikzCode),
            (3, ZoneKind::TikzPreview),
            (4, ZoneKind::Footer),
            (5, ZoneKind::StatusBar),
        ]
    );
    let header_zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzHeader)
        .expect("tikz header zone");
    let code_zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzCode)
        .expect("tikz code zone");
    assert_eq!(header_zone.control_ids.len(), 2);
    assert_eq!(code_zone.control_ids.len(), 1);
    let cwl_id = header_zone.control_ids[0];
    let template_id = header_zone.control_ids[1];
    let code_id = code_zone.control_ids[0];
    assert!(
        ctx.read_response(cwl_id).unwrap().rect.right()
            < ctx.read_response(template_id).unwrap().rect.left()
    );
    assert!(header_zone.rect.bottom() < code_zone.rect.top());
    assert_eq!(code_zone.preferred_focus_id(), Some(code_id));
    ctx.memory_mut(|mem| mem.request_focus(code_id));
    let _ = stable_frame(&mut app, &ctx);

    // Alt tap opens the 5-zone overlay with badge 2 (TikzCode) highlighted in red.
    let overlay = tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);
    for badge in ["1", "2", "3", "4", "5"] {
        assert!(overlay.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(shape) if shape.galley.text() == badge)
        }));
    }
    let badge_region = Rect::from_min_size(
        app.navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::TikzCode)
            .unwrap()
            .rect
            .min,
        Vec2::splat(32.0),
    );
    let two_pos = assert_label_fits(&overlay, badge_region, "2").center();
    let red = egui::Color32::from_rgb(214, 48, 49);
    assert!(overlay.shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.fill == red && shape.rect.contains(two_pos))
    }));

    // Press 3 -> jumps to TikzPreview (tikz-zoom) and closes overlay.
    press_tikz_key(&mut app, &ctx, egui::Key::Num3, egui::Modifiers::NONE);
    assert!(!app.navigation.zone_nav.overlay_open);
    let current_zone = |app: &App, ctx: &egui::Context| {
        app.navigation
            .zone_nav
            .snapshot
            .zone_for_focus(ctx.memory(|mem| mem.focused()))
    };
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::TikzPreview));

    // Ctrl+Tab cycles Preview -> Footer -> StatusBar -> wraps to TikzHeader -> TikzCode.
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::Footer));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::StatusBar));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::TikzHeader));
    let code_frame = press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(code_id));
    let tokens = ThemeTokens::for_mode(false);
    assert!(code_frame.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Rect(shape) if shape.stroke.color == tokens.accent && shape.stroke.width >= 2.0
        )
    }));

    // Ctrl+Shift+Tab moves backward from TikzCode -> TikzHeader -> StatusBar -> Footer.
    press_tikz_key(
        &mut app,
        &ctx,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::TikzHeader));
    press_tikz_key(
        &mut app,
        &ctx,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::StatusBar));
    press_tikz_key(
        &mut app,
        &ctx,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::Footer));
}

#[test]
fn tikz_zone_scoped_tab_indents_code_and_cycles_other_controls_in_order() {
    use crate::app::zone_nav::ZoneKind;

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code.clear();
    let _ = stable_frame(&mut app, &ctx);

    // Empty code leaves Engine, DPI, and Column scale enabled.
    let empty_footer = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .expect("tikz footer");
    assert_eq!(empty_footer.control_ids.len(), 3);

    // Non-empty code in standalone mode: Footer has 5 controls left-to-right.
    app.tikz.source.code = TEST_CODE.into();
    let _ = stable_frame(&mut app, &ctx);

    // Zone 1 (TikzHeader): Tab/Shift+Tab cycles strictly between [Add CWL, Template].
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num1, egui::Modifiers::NONE);
    let header_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzHeader)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(header_ids.len(), 2);
    let cwl_id = header_ids[0];
    let template_id = header_ids[1];
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(cwl_id));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(template_id));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(cwl_id));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(template_id));

    // Zone 2 (TikzCode): Tab and Shift+Tab indent/outdent code and keep focus inside the editor.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::NONE);
    let code_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzCode)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(code_ids.len(), 1);
    let editor_id = code_ids[0];
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_id));
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            zone_key_event(egui::Key::Tab, true, egui::Modifiers::NONE),
            egui::Event::Text("\t".into()),
        ],
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_id));
    assert_eq!(app.tikz.source.code, format!("  {TEST_CODE}"));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_id));
    assert_eq!(app.tikz.source.code, TEST_CODE);

    // Zone 3 (TikzPreview): [tikz-zoom, Preview] cycle with Tab and zoom adjusts with ArrowUp.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num3, egui::Modifiers::NONE);
    let preview_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzPreview)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(preview_ids.len(), 2);
    let zoom_id = preview_ids[0];
    let preview_btn_id = preview_ids[1];
    assert!(
        ctx.read_response(zoom_id).unwrap().rect.right()
            < ctx.read_response(preview_btn_id).unwrap().rect.left()
    );
    let zoom_before = app.persisted.tikz_zoom;
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));
    assert!(app.persisted.tikz_zoom > zoom_before);
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(preview_btn_id));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));

    // Zone 4 (TikzFooter standalone): [tikz-engine, tikz-dpi, Column scale, Save, Save menu] strictly left-to-right.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num4, egui::Modifiers::NONE);
    let footer_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(footer_ids.len(), 5);
    let left_positions: Vec<f32> = footer_ids
        .iter()
        .map(|id| {
            ctx.read_response(*id)
                .expect("footer widget rect")
                .rect
                .left()
        })
        .collect();
    assert!(
        left_positions.windows(2).all(|pair| pair[0] < pair[1]),
        "expected left-to-right TikZ footer order, got {left_positions:?}"
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(footer_ids[0]));
    for &expected in footer_ids.iter().skip(1) {
        press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(expected));
    }
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(footer_ids[0]));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert_eq!(
        ctx.memory(|mem| mem.focused()),
        Some(*footer_ids.last().unwrap())
    );

    // Office TikZ mode: [tikz-engine, tikz-dpi, Column scale, tikz-width, Save & return].
    app.office.is_tikz = true;
    app.office.session = Some("tikz-session".into());
    let _ = stable_frame(&mut app, &ctx);
    let office_footer_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(office_footer_ids.len(), 5);
    let office_lefts: Vec<f32> = office_footer_ids
        .iter()
        .map(|id| {
            ctx.read_response(*id)
                .expect("office footer rect")
                .rect
                .left()
        })
        .collect();
    assert!(
        office_lefts.windows(2).all(|pair| pair[0] < pair[1]),
        "expected left-to-right Office TikZ footer order, got {office_lefts:?}"
    );
}

#[test]
fn tikz_editing_keys_undo_and_redo_text_and_selection_in_one_step() {
    use egui::text::{CCursor, CCursorRange};

    let ctrl = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
    let none = egui::Modifiers::NONE;
    let shift = egui::Modifiers::SHIFT;
    let block_cursor = CCursorRange::two(CCursor::new(8), CCursor::new(1));
    for (key, modifiers, before, before_cursor, after) in [
        (
            egui::Key::Tab,
            none,
            "đầu\n  x\ny",
            block_cursor,
            "  đầu\n    x\ny",
        ),
        (
            egui::Key::Tab,
            shift,
            "\tđầu\n x\ny",
            block_cursor,
            "đầu\nx\ny",
        ),
        (
            egui::Key::T,
            ctrl,
            "đầu\n  x\ny",
            block_cursor,
            "%đầu\n  %x\ny",
        ),
        (
            egui::Key::U,
            ctrl,
            " % x %note",
            CCursorRange::one(CCursor::new(5)),
            "  x %note",
        ),
        (
            egui::Key::Enter,
            none,
            r"\begin{scope}",
            CCursorRange::one(CCursor::new(13)),
            "\\begin{scope}\n  ",
        ),
        (
            egui::Key::Enter,
            none,
            "\\begin{scope}\n  \\end{scope}",
            CCursorRange::one(CCursor::new(27)),
            "\\begin{scope}\n\\end{scope}\n",
        ),
    ] {
        let ctx = setup_tikz_zone_ctx(false);
        let mut app = new_app();
        app.activate_tikz_tab();
        app.tikz.source.code = before.into();
        stable_frame(&mut app, &ctx);
        let id = app.tikz_code_input_id().unwrap();
        ctx.memory_mut(|mem| mem.request_focus(id));
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(before_cursor));
        state.store(&ctx, id);
        let cursor = || {
            egui::TextEdit::load_state(&ctx, id)
                .unwrap()
                .cursor
                .char_range()
                .unwrap()
        };

        press_tikz_key(&mut app, &ctx, key, modifiers);
        assert_eq!(app.tikz.source.code, after);
        assert!(app.tikz.job.is_none());
        let after_cursor = cursor();

        press_tikz_key(&mut app, &ctx, egui::Key::Z, ctrl);
        assert_eq!(app.tikz.source.code, before);
        assert_eq!(cursor(), before_cursor);
        press_tikz_key(&mut app, &ctx, egui::Key::Z, ctrl | shift);
        assert_eq!(app.tikz.source.code, after);
        assert_eq!(cursor(), after_cursor);
    }
}

#[test]
fn tikz_code_indents_nested_environments_when_typing_and_enter_share_a_frame() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code.clear();
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));
    let enter = zone_key_event(egui::Key::Enter, true, egui::Modifiers::NONE);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::Text(r"\begin{tikzpicture}".into()),
            enter.clone(),
            egui::Event::Text(r"\begin{scope}".into()),
            enter.clone(),
            egui::Event::Text(r"\end{scope}".into()),
            enter,
            egui::Event::Text(r"\end{tikzpicture}".into()),
        ],
    );
    assert_eq!(
        app.tikz.source.code,
        "\\begin{tikzpicture}\n  \\begin{scope}\n  \\end{scope}\n\\end{tikzpicture}"
    );
    assert!(ctx.memory(|mem| mem.has_focus(id)));
}

#[test]
fn tikz_alt_template_shortcut_toggles_inline_template_and_supports_editor_keys() {
    let directory = tempfile::tempdir().unwrap();
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.tikz.template_config_dir = Some(directory.path().to_path_buf());
    app.activate_tikz_tab();
    app.tikz.source.code = "% code".into();
    stable_frame(&mut app, &ctx);
    let code_id = app.tikz.code_editor_id.unwrap();
    let template_id = app.tikz.template_editor_id.unwrap();
    ctx.memory_mut(|mem| mem.request_focus(code_id));

    // Alt+T switches into inline template mode without opening the Alt zone overlay.
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            zone_key_event(egui::Key::AltLeft, true, egui::Modifiers::ALT),
            zone_key_event(egui::Key::T, true, egui::Modifiers::ALT),
            egui::Event::Text("t".into()),
        ],
    );
    assert!(app.tikz.template_draft.is_some());
    assert!(!app.navigation.zone_nav.overlay_open);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![zone_key_event(
            egui::Key::AltLeft,
            false,
            egui::Modifiers::NONE,
        )],
    );
    assert!(!app.navigation.zone_nav.overlay_open);
    assert!(ctx.memory(|mem| mem.has_focus(template_id)));
    assert_eq!(
        app.tikz.template_draft.as_deref(),
        Some(app.tikz.source.template.as_str())
    );

    // Inline template editor supports Tab indent and Ctrl+T/Ctrl+U comments without touching TikZ code.
    let ctrl = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
    press_tikz_key(&mut app, &ctx, egui::Key::T, ctrl);
    assert!(app.tikz.template_draft.as_deref().unwrap().starts_with('%'));
    assert_eq!(app.tikz.source.code, "% code");
    press_tikz_key(&mut app, &ctx, egui::Key::U, ctrl);
    assert_eq!(
        app.tikz.template_draft.as_deref(),
        Some(app.tikz.source.template.as_str())
    );

    // Pressing Alt+T again returns to TikZ code and restores focus to the code input.
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            zone_key_event(egui::Key::T, true, egui::Modifiers::ALT),
            egui::Event::Text("t".into()),
        ],
    );
    assert!(app.tikz.template_draft.is_none());
    assert!(ctx.memory(|mem| mem.has_focus(code_id)));

    press_tikz_key(&mut app, &ctx, egui::Key::U, egui::Modifiers::CTRL);
    assert_eq!(app.tikz.source.code, " code");
    app.tikz.source.code = "% code".into();
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::T, egui::Modifiers::ALT);
    press_tikz_key(&mut app, &ctx, egui::Key::U, egui::Modifiers::CTRL);
    assert!(app.navigation.zone_nav.overlay_open);
    assert!(app.tikz.template_draft.is_none());
    assert_eq!(app.tikz.source.code, "% code");

    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    let mut job = CompileJob::pending_preview();
    job.purpose = CompilePurpose::Office;
    app.tikz.job = Some(job);
    press_tikz_key(&mut app, &ctx, egui::Key::T, egui::Modifiers::ALT);
    press_tikz_key(&mut app, &ctx, egui::Key::U, egui::Modifiers::CTRL);
    assert!(app.tikz.template_draft.is_none());
    assert_eq!(app.tikz.source.code, "% code");
}

#[test]
fn tikz_template_warning_save_menu_and_dropdown_popup_take_precedence_over_zone_nav() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    let _ = stable_frame(&mut app, &ctx);

    // 1. Missing-placeholder warning dialog blocks Alt overlay and Ctrl+Tab while Esc dismisses it.
    app.open_tikz_template_editor(&ctx);
    app.tikz.template_draft = Some("\\documentclass[tikz]{standalone}".into());
    app.tikz.template_missing_placeholder_warning = true;
    let _ = stable_frame(&mut app, &ctx);
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    let modal_focus_before = ctx.memory(|mem| mem.focused());
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!app.tikz.template_missing_placeholder_warning);
    assert!(app.tikz.template_draft.is_some());
    app.close_tikz_template_editor(&ctx);
    let _ = stable_frame(&mut app, &ctx);

    // 2. Save menu blocks Alt overlay and Ctrl+Tab; Esc closes save menu.
    app.tikz.save_menu_open = true;
    let _ = stable_frame(&mut app, &ctx);
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    let focus_before_menu = ctx.memory(|mem| mem.focused());
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), focus_before_menu);
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!app.tikz.save_menu_open);

    // 3. Open dropdown popup (tikz-engine) blocks Alt overlay and Ctrl+Tab until dismissed.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num4, egui::Modifiers::NONE);
    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&ctx));
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    let focus_in_popup = ctx.memory(|mem| mem.focused());
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), focus_in_popup);
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[test]
fn tikz_zoom_and_width_support_two_mode_keyboard_and_preserve_click_reset() {
    use crate::app::zone_nav::ZoneKind;

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.office.bridge_ready = true;
    app.office.is_tikz = true;
    app.office.session = Some("tikz-numeric".into());
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    app.persisted.tikz_zoom = 1.2;
    app.tikz.width_pt = Some(72.0 / 2.54 * 10.0);
    let _ = stable_frame(&mut app, &ctx);

    // 1. TikZ Zoom: Mode A arrows -> Enter enters Mode B (does NOT reset to 100%) -> Enter/Esc.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num3, egui::Modifiers::NONE);
    let zoom_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzPreview)
        .unwrap()
        .control_ids[0];
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));

    press_tikz_key(&mut app, &ctx, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert!((app.persisted.tikz_zoom - 1.3).abs() < 1e-4);
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowRight, egui::Modifiers::NONE);
    assert!((app.persisted.tikz_zoom - 1.4).abs() < 1e-4);
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowLeft, egui::Modifiers::NONE);
    assert!((app.persisted.tikz_zoom - 1.3).abs() < 1e-4);

    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    assert!((app.persisted.tikz_zoom - 1.3).abs() < 1e-4);
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("220".into())]);
    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!((app.persisted.tikz_zoom - 2.2).abs() < 1e-4);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));

    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("350".into())]);
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!((app.persisted.tikz_zoom - 2.2).abs() < 1e-4);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));

    // Mouse click on TikZ Zoom still resets zoom to 100% and pan to zero.
    let zoom_center = ctx.read_response(zoom_id).unwrap().rect.center();
    app.tikz.preview_pan = Vec2::new(12.0, -8.0);
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(zoom_center),
            egui::Event::PointerButton {
                pos: zoom_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: zoom_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.persisted.tikz_zoom, 1.0);
    assert_eq!(app.tikz.preview_pan, Vec2::ZERO);

    // 2. Office TikZ Image width (Footer control_ids[3]): Mode A arrows + Enter/Esc.
    let width_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids[3];
    app.mark_keyboard_focus_visible(&ctx);
    ctx.memory_mut(|mem| mem.request_focus(width_id));
    let _ = run_tikz_frame(&mut app, &ctx, vec![]);
    let points_per_cm = 72.0 / 2.54;
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert!((app.tikz.width_pt.unwrap() - 10.1 * points_per_cm).abs() < 0.05);
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert!((app.tikz.width_pt.unwrap() - 10.0 * points_per_cm).abs() < 0.05);

    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("15".into())]);
    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    assert!((app.tikz.width_pt.unwrap() - 15.0 * points_per_cm).abs() < 0.05);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(width_id));

    press_tikz_key(&mut app, &ctx, egui::Key::Enter, egui::Modifiers::NONE);
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("25".into())]);
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!((app.tikz.width_pt.unwrap() - 15.0 * points_per_cm).abs() < 0.05);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(width_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
}

#[test]
fn preview_ctrl_wheel_syncs_header_in_one_pass_preserves_anchor_bounds_resize_and_reset() {
    let directory = tempfile::tempdir().unwrap();
    let settings_path = directory.path().join("settings.json");
    fs::write(&settings_path, "{}").unwrap();

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app().with_settings_path(settings_path.clone(), None);
    app.activate_tikz_tab();
    let original = metadata();
    let png = png_with_metadata(&original);
    app.handle_window_request(
        eqntide_bridge::DesktopWindowRequest {
            tab: Some("tikz".into()),
            tikz_code: Some(original.code.clone()),
            tikz_template: Some(original.template.clone()),
            tikz_engine: Some(original.engine.as_str().into()),
            tikz_dpi: Some(original.dpi),
            tikz_background: Some(original.background.as_str().into()),
            tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
            ..Default::default()
        },
        &ctx,
    );
    finish_tikz_worker(&mut app, &ctx);
    let initial = stable_frame(&mut app, &ctx);
    let preview_id = app.tikz.preview.as_ref().unwrap().texture.id();
    let preview_mesh_rect = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == preview_id => {
                    Some(mesh.calc_bounds())
                }
                _ => None,
            })
            .expect("preview mesh")
    };
    let preview_zone_rect = app
        .navigation
        .zone_nav
        .snapshot
        .zone(crate::app::zone_nav::ZoneKind::TikzPreview)
        .unwrap()
        .rect;
    let pointer = preview_zone_rect.center() + Vec2::new(36.0, -24.0);
    let before_rect = preview_mesh_rect(&initial);
    let uv_before = (pointer - before_rect.min) / before_rect.size();

    let wheel_at = |app: &mut App, screen: Rect, pos: Pos2, delta_y: f32| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: Vec2::new(0.0, delta_y),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::CTRL,
                    },
                ],
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
        output
    };

    // Settled Ctrl+Wheel updates header zoom and preview geometry in 1 UI pass.
    let pass_before = ctx.cumulative_pass_nr();
    let zoomed_out = wheel_at(&mut app, viewport(), pointer, 1.0);
    assert_eq!(ctx.cumulative_pass_nr() - pass_before, 1);
    assert!((app.persisted.tikz_zoom - 1.1).abs() < 1e-4);
    assert_label_fits(&zoomed_out, viewport(), "110%");
    let after_rect = preview_mesh_rect(&zoomed_out);
    let uv_after = (pointer - after_rect.min) / after_rect.size();
    assert!((uv_after.x - uv_before.x).abs() < 0.01);
    assert!((uv_after.y - uv_before.y).abs() < 0.01);

    // Clamp at bounds (20%..400%).
    app.persisted.tikz_zoom = 3.9;
    stable_frame(&mut app, &ctx);
    let pass_before = ctx.cumulative_pass_nr();
    let max_out = wheel_at(&mut app, viewport(), pointer, 3.0);
    assert_eq!(ctx.cumulative_pass_nr() - pass_before, 1);
    assert_eq!(app.persisted.tikz_zoom, 4.0);
    assert_label_fits(&max_out, viewport(), "400%");

    app.persisted.tikz_zoom = 0.3;
    stable_frame(&mut app, &ctx);
    let min_out = wheel_at(&mut app, viewport(), pointer, -3.0);
    assert_eq!(app.persisted.tikz_zoom, 0.2);
    assert_label_fits(&min_out, viewport(), "20%");

    // Resize invalidates prior region, synchronizes header cleanly, and settles back to 1 pass.
    let resized = Rect::from_min_size(Pos2::ZERO, Vec2::new(1220.0, 760.0));
    let resized_pointer = Pos2::new(resized.width() * 0.75, resized.height() * 0.45);
    let resize_out = wheel_at(&mut app, resized, resized_pointer, 1.0);
    assert!((app.persisted.tikz_zoom - 0.3).abs() < 1e-4);
    assert_label_fits(&resize_out, resized, "30%");
    let settled_pass = ctx.cumulative_pass_nr();
    let settled_out = wheel_at(&mut app, resized, resized_pointer, 1.0);
    assert_eq!(ctx.cumulative_pass_nr() - settled_pass, 1);
    assert!((app.persisted.tikz_zoom - 0.4).abs() < 1e-4);
    assert_label_fits(&settled_out, resized, "40%");

    // Double-click resets pan while preserving zoom; clicking percentage resets both.
    app.tikz.preview_pan = Vec2::new(22.0, -14.0);
    for pressed in [true, false, true, false] {
        run_tikz_frame(
            &mut app,
            &ctx,
            vec![egui::Event::PointerButton {
                pos: resized_pointer,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }
    assert_eq!(app.tikz.preview_pan, Vec2::ZERO);
    assert!((app.persisted.tikz_zoom - 0.4).abs() < 1e-4);

    app.persisted.tikz_zoom = 1.6;
    app.tikz.preview_pan = Vec2::new(18.0, -12.0);
    let header_out = run_tikz_frame(&mut app, &ctx, vec![]);
    let zoom_btn = assert_label_fits(&header_out, viewport(), "160%").center();
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            egui::Event::PointerMoved(zoom_btn),
            egui::Event::PointerButton {
                pos: zoom_btn,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: zoom_btn,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.persisted.tikz_zoom, 1.0);
    assert_eq!(app.tikz.preview_pan, Vec2::ZERO);
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&settings_path).tikz_zoom, 1.0);
}

#[test]
fn preview_pan_and_zoom_reuse_textures_without_compile_decode_or_upload() {
    use super::compile::WorkerHooks;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let tex_calls = Arc::new(AtomicUsize::new(0));
    let original = metadata();
    let png = png_with_metadata(&original);
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&tex_calls),
        tex_override: Some(Arc::new(|_, _| {
            unreachable!("motion must not trigger TeX compilation")
        })),
        prepare_gate: None,
    });
    app.handle_window_request(
        eqntide_bridge::DesktopWindowRequest {
            tab: Some("tikz".into()),
            tikz_code: Some(original.code.clone()),
            tikz_template: Some(original.template.clone()),
            tikz_engine: Some(original.engine.as_str().into()),
            tikz_dpi: Some(original.dpi),
            tikz_background: Some(original.background.as_str().into()),
            tikz_preview_png_base64: Some(eqntide::base64_encode(&png)),
            ..Default::default()
        },
        &ctx,
    );
    finish_tikz_worker(&mut app, &ctx);
    let settled = stable_frame(&mut app, &ctx);
    let preview_id = app.tikz.preview.as_ref().unwrap().texture.id();
    let checker_id = app.tikz.checker.as_ref().unwrap().1.id();
    let base_rect = settled
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id == preview_id => Some(mesh.calc_bounds()),
            _ => None,
        })
        .expect("settled preview mesh");

    let center = Pos2::new(MIN_WINDOW_SIZE[0] * 0.75, MIN_WINDOW_SIZE[1] * 0.45);
    let assert_no_upload = |app: &mut App, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                focused: true,
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        let uploaded_preview_or_checker = output
            .textures_delta
            .set
            .iter()
            .any(|(id, _)| *id == preview_id || *id == checker_id);
        let freed_preview_or_checker = output
            .textures_delta
            .free
            .iter()
            .any(|id| *id == preview_id || *id == checker_id);
        output.textures_delta.clear();
        assert!(
            !uploaded_preview_or_checker,
            "motion must not upload preview or checker textures"
        );
        assert!(!freed_preview_or_checker);
        assert_eq!(app.tikz.preview.as_ref().unwrap().texture.id(), preview_id);
        assert_eq!(app.tikz.checker.as_ref().unwrap().1.id(), checker_id);
        assert_eq!(tex_calls.load(Ordering::Relaxed), 0);
        assert!(app.tikz.job.is_none());
        output
    };

    // Zoom up to 200% with Ctrl+Wheel at preview center.
    let mut last_output = egui::FullOutput::default();
    for _ in 0..10 {
        last_output = assert_no_upload(
            &mut app,
            vec![
                egui::Event::PointerMoved(center),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::Y,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::CTRL,
                },
            ],
        );
    }
    assert!((app.persisted.tikz_zoom - 2.0).abs() < 1e-4);
    let zoomed_rect = last_output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id == preview_id => Some(mesh.calc_bounds()),
            _ => None,
        })
        .expect("zoomed preview mesh");
    assert!((zoomed_rect.width() - base_rect.width() * 2.0).abs() < 1.5);

    // Drag pan without texture uploads or recompiles.
    assert_no_upload(
        &mut app,
        vec![
            egui::Event::PointerMoved(center),
            egui::Event::PointerButton {
                pos: center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let pan_before = app.tikz.preview_pan;
    let moved_out = assert_no_upload(
        &mut app,
        vec![egui::Event::PointerMoved(center + Vec2::new(40.0, -25.0))],
    );
    assert_no_upload(
        &mut app,
        vec![egui::Event::PointerButton {
            pos: center + Vec2::new(40.0, -25.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    let travel = app.tikz.preview_pan - pan_before;
    assert!((travel.x - 40.0).abs() < 0.5 && (travel.y + 25.0).abs() < 0.5);
    let moved_rect = moved_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id == preview_id => Some(mesh.calc_bounds()),
            _ => None,
        })
        .expect("panned preview mesh");
    assert!((moved_rect.center().x - zoomed_rect.center().x - travel.x).abs() < 1.0);
    assert!((moved_rect.center().y - zoomed_rect.center().y - travel.y).abs() < 1.0);
}

#[test]
fn repeated_preview_and_tab_cycles_bound_live_resources() {
    use super::compile::WorkerHooks;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    let ctx = setup_tikz_zone_ctx(false);
    let width = MIN_WINDOW_SIZE[0] as usize;
    let height = MIN_WINDOW_SIZE[1] as usize;
    let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
    let mut pixels = vec![[0_u8; 4]; width * height];

    let mut app = new_app();
    app.office.bridge_ready = true;
    app.activate_tikz_tab();

    let should_fail = Arc::new(AtomicBool::new(false));
    let fail_flag = Arc::clone(&should_fail);
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::new(AtomicUsize::new(0)),
        tex_override: Some(Arc::new(move |request, cancel| {
            if fail_flag.load(Ordering::Relaxed) {
                return Err(tikz::TikzCompileError {
                    summary: "Cycle error".into(),
                    log: "! Cycle error\nl.1 x".into(),
                    ..Default::default()
                });
            }
            if cancel.load(Ordering::Relaxed) {
                return Err(tikz::TikzCompileError {
                    cancelled: true,
                    ..Default::default()
                });
            }
            let meta = TikzSourceMetadata {
                v: tikz::TIKZ_METADATA_VERSION,
                code: request.code.clone(),
                template: request.template.clone().unwrap_or_default(),
                engine: request.engine,
                dpi: request.dpi,
                background: request.background,
            };
            let png = png_with_metadata(&meta);
            Ok(tikz::TikzCompileOutput {
                png,
                width_px: 8,
                height_px: 4,
                width_pt: 8.0 * 72.0 / request.dpi as f32,
                height_pt: 4.0 * 72.0 / request.dpi as f32,
                metadata: meta,
                log: String::new(),
                elapsed_ms: 1,
            })
        })),
        prepare_gate: None,
    });

    let mut render_frame = |app: &mut App, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        let mut buffer = BufferMutRef::new(&mut pixels, width, height);
        renderer.render(
            &mut buffer,
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
        );
        output.textures_delta.clear();
    };

    let mut baseline_textures = None;
    for cycle in 0..20 {
        app.activate_tikz_tab();
        app.tikz.source.code =
            format!("\\begin{{tikzpicture}}\\draw (0,0) -- ({cycle},1);\\end{{tikzpicture}}");
        should_fail.store(false, Ordering::Relaxed);
        app.start_tikz_preview();
        finish_tikz_worker(&mut app, &ctx);
        render_frame(&mut app, vec![]);

        // Open and dismiss suggestions via tab switch.
        let code_id = app.tikz_code_input_id().unwrap();
        ctx.memory_mut(|mem| mem.request_focus(code_id));
        render_frame(
            &mut app,
            vec![zone_key_event(
                egui::Key::Space,
                true,
                egui::Modifiers::CTRL,
            )],
        );
        app.navigation.tab = AppTab::Editor;
        render_frame(&mut app, vec![]);
        assert!(!app.tikz.completion.open);

        // Return to TikZ, run a failed compile and a cancelled compile.
        app.activate_tikz_tab();
        should_fail.store(true, Ordering::Relaxed);
        app.start_tikz_preview();
        finish_tikz_worker(&mut app, &ctx);
        render_frame(&mut app, vec![]);

        should_fail.store(false, Ordering::Relaxed);
        app.start_tikz_preview();
        app.tikz.cancel_compile();
        finish_tikz_worker(&mut app, &ctx);
        render_frame(&mut app, vec![]);

        let live_textures = ctx.tex_manager().read().allocated().len();
        if let Some(baseline) = baseline_textures {
            assert_eq!(live_textures, baseline, "cycle {cycle} leaked textures");
        } else {
            baseline_textures = Some(live_textures);
        }
        assert!(app.tikz.job.is_none());
        assert!(app.tikz.retiring_jobs.is_empty());
        assert!(app
            .tikz
            .preview
            .as_ref()
            .is_some_and(|preview| preview.png.len() < 4096));
    }
}

#[test]
fn tab_switch_restores_draft_selection_undo_and_preview_while_figure_switch_isolates() {
    use super::compile::{TestGate, WorkerHooks};
    use egui::text::{CCursor, CCursorRange};
    use std::sync::atomic::{AtomicUsize, Ordering};

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let tex_calls = Arc::new(AtomicUsize::new(0));
    app.tikz.worker_hooks = Some(WorkerHooks {
        tex_calls: Arc::clone(&tex_calls),
        tex_override: Some(Arc::new(|request, _| {
            let meta = TikzSourceMetadata {
                v: tikz::TIKZ_METADATA_VERSION,
                code: request.code.clone(),
                template: request.template.clone().unwrap_or_default(),
                engine: request.engine,
                dpi: request.dpi,
                background: request.background,
            };
            Ok(tikz::TikzCompileOutput {
                png: png_with_metadata(&meta),
                width_px: 8,
                height_px: 4,
                width_pt: 8.0 * 72.0 / request.dpi as f32,
                height_pt: 4.0 * 72.0 / request.dpi as f32,
                metadata: meta,
                log: String::new(),
                elapsed_ms: 1,
            })
        })),
        prepare_gate: None,
    });

    app.tikz.source.code = TEST_CODE.into();
    stable_frame(&mut app, &ctx);
    let code_id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(code_id));
    let before_edit = app.tikz.source.code.clone();
    run_tikz_frame(&mut app, &ctx, vec![egui::Event::Text("% draft\n".into())]);
    let draft = app.tikz.source.code.clone();
    assert_ne!(draft, before_edit);

    app.start_tikz_preview();
    finish_tikz_worker(&mut app, &ctx);
    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);
    let preview_id = app.tikz.matching_preview().unwrap().texture.id();

    let selection = CCursorRange::two(CCursor::new(7), CCursor::new(2));
    let mut state = egui::TextEdit::load_state(&ctx, code_id).unwrap();
    state.cursor.set_char_range(Some(selection));
    state.store(&ctx, code_id);
    stable_frame(&mut app, &ctx);

    // Switch away to Editor tab and back to TikZ.
    app.navigation.tab = AppTab::Editor;
    stable_frame(&mut app, &ctx);
    app.activate_tikz_tab();
    stable_frame(&mut app, &ctx);

    assert_eq!(tex_calls.load(Ordering::Relaxed), 1);
    assert_eq!(app.tikz.source.code, draft);
    assert_eq!(
        app.tikz.matching_preview().unwrap().texture.id(),
        preview_id
    );
    let restored_sel = egui::TextEdit::load_state(&ctx, code_id)
        .unwrap()
        .cursor
        .char_range()
        .unwrap();
    assert_eq!(restored_sel, selection);

    let ctrl = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
    ctx.memory_mut(|mem| mem.request_focus(code_id));
    press_tikz_key(&mut app, &ctx, egui::Key::Z, ctrl);
    assert_eq!(app.tikz.source.code, before_edit);
    press_tikz_key(&mut app, &ctx, egui::Key::Y, ctrl);
    assert_eq!(app.tikz.source.code, draft);

    // Open a new figure while a worker and completion popup are active on the old figure.
    let (gate, entered_rx) = TestGate::new();
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = Some(Arc::clone(&gate));
    app.start_tikz_preview();
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    app.tikz.worker_hooks.as_mut().unwrap().prepare_gate = None;

    let new_code = "\\begin{tikzpicture}\\draw (0,0) circle (2);\\end{tikzpicture}";
    app.load_tikz_source(&ctx, &serde_json::json!({ "tikz_code": new_code }));
    stable_frame(&mut app, &ctx);
    assert_eq!(app.tikz.source.code, new_code);
    assert!(app.tikz.preview.is_none());
    assert!(!app.tikz.completion.open);

    // Undo cannot restore the previous figure's draft.
    ctx.memory_mut(|mem| mem.request_focus(code_id));
    press_tikz_key(&mut app, &ctx, egui::Key::Z, ctrl);
    assert_eq!(app.tikz.source.code, new_code);

    // Stale worker completion from the previous figure is discarded.
    gate.release();
    finish_tikz_worker(&mut app, &ctx);
    assert!(app.tikz.preview.is_none());
    assert!(app.tikz.retiring_jobs.is_empty());
}

#[test]
fn settled_tikz_idle_respects_caret_policy_and_avoids_redundant_wakeups() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let cwl_dir = tempfile::tempdir().unwrap();
    fs::write(cwl_dir.path().join("init.cwl"), "\\initCmd\n").unwrap();

    let ctx = setup_tikz_zone_ctx(false);
    let repaints = Arc::new(AtomicUsize::new(0));
    let repaint_sink = Arc::clone(&repaints);
    ctx.set_request_repaint_callback(move |_| {
        repaint_sink.fetch_add(1, Ordering::Relaxed);
    });

    let mut app = new_app();
    app.tikz.vocab.set_cwl_dir(cwl_dir.path().to_path_buf());
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    let code_id = {
        stable_frame(&mut app, &ctx);
        app.tikz_code_input_id().unwrap()
    };
    ctx.memory_mut(|mem| mem.request_focus(code_id));

    // Steady caret policy (`blink = false`): settled focused TikZ schedules zero repaints or scans.
    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.visuals.text_cursor.blink = false;
    });
    for step in 1..=3 {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                focused: true,
                time: Some(step as f64 * 0.2),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
    }
    let scans_before = app.tikz.layout.scan_count;
    let layouts_before = app.tikz.layout.layout_count;
    let vocab_before = app.tikz.vocab.extra().commands.len();
    repaints.store(0, Ordering::Relaxed);
    fs::write(cwl_dir.path().join("later.cwl"), "\\laterCmd\n").unwrap();
    for step in 4..=8 {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                focused: true,
                time: Some(step as f64 * 0.2),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
    }
    assert_eq!(repaints.load(Ordering::Relaxed), 0);
    assert_eq!(app.tikz.layout.scan_count, scans_before);
    assert_eq!(app.tikz.layout.layout_count, layouts_before);
    assert_eq!(app.tikz.vocab.extra().commands.len(), vocab_before);

    // Unfocused TikZ schedules zero repaints even when blinking caret policy is enabled.
    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.visuals.text_cursor.blink = true;
    });
    let mut unfocus_settle = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(viewport()),
            focused: false,
            time: Some(2.0),
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    unfocus_settle.textures_delta.clear();
    repaints.store(0, Ordering::Relaxed);
    for step in 1..=3 {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                focused: false,
                time: Some(2.0 + step as f64 * 0.2),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
    }
    assert_eq!(repaints.load(Ordering::Relaxed), 0);
    assert_eq!(app.tikz.layout.scan_count, scans_before);
    assert_eq!(app.tikz.layout.layout_count, layouts_before);

    // Hidden behind Editor tab: zero TikZ scans/layouts, and tab return restores draft.
    app.navigation.tab = AppTab::Editor;
    for step in 1..=3 {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport()),
                focused: true,
                time: Some(3.0 + step as f64 * 0.2),
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
    }
    assert_eq!(app.tikz.layout.scan_count, scans_before);
    assert_eq!(app.tikz.layout.layout_count, layouts_before);
    app.activate_tikz_tab();
    stable_frame(&mut app, &ctx);
    assert_eq!(app.tikz.source.code, TEST_CODE);
}
