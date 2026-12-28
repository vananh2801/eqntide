use super::*;
use crate::app::AppTab;

#[test]
fn canvas_scrolls_only_for_formula_overflow_across_dpi_changes() {
    for dpi in [1.0, 1.25, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_pixels_per_point(dpi);
        let mut app = crate::app::tests::helpers::app();
        let short = MathNode::with_children("math", vec![MathNode::leaf("mi", "x")]);
        let long = MathNode::with_children("math", vec![MathNode::leaf("mi", &"x".repeat(100))]);
        let mut tall = MathNode::leaf("mi", "x");
        for _ in 0..8 {
            tall = MathNode::with_children("mfrac", vec![tall, MathNode::leaf("mi", "x")]);
        }
        let tall = MathNode::with_children("math", vec![tall]);
        let both = MathNode::with_children("math", vec![long.clone(), tall.clone()]);
        let mut frame = 0;
        let mut full_size = Vec2::ZERO;
        for (math, horizontal, vertical, near_fit) in [
            (&short, false, false, false),
            (&long, true, false, false),
            (&short, false, false, false),
            (&tall, false, true, false),
            (&both, true, true, false),
            (&short, false, false, true),
        ] {
            let mut preview = eqntide::render::render_interactive(math, CANVAS_FONT_PT).unwrap();
            if near_fit {
                let scale = app.persisted.zoom * 96.0 / 72.0;
                preview.preview.width_pt = (full_size.x - 12.0 - 4.0) / scale;
                preview.preview.height_pt = (full_size.y - 20.0 - 4.0) / scale;
            }
            app.canvas_render.rendered = Some(Rendered {
                placeholders: vec![],
                image: egui::ColorImage::from_rgba_unmultiplied([1, 1], &[0, 0, 0, 255]),
                preview,
            });
            for pass in 0..4 {
                let mut scroll = None;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.3, 200.7))),
                        time: Some(frame as f64 * 0.25),
                        ..Default::default()
                    },
                    |ui| {
                        scroll = Some(app.draw_canvas(ui));
                    },
                );
                frame += 1;
                output.textures_delta.clear();
                let scroll = scroll.unwrap();
                if pass != 3 {
                    continue;
                }
                assert_eq!(
                    scroll.content_size.x > scroll.inner_rect.width(),
                    horizontal,
                    "horizontal overflow at DPI {dpi}: {:?} in {:?}",
                    scroll.content_size,
                    scroll.inner_rect
                );
                assert_eq!(
                    scroll.content_size.y > scroll.inner_rect.height(),
                    vertical,
                    "vertical overflow at DPI {dpi}: {:?} in {:?}",
                    scroll.content_size,
                    scroll.inner_rect
                );
                let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
                let tracks = scroll_tracks(&output, pal.scroll_track, 6.0);
                assert_eq!(
                    tracks.len(),
                    usize::from(horizontal) + usize::from(vertical)
                );
                for track in tracks {
                    let gap = if track.width() > track.height() {
                        track.top() - scroll.inner_rect.bottom()
                    } else {
                        track.left() - scroll.inner_rect.right()
                    };
                    assert!((gap - theme::CONTENT_SCROLLBAR_GAP).abs() < 0.5);
                }
                if !horizontal && !vertical {
                    full_size = scroll.inner_rect.size();
                }
                let canvas = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect_shape)
                            if rect_shape.fill == pal.bg
                                && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                                && rect_shape.stroke == Stroke::NONE =>
                        {
                            Some(rect_shape)
                        }
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(canvas.corner_radius, theme::SURFACE_CORNER_RADIUS);
            }
        }
    }
}

#[test]
fn ayu_canvas_surfaces_adapt_by_theme_and_hide_preset_pickers_in_settings() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);

    // Render preview texture for ink verification.
    let (mask, preview) = eqntide::render::render_interactive_alpha_scaled(
        &app.document.editor.math(),
        CANVAS_FONT_PT,
        1.0,
    )
    .unwrap();
    let img = egui::ColorImage {
        size: [mask.width as usize, mask.height as usize],
        source_size: Vec2::new(mask.width as f32, mask.height as f32),
        pixels: mask
            .alpha
            .into_iter()
            .map(Color32::from_white_alpha)
            .collect(),
    };
    app.canvas_render.texture =
        Some(ctx.load_texture("eq-test", img, egui::TextureOptions::LINEAR));
    app.canvas_render.rendered = Some(Rendered {
        placeholders: Vec::new(),
        preview,
        image: egui::ColorImage::filled([1, 1], Color32::WHITE),
    });
    app.canvas_render.requested_key = app.canvas_render.render_key;

    let has_formula_ink = |output: &egui::FullOutput, tex_id: egui::TextureId, ink: Color32| {
        output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape) => {
                rect_shape.fill == ink
                    && rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == tex_id)
            }
            egui::Shape::Mesh(mesh) => {
                mesh.texture_id == tex_id && mesh.vertices.iter().all(|vert| vert.color == ink)
            }
            _ => false,
        })
    };

    // Dark mode defaults directly to Ayu Dark surface + light ink on both canvas and LaTeX source.
    ctx.set_theme(egui::Theme::Dark);
    let dark_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let tex_id = app.canvas_render.texture.as_ref().unwrap().id();
    let latex_rect = ctx
        .read_response(egui::Id::unique("latex-source"))
        .unwrap()
        .rect;
    let ayu_dark_pal = theme::CanvasPalette::for_mode(true);
    assert!(dark_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape.fill == ayu_dark_pal.bg
                && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                && rect_shape.stroke == Stroke::NONE
    )));
    assert!(dark_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.fill == ayu_dark_pal.bg && rect_shape.rect == latex_rect
    )));
    assert!(has_formula_ink(&dark_out, tex_id, ayu_dark_pal.ink));

    // Light mode defaults directly to Ayu Light surface + dark ink on both canvas and LaTeX source.
    ctx.set_theme(egui::Theme::Light);
    let light_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let ayu_light_pal = theme::CanvasPalette::for_mode(false);
    assert!(light_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape.fill == ayu_light_pal.bg
                && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                && rect_shape.stroke == Stroke::NONE
    )));
    assert!(light_out.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.fill == ayu_light_pal.bg && rect_shape.rect == latex_rect
    )));
    assert!(has_formula_ink(&light_out, tex_id, ayu_light_pal.ink));

    // Settings no longer exposes the multi-option canvas preset pickers.
    app.navigation.tab = AppTab::Settings;
    let settings_out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
    for removed in [
        "Light mode canvas",
        "Dark mode canvas",
        "Soft paper",
        "Pure white",
        "Cool slate",
        "Warm cream",
        "Dim slate",
        "Soft charcoal",
        "Deep ink",
    ] {
        assert!(
            !settings_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text_shape) if text_shape.galley.text() == removed
            )),
            "unexpected removed canvas preset label {removed:?} in Settings"
        );
    }
}

#[test]
fn multiline_latex_scrolls_within_bounds_without_canvas_overlap() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let latex_id = egui::Id::unique("latex-source");

    let find_canvas_and_latex_frames = |output: &egui::FullOutput| {
        let canvas = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == pal.bg
                        && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.rect.width() > 100.0
                        && rect_shape.rect.height() > LATEX_INPUT_HEIGHT + 1.0 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("canvas frame");
        let latex = output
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
        (canvas, latex)
    };

    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let (canvas_single, latex_single) = find_canvas_and_latex_frames(&out);
    assert!(canvas_single.bottom() + CONTENT_PADDING as f32 <= latex_single.top() + 1.0);
    assert!((canvas_single.left() - latex_single.left()).abs() <= 1.0);
    assert!((canvas_single.right() - latex_single.right()).abs() <= 1.0);
    // Empty LaTeX box renders muted "Type LaTeX here…" hint in monospace matching latex_font_pt.
    assert!(app.source.latex.is_empty());
    let (hint_pos, hint_color, hint_font) = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == "Type LaTeX here…" => {
                let col = text_shape
                    .override_text_color
                    .filter(|color| *color != Color32::PLACEHOLDER)
                    .or_else(|| {
                        text_shape
                            .galley
                            .job
                            .sections
                            .first()
                            .map(|section| section.format.color)
                            .filter(|color| *color != Color32::PLACEHOLDER)
                    })
                    .unwrap_or(text_shape.fallback_color);
                let font = text_shape
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.font_id.clone())
                    .expect("hint font section");
                Some((text_shape.pos, col, font))
            }
            _ => None,
        })
        .expect("Type LaTeX here… hint shape");
    assert_eq!(
        hint_color,
        ctx.style_of(ctx.theme()).visuals.weak_text_color()
    );
    assert_eq!(
        hint_font,
        egui::FontId::monospace(app.persisted.latex_font_pt)
    );
    assert!(hint_color.a() < 255);
    assert!(latex_single.contains(hint_pos));

    // No scrollbar handle/track appears inside the empty LaTeX box.
    assert!(!out.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape) if latex_single.contains_rect(rect_shape.rect) && rect_shape.fill == pal.scroll_track)));

    // Clicking inside the LaTeX box focuses it without adding a focus or outer border.
    let out = run_ui_pass_frame(&ctx, &mut app, click_events(latex_single.center()));
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));
    assert!(!out.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.rect == latex_single && rect_shape.stroke.color == pal.caret)));
    assert!(out.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.rect == latex_single && rect_shape.fill == pal.bg && rect_shape.stroke == Stroke::NONE)));

    // Pressing Enter repeatedly to produce many lines keeps the LaTeX box bounded and scrollable.
    let mut events = Vec::new();
    for i in 1..=8 {
        events.push(egui::Event::Text(format!("line{i}")));
        events.push(egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    run_ui_pass_frame(&ctx, &mut app, events);
    for _ in 0..12 {
        run_ui_pass_frame(&ctx, &mut app, vec![]);
    }
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let (canvas_multi, latex_multi) = find_canvas_and_latex_frames(&out);
    assert_eq!(canvas_multi, canvas_single);
    assert_eq!(latex_multi, latex_single);
    assert!(canvas_multi.bottom() + CONTENT_PADDING as f32 <= latex_multi.top() + 1.0);

    assert!(!has_rendered_text(&out, "Type LaTeX here…"));
    let save_center = find_text_center(&out, |text| text == "Save PNG");
    assert!(latex_multi.bottom() < save_center.y);

    // Rendered LaTeX lines stay clipped inside the bounded ScrollArea, never leaking out.
    let line_shapes: Vec<_> = out
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text_shape)
                if text_shape.galley.text().contains("line"))
        })
        .collect();
    assert!(!line_shapes.is_empty());
    for clipped in line_shapes {
        assert!(
            clipped.clip_rect.top() >= latex_multi.top() - 0.5
                && clipped.clip_rect.bottom() <= latex_multi.bottom() + 0.5,
            "latex text clip {:?} escaped frame {:?}",
            clipped.clip_rect,
            latex_multi
        );
    }
    let track = scroll_tracks(&out, pal.scroll_track, 6.0)
        .into_iter()
        .find(|track| latex_multi.contains_rect(*track))
        .expect("LaTeX scrollbar");
    let text_edit = ctx.read_response(latex_id).unwrap().rect;
    assert!((track.left() - text_edit.right() - theme::CONTENT_SCROLLBAR_GAP).abs() < 0.5);

    run_ui_pass_frame(
        &ctx,
        &mut app,
        click_events(track.center_bottom() - Vec2::Y),
    );
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let bottom = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(bottom.shapes.iter().any(|clipped| {
        let egui::Shape::Text(text) = &clipped.shape else {
            return false;
        };
        text.galley.text().contains("line8")
            && text.galley.rows.iter().any(|row| {
                row.text() == "line8"
                    && clipped
                        .clip_rect
                        .contains_rect(row.rect().translate(text.pos.to_vec2()))
            })
    }));

    app.source.latex.clear();
    for _ in 0..12 {
        run_ui_pass_frame(&ctx, &mut app, vec![]);
    }
    let cleared = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(scroll_tracks(&cleared, pal.scroll_track, 6.0).is_empty());
    assert!(ctx.read_response(latex_id).unwrap().rect.right() > text_edit.right());
}

#[test]
fn settings_and_about_scrollbars_keep_their_geometry_on_hover_and_drag() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let tokens = ThemeTokens::for_mode(theme == egui::Theme::Dark);
        let scroll_colors = tokens.scrollbar_colors();
        for tab in [AppTab::Settings, AppTab::About] {
            let ctx = egui::Context::default();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(theme);
            ctx.style_mut_of(theme, |style| style.animation_time = 0.0);
            let mut app = crate::app::tests::helpers::app();
            app.navigation.tab = tab;
            let size = Vec2::new(MIN_WINDOW_SIZE[0], 180.0);
            for _ in 0..2 {
                run_ui_pass_sized(&ctx, &mut app, size);
            }
            let idle = run_ui_pass_sized(&ctx, &mut app, size);
            let track = scroll_tracks(&idle, scroll_colors.track, theme::EDITOR_SCROLLBAR_WIDTH)
                .into_iter()
                .max_by(|first, second| first.right().total_cmp(&second.right()))
                .expect("outer scrollbar");
            let handle =
                scroll_tracks(&idle, scroll_colors.inactive, theme::EDITOR_SCROLLBAR_WIDTH)
                    .into_iter()
                    .find(|handle| track.contains_rect(*handle))
                    .expect("idle handle");
            let center = handle.center();
            let hovered = run_ui_pass_sized_events(
                &ctx,
                &mut app,
                size,
                vec![egui::Event::PointerMoved(center)],
            );
            let hovered_tracks =
                scroll_tracks(&hovered, scroll_colors.track, theme::EDITOR_SCROLLBAR_WIDTH);
            assert!(
                hovered_tracks.contains(&track),
                "{theme:?} tab {tab:?}: {track:?} -> {hovered_tracks:?}"
            );
            assert!(
                scroll_tracks(&hovered, scroll_colors.hover, theme::EDITOR_SCROLLBAR_WIDTH)
                    .contains(&handle)
            );

            run_ui_pass_sized_events(
                &ctx,
                &mut app,
                size,
                vec![egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            let dragged = run_ui_pass_sized_events(
                &ctx,
                &mut app,
                size,
                vec![egui::Event::PointerMoved(center + Vec2::new(0.0, 20.0))],
            );
            assert!(
                scroll_tracks(&dragged, scroll_colors.track, theme::EDITOR_SCROLLBAR_WIDTH)
                    .contains(&track)
            );
            assert!(scroll_tracks(
                &dragged,
                scroll_colors.active,
                theme::EDITOR_SCROLLBAR_WIDTH
            )
            .iter()
            .any(|moved| track.contains_rect(*moved) && moved.top() > handle.top()));
        }
    }
}

#[test]
fn about_tab_hides_scrollbar_on_first_frame_after_visiting_settings_and_back() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let scroll_colors = tokens.scrollbar_colors();
    let mut app = crate::app::tests::helpers::app();
    let size = Vec2::from(MIN_WINDOW_SIZE);
    let mut time = 0.0_f64;

    let mut run_frame = |app_state: &mut App, events: Vec<egui::Event>| {
        time += 0.25;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| app_state.draw_ui(ui),
        );
        out.textures_delta.clear();
        out
    };

    let editor_out = run_frame(&mut app, vec![]);
    let settings_btn = find_icon_center(&editor_out, &app, "settings");
    let _ = run_frame(&mut app, click_events(settings_btn));
    assert_eq!(app.navigation.tab, AppTab::Settings);

    let mut settings_out = egui::FullOutput::default();
    for _ in 0..4 {
        settings_out = run_frame(&mut app, vec![]);
    }
    assert!(
        !scroll_tracks(
            &settings_out,
            scroll_colors.track,
            theme::EDITOR_SCROLLBAR_WIDTH
        )
        .is_empty(),
        "expected overflowing Settings tab to display a scrollbar"
    );

    let back_btn = find_text_center(&settings_out, |text| text == "Back");
    let _ = run_frame(&mut app, click_events(back_btn));
    assert_eq!(app.navigation.tab, AppTab::Editor);
    let editor_back_out = run_frame(&mut app, vec![]);

    let about_btn = find_icon_center(&editor_back_out, &app, "info-circle");
    let about_first_frame = run_frame(&mut app, click_events(about_btn));
    assert_eq!(app.navigation.tab, AppTab::About);
    let expected_title = format!("EqnTide {}", crate::version::app_version());
    assert!(
        about_first_frame.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(shape) if shape.galley.text() == expected_title)
        }),
        "expected About content to render on frame 1"
    );
    assert!(
        scroll_tracks(
            &about_first_frame,
            scroll_colors.track,
            theme::EDITOR_SCROLLBAR_WIDTH
        )
        .is_empty(),
        "About tab should not render a scrollbar track on frame 1 after Settings -> Back"
    );
    assert!(
        scroll_tracks(
            &about_first_frame,
            scroll_colors.inactive,
            theme::EDITOR_SCROLLBAR_WIDTH
        )
        .is_empty(),
        "About tab should not render a scrollbar handle on frame 1 after Settings -> Back"
    );
}

#[test]
fn canvas_opacity_updates_equation_canvas_and_latex_box_without_affecting_solid_mode() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let img = egui::ColorImage::filled([32, 32], Color32::from_rgb(40, 120, 210));
    app.background.background_texture =
        Some(ctx.load_texture("bg-canvas-op", img, egui::TextureOptions::LINEAR));
    app.persisted.background_mode = BackgroundMode::Image;
    app.persisted.background_opacity = 0.70;

    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_theme(theme);

        // 100% default keeps Equation Canvas and LaTeX box opaque.
        app.persisted.canvas_opacity = 1.0;
        let full_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let latex_rect = ctx
            .read_response(egui::Id::unique("latex-source"))
            .unwrap()
            .rect;
        let full_pal = app.active_canvas_palette(dark);
        assert_eq!(full_pal.bg.a(), 255);
        assert!(full_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == full_pal.bg
                    && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                    && rect_shape.stroke == Stroke::NONE
        )));
        assert!(full_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape) if rect_shape.fill == full_pal.bg && rect_shape.rect == latex_rect
        )));

        // Lowering canvas_opacity applies 38%..=100% directly to both surfaces independently of panel_bg.
        for opacity in [0.65_f32, 0.38_f32] {
            app.persisted.canvas_opacity = opacity;
            let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let pal = app.active_canvas_palette(dark);
            let expected_alpha = (opacity * 255.0_f32).round() as u8;
            assert_eq!(pal.bg.a(), expected_alpha);
            assert!(out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == pal.bg
                        && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.stroke == Stroke::NONE
            )));
            assert!(out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape) if rect_shape.fill == pal.bg && rect_shape.rect == latex_rect
            )));
        }

        // Switching to Solid mode keeps both surfaces 100% opaque even if canvas_opacity < 1.0.
        app.persisted.background_mode = BackgroundMode::Solid;
        let solid_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let solid_pal = app.active_canvas_palette(dark);
        assert_eq!(solid_pal.bg.a(), 255);
        assert!(solid_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == solid_pal.bg
                    && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                    && rect_shape.stroke == Stroke::NONE
        )));
        assert!(solid_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape) if rect_shape.fill == solid_pal.bg && rect_shape.rect == latex_rect
        )));
        app.persisted.background_mode = BackgroundMode::Image;
    }
}

#[test]
fn equation_canvas_dims_behind_modals_but_stays_opaque_for_draft_dirty() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.mark_canvas_changed();

    let pal = app.active_canvas_palette(true);
    let has_full_canvas_frame = |output: &egui::FullOutput| {
        output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.fill == pal.bg
                        && rect_shape.stroke == Stroke::NONE
            )
        })
    };
    let has_dimmed_canvas_frame = |output: &egui::FullOutput| {
        let dimmed_bg = pal
            .bg
            .gamma_multiply(ctx.style_of(egui::Theme::Dark).visuals.disabled_alpha());
        output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.fill == dimmed_bg
                        && rect_shape.stroke == Stroke::NONE
            )
        })
    };

    let normal_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_full_canvas_frame(&normal_out));

    // Pending LaTeX draft disables canvas interaction while keeping the preview fully opaque.
    app.source.draft_dirty = true;
    let draft_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_full_canvas_frame(&draft_out));
    app.source.draft_dirty = false;

    // Modal dialogs dim the Equation Canvas uniformly with surrounding panels.
    app.office.pending = Some(Intent::Close);
    let pending_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!has_full_canvas_frame(&pending_out));
    assert!(has_dimmed_canvas_frame(&pending_out));
    app.office.pending = None;

    app.matrix_dialog = Some(MatrixDialog::default());
    let matrix_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!has_full_canvas_frame(&matrix_out));
    assert!(has_dimmed_canvas_frame(&matrix_out));
}

#[test]
fn equation_canvas_ctrl_wheel_zooms_syncs_footer_persists_and_respects_disable_gates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    assert!(app.load_math("<math><mi>x</mi><mo>+</mo><mi>y</mi></math>", None, None));

    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let canvas_rect = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == pal.bg
                    && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                    && rect_shape.rect.width() > 100.0
                    && rect_shape.rect.height() > LATEX_INPUT_HEIGHT + 1.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("canvas frame");

    let ctrl_wheel = |pos: Pos2, unit: egui::MouseWheelUnit, delta_y: f32| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::MouseWheel {
                unit,
                delta: Vec2::new(0.0, delta_y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ]
    };

    // Plain wheel over the equation canvas does not zoom.
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(canvas_rect.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.persisted.zoom, 2.0);

    // Ctrl+Wheel up steps by +10% (200% -> 210%), persists, and syncs footer without changing latex_font_pt.
    let zoomed = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
    );
    assert!(has_rendered_text(&zoomed, "210%"));
    assert_eq!(zoomed.platform_output.num_completed_passes, 1);
    assert_eq!(app.persisted.zoom, 2.1);
    assert_eq!(app.persisted.latex_font_pt, settings::DEFAULT_LATEX_FONT_PT);
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).zoom, 2.1);
    let settled = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_rendered_text(&settled, "210%"));

    // Smooth Point deltas accumulate across frames without jumping until threshold.
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Point, 8.0),
    );
    assert_eq!(app.persisted.zoom, 2.1);
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Point, 8.0),
    );
    assert_eq!(app.persisted.zoom, 2.2);

    // Clamps cleanly to 150%..=400% (1.5..=4.0).
    for _ in 0..10 {
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, -1.0),
        );
    }
    assert_eq!(app.persisted.zoom, 1.5);
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).zoom, 1.5);

    for _ in 0..30 {
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
        );
    }
    assert_eq!(app.persisted.zoom, 4.0);
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).zoom, 4.0);

    // Dirty draft and active modal suppress Equation Canvas Ctrl+Wheel.
    app.persisted.zoom = 2.0;
    app.source.draft_dirty = true;
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
    );
    assert_eq!(app.persisted.zoom, 2.0);
    app.source.draft_dirty = false;

    app.matrix_dialog = Some(MatrixDialog::default());
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
    );
    assert_eq!(app.persisted.zoom, 2.0);
    app.matrix_dialog = None;

    // Hovering over the open inline \command popup blocks canvas Ctrl+Wheel.
    app.handle_canvas_text("\\");
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup_pos = find_text_center(&popup_out, |text| text.contains("Esc hide"));
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(popup_pos, egui::MouseWheelUnit::Line, -1.0),
    );
    assert_eq!(app.persisted.zoom, 2.0);
}

#[test]
fn equation_canvas_ctrl_wheel_anchors_zoom_at_pointer_and_avoids_plain_scroll() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let mut tall = "<mi>x</mi>".to_string();
    for _ in 0..6 {
        tall = format!("<mfrac>{tall}<mi>y</mi></mfrac>");
    }
    let wide = format!("<mi>{}</mi>", "x".repeat(34));
    let mathml = format!("<math>{tall}{wide}</math>");
    assert!(app.load_math(&mathml, None, Some(14.0)));

    let view_size = Vec2::new(720.0, 440.0);
    let _ = run_ui_pass_sized(&ctx, &mut app, view_size);
    let out = run_ui_pass_sized(&ctx, &mut app, view_size);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let canvas_rect = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == pal.bg
                    && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                    && rect_shape.rect.width() > 100.0
                    && rect_shape.rect.height() > LATEX_INPUT_HEIGHT + 1.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("canvas frame");
    let tex_id = app
        .canvas_render
        .texture
        .as_ref()
        .unwrap_or_else(|| panic!("equation texture missing; status={}", app.status))
        .id();
    let eq_rect = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == tex_id => Some(mesh.calc_bounds()),
                egui::Shape::Rect(rect_shape)
                    if rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == tex_id) =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("equation texture rect")
    };
    let initial_eq = eq_rect(&out);
    assert!(initial_eq.width() > canvas_rect.width());
    assert!(initial_eq.height() > canvas_rect.height());

    // Scroll into the interior of the overflowing equation before zooming.
    let anchor_pos = Pos2::new(canvas_rect.left() + 180.0, canvas_rect.top() + 80.0);
    for _ in 0..2 {
        let _ = run_ui_pass_sized_events(
            &ctx,
            &mut app,
            view_size,
            vec![
                egui::Event::PointerMoved(anchor_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(-25.0, -25.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    for _ in 0..12 {
        let _ = run_ui_pass_sized(&ctx, &mut app, view_size);
    }
    let before_out = run_ui_pass_sized(&ctx, &mut app, view_size);
    let origin_before = eq_rect(&before_out).min;
    let old_scale = app.persisted.zoom * 96.0 / 72.0;
    let eq_point = (anchor_pos - origin_before) / old_scale;

    // Ctrl+Wheel up keeps the equation point directly beneath anchor_pos in the same frame.
    let zoom_in_out = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        view_size,
        vec![
            egui::Event::PointerMoved(anchor_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ],
    );
    assert_eq!(app.persisted.zoom, 2.1);
    let new_scale = app.persisted.zoom * 96.0 / 72.0;
    let origin_after_in = eq_rect(&zoom_in_out).min;
    let screen_after_in = origin_after_in + eq_point * new_scale;
    assert!(
        (screen_after_in - anchor_pos).length() <= 1.0,
        "expected zoom-in anchor {anchor_pos:?}, got {screen_after_in:?}"
    );

    // Ctrl+Wheel back down returns the anchored point cleanly.
    let zoom_out_out = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        view_size,
        vec![
            egui::Event::PointerMoved(anchor_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, -1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ],
    );
    assert_eq!(app.persisted.zoom, 2.0);
    let origin_after_out = eq_rect(&zoom_out_out).min;
    let screen_after_out = origin_after_out + eq_point * old_scale;
    assert!(
        (screen_after_out - anchor_pos).length() <= 1.0,
        "expected zoom-out anchor {anchor_pos:?}, got {screen_after_out:?}"
    );

    // At the minimum zoom clamp, Ctrl+Wheel does not accidentally scroll the canvas.
    app.persisted.zoom = 1.5;
    for _ in 0..10 {
        let _ = run_ui_pass_sized(&ctx, &mut app, view_size);
    }
    let clamped_before = run_ui_pass_sized(&ctx, &mut app, view_size);
    let origin_clamped_before = eq_rect(&clamped_before).min;
    let clamped_after = run_ui_pass_sized_events(
        &ctx,
        &mut app,
        view_size,
        vec![
            egui::Event::PointerMoved(anchor_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, -1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ],
    );
    assert_eq!(app.persisted.zoom, 1.5);
    assert_eq!(eq_rect(&clamped_after).min, origin_clamped_before);
}

#[test]
fn ctrl_wheel_and_footer_zoom_reraster_at_physical_pixels_after_settle() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    app.persisted.zoom = 1.5;
    let math = eqntide::latex::parse_latex_to_mathml(r"\frac{x}{2}").unwrap();
    app.document.editor.replace(&math);
    app.canvas_render.render_key += 1;

    let dpi = 2.0_f32;
    let run_dpi_frame = |app: &mut App, time_sec: f64, events: Vec<egui::Event>| {
        ctx.set_pixels_per_point(dpi);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            time: Some(time_sec),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.draw_ui(ui))
    };

    let mut warmup = run_dpi_frame(&mut app, 0.9, Vec::new());
    warmup.textures_delta.clear();
    let mut initial = run_dpi_frame(&mut app, 1.0, Vec::new());
    initial.textures_delta.clear();
    let initial_tex = app
        .canvas_render
        .texture
        .as_ref()
        .expect("initial equation texture");
    let initial_size = initial_tex.size();
    let preview = &app.canvas_render.rendered.as_ref().unwrap().preview.preview;
    let expected_w_15 = preview.width_pt * 1.5 * (96.0 / 72.0) * dpi;
    assert!(
        (initial_size[0] as f32 - expected_w_15).abs() <= 2.0,
        "expected width ~{expected_w_15}, got {}",
        initial_size[0]
    );

    // Painted equation rect aligns to physical pixels and matches texel dimensions 1:1.
    let eq_id = initial_tex.id();
    let painted_rect = initial
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == eq_id) =>
            {
                Some(shape.rect)
            }
            egui::Shape::Mesh(mesh) if mesh.texture_id == eq_id => {
                Some(clipped.shape.visual_bounding_rect())
            }
            _ => None,
        })
        .expect("painted equation rect");
    assert!((painted_rect.min.x * dpi - (painted_rect.min.x * dpi).round()).abs() < 1e-3);
    assert!((painted_rect.min.y * dpi - (painted_rect.min.y * dpi).round()).abs() < 1e-3);
    assert!((painted_rect.width() * dpi - initial_size[0] as f32).abs() < 1e-3);
    assert!((painted_rect.height() * dpi - initial_size[1] as f32).abs() < 1e-3);

    // Ctrl+Wheel up schedules debounced re-rasterization without blocking the gesture frame.
    let mut wheel_out = run_dpi_frame(
        &mut app,
        1.1,
        vec![
            egui::Event::PointerMoved(Pos2::new(400.0, 220.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ],
    );
    wheel_out.textures_delta.clear();
    assert_eq!(app.persisted.zoom, 1.6);
    assert!(app.canvas_render.zoom_reraster_deadline.is_some());
    assert_eq!(
        app.canvas_render.texture.as_ref().unwrap().size(),
        initial_size
    );

    // Settling triggers re-rasterization at the new target density and stops idle wakeups.
    let settled_at =
        app.canvas_render.zoom_reraster_deadline.unwrap() + std::time::Duration::from_millis(5);
    app.poll_zoom_reraster(&ctx, settled_at);
    app.sync_render(&ctx);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());
    let size_after_wheel = app.canvas_render.texture.as_ref().unwrap().size();
    assert!(size_after_wheel[0] > initial_size[0]);
    let key_after_settle = app.canvas_render.render_key;
    // Drain the settle frame's texture upload delta, then verify subsequent idle frames upload nothing.
    let mut settle_drain = run_dpi_frame(&mut app, 1.25, Vec::new());
    settle_drain.textures_delta.clear();
    let mut idle_out = run_dpi_frame(&mut app, 1.3, Vec::new());
    let had_eq_upload = idle_out
        .textures_delta
        .set
        .contains_key(&app.canvas_render.texture.as_ref().unwrap().id());
    idle_out.textures_delta.clear();
    assert_eq!(app.canvas_render.render_key, key_after_settle);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());
    assert!(!had_eq_upload);

    // Footer Zoom wheel adjustment also schedules debounced re-rasterization.
    let footer_center = find_text_center(&idle_out, |text| text == "160%");
    let mut footer_wheel = run_dpi_frame(
        &mut app,
        1.4,
        vec![
            egui::Event::PointerMoved(footer_center),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 2.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    footer_wheel.textures_delta.clear();
    assert!(app.persisted.zoom > 1.6);
    assert!(app.canvas_render.zoom_reraster_deadline.is_some());
    let footer_settled_at =
        app.canvas_render.zoom_reraster_deadline.unwrap() + std::time::Duration::from_millis(5);
    app.poll_zoom_reraster(&ctx, footer_settled_at);
    app.sync_render(&ctx);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());
    assert!(app.canvas_render.texture.as_ref().unwrap().size()[0] > size_after_wheel[0]);
}

#[test]
fn dpi_change_triggers_debounced_reraster_at_new_density() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    app.persisted.zoom = 2.0;
    let math = eqntide::latex::parse_latex_to_mathml(r"\frac{x+1}{y}").unwrap();
    app.document.editor.replace(&math);
    app.canvas_render.render_key += 1;

    let run_with_dpi = |app: &mut App, dpi: f32, time_sec: f64| {
        ctx.set_pixels_per_point(dpi);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            time: Some(time_sec),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.draw_ui(ui))
            .textures_delta
            .clear();
    };

    run_with_dpi(&mut app, 1.0, 1.0);
    let size_1x = app.canvas_render.texture.as_ref().unwrap().size();
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());

    run_with_dpi(&mut app, 2.0, 1.1);
    assert!(
        app.canvas_render.zoom_reraster_deadline.is_some(),
        "ppp={}, rendered_scale={:?}, target_scale={}",
        ctx.pixels_per_point(),
        app.canvas_render.rendered_raster_scale,
        app.target_canvas_raster_scale(&ctx)
    );
    let settled_at =
        app.canvas_render.zoom_reraster_deadline.unwrap() + std::time::Duration::from_millis(5);
    app.poll_zoom_reraster(&ctx, settled_at);
    app.sync_render(&ctx);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());
    let size_2x = app.canvas_render.texture.as_ref().unwrap().size();
    assert!(size_2x[0] >= size_1x[0] * 2 - 2);
}

#[test]
fn oversized_equation_clamps_to_max_texture_side_without_reraster_loop() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    app.persisted.zoom = 4.0;
    let wide =
        MathNode::with_children("math", (0..60).map(|_| MathNode::leaf("mi", "M")).collect());
    app.document.editor.replace(&wide);
    app.canvas_render.render_key += 1;

    let run_bounded = |app: &mut App, time_sec: f64| {
        ctx.set_pixels_per_point(2.0);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            max_texture_side: Some(1024),
            time: Some(time_sec),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.draw_ui(ui))
            .textures_delta
            .clear();
    };

    run_bounded(&mut app, 1.0);
    let tex_size = app
        .canvas_render
        .texture
        .as_ref()
        .expect("clamped equation texture")
        .size();
    assert!(tex_size[0] <= 1024 && tex_size[1] <= 1024);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());

    let key_after = app.canvas_render.render_key;
    run_bounded(&mut app, 1.2);
    assert_eq!(app.canvas_render.render_key, key_after);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());
}

#[test]
fn canvas_edit_at_zoom_deadline_rasterizes_only_the_edited_equation() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    assert!(app.load_math("<math><mi>x</mi></math>", None, None));
    for _ in 0..3 {
        run_ui_pass_frame(&ctx, &mut app, vec![]);
    }
    let previous_key = app.canvas_render.render_key;
    let previous_width = app
        .canvas_render
        .rendered
        .as_ref()
        .unwrap()
        .preview
        .preview
        .width_pt;
    let texture_id = app.canvas_render.texture.as_ref().unwrap().id();
    app.persisted.zoom = 4.0;
    app.canvas_render.zoom_reraster_deadline = Some(Instant::now());
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            events: vec![egui::Event::Text("y".into())],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    let uploads = output
        .textures_delta
        .set
        .get(&texture_id)
        .map_or(0, |deltas| deltas.len());
    output.textures_delta.clear();
    assert!(app.source.latex.contains('y'));
    assert_eq!(app.canvas_render.render_key, previous_key + 1);
    assert_eq!(
        app.canvas_render.requested_key,
        app.canvas_render.render_key
    );
    assert_eq!(uploads, 1);
    assert!(app.canvas_render.zoom_reraster_deadline.is_none());
    assert_eq!(
        app.canvas_render.rendered_raster_scale,
        Some(app.target_canvas_raster_scale(&ctx))
    );
    assert!(
        app.canvas_render
            .rendered
            .as_ref()
            .unwrap()
            .preview
            .preview
            .width_pt
            > previous_width
    );
}

#[test]
fn canvas_zoom_uses_current_hit_area_after_resize() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
    let render = |app: &mut App, height: f32, events: Vec<egui::Event>| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, height))),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
        output
    };
    let wheel = || {
        vec![
            egui::Event::PointerMoved(Pos2::new(400.0, 520.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ]
    };
    render(&mut app, 900.0, vec![]);
    render(&mut app, 570.0, wheel());
    assert_eq!(app.persisted.zoom, 2.0);
    let enlarged = render(&mut app, 900.0, wheel());
    assert_eq!(app.persisted.zoom, 2.1);
    assert!(has_rendered_text(&enlarged, "210%"));
}
