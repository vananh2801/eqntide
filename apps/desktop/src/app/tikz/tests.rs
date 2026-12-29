use super::{compile::CompileJob, template_modal::TemplateAction};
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
                    localized(TextKey::TikzTemplate),
                    localized(TextKey::TikzPreview),
                    "400%",
                ] {
                    let rect = assert_label_fits(&output, header, label);
                    assert!(rect.left() > right, "unexpected header order for {label}");
                    right = rect.right();
                }
                assert!(!output.shapes.iter().any(|clipped| matches!(
                    &clipped.shape, egui::Shape::Text(shape)
                        if header.contains(shape.visual_bounding_rect().center())
                            && matches!(shape.galley.text(), "−" | "-" | "+")
                )));
                let engine = assert_label_fits(&output, footer, "LuaLaTeX");
                let dpi = assert_label_fits(&output, footer, "600 DPI");
                let preview = assert_label_fits(
                    &output,
                    footer,
                    localized(if compiling {
                        TextKey::TikzStop
                    } else {
                        TextKey::TikzPreview
                    }),
                );
                let save = assert_label_fits(
                    &output,
                    footer,
                    localized(if office {
                        TextKey::SessionSaveReturn
                    } else {
                        TextKey::TikzSavePng
                    }),
                );
                assert!(engine.right() < dpi.left() && dpi.right() < preview.left());
                assert!((0.0..64.0).contains(&(save.left() - preview.right())));
                for key in [TextKey::TikzEngine, TextKey::TikzDpi, TextKey::ShellZoom] {
                    assert!(!output.shapes.iter().any(|clipped| matches!(
                        &clipped.shape, egui::Shape::Text(shape)
                            if shape.galley.text() == localized(key)
                    )));
                }
                if office {
                    let width =
                        assert_label_fits(&output, footer, localized(TextKey::TikzImageWidth));
                    assert!(width.left() > dpi.right() && width.right() < preview.left());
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

                app.open_tikz_template_modal();
                let output = stable_frame(&mut app, &ctx);
                for key in [
                    TextKey::TikzTemplateTitle,
                    TextKey::TikzTemplateHint,
                    TextKey::TikzResetDefault,
                    TextKey::TikzApplyTemplate,
                    TextKey::TikzSaveDefault,
                    TextKey::CommonCancel,
                ] {
                    assert_label_fits(&output, viewport(), localized(key));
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
    assert_eq!(app.navigation.tab, AppTab::Tikz);
    assert_eq!(app.tikz.source, original);
    assert!(app.tikz.matching_preview().is_some());

    let mut value = serde_json::json!({"state": "waiting", "source_app": "word", "operation": "insert", "width_pt": 120.0});
    super::merge_tikz_window_payload(&mut value, request);
    app.office.loading_session = Some("test-session".into());
    app.handle_session_event("test-session".into(), Ok(value), &ctx);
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
fn template_actions_apply_save_reset_and_preserve_drafts_on_error() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path();
    let mut app = new_app();
    let stored = format!("% stored\n{}", tikz::DEFAULT_TIKZ_TEMPLATE);
    tikz::save_tikz_template_in(config, &stored).unwrap();
    let figure = format!("% figure only\n{}", tikz::DEFAULT_TIKZ_TEMPLATE);
    app.open_tikz_template_modal();
    app.tikz.template_draft = Some(figure.clone());
    app.apply_tikz_template_action(
        TemplateAction::Apply,
        |_| panic!("Apply must only affect the figure"),
        || panic!("Apply must not reset the default"),
    );
    assert_eq!(app.tikz.source.template, figure);
    assert_eq!(tikz::load_tikz_template_in(config), stored);
    assert!(app.tikz.template_draft.is_none());

    app.open_tikz_template_modal();
    app.apply_tikz_template_action(
        TemplateAction::Save,
        |text| Err(std::io::Error::other(format!("could not save {} bytes", text.len())).into()),
        || panic!("Save must not reset the default"),
    );
    assert_eq!(app.tikz.template_draft.as_deref(), Some(figure.as_str()));
    assert!(app.tikz.template_error.is_some());

    app.apply_tikz_template_action(
        TemplateAction::Save,
        |text| tikz::save_tikz_template_in(config, text),
        || panic!("Save must not reset the default"),
    );
    assert_eq!(tikz::load_tikz_template_in(config), figure);
    assert!(app.tikz.template_draft.is_none());

    app.open_tikz_template_modal();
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
    let well_rects: Vec<(Rect, Rect)> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == well_bg && shape.rect.width() > 50.0 => {
                Some((clipped.clip_rect, shape.rect))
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
    for (index, (clip, rect)) in well_rects.iter().enumerate() {
        assert!(
            clip.expand(0.5).contains_rect(*rect),
            "well {index} overflowed clip: rect={rect:?}, clip={clip:?}"
        );
        let card = card_rects[index].1;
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

            let phases: &[&str] = if capture_dir.is_some() {
                &["idle", "preview", "zoomed", "error", "template", "office"]
            } else {
                &["idle", "template"]
            };
            for phase in phases {
                app.tikz.template_draft = None;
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
                        app.open_tikz_template_modal();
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

fn new_app() -> App {
    let (tx, rx) = mpsc::channel();
    App::from_parts(None, EventSender::new(tx), rx, vec![])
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

fn viewport() -> Rect {
    Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))
}

fn stable_frame(app: &mut App, ctx: &egui::Context) -> egui::FullOutput {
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

fn zone_key_event(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn run_tikz_frame(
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

fn press_tikz_key(
    app: &mut App,
    ctx: &egui::Context,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> egui::FullOutput {
    run_tikz_frame(app, ctx, vec![zone_key_event(key, true, modifiers)])
}

fn setup_tikz_zone_ctx(dark_mode: bool) -> egui::Context {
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
fn tikz_four_zones_alt_overlay_ctrl_tab_and_default_code_entry() {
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
            (1, ZoneKind::TikzCode),
            (2, ZoneKind::TikzPreview),
            (3, ZoneKind::Footer),
            (4, ZoneKind::StatusBar),
        ]
    );
    let code_zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzCode)
        .expect("tikz code zone");
    assert_eq!(code_zone.control_ids.len(), 2);
    let template_id = code_zone.control_ids[0];
    let code_id = code_zone.control_ids[1];
    assert!(
        ctx.read_response(template_id).unwrap().rect.bottom()
            < ctx.read_response(code_id).unwrap().rect.top()
    );
    assert_eq!(code_zone.preferred_focus_id(), Some(code_id));

    // Alt tap opens the 4-zone overlay with badge 1 highlighted in red.
    let overlay = tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);
    for badge in ["1", "2", "3", "4"] {
        assert!(overlay.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(shape) if shape.galley.text() == badge)
        }));
    }
    let one_pos = assert_label_fits(&overlay, viewport(), "1").center();
    let red = egui::Color32::from_rgb(214, 48, 49);
    assert!(overlay.shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.fill == red && shape.rect.contains(one_pos))
    }));

    // Press 2 -> jumps to TikzPreview (tikz-zoom) and closes overlay.
    press_tikz_key(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::NONE);
    assert!(!app.navigation.zone_nav.overlay_open);
    let current_zone = |app: &App, ctx: &egui::Context| {
        app.navigation
            .zone_nav
            .snapshot
            .zone_for_focus(ctx.memory(|mem| mem.focused()))
    };
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::TikzPreview));

    // Ctrl+Tab cycles Preview -> Footer -> StatusBar -> wraps to TikzCode (default = tikz-code-input).
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::Footer));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app, &ctx), Some(ZoneKind::StatusBar));
    let code_frame = press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(code_id));
    let tokens = ThemeTokens::for_mode(false);
    assert!(code_frame.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::Rect(shape) if shape.stroke.color == tokens.accent && shape.stroke.width >= 2.0
        )
    }));

    // Ctrl+Shift+Tab wraps backward from TikzCode to StatusBar -> Footer.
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
fn tikz_zone_scoped_tab_cycles_code_preview_and_footer_in_left_to_right_order() {
    use crate::app::zone_nav::ZoneKind;

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code.clear();
    let _ = stable_frame(&mut app, &ctx);

    // Empty code: Footer skips disabled Preview and Save, leaving [tikz-engine, tikz-dpi].
    let empty_footer = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .expect("tikz footer");
    assert_eq!(empty_footer.control_ids.len(), 2);

    // Non-empty code in standalone mode: Footer has 5 controls left-to-right.
    app.tikz.source.code = TEST_CODE.into();
    let _ = stable_frame(&mut app, &ctx);

    // Zone 1 (TikzCode): Tab switches between tikz-code-input and Template without inserting '\t'.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num1, egui::Modifiers::NONE);
    let code_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzCode)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(code_ids[1]));
    run_tikz_frame(
        &mut app,
        &ctx,
        vec![
            zone_key_event(egui::Key::Tab, true, egui::Modifiers::NONE),
            egui::Event::Text("\t".into()),
        ],
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(code_ids[0]));
    assert_eq!(app.tikz.source.code, TEST_CODE);
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(code_ids[1]));
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(code_ids[0]));

    // Zone 2 (TikzPreview): zoom stays focused on Tab and adjusts with ArrowUp.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::NONE);
    let zoom_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::TikzPreview)
        .unwrap()
        .control_ids[0];
    let zoom_before = app.persisted.tikz_zoom;
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));
    press_tikz_key(&mut app, &ctx, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(zoom_id));
    assert!(app.persisted.tikz_zoom > zoom_before);

    // Zone 3 (TikzFooter standalone): [tikz-engine, tikz-dpi, Preview, Save, Save menu] strictly left-to-right.
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    press_tikz_key(&mut app, &ctx, egui::Key::Num3, egui::Modifiers::NONE);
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

    // Office TikZ mode: [tikz-engine, tikz-dpi, tikz-width, Preview, Save & return].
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
fn tikz_template_modal_save_menu_and_dropdown_popup_take_precedence_over_zone_nav() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code = TEST_CODE.into();
    let _ = stable_frame(&mut app, &ctx);

    // 1. Template modal blocks Alt overlay and Ctrl+Tab while handling modal Tab & Esc.
    app.open_tikz_template_modal();
    let _ = stable_frame(&mut app, &ctx);
    tap_tikz_alt(&mut app, &ctx, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    let modal_focus_before = ctx.memory(|mem| mem.focused());
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_tikz_key(&mut app, &ctx, egui::Key::Tab, egui::Modifiers::NONE);
    assert_ne!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_tikz_key(&mut app, &ctx, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.tikz.template_draft.is_none());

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
    press_tikz_key(&mut app, &ctx, egui::Key::Num3, egui::Modifiers::NONE);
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
    press_tikz_key(&mut app, &ctx, egui::Key::Num2, egui::Modifiers::NONE);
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

    // 2. Office TikZ Image width (Footer control_ids[2]): Mode A arrows + Enter/Esc.
    let width_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids[2];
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
