use super::*;
use crate::app::AppTab;

#[test]
fn symbol_buttons_use_at_most_three_rows_even_during_startup_resize() {
    for dpi in [1.0, 1.25, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(dpi);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.category = "Symbols".into();
        for width in [960.0, MIN_WINDOW_SIZE[0], 1280.0] {
            for _ in 0..2 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 650.0))),
                        ..Default::default()
                    },
                    |ui| app.draw_shell(ui),
                );
                output.textures_delta.clear();
                let textures = app.palette_texture_ids();
                let images: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Rect(rect_shape) = &shape.shape {
                            if rect_shape
                                .brush
                                .as_ref()
                                .is_some_and(|brush| textures.contains(&brush.fill_texture_id))
                            {
                                return Some(rect_shape.rect);
                            }
                        }
                        None
                    })
                    .collect();
                let mut rows: Vec<f32> = vec![];
                for image in &images {
                    if !rows.iter().any(|y| (y - image.center().y).abs() < 2.0) {
                        rows.push(image.center().y);
                    }
                }
                assert!(
                    rows.len() <= 3,
                    "{} rows at width {width}, DPI {dpi}",
                    rows.len()
                );
                if width >= 1280.0 {
                    let count = palette::PALETTE
                        .iter()
                        .filter(|(group, _, _)| *group == "Symbols")
                        .count();
                    assert_eq!(
                        images.len(),
                        count,
                        "every symbol must fit in the wider viewport"
                    );
                    assert!(images
                        .iter()
                        .all(|rect| output.shapes.iter().any(|clipped| {
                            matches!(&clipped.shape, egui::Shape::Rect(painted)
                            if painted.rect == *rect && clipped.clip_rect.contains_rect(*rect))
                        })));
                }
            }
        }
    }
}

#[test]
fn every_category_keeps_three_palette_rows_at_compact_sizes() {
    for dpi in [1.0, 1.25, 1.5] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(dpi);
        let mut app = crate::app::tests::helpers::app();
        for group in palette::UI_GROUPS {
            app.persisted.category = group.id.into();
            for width in [960.0, MIN_WINDOW_SIZE[0]] {
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(width, 560.0),
                            )),
                            ..Default::default()
                        },
                        |ui| app.draw_shell(ui),
                    );
                    output.textures_delta.clear();
                    let textures = app.palette_texture_ids();
                    let mut rows = Vec::<f32>::new();
                    for shape in &output.shapes {
                        if let egui::Shape::Rect(rect_shape) = &shape.shape {
                            if rect_shape
                                .brush
                                .as_ref()
                                .is_some_and(|brush| textures.contains(&brush.fill_texture_id))
                                && !rows
                                    .iter()
                                    .any(|y| (y - rect_shape.rect.center().y).abs() < 2.0)
                            {
                                rows.push(rect_shape.rect.center().y);
                            }
                        }
                    }
                    assert!(
                        !rows.is_empty(),
                        "{} must contain rendered buttons",
                        group.id
                    );
                    assert!(
                        rows.len() <= 3,
                        "{}: {} rows at width {width}, DPI {dpi}",
                        group.id,
                        rows.len()
                    );
                }
            }
        }
    }
}

#[test]
fn all_sidebar_categories_share_one_column_and_fit_without_scrolling() {
    for dpi in [1.0, 1.25, 1.5, 2.0] {
        let ctx = egui::Context::default();
        gpu::register_fonts(&ctx);
        ThemeTokens::apply_style(&ctx);
        ctx.enable_accesskit();
        let mut app = crate::app::tests::helpers::app();
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(dpi);
        let mut output = ctx.run_ui(input, |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        assert!(!output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Recent")
        }));
        let sidebar_icon_count = output
            .shapes
            .iter()
            .filter(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(shape)
                if shape.brush.is_some() && shape.rect.right() < SIDEBAR_WIDTH
                    && (shape.rect.width() - SIDEBAR_CATEGORY_ICON_SIZE).abs() <= 0.5)
            })
            .count();
        assert_eq!(sidebar_icon_count, 13);
        let mut label_left: Option<f32> = None;
        let mut minimum_right_padding = f32::INFINITY;
        for (index, group) in palette::UI_GROUPS.iter().enumerate() {
            let expected_top =
                CONTENT_PADDING as f32 + index as f32 * (SIDEBAR_BUTTON_HEIGHT + theme::SPACE_SM);
            let label = output
                .shapes
                .iter()
                .find(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text_shape)
                    if text_shape.galley.text() == group.label)
                })
                .unwrap_or_else(|| panic!("missing label {}", group.label));
            let egui::Shape::Text(text_shape) = &label.shape else {
                unreachable!();
            };
            let label_rect = text_shape.galley.rect.translate(text_shape.pos.to_vec2());
            assert!(
                label.clip_rect.contains_rect(label_rect),
                "clipped label {}",
                group.label
            );
            assert!(
                (label_rect.left() - *label_left.get_or_insert(label_rect.left())).abs() <= 0.5
            );
            let row = accessible_button_rect(&output, group.label);
            assert!((row.left() - theme::SPACE_LG).abs() <= 0.5);
            assert!((row.right() - (SIDEBAR_WIDTH - theme::SPACE_LG)).abs() <= 0.5);
            assert!((row.top() - expected_top).abs() <= 0.5);
            assert!(row.contains_rect(label_rect));
            minimum_right_padding = minimum_right_padding.min(row.right() - label_rect.right());
            for icon in group.icons.iter().take(1) {
                let shape = find_icon_shape(&output, &app, icon);
                let rect = shape.shape.visual_bounding_rect();
                let expected_left = row.left() + theme::SPACE_LG;
                assert!((rect.left() - expected_left).abs() <= 0.5);
                assert!((label_rect.left() - rect.right() - theme::SPACE_LG).abs() <= 0.5);
                assert!(shape.clip_rect.contains_rect(rect), "clipped icon {icon}");
                assert!(row.contains_rect(rect));
            }
        }
        assert!(
            (12.0..13.0).contains(&minimum_right_padding),
            "right padding for the widest label is {minimum_right_padding} at DPI {dpi}"
        );
    }
}

#[test]
fn footer_batch_and_back_preserve_unsaved_equation() {
    let mut app = crate::app::tests::helpers::app();
    app.document.editor.insert_text("x");
    app.mark_canvas_changed();
    let before = app.document.editor.math();
    let source = app.source.latex.clone();
    let ctx = egui::Context::default();
    for (icon, expected_tab) in [
        ("file-type-docx", AppTab::Batch),
        ("chevron-left", AppTab::Editor),
    ] {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        let pos = find_icon_center(&output, &app, icon);
        ctx.run_ui(
            egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        )
        .textures_delta
        .clear();
        assert_eq!(app.navigation.tab, expected_tab);
        assert_eq!(app.document.editor.math(), before);
        assert_eq!(app.source.latex, source);
        assert!(app.is_dirty());
    }
}

#[test]
fn palette_icons_use_theme_contrast_and_physical_dpi() {
    let mut app = crate::app::tests::helpers::app();
    for (theme, expected_tint) in [
        (egui::Theme::Dark, ThemeTokens::for_mode(true).text_primary),
        (
            egui::Theme::Light,
            ThemeTokens::for_mode(false).text_primary,
        ),
    ] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);
        ctx.set_pixels_per_point(1.5);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        let texture_ids = app.palette_texture_ids();
        assert_eq!(texture_ids.len(), 1);
        let atlas = app
            .palette
            .palette_atlas
            .as_ref()
            .expect("shared palette atlas");
        assert_eq!(atlas.pixel_size, [60, 39]);
        assert_eq!(
            atlas.entries.len(),
            palette::items_for_ui_group(&app.persisted.category).len()
        );
        let tinted_match = output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape) => rect_shape.brush.as_ref().is_some_and(|brush| {
                texture_ids.contains(&brush.fill_texture_id) && rect_shape.fill == expected_tint
            }),
            _ => false,
        });
        assert!(
            tinted_match,
            "expected palette icons to tint {expected_tint:?} in {theme:?}"
        );
    }
}

#[test]
fn footer_settings_and_about_tabs_work_and_toggle_theme() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |style| style.animation_time = 0.0);
    }
    ctx.set_theme(egui::Theme::Dark);

    for (icon, expected_tab) in [
        ("settings", AppTab::Settings),
        ("chevron-left", AppTab::Editor),
        ("info-circle", AppTab::About),
        ("chevron-left", AppTab::Editor),
    ] {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        let pos = find_icon_center(&output, &app, icon);
        ctx.run_ui(
            egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        )
        .textures_delta
        .clear();
        assert_eq!(app.navigation.tab, expected_tab);
    }

    // Verify About displays logo, version, author, and GitHub link
    app.navigation.tab = AppTab::About;
    let mut about_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
    about_out.textures_delta.clear();
    let texts: Vec<_> = about_out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) => Some(text_shape.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    let expected_title = format!("EqnTide {}", crate::version::app_version());
    assert!(texts.contains(&expected_title));
    assert!(!texts.iter().any(|text| text == "About EqnTide"));
    assert!(!texts
        .iter()
        .any(|text| text == "Version:" || text.starts_with("Version ")));
    assert!(texts
        .iter()
        .any(|text| text.starts_with("Bidirectional math equation")));
    assert!(texts.iter().any(|text| text == env!("CARGO_PKG_AUTHORS")));
    assert!(texts.iter().any(|text| text == "GitHub"));
    assert!(app.updates.logo_texture.is_some());

    // Verify Settings switches theme from Dark -> Light via selectable Light/Dark buttons
    app.navigation.tab = AppTab::Settings;
    ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui))
        .textures_delta
        .clear();
    let mut settings_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
    settings_out.textures_delta.clear();
    let dark_tokens = ThemeTokens::for_mode(true);
    let dark_btn_pos = find_text_center(&settings_out, |text| text == "Dark");
    let light_btn_pos = find_text_center(&settings_out, |text| text == "Light");
    assert!(settings_out.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.rect.contains(dark_btn_pos) && rect_shape.fill == dark_tokens.selected_bg)));
    assert!(!settings_out.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape) if rect_shape.rect.contains(light_btn_pos) && rect_shape.fill == dark_tokens.selected_bg)));

    ctx.run_ui(
        egui::RawInput {
            events: click_events(light_btn_pos),
            ..Default::default()
        },
        |ui| app.draw_shell(ui),
    )
    .textures_delta
    .clear();
    assert_eq!(ctx.theme(), egui::Theme::Light);

    let mut after_light = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
    after_light.textures_delta.clear();

    let light_tokens = ThemeTokens::for_mode(false);
    let light_btn_pos = find_text_center(&after_light, |text| text == "Light");
    let dark_btn_pos = find_text_center(&after_light, |text| text == "Dark");
    assert!(after_light.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape.rect.contains(light_btn_pos)
                && (rect_shape.fill == light_tokens.selected_bg || rect_shape.fill == light_tokens.selected_hover_bg)
                && rect_shape.stroke == Stroke::NONE)));
    assert!(!after_light.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape)
            if rect_shape.rect.contains(dark_btn_pos)
                && (rect_shape.fill == light_tokens.selected_bg || rect_shape.fill == light_tokens.selected_hover_bg))));
    assert!(!after_light
        .shapes
        .iter()
        .any(|clipped| matches!(&clipped.shape,
        egui::Shape::Text(text_shape) if text_shape.galley.text() == "Theme")));
    assert!(!has_rendered_text(&after_light, "Canvas zoom"));
    assert!(!has_rendered_text(&after_light, "Reset (200%)"));
    // Solid mode hides Image-only background controls.
    for hidden_label in [
        "Choose image…",
        "Clear",
        "Match accent color to background",
        "Overlay opacity",
        "Canvas opacity",
    ] {
        assert!(
            !has_rendered_text(&after_light, hidden_label),
            "{hidden_label} must remain hidden in Solid background mode"
        );
    }

    // Opacity level-fill tracks in Light Image mode contrast against card_bg (not white-on-white).
    app.persisted.background_mode = BackgroundMode::Image;
    let mut after_image_mode = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
    after_image_mode.textures_delta.clear();
    let overlay_pos = find_text_center(&after_image_mode, |text| text == "Overlay opacity");
    assert!(after_image_mode
        .shapes
        .iter()
        .any(|clipped| matches!(&clipped.shape,
        egui::Shape::Rect(rect_shape)
            if (rect_shape.rect.center().y - overlay_pos.y).abs() < 2.0
                && (rect_shape.rect.width() - 220.0).abs() <= 0.5
                && (rect_shape.rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5
                && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                && rect_shape.fill == light_tokens.control_disabled_bg)));
}

#[test]
fn sidebar_icons_rasterize_at_physical_size_and_tint_across_themes() {
    let mut app = crate::app::tests::helpers::app();
    let ctx = egui::Context::default();
    for dpi in [1.0, 2.0] {
        ctx.set_pixels_per_point(dpi);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        out.textures_delta.clear();
        for group in palette::UI_GROUPS.iter() {
            for &icon_name in group.icons.iter().take(1) {
                let handle = app
                    .palette
                    .ui_icons
                    .get(icon_name)
                    .unwrap_or_else(|| panic!("missing texture for {icon_name}"));
                assert_eq!(handle.size(), [(20.0 * dpi) as usize; 2]);
                let tex_id = handle.id();
                let icon_rect = out
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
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
                    .unwrap_or_else(|| panic!("missing painted sidebar icon {icon_name}"));
                assert!((icon_rect.width() - SIDEBAR_CATEGORY_ICON_SIZE).abs() <= 0.5);
                assert!((icon_rect.height() - SIDEBAR_CATEGORY_ICON_SIZE).abs() <= 0.5);
            }
        }
    }

    for (theme, expected_tint) in [
        (egui::Theme::Dark, ThemeTokens::for_mode(true).text_primary),
        (
            egui::Theme::Light,
            ThemeTokens::for_mode(false).text_primary,
        ),
    ] {
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);
        let mut tint = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            tint = Some(app.theme_tokens(ui).icon_tint(false, ui.is_enabled()));
        });
        out.textures_delta.clear();
        assert_eq!(tint, Some(expected_tint));
    }
}

#[test]
fn palette_scrolls_horizontally_with_either_wheel_axis() {
    fn run_wheel_case(category: &str, wheel_delta: Vec2, expected_overflow: bool, dpi: f32) {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_pixels_per_point(dpi);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.category = category.into();
        let hover_pos = Pos2::new(360.0, 48.0);
        let mut time = 0.0f64;

        // Prime layout and palette rect.
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                time: Some(time),
                predicted_dt: 1.0 / 60.0,
                events: vec![egui::Event::PointerMoved(hover_pos)],
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        out.textures_delta.clear();

        // Send mouse-wheel scroll while hovering over palette.
        time += 0.1;
        let mut wheel_out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                time: Some(time),
                predicted_dt: 1.0 / 60.0,
                events: vec![
                    egui::Event::PointerMoved(hover_pos),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: wheel_delta,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        wheel_out.textures_delta.clear();

        // Step settle frames so smooth/kinetic scroll finishes.
        let mut settle_out = wheel_out;
        for _ in 0..4 {
            time += 0.05;
            settle_out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                    time: Some(time),
                    predicted_dt: 1.0 / 60.0,
                    events: vec![egui::Event::PointerMoved(hover_pos)],
                    ..Default::default()
                },
                |ui| app.draw_shell(ui),
            );
            settle_out.textures_delta.clear();
        }

        let atlas = app
            .palette
            .palette_atlas
            .as_ref()
            .expect("shared palette atlas");
        let palette_tex = atlas.texture.id();
        let category_items = palette::items_for_ui_group(category);
        let tracked_item = category_items
            .get(12)
            .unwrap_or_else(|| category_items.last().expect("palette items"))
            .2;
        let tracked_uv = atlas.entries[tracked_item].uv;
        let tile_x = |shapes: &[egui::epaint::ClippedShape]| -> f32 {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.brush.as_ref().is_some_and(|brush| {
                            brush.fill_texture_id == palette_tex && brush.uv == tracked_uv
                        }) =>
                    {
                        Some(rect_shape.rect.left())
                    }
                    _ => None,
                })
                .expect("tracked palette tile")
        };
        let initial_x = tile_x(&out.shapes);
        let final_x = tile_x(&settle_out.shapes);
        let palette = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
        let tracks = scroll_tracks(&settle_out, palette.scroll_track, 6.0);
        assert!(tracks.is_empty(), "the palette never shows a scrollbar");
        if expected_overflow {
            let mut rows = Vec::new();
            for clipped in &settle_out.shapes {
                let egui::Shape::Rect(shape) = &clipped.shape else {
                    continue;
                };
                if shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == palette_tex)
                {
                    assert!(shape.rect.bottom() <= clipped.clip_rect.bottom());
                    rows.push(shape.rect.center().y.round() as i32);
                }
            }
            rows.sort_unstable();
            rows.dedup();
            assert_eq!(rows.len(), 3);
            assert!(
                final_x < initial_x - 20.0,
                "expected overflowing category {category} to pan left (scroll right) with {wheel_delta:?}: {initial_x} -> {final_x}"
            );
        } else {
            assert!(
                (final_x - initial_x).abs() < 1.0,
                "expected non-overflowing category {category} to stay stationary with {wheel_delta:?}: {initial_x} -> {final_x}"
            );
        }
    }

    for dpi in [1.0, 1.25, 2.0] {
        run_wheel_case("LogicSetsSymbols", Vec2::new(0.0, -180.0), true, dpi);
        run_wheel_case("LogicSetsSymbols", Vec2::new(-180.0, 0.0), true, dpi);
        run_wheel_case("Fractions", Vec2::new(0.0, -180.0), false, dpi);
    }
}

#[test]
fn modern_theme_applies_zero_hover_expansion_radii_and_tinted_sidebar_selection() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        let tokens = ThemeTokens::for_mode(dark_mode);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.enable_accesskit();
        ctx.set_theme(theme);

        let mut app = crate::app::tests::helpers::app();
        let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

        // Selected sidebar category ("Fractions") displays tinted-accent surface and matching icon tint.
        let fractions_tex = app
            .ui_icon_texture_id(palette::ui_group("Fractions").unwrap().icons[0])
            .expect("Fractions sidebar texture");
        assert!(out.shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(rect_shape) if rect_shape.fill == tokens.selected_bg && rect_shape.stroke == Stroke::NONE)));
        assert!(out.shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.brush.as_ref().is_some_and(|brush| brush.fill_texture_id == fractions_tex)
                    && rect_shape.fill == tokens.selected_fg)));

        assert!(out.shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Text(text)
                if text.galley.text() == "Fractions & Radicals"
                    && text.fallback_color == tokens.selected_fg)));

        let scripts_rect = accessible_button_rect(&out, "Scripts");
        assert!(!out.shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(shape) if shape.brush.is_none()
                && shape.rect == scripts_rect && shape.fill != Color32::TRANSPARENT)));
        let hovered_sidebar = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(scripts_rect.center())],
        );
        assert!(hovered_sidebar
            .shapes
            .iter()
            .any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(shape) if shape.rect == scripts_rect
                && shape.fill == tokens.control_hover_bg)));

        // Primary Save button uses primary_bg at rest, primary_hover_bg on hover without growing, and disabled fill when disabled.
        let save_pos = find_text_center(&out, |text| text == "Save PNG");
        let save_rest = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.primary_bg
                        && rect_shape.rect.contains(save_pos) =>
                {
                    Some((rect_shape.rect, rect_shape.corner_radius))
                }
                _ => None,
            })
            .expect("Save button rest rect");
        assert_eq!(
            save_rest.1,
            egui::CornerRadius {
                nw: theme::RADIUS_CONTROL,
                sw: theme::RADIUS_CONTROL,
                ..egui::CornerRadius::ZERO
            }
        );

        let hover_out =
            run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(save_pos)]);
        let save_hover = hover_out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.primary_hover_bg
                        && rect_shape.rect.contains(save_pos) =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("Save button hover rect");
        assert_eq!(save_hover, save_rest.0);

        // Disabled Save button suppresses primary/hover blue emphasis.
        app.source.draft_dirty = true;
        let disabled_out =
            run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(save_pos)]);
        assert!(disabled_out
            .shapes
            .iter()
            .any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.rect.contains(save_pos)
                    && rect_shape.fill != tokens.primary_bg
                    && rect_shape.fill != tokens.primary_hover_bg)));
        app.source.draft_dirty = false;

        // Settings zoom slider shares CONTROL_CORNER_RADIUS (no 4px override).
        app.navigation.tab = AppTab::Settings;
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let style = ctx.style_of(theme);
        assert_eq!(
            style.visuals.widgets.inactive.corner_radius,
            theme::CONTROL_CORNER_RADIUS
        );
        assert_eq!(style.visuals.widgets.hovered.expansion, 0.0);
    }
}

#[test]
fn sidebar_and_palette_icons_render_at_uniform_base_em_scale() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "Scripts".into();
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

    for group in palette::UI_GROUPS.iter() {
        for &icon_name in group.icons.iter().take(1) {
            let tex = app
                .ui_icon_texture_id(icon_name)
                .unwrap_or_else(|| panic!("missing sidebar icon {icon_name}"));
            let rect = out
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape
                            .brush
                            .as_ref()
                            .is_some_and(|brush| brush.fill_texture_id == tex) =>
                    {
                        Some(rect_shape.rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing painted sidebar icon {icon_name}"));
            assert!((rect.width() - SIDEBAR_CATEGORY_ICON_SIZE).abs() <= 0.5);
            assert!((rect.height() - SIDEBAR_CATEGORY_ICON_SIZE).abs() <= 0.5);
            let tile_rect = accessible_button_rect(&out, group.label);
            assert!((tile_rect.width() - (SIDEBAR_WIDTH - 2.0 * theme::SPACE_LG)).abs() <= 0.5);
            assert!((tile_rect.height() - SIDEBAR_BUTTON_HEIGHT).abs() <= 0.5);
        }
    }

    let scripts_items = palette::items_for_ui_group("Scripts");
    let scripts_atlas = app
        .palette
        .palette_atlas
        .as_ref()
        .expect("shared palette atlas");
    let first_h = scripts_atlas.entries[scripts_items[0].2].display_size.y;
    let second_h = scripts_atlas.entries[scripts_items[1].2].display_size.y;
    assert!(first_h <= 26.0 && second_h <= 26.0);
    assert!((first_h - second_h).abs() <= 2.0);

    // Verify palette button frames share uniform 46x32 dimensions.
    let scripts_tex = scripts_atlas.texture.id();
    let icon_rects: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == scripts_tex) =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .collect();
    assert!(!icon_rects.is_empty());
    let first_icon = icon_rects[0];
    let button_rect = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape.brush.is_none()
                    && rect_shape.rect.contains(first_icon.center())
                    && (rect_shape.rect.width() - PALETTE_BUTTON_SIZE.x).abs() < 1.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("palette tile rect");
    assert!((button_rect.width() - PALETTE_BUTTON_SIZE.x).abs() < 1.0);
    assert!((button_rect.height() - PALETTE_BUTTON_SIZE.y).abs() < 1.0);
}

#[test]
fn palette_panel_uses_panel_bg_with_overlay_opacity_and_bottom_divider() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let img = egui::ColorImage::filled([32, 32], Color32::from_rgb(40, 120, 210));
    app.background.background_texture =
        Some(ctx.load_texture("bg-palette-panel", img, egui::TextureOptions::LINEAR));

    // At the minimum window size in Solid mode, palette panel sits at y=0..PALETTE_HEIGHT with 8px top/bottom
    // padding and Equation Canvas begins 8px below the palette divider.
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_theme(theme);
        app.persisted.background_mode = BackgroundMode::Solid;
        let out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
        let tokens = ThemeTokens::for_mode(dark);
        let pal = app.active_canvas_palette(dark);

        let palette_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.panel_bg
                        && (rect_shape.rect.height() - PALETTE_HEIGHT).abs() < 0.01
                        && rect_shape.rect.width() > 800.0 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("top palette chrome panel fill");
        assert!((palette_rect.top() - 0.0).abs() <= 0.5);

        let canvas_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == pal.bg
                        && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && rect_shape.rect.width() > 500.0
                        && rect_shape.rect.height() > LATEX_INPUT_HEIGHT + 1.0 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("equation canvas frame");
        assert!(
            (canvas_rect.top() - palette_rect.bottom() - CONTENT_PADDING as f32).abs() <= 1.0,
            "expected 8px clearance below palette divider: palette={palette_rect:?}, canvas={canvas_rect:?}"
        );
        let latex_frame_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == pal.bg
                        && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && (rect_shape.rect.height() - LATEX_INPUT_HEIGHT).abs() <= 1.0 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("latex frame rect");
        let footer_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.panel_bg
                        && (rect_shape.rect.height() - 56.0).abs() < 0.01 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("footer panel rect");
        let canvas_to_latex_gap = latex_frame_rect.top() - canvas_rect.bottom();
        let latex_to_footer_gap = footer_rect.top() - latex_frame_rect.bottom();
        assert!(
            (canvas_to_latex_gap - latex_to_footer_gap).abs() <= 0.5
                && (canvas_to_latex_gap - CONTENT_PADDING as f32).abs() <= 0.5,
            "expected equal 8px gaps around LaTeX box: canvas_to_latex={canvas_to_latex_gap}, latex_to_footer={latex_to_footer_gap}"
        );

        let atlas_tex = app
            .palette
            .palette_atlas
            .as_ref()
            .expect("palette atlas")
            .texture
            .id();
        let tile_bounds = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == atlas_tex) =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .fold(Rect::NOTHING, |acc, rect| acc.union(rect));
        assert!(tile_bounds.is_positive());
        assert!(
            tile_bounds.top() - palette_rect.top() >= CONTENT_PADDING as f32 - 0.5,
            "palette tiles need top padding inside chrome panel"
        );
        assert!(
            palette_rect.bottom() - tile_bounds.bottom() >= CONTENT_PADDING as f32 - 0.5,
            "palette tiles need bottom padding inside chrome panel"
        );

        assert!(out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == tokens.border
                    && (points[0].y - points[1].y).abs() < 0.01
                    && (points[0].y - (palette_rect.max.y - 0.5)).abs() < 0.5
                    && (points[0].x - palette_rect.min.x).abs() < 0.5
                    && (points[1].x - palette_rect.max.x).abs() < 0.5
        )));

        // Typing an incomplete LaTeX draft disables tiles without dimming the palette panel chrome fill.
        app.source.draft_dirty = true;
        let draft_out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
        assert!(draft_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == tokens.panel_bg
                    && (rect_shape.rect.height() - PALETTE_HEIGHT).abs() < 0.01
                    && rect_shape.rect.width() > 800.0
        )));
        app.source.draft_dirty = false;

        // In Image mode, palette panel_bg scales translucency with Overlay opacity just like sidebar/footer.
        app.persisted.background_mode = BackgroundMode::Image;
        for opacity in [0.38_f32, 0.70_f32, 1.0_f32] {
            app.persisted.background_opacity = opacity;
            let image_out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
            let expected_panel_bg =
                ThemeTokens::for_mode_with_background_and_accent(dark, true, opacity, None)
                    .panel_bg;
            assert!(
                image_out.shapes.iter().any(|clipped| matches!(
                    &clipped.shape,
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.fill == expected_panel_bg
                            && (rect_shape.rect.height() - PALETTE_HEIGHT).abs() < 0.01
                            && rect_shape.rect.width() > 800.0
                )),
                "palette panel must track Overlay opacity={opacity}"
            );
        }
        app.persisted.background_mode = BackgroundMode::Solid;
    }
}
