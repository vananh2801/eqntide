use super::*;
use crate::app::AppTab;
use crate::settings::DocumentTarget;

#[test]
fn status_bar_readiness_dot_uses_active_accent_while_text_keeps_neutral_or_error_colors() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("cyan-bg.png");
    let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([20, 140, 220, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.office.bridge_ready = true;
    app.status = "Saved.".into();

    let collect_status_dot = |out: &egui::FullOutput| -> egui::epaint::CircleShape {
        out.shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) => Some(*circle),
                _ => None,
            })
            .expect("status bar readiness circle")
    };

    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        ctx.set_theme(theme);
        let default_tokens = ThemeTokens::for_mode(dark_mode);

        app.office.bridge_ready = true;
        let mut ready_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        ready_out.textures_delta.clear();
        assert_eq!(collect_status_dot(&ready_out).fill, default_tokens.accent);
        assert!(ready_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Text(text_shape)
                if text_shape.galley.text() == "Saved."
                    && text_shape.override_text_color != Some(default_tokens.accent)
        )));

        app.office.bridge_ready = false;
        let mut off_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        off_out.textures_delta.clear();
        let off_dot = collect_status_dot(&off_out);
        assert_eq!(off_dot.fill, Color32::TRANSPARENT);
        assert_eq!(off_dot.stroke.color, default_tokens.accent);
    }

    app.source.latex_error = Some("unexpected token".into());
    ctx.set_theme(egui::Theme::Dark);
    let mut err_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
    err_out.textures_delta.clear();
    let dark_tokens = ThemeTokens::for_mode(true);
    assert!(err_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(text_shape)
            if text_shape.galley.text().starts_with("LaTeX error:")
                && text_shape.galley.job.sections.iter().all(|sec| sec.format.color == dark_tokens.error_fg)
    )));
    app.source.latex_error = None;

    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.persisted.background_accent.expect("cyan accent seed");
    app.office.bridge_ready = true;
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        ctx.set_theme(theme);
        let default_tokens = ThemeTokens::for_mode(dark_mode);
        let adaptive_tokens = ThemeTokens::for_mode_with_accent(dark_mode, Some(seed));
        assert_ne!(adaptive_tokens.accent, default_tokens.accent);

        app.persisted.background_accent_enabled = true;
        let mut adaptive_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        adaptive_out.textures_delta.clear();
        assert_eq!(
            collect_status_dot(&adaptive_out).fill,
            adaptive_tokens.accent
        );

        app.persisted.background_accent_enabled = false;
        let mut fallback_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        fallback_out.textures_delta.clear();
        assert_eq!(
            collect_status_dot(&fallback_out).fill,
            default_tokens.accent
        );
    }
}

#[test]
fn adaptive_background_accent_propagates_to_controls_and_global_style() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("emerald-bg.png");
    let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([30, 180, 110, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app
        .persisted
        .background_accent
        .expect("emerald accent seed");

    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        ctx.set_theme(theme);
        app.persisted.background_mode = BackgroundMode::Image;
        app.persisted.background_accent_enabled = true;

        let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let adaptive_tokens = ThemeTokens::for_mode_with_accent(dark_mode, Some(seed));
        let default_tokens = ThemeTokens::for_mode(dark_mode);
        assert_ne!(adaptive_tokens.primary_bg, default_tokens.primary_bg);
        let pin_texture = app.palette.ui_icons.texture_id("pin").unwrap();
        let pin_tint = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape)
                        if shape
                            .brush
                            .as_ref()
                            .is_some_and(|brush| brush.fill_texture_id == pin_texture) =>
                    {
                        Some(shape.fill)
                    }
                    _ => None,
                })
                .expect("footer pin should be painted")
        };
        assert_eq!(pin_tint(&out), adaptive_tokens.accent);

        let style = ctx.style_of(theme);
        assert_eq!(style.visuals.hyperlink_color, adaptive_tokens.accent);
        assert_eq!(
            style.visuals.text_cursor.stroke.color,
            adaptive_tokens.accent
        );
        assert_eq!(style.visuals.selection.bg_fill, adaptive_tokens.selected_bg);

        let save_pos = find_text_center(&out, |text| text == "Save PNG");
        assert!(out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == adaptive_tokens.primary_bg
                    && rect_shape.rect.contains(save_pos)
        )));
        assert!(out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == adaptive_tokens.selected_bg
                    && rect_shape.stroke == Stroke::NONE
        )));

        app.persisted.background_accent_enabled = false;
        let no_accent_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_eq!(pin_tint(&no_accent_out), default_tokens.text_primary);
        app.persisted.background_accent_enabled = true;
        app.persisted.background_mode = BackgroundMode::Solid;
        let solid_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_eq!(pin_tint(&solid_out), default_tokens.text_primary);
        let style_after = ctx.style_of(theme);
        assert_eq!(style_after.visuals.hyperlink_color, default_tokens.accent);
        assert_eq!(
            style_after.visuals.selection.bg_fill,
            default_tokens.selected_bg
        );
        assert!(solid_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == default_tokens.primary_bg
                    && rect_shape.rect.contains(save_pos)
        )));
    }
}

#[test]
fn footer_radios_hover_borders_and_drag_value_focus_reflect_active_accent() {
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

    fn find_caption_text(out: &egui::FullOutput, label: &str) -> (Rect, Color32) {
        out.shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == label => Some((
                    clipped.shape.visual_bounding_rect(),
                    extract_text_color(text_shape),
                )),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing text {label:?}"))
    }

    fn target_button_for(out: &egui::FullOutput, caption_rect: Rect) -> egui::epaint::RectShape {
        assert!(
            !out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) => {
                    (circle.center.y - caption_rect.center().y).abs() <= 4.0
                        && circle.center.x < caption_rect.left()
                        && circle.center.x >= caption_rect.left() - 26.0
                }
                _ => false,
            }),
            "footer target options must not render circular radio indicators"
        );
        out.shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.brush.is_none()
                        && rect_shape.rect.contains(caption_rect.center())
                        && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5 =>
                {
                    Some(rect_shape.clone())
                }
                _ => None,
            })
            .expect("footer target selectable button rect")
    }

    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let img_path = dir.path().join("cyan-bg.png");
    let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([20, 150, 230, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&img_path, image::ImageFormat::Png)
        .unwrap();
    let folder = dir.path().join("course");
    std::fs::create_dir_all(&folder).unwrap();

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.persisted.background_accent.expect("cyan accent seed");
    app.batch.batch_entries = vec![
        batch::BatchItem::from_folder(folder.join("a.docx"), folder.clone()),
        batch::BatchItem::from_folder(folder.join("b.docx"), folder),
    ]
    .into_iter()
    .map(batch::BatchEntry::new)
    .collect();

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

            // 1. Enabled footer target buttons use borderless selectable styling matching Settings.
            app.navigation.tab = AppTab::Editor;
            app.persisted.target = DocumentTarget::Omml;
            app.source.draft_dirty = false;
            let _ = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
            let editor_out = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);

            let (omml_rect, omml_caption_color) = find_caption_text(&editor_out, "OMML");
            let (mt_rect, mt_caption_color) = find_caption_text(&editor_out, "MathType");
            assert_eq!(omml_caption_color, expected.selected_fg);
            assert_eq!(mt_caption_color, expected.text_primary);

            let omml_button = target_button_for(&editor_out, omml_rect);
            let mt_button = target_button_for(&editor_out, mt_rect);
            assert_eq!(omml_button.fill, expected.selected_bg);
            assert_eq!(omml_button.stroke, Stroke::NONE);
            assert_eq!(omml_button.corner_radius, theme::CONTROL_CORNER_RADIUS);
            assert_eq!(mt_button.fill, expected.control_bg);
            assert_eq!(mt_button.stroke, Stroke::NONE);
            assert_eq!(mt_button.corner_radius, theme::CONTROL_CORNER_RADIUS);
            assert!(
                (omml_button.rect.left() - mt_button.rect.right() - theme::SPACE_MD).abs() <= 0.5
            );

            // Clicking MathType switches selectable styling cleanly.
            let _ = run_frame(&mut app, click_events(mt_rect.center()));
            assert_eq!(app.target(), DocumentTarget::Mathtype);
            let switched_out = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
            let (switched_mt_rect, switched_mt_color) =
                find_caption_text(&switched_out, "MathType");
            let (switched_omml_rect, switched_omml_color) =
                find_caption_text(&switched_out, "OMML");
            assert_eq!(switched_mt_color, expected.selected_fg);
            assert_eq!(switched_omml_color, expected.text_primary);
            let switched_mt = target_button_for(&switched_out, switched_mt_rect);
            let switched_omml = target_button_for(&switched_out, switched_omml_rect);
            assert_eq!(switched_mt.fill, expected.selected_bg);
            assert_eq!(switched_mt.stroke, Stroke::NONE);
            assert_eq!(switched_omml.fill, expected.control_bg);
            assert_eq!(switched_omml.stroke, Stroke::NONE);

            // 2. Target buttons stay enabled while draft_dirty == true, and disable when a modal is open.
            app.source.draft_dirty = true;
            let dirty_out = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
            let (dirty_mt_rect, dirty_mt_color) = find_caption_text(&dirty_out, "MathType");
            let (dirty_omml_rect, dirty_omml_color) = find_caption_text(&dirty_out, "OMML");
            let dirty_mt = target_button_for(&dirty_out, dirty_mt_rect);
            let dirty_omml = target_button_for(&dirty_out, dirty_omml_rect);
            assert_eq!(dirty_mt.fill, expected.selected_bg);
            assert_eq!(dirty_mt_color, expected.selected_fg);
            assert_eq!(dirty_omml.fill, expected.control_bg);
            assert_eq!(dirty_omml_color, expected.text_primary);
            let _ = run_frame(&mut app, click_events(dirty_omml_rect.center()));
            assert_eq!(app.target(), DocumentTarget::Omml);
            let _ = run_frame(&mut app, click_events(dirty_mt_rect.center()));
            assert_eq!(app.target(), DocumentTarget::Mathtype);

            app.matrix_dialog = Some(MatrixDialog::default());
            let disabled_out = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
            let (dis_mt_rect, dis_mt_color) = find_caption_text(&disabled_out, "MathType");
            let (dis_omml_rect, dis_omml_color) = find_caption_text(&disabled_out, "OMML");
            let dis_mt = target_button_for(&disabled_out, dis_mt_rect);
            let dis_omml = target_button_for(&disabled_out, dis_omml_rect);
            assert_eq!(dis_mt.stroke, Stroke::NONE);
            assert_eq!(dis_omml.stroke, Stroke::NONE);
            assert_ne!(dis_mt.fill, expected.selected_bg);
            assert_ne!(dis_mt_color, expected.selected_fg);
            assert_ne!(dis_omml.fill, expected.control_hover_bg);
            assert_ne!(dis_omml_color, expected.text_primary);
            let _ = run_frame(&mut app, click_events(dis_omml_rect.center()));
            assert_eq!(app.target(), DocumentTarget::Mathtype);
            app.matrix_dialog = None;
            app.source.draft_dirty = false;
            let _ = run_frame(&mut app, vec![]);

            // 3. Hovered non-selected control stays borderless with control_hover_bg while Batch tree guides stay faint and neutral.
            let batch_pos = find_icon_center(&editor_out, &app, "file-type-docx");
            let hover_out = run_frame(&mut app, vec![egui::Event::PointerMoved(batch_pos)]);
            assert!(
                hover_out.shapes.iter().any(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape) => {
                        rect_shape.rect.contains(batch_pos)
                            && rect_shape.rect.height() <= 40.0
                            && rect_shape.fill == expected.control_hover_bg
                            && rect_shape.stroke == Stroke::NONE
                    }
                    _ => false,
                }),
                "hovered standard control must stay borderless with control_hover_bg in {theme:?}/{mode:?}"
            );
            let _ = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);

            app.navigation.tab = AppTab::Batch;
            let _ = run_frame(&mut app, vec![]);
            let batch_out = run_frame(&mut app, vec![]);
            let expected_row_divider = expected.border.gamma_multiply(0.85);
            let tree_lines: Vec<_> = batch_out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::LineSegment { stroke, .. }
                        if stroke.color == expected.border_hover.gamma_multiply(0.5) =>
                    {
                        Some(*stroke)
                    }
                    _ => None,
                })
                .collect();
            assert!(!tree_lines.is_empty());
            assert!(tree_lines
                .iter()
                .all(|stroke| (stroke.width - 1.0).abs() <= 0.05));
            assert!(!batch_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::LineSegment { stroke, .. }
                    if (stroke.width - 1.0).abs() <= 0.05 && stroke.color == expected_row_divider
            )));
            assert!(batch_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == expected.card_bg
                        && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.stroke == Stroke::NONE
            )));
            // 4. Footer DragValue enters edit focus with active accent stroke and updates when mode changes.
            app.navigation.tab = AppTab::Editor;
            let _ = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
            let pre_focus_out = run_frame(&mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
            let font_pos = find_text_center(&pre_focus_out, |text| text.ends_with(" pt"));
            let _ = run_frame(&mut app, click_events(font_pos));
            let focused_out = run_frame(&mut app, vec![]);
            assert!(
                focused_out
                    .shapes
                    .iter()
                    .any(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect_shape) => {
                            rect_shape.rect.contains(font_pos)
                                && rect_shape.rect.height() <= 40.0
                                && rect_shape.stroke.color == expected.accent
                        }
                        _ => false,
                    }),
                "focused DragValue border must use active accent in {theme:?}/{mode:?}"
            );

            let alt_mode = if mode == BackgroundMode::Solid {
                BackgroundMode::Image
            } else {
                BackgroundMode::Solid
            };
            let alt_adaptive = alt_mode == BackgroundMode::Image;
            app.persisted.background_mode = alt_mode;
            app.persisted.background_accent_enabled = alt_adaptive;
            let alt_expected = ThemeTokens::for_mode_with_background_and_accent(
                dark_mode,
                alt_mode == BackgroundMode::Image,
                app.persisted.background_opacity,
                if alt_adaptive { Some(seed) } else { None },
            );
            assert_ne!(alt_expected.accent, expected.accent);
            let _ = run_frame(&mut app, vec![]);
            let alt_focused_out = run_frame(&mut app, vec![]);
            assert!(
                alt_focused_out
                    .shapes
                    .iter()
                    .any(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect_shape) => {
                            rect_shape.rect.contains(font_pos)
                                && rect_shape.rect.height() <= 40.0
                                && rect_shape.stroke.color == alt_expected.accent
                        }
                        _ => false,
                    }),
                "focused DragValue border must track live mode changes in {theme:?}/{alt_mode:?}"
            );

            // Exit DragValue edit focus cleanly before next iteration.
            app.persisted.background_mode = mode;
            app.persisted.background_accent_enabled = use_adaptive;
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
        }
    }
}

#[test]
fn footer_font_and_zoom_render_soft_accent_left_fill_and_adjust_on_wheel() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let dark_mode = theme == egui::Theme::Dark;
        let tokens = ThemeTokens::for_mode(dark_mode);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app =
            crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
        ctx.set_theme(theme);
        app.persisted.font_pt = 39.0; // midpoint of 6.0..=72.0 (50%)
        app.persisted.zoom = 2.75; // midpoint of 1.5..=4.0 (50%)

        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

        let font_pos = find_text_center(&out, |text| text == "39.0");
        let zoom_pos = find_text_center(&out, |text| text == "275%");
        let find_track_and_fill =
            |frame: &egui::FullOutput, pos: Pos2, track_color: Color32, fill_color: Color32| {
                let track = frame
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect_shape)
                            if rect_shape.fill == track_color
                                && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                                && rect_shape.rect.contains(pos)
                                && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs()
                                    <= 0.5 =>
                        {
                            Some(rect_shape.rect)
                        }
                        _ => None,
                    })
                    .expect("missing level control track");
                let fill = frame
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect_shape)
                            if rect_shape.fill == fill_color
                                && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                                && (rect_shape.rect.left() - track.left()).abs() <= 0.5
                                && (rect_shape.rect.center().y - track.center().y).abs() <= 0.5
                                && (rect_shape.rect.height() - track.height()).abs() <= 0.5 =>
                        {
                            Some(rect_shape.rect.intersect(clipped.clip_rect))
                        }
                        _ => None,
                    })
                    .expect("missing level control left fill");
                (track, fill)
            };

        let idle_fill_color = tokens.soft_accent_fill(false, true);
        let (font_track, font_fill) =
            find_track_and_fill(&out, font_pos, tokens.control_bg, idle_fill_color);
        let (zoom_track, zoom_fill) =
            find_track_and_fill(&out, zoom_pos, tokens.control_bg, idle_fill_color);
        assert!((font_fill.width() - font_track.width() * 0.5).abs() <= 1.0);
        assert!((zoom_fill.width() - zoom_track.width() * 0.5).abs() <= 1.0);
        assert!((font_track.center().y - zoom_track.center().y).abs() <= 0.5);

        // Hovering updates both track and left soft-accent fill; wheeling steps by 1pt / 10%.
        let wheel_up_font = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(font_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.font_pt(), 40.0);
        assert_eq!(Settings::load_from_path(&path).font_pt, 40.0);
        let hover_fill_color = tokens.soft_accent_fill(true, true);
        let _ = find_track_and_fill(
            &wheel_up_font,
            font_pos,
            tokens.control_hover_bg,
            hover_fill_color,
        );

        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(zoom_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, -1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        // 2.75 stepped down by 10% (0.1) snaps onto the 10% grid at 2.7 (270%).
        assert_eq!(app.persisted.zoom, 2.7);
        app.finish_zoom_saves();
        assert_eq!(Settings::load_from_path(&path).zoom, 2.7);
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(zoom_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, -1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.persisted.zoom, 2.6);
        app.finish_zoom_saves();
        assert_eq!(Settings::load_from_path(&path).zoom, 2.6);

        // Editor focus remains on Equation canvas after wheeling without clicking.
        assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));

        // Dirty drafts keep Zoom wheel stepping active and disable Save; modals disable Zoom.
        app.document.editor.insert_text("x");
        app.mark_canvas_changed();
        app.source.draft_dirty = true;
        let dirty_zoom_out = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(zoom_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.persisted.zoom, 2.7);
        let save_pos = find_text_center(&dirty_zoom_out, |text| text == "Save PNG");
        let _ = run_ui_pass_frame(&ctx, &mut app, click_events(save_pos));
        assert!(!app.office.save_clicked);
        assert_eq!(app.document.editor.math().to_latex(), "x");
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(zoom_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, -1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.persisted.zoom, 2.6);
        app.source.draft_dirty = false;

        // Disabling via active modal suppresses wheel stepping and renders disabled track/fill.
        app.matrix_dialog = Some(MatrixDialog::default());
        let disabled_out = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(zoom_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.persisted.zoom, 2.6);
        let disabled_fill_color = tokens.soft_accent_fill(false, false);
        let _ = find_track_and_fill(
            &disabled_out,
            zoom_pos,
            tokens.control_disabled_bg,
            disabled_fill_color,
        );
        app.matrix_dialog = None;
    }
}

#[test]
fn footer_level_fills_preserve_rounded_corners_across_narrow_and_near_full_values() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        let tokens = ThemeTokens::for_mode(dark_mode);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);
        let mut app = crate::app::tests::helpers::app();
        let fill_color = tokens.soft_accent_fill(false, true);

        let inspect_control = |frame: &egui::FullOutput, label: &str, expected_fraction: f32| {
            let pos = find_text_center(frame, |text| text == label);
            let (track_rect, track_clip) = frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == tokens.control_bg
                            && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                            && rect_shape.rect.contains(pos)
                            && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5 =>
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
                    "minimum value {label} should not paint a fill sliver"
                );
                return;
            }

            let (fill_rect, fill_radius, fill_clip) =
                fill_match.unwrap_or_else(|| panic!("missing fill for {label} in {theme:?}"));
            assert_eq!(
                fill_rect, track_rect,
                "fill shape for {label} must match full track bounds so epaint never clamps corners"
            );
            assert_eq!(fill_radius, theme::CONTROL_CORNER_RADIUS);
            assert_eq!(fill_clip.min, track_clip.min);
            assert_eq!(fill_clip.max.y, track_clip.max.y);

            if expected_fraction >= 0.999 {
                assert_eq!(fill_clip, track_clip);
            } else {
                let expected_right = track_rect.left() + track_rect.width() * expected_fraction;
                assert!(
                    (fill_clip.max.x - expected_right).abs() <= 0.5,
                    "fill right clip {} should match expected {} for {label}",
                    fill_clip.max.x,
                    expected_right
                );
                let visible = fill_rect.intersect(fill_clip);
                assert!(
                    (visible.width() - track_rect.width() * expected_fraction).abs() <= 0.5,
                    "visible fill width {} should match proportional width for {label}",
                    visible.width()
                );
            }
        };

        let cases = [
            (6.0_f32, "6.0", 1.5_f32, "150%"),
            (7.0, "7.0", 1.6, "160%"),
            (12.0, "12.0", 1.7, "170%"),
            (71.0, "71.0", 3.9, "390%"),
            (72.0, "72.0", 4.0, "400%"),
        ];
        for (font_pt, font_label, zoom, zoom_label) in cases {
            app.persisted.font_pt = font_pt;
            app.persisted.zoom = zoom;
            let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

            let font_fraction = (font_pt - *settings::FONT_PT_RANGE.start())
                / (*settings::FONT_PT_RANGE.end() - *settings::FONT_PT_RANGE.start());
            let zoom_fraction = (zoom - *settings::ZOOM_RANGE.start())
                / (*settings::ZOOM_RANGE.end() - *settings::ZOOM_RANGE.start());
            inspect_control(&out, font_label, font_fraction);
            inspect_control(&out, zoom_label, zoom_fraction);
        }
    }
}
