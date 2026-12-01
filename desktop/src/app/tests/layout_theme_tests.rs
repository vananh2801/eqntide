use super::super::*;
use super::helpers::*;
use crate::settings::ThemeMode;
use crate::theme;
use eframe::egui::{Color32, Stroke};
use eqntide::MathNode;

#[test]
fn fixed_layout_keeps_save_and_source_visible_across_sizes_and_themes() {
    for office in [false, true] {
        for size in [
            Vec2::from(MIN_WINDOW_SIZE),
            Vec2::new(1100.0, 650.0),
            Vec2::new(1440.0, 900.0),
        ] {
            for theme in [egui::Theme::Light, egui::Theme::Dark] {
                let mut app = super::helpers::app();
                app.bridge_ready = true;
                app.latex = "source-marker".into();
                if office {
                    app.session = Some("office".into());
                }
                let ctx = egui::Context::default();
                ThemeTokens::apply_style(&ctx);
                ctx.set_theme(theme);
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                // Run twice to cover initial panel sizing and the settled layout.
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| app.draw_shell(ui),
                    );
                    output.textures_delta.clear();
                    let label = if office {
                        "Save & Return to Document"
                    } else {
                        "Save MathML"
                    };
                    for text in [
                        label,
                        "source-marker",
                        "MathType",
                        "OMML",
                        "Font size",
                        "Zoom",
                    ] {
                        let shape = output
                            .shapes
                            .iter()
                            .find(|clipped| {
                                matches!(&clipped.shape, egui::Shape::Text(text_shape)
                                    if text_shape.galley.text() == text)
                            })
                            .unwrap_or_else(|| panic!("missing {text} at {size:?}"));
                        let rect = shape.shape.visual_bounding_rect();
                        if text != "source-marker" {
                            let save = output
                                .shapes
                                .iter()
                                .find(|clipped| {
                                    matches!(&clipped.shape, egui::Shape::Text(text_shape)
                                        if text_shape.galley.text() == label)
                                })
                                .unwrap();
                            assert!(
                                (rect.center().y - save.shape.visual_bounding_rect().center().y)
                                    .abs()
                                    <= 3.0,
                                "footer control {text} must share the save row"
                            );
                        }
                        if text == "source-marker" {
                            let pal = app.active_canvas_palette(theme == egui::Theme::Dark);
                            for painted in &output.shapes {
                                if let egui::Shape::Rect(frame) = &painted.shape {
                                    if frame.fill == pal.bg
                                        && frame.stroke == Stroke::NONE
                                        && frame.corner_radius == theme::SURFACE_CORNER_RADIUS
                                        && frame.rect.width() > 100.0
                                    {
                                        assert!(
                                            (frame.rect.top()
                                                - CONTENT_PADDING as f32
                                                - PALETTE_HEIGHT)
                                                .abs()
                                                <= 1.0,
                                            "palette must reserve three rows at every size"
                                        );
                                        let source = ctx
                                            .read_response(egui::Id::unique("latex-source"))
                                            .unwrap()
                                            .rect;
                                        assert!(
                                            (frame.rect.left() - source.left()).abs() <= 1.0,
                                            "left edges: canvas {:?}, source {:?}",
                                            frame.rect,
                                            source
                                        );
                                        assert!(
                                            (frame.rect.right() - source.right()).abs() <= 1.0,
                                            "right edges: canvas {:?}, source {:?}",
                                            frame.rect,
                                            source
                                        );
                                        assert!(
                                            frame.rect.bottom() <= rect.top(),
                                            "canvas {:?} covers source {:?} at {:?}",
                                            frame.rect,
                                            rect,
                                            size
                                        );
                                    }
                                }
                            }
                        }
                        assert!(screen.contains_rect(rect), "{text}: {rect:?} at {size:?}");
                        assert!(
                            shape.clip_rect.contains_rect(rect),
                            "{text} clipped: {rect:?} by {:?}",
                            shape.clip_rect
                        );
                    }
                    let save_center_y = find_text_center(&output, |text| text == label).y;
                    for icon_name in ["arrow-back-up", "arrow-forward-up"] {
                        let tex_id = app
                            .ui_icon_texture_id(icon_name)
                            .unwrap_or_else(|| panic!("missing footer icon {icon_name}"));
                        let icon_rect = output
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
                            .unwrap_or_else(|| panic!("missing painted footer icon {icon_name}"));
                        assert!(
                            (icon_rect.center().y - save_center_y).abs() <= 3.0,
                            "footer icon {icon_name} must share the save row"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn symbol_buttons_use_at_most_three_rows_even_during_startup_resize() {
    for dpi in [1.0, 1.25, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(dpi);
        let mut app = super::helpers::app();
        app.category = "Symbols".into();
        for width in [960.0, MIN_WINDOW_SIZE[0], 1100.0] {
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
                if width >= MIN_WINDOW_SIZE[0] {
                    let count = palette::PALETTE
                        .iter()
                        .filter(|(group, _, _)| *group == "Symbols")
                        .count();
                    assert_eq!(
                        images.len(),
                        count,
                        "every symbol must fit at the minimum width"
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
        let mut app = super::helpers::app();
        for group in palette::UI_GROUPS {
            if group.id == palette::RECENT_GROUP {
                continue;
            }
            app.category = group.id.into();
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
                    let batch = output
                        .shapes
                        .iter()
                        .find(|clipped| {
                            matches!(&clipped.shape, egui::Shape::Text(text_shape)
                                if text_shape.galley.text() == "Batch DOCX")
                        })
                        .unwrap();
                    assert!(
                        batch
                            .clip_rect
                            .contains_rect(batch.shape.visual_bounding_rect()),
                        "{}",
                        group.id
                    );
                }
            }
        }
    }
}

#[test]
fn all_sidebar_categories_and_batch_stay_visible_without_scrolling() {
    for dpi in [1.0, 1.25, 1.5] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(dpi);
        let mut app = super::helpers::app();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        output.textures_delta.clear();
        let sidebar_tex_ids: std::collections::HashSet<_> = palette::UI_GROUPS
            .iter()
            .flat_map(|group| group.icons.iter().copied())
            .map(|icon_name| {
                app.ui_icon_texture_id(icon_name)
                    .unwrap_or_else(|| panic!("missing sidebar icon {icon_name}"))
            })
            .collect();
        let expected_icon_count: usize = palette::UI_GROUPS
            .iter()
            .map(|group| group.icons.len())
            .sum();
        let icon_rects: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Rect(rect_shape) = &shape.shape {
                    if rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| sidebar_tex_ids.contains(&brush.fill_texture_id))
                    {
                        return Some((rect_shape.rect, shape.clip_rect));
                    }
                }
                None
            })
            .collect();
        assert_eq!(
            icon_rects.len(),
            expected_icon_count,
            "all {expected_icon_count} category icons must render at DPI {dpi}"
        );
        for (rect, clip) in icon_rects {
            assert!(
                clip.contains_rect(rect),
                "category icon {rect:?} clipped by {clip:?} at DPI {dpi}"
            );
        }
        for nav in ["Batch DOCX", "Settings", "About"] {
            let (rect, clip) = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text_shape) if text_shape.galley.text() == nav => {
                        Some((shape.shape.visual_bounding_rect(), shape.clip_rect))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing sidebar button {nav}"));
            assert!(
                clip.contains_rect(rect),
                "{nav} clipped at minimum window size"
            );
        }
    }
}

#[test]
fn startup_resize_corrects_undersized_native_and_wayland_viewports() {
    for wayland in [false, true] {
        for (size, maximized, monitor, expected) in [
            (
                Vec2::new(960.0, 540.0),
                false,
                Vec2::new(1600.0, 900.0),
                Some(Vec2::from(MIN_WINDOW_SIZE)),
            ),
            (
                Vec2::new(1100.0, 650.0),
                false,
                Vec2::new(1600.0, 900.0),
                None,
            ),
            (
                Vec2::new(960.0, 540.0),
                true,
                Vec2::new(1600.0, 900.0),
                None,
            ),
            (
                Vec2::new(900.0, 600.0),
                false,
                Vec2::new(900.0, 600.0),
                None,
            ),
        ] {
            let ctx = egui::Context::default();
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            let mut input = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let viewport = input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
            viewport.inner_rect = (!wayland).then_some(rect);
            viewport.monitor_size = Some(monitor);
            viewport.maximized = Some(maximized);
            let mut output = ctx.run_ui(input, |ui| App::enforce_window_minimum(ui.ctx()));
            output.textures_delta.clear();
            let requested = output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .find_map(|cmd| {
                    if let egui::ViewportCommand::InnerSize(inner_size) = cmd {
                        Some(*inner_size)
                    } else {
                        None
                    }
                });
            assert_eq!(requested, expected, "Wayland fallback: {wayland}");
        }
    }
}

#[test]
fn canvas_scrolls_only_for_formula_overflow_across_dpi_changes() {
    for dpi in [1.0, 1.25, 1.5, 2.0] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_pixels_per_point(dpi);
        let mut app = super::helpers::app();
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
                let scale = app.zoom * 96.0 / 72.0;
                preview.preview.width_pt = (full_size.x - 12.0 - 4.0) / scale;
                preview.preview.height_pt = (full_size.y - 20.0 - 4.0) / scale;
            }
            app.rendered = Some(Rendered {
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
fn sidebar_batch_and_back_preserve_unsaved_equation() {
    let mut app = super::helpers::app();
    app.editor.insert_text("x");
    app.mark_canvas_changed();
    let before = app.editor.math();
    let source = app.latex.clone();
    let ctx = egui::Context::default();
    for (label, expected_tab) in [("Batch DOCX", 1), ("Back", 0)] {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        let pos = output
            .shapes
            .iter()
            .find_map(|clipped| {
                if let egui::Shape::Text(text_shape) = &clipped.shape {
                    if text_shape.galley.text() == label {
                        return Some(clipped.shape.visual_bounding_rect().center());
                    }
                }
                None
            })
            .unwrap();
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
        assert_eq!(app.tab, expected_tab);
        assert_eq!(app.editor.math(), before);
        assert_eq!(app.latex, source);
        assert!(app.is_dirty());
    }
}

#[test]
fn palette_icons_use_theme_contrast_and_physical_dpi() {
    let mut app = super::helpers::app();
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
        let atlas = app.palette_atlas.as_ref().expect("shared palette atlas");
        assert_eq!(atlas.texture.size(), [2016, 1232]);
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
fn sidebar_settings_and_about_tabs_work_and_toggle_theme() {
    let mut app = super::helpers::app();
    let ctx = egui::Context::default();
    ctx.set_theme(egui::Theme::Dark);

    // Open Settings from sidebar
    for (label, expected_tab) in [("Settings", 2), ("Back", 0), ("About", 3), ("Back", 0)] {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        output.textures_delta.clear();
        let pos = output
            .shapes
            .iter()
            .find_map(|clipped| {
                if let egui::Shape::Text(text_shape) = &clipped.shape {
                    if text_shape.galley.text() == label {
                        return Some(clipped.shape.visual_bounding_rect().center());
                    }
                }
                None
            })
            .unwrap_or_else(|| panic!("missing button {label}"));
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
        assert_eq!(app.tab, expected_tab);
    }

    // Verify About displays logo, version, author, and GitHub link
    app.tab = 3;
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
    assert!(texts
        .iter()
        .any(|text| text == env!("CARGO_PKG_REPOSITORY")));
    assert!(app.logo_texture.is_some());

    // Verify Settings switches theme from Dark -> Light via selectable Light/Dark buttons
    app.tab = 2;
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
    app.background_mode = BackgroundMode::Image;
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
fn sidebar_icons_load_48px_textures_and_tint_across_themes() {
    let mut app = super::helpers::app();
    let ctx = egui::Context::default();
    for dpi in [1.0, 2.0] {
        ctx.set_pixels_per_point(dpi);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_shell(ui));
        out.textures_delta.clear();
        for group in palette::UI_GROUPS {
            for &icon_name in group.icons {
                let handle = app
                    .ui_icons
                    .get(icon_name)
                    .unwrap_or_else(|| panic!("missing texture for {icon_name}"));
                assert_eq!(handle.size(), [48, 48]);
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
fn recent_palette_tracks_mru_without_duplicates_and_renders() {
    let mut app = super::helpers::app();
    let ctx = egui::Context::default();
    assert_eq!(app.category, palette::DEFAULT_GROUP);
    assert!(app.recent_palette.is_empty());

    app.category = palette::RECENT_GROUP.into();
    let mut empty_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            ..Default::default()
        },
        |ui| app.draw_shell(ui),
    );
    empty_out.textures_delta.clear();
    assert!(empty_out
        .shapes
        .iter()
        .any(|clipped| matches!(&clipped.shape,
        egui::Shape::Text(text_shape) if text_shape.galley.text().contains("Click any symbol"))));

    app.category = "Fractions".into();
    let mut frac_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            ..Default::default()
        },
        |ui| app.draw_shell(ui),
    );
    frac_out.textures_delta.clear();
    let frac_tex = app
        .palette_atlas
        .as_ref()
        .expect("shared palette atlas")
        .texture
        .id();
    let first_pos = frac_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == frac_tex) =>
            {
                Some(rect_shape.rect.center())
            }
            _ => None,
        })
        .expect("fraction palette button");

    ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            events: vec![
                egui::Event::PointerMoved(first_pos),
                egui::Event::PointerButton {
                    pos: first_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: first_pos,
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
    assert_eq!(app.recent_palette.len(), 1);
    let first_source = app.recent_palette[0];

    app.record_recent_palette(r"\alpha");
    app.record_recent_palette(first_source);
    assert_eq!(app.recent_palette, vec![first_source, r"\alpha"]);

    app.category = palette::RECENT_GROUP.into();
    let mut recent_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            ..Default::default()
        },
        |ui| app.draw_shell(ui),
    );
    recent_out.textures_delta.clear();
    let recent_tex = app
        .palette_atlas
        .as_ref()
        .expect("shared palette atlas")
        .texture
        .id();
    let rendered_recent = recent_out
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(&clipped.shape, egui::Shape::Rect(rect_shape)
                if rect_shape.brush.as_ref().is_some_and(|brush| brush.fill_texture_id == recent_tex))
        })
        .count();
    assert_eq!(rendered_recent, 2);
}

#[test]
fn palette_scrolls_horizontally_with_either_wheel_axis() {
    fn run_wheel_case(category: &str, wheel_delta: Vec2, expected_overflow: bool, dpi: f32) {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_pixels_per_point(dpi);
        let mut app = super::helpers::app();
        app.category = category.into();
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

        let atlas = app.palette_atlas.as_ref().expect("shared palette atlas");
        let palette_tex = atlas.texture.id();
        let category_items = palette::items_for_ui_group(category, &[]);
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
        ctx.set_theme(theme);

        let mut app = super::helpers::app();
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

        // Primary Save button uses primary_bg at rest, primary_hover_bg on hover without growing, and disabled fill when disabled.
        let save_pos = find_text_center(&out, |text| text == "Save MathML");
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
        assert_eq!(save_rest.1, theme::CONTROL_CORNER_RADIUS);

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
        app.draft_dirty = true;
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
        app.draft_dirty = false;

        // Settings zoom slider shares CONTROL_CORNER_RADIUS (no 4px override).
        app.tab = 2;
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
fn ayu_canvas_surfaces_adapt_by_theme_and_hide_preset_pickers_in_settings() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    app.load_math("<math><mi>x</mi></math>", None, None);

    // Render preview texture for ink verification.
    let (mask, preview) =
        eqntide::render::render_interactive_alpha_scaled(&app.editor.math(), CANVAS_FONT_PT, 1.0)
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
    app.texture = Some(ctx.load_texture("eq-test", img, egui::TextureOptions::LINEAR));
    app.rendered = Some(Rendered {
        placeholders: Vec::new(),
        preview,
        image: egui::ColorImage::filled([1, 1], Color32::WHITE),
    });
    app.requested_key = app.render_key;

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
    let tex_id = app.texture.as_ref().unwrap().id();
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
    app.tab = 2;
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
fn sidebar_and_palette_icons_render_at_uniform_base_em_scale() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    app.category = "Scripts".into();
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

    for group in palette::UI_GROUPS {
        for &icon_name in group.icons {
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
            let tile_rect = out
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect_shape)
                        if rect_shape.brush.is_none()
                            && rect_shape.rect.contains(rect.center())
                            && rect_shape.rect.height() <= 40.0 =>
                    {
                        Some(rect_shape.rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing sidebar category tile for {icon_name}"));
            assert!((tile_rect.width() - 58.0).abs() <= 0.5);
            assert!((tile_rect.height() - SIDEBAR_BUTTON_HEIGHT).abs() <= 0.5);
        }
    }

    let scripts_items = palette::items_for_ui_group("Scripts", &[]);
    let scripts_atlas = app.palette_atlas.as_ref().expect("shared palette atlas");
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
fn button_height_tiers_align_footer_tabs_and_compact_controls() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    app.category = "MatricesAndBoxes".into();
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);

    let button_rect_in = |frame: &egui::FullOutput, label: &str| -> Rect {
        let pos = find_text_center(frame, |text| text == label);
        frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.brush.is_none()
                        && rect_shape.rect.contains(pos)
                        && rect_shape.rect.height() <= 40.0 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing button rect for {label}"))
    };

    let icon_button_rect = |frame: &egui::FullOutput, app: &App, icon_name: &str| -> Rect {
        let tex = app
            .ui_icon_texture_id(icon_name)
            .unwrap_or_else(|| panic!("missing icon texture {icon_name}"));
        let pos = frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == tex) =>
                {
                    Some(rect_shape.rect.center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing painted icon {icon_name}"));
        frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.brush.is_none()
                        && rect_shape.rect.contains(pos)
                        && rect_shape.rect.height() <= 40.0 =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing button rect for icon {icon_name}"))
    };

    // Footer standard buttons and DragValue share BUTTON_HEIGHT (30px) and vertical centerline.
    let mt_rect = button_rect_in(&out, "MathType");
    let omml_rect = button_rect_in(&out, "OMML");
    let save_rect = button_rect_in(&out, "Save MathML");
    let undo_rect = icon_button_rect(&out, &app, "arrow-back-up");
    let redo_rect = icon_button_rect(&out, &app, "arrow-forward-up");
    assert!((mt_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);
    assert!((omml_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);
    assert!((omml_rect.left() - mt_rect.right() - theme::SPACE_MD).abs() <= 0.5);
    assert!((mt_rect.center().y - save_rect.center().y).abs() <= 0.5);
    assert!((omml_rect.center().y - save_rect.center().y).abs() <= 0.5);
    assert!((save_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);
    assert!((undo_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);
    assert!((redo_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);

    // Sidebar navigation tabs share SIDEBAR_TAB_HEIGHT == BUTTON_HEIGHT (30px).
    assert_eq!(theme::SIDEBAR_TAB_HEIGHT, theme::BUTTON_HEIGHT);
    for tab_label in ["Batch DOCX", "Settings", "About"] {
        let tab_rect = button_rect_in(&out, tab_label);
        assert!((tab_rect.height() - theme::SIDEBAR_TAB_HEIGHT).abs() <= 0.5);
    }

    // Scroll the overflowing MatricesAndBoxes palette to expose the trailing matrix tool block.
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(Pos2::new(360.0, 48.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -10_000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let mut dots_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    for _ in 0..3 {
        dots_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    }

    // Matrix row/col controls sit in a 2x2 grid below Custom matrix at the shared palette tile height.
    for matrix_label in ["+ row", "− row", "+ col", "− col"] {
        let rect = button_rect_in(&dots_out, matrix_label);
        assert!(
            (rect.height() - super::super::palette_ribbon::MATRIX_ACTION_BUTTON_HEIGHT).abs()
                <= 0.5
        );
        assert!((rect.height() - super::super::PALETTE_BUTTON_SIZE.y).abs() <= 0.5);
    }

    // Custom Matrix button sits on top of the trailing tool block at the same row height and opens MatrixDialog.
    let custom_rect = button_rect_in(&dots_out, "Custom");
    assert!(
        (custom_rect.width() - super::super::palette_ribbon::MATRIX_TOOL_BLOCK_WIDTH).abs() <= 0.5
    );
    assert!(
        (custom_rect.height() - super::super::palette_ribbon::MATRIX_CUSTOM_BUTTON_HEIGHT).abs()
            <= 0.5
    );
    assert!((custom_rect.height() - super::super::PALETTE_BUTTON_SIZE.y).abs() <= 0.5);
    assert!(app.matrix_dialog.is_none());
    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(custom_rect.center()));
    assert!(app.matrix_dialog.is_some());
}

#[test]
fn multiline_latex_scrolls_within_bounds_without_canvas_overlap() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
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
                        && rect_shape.rect.width() > 100.0 =>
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
                        && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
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
    assert!(app.latex.is_empty());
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
    assert_eq!(hint_font, egui::FontId::monospace(app.latex_font_pt));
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
    let save_center = find_text_center(&out, |text| text == "Save MathML");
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

    app.latex.clear();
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
        for tab in [2, 3] {
            let ctx = egui::Context::default();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(theme);
            ctx.style_mut_of(theme, |style| style.animation_time = 0.0);
            let mut app = super::helpers::app();
            app.tab = tab;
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
                "{theme:?} tab {tab}: {track:?} -> {hovered_tracks:?}"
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
    let mut app = super::helpers::app();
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
    let settings_btn = find_text_center(&editor_out, |text| text == "Settings");
    let _ = run_frame(&mut app, click_events(settings_btn));
    assert_eq!(app.tab, 2);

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
    assert_eq!(app.tab, 0);
    let editor_back_out = run_frame(&mut app, vec![]);

    let about_btn = find_text_center(&editor_back_out, |text| text == "About");
    let about_first_frame = run_frame(&mut app, click_events(about_btn));
    assert_eq!(app.tab, 3);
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
fn about_card_spans_full_central_panel_width() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let mut app = super::helpers::app();
    app.tab = 3;

    for width in [MIN_WINDOW_SIZE[0], 1400.0] {
        let size = Vec2::new(width, MIN_WINDOW_SIZE[1]);
        let _ = run_ui_pass_sized(&ctx, &mut app, size);
        let out = run_ui_pass_sized(&ctx, &mut app, size);
        let expected_width = width - 2.0 * theme::SPACE_LG;
        let expected_title = format!("EqnTide {}", crate::version::app_version());
        let cards = card_rects_for_section_titles(&out, tokens, &[expected_title.as_str()]);
        let rect = cards[0];
        assert!(
            rect.width() >= expected_width - 24.0 && rect.width() <= expected_width + 0.5,
            "About card width {} did not match panel width {} (rect={rect:?})",
            rect.width(),
            expected_width
        );
        assert!(
            (rect.left() - theme::SPACE_LG).abs() <= 1.0,
            "About card left {} misaligned at width {width}",
            rect.left()
        );
        let github_pos = find_text_center(&out, |text| text == env!("CARGO_PKG_REPOSITORY"));
        assert!(
            rect.contains(github_pos),
            "About metadata grid should sit inside full-width card {rect:?}"
        );
        let logo_tex = app.logo_texture.as_ref().expect("about logo texture").id();
        let logo_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == logo_tex) =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("about logo rect");
        let title_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == expected_title => {
                    Some(clipped.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("about title rect");
        let desc_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape)
                    if text_shape
                        .galley
                        .text()
                        .starts_with("Bidirectional math equation") =>
                {
                    Some(clipped.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("about desc rect");
        let text_mid_y = (title_rect.top() + desc_rect.bottom()) * 0.5;
        assert!(
            (text_mid_y - logo_rect.center().y).abs() <= 2.5,
            "about header text ({text_mid_y}) should align vertically with logo ({})",
            logo_rect.center().y
        );
    }
}

#[test]
fn desktop_ui_views_render_assigned_tabler_icons() {
    let assert_painted = |app: &App, out: &egui::FullOutput, icon: &str, tint: Color32| {
        let tex = app
            .ui_icon_texture_id(icon)
            .unwrap_or_else(|| panic!("missing icon texture {icon}"));
        assert!(
            out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape) => {
                    rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == tex)
                        && rect_shape.fill == tint
                }
                _ => false,
            }),
            "expected painted icon {icon} with tint {tint:?}"
        );
    };

    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let tokens = ThemeTokens::for_mode(theme == egui::Theme::Dark);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);
        let mut app = super::helpers::app();

        // Editor view: sidebar tabs + Undo/Redo.
        let editor_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        for icon in [
            "file-type-docx",
            "settings",
            "info-circle",
            "arrow-back-up",
            "arrow-forward-up",
        ] {
            assert_painted(&app, &editor_out, icon, tokens.text_primary);
        }

        // Batch DOCX view (empty drop-zone + buttons).
        app.tab = 1;
        let batch_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        for icon in ["chevron-left", "file", "folder"] {
            assert_painted(&app, &batch_out, icon, tokens.text_primary);
        }
        assert_painted(
            &app,
            &batch_out,
            "arrows-left-right",
            tokens
                .text_primary
                .gamma_multiply(ctx.style_of(theme).visuals.disabled_alpha()),
        );

        // Settings view.
        app.tab = 2;
        let settings_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_painted(&app, &settings_out, "chevron-left", tokens.text_primary);

        // About view.
        app.tab = 3;
        let about_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_painted(&app, &about_out, "chevron-left", tokens.text_primary);
        for icon in ["user", "license", "brand-github"] {
            assert_painted(&app, &about_out, icon, tokens.text_muted);
        }
    }
}

#[test]
fn panel_dividers_draw_over_opaque_fills_and_clear_color_matches_theme() {
    let base_app = super::helpers::app();
    let light_tokens = ThemeTokens::for_mode(false);
    let dark_tokens = ThemeTokens::for_mode(true);
    assert_eq!(
        eframe::App::clear_color(&base_app, &egui::Visuals::light()),
        light_tokens.app_bg.to_normalized_gamma_f32()
    );
    assert_eq!(
        eframe::App::clear_color(&base_app, &egui::Visuals::dark()),
        dark_tokens.app_bg.to_normalized_gamma_f32()
    );

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    app.persisted.theme = ThemeMode::Light;
    ctx.set_theme(egui::Theme::Light);
    let out = run_ui_pass_sized(&ctx, &mut app, Vec2::new(1100.0, 650.0));

    // Palette panel, CentralPanel (app_bg), app-footer, and app-status meet flush while divider lines draw over opaque fills.
    let mut central_min_y = None;
    let mut central_max_y = None;
    let mut palette_rect = None;
    let mut footer_min_y = None;
    let mut status_min_y = None;
    let mut status_stroke = None;
    let mut central_idx = None;
    let mut palette_divider_idx = None;
    let mut status_divider_idx = None;
    let mut footer_divider_idx = None;
    let mut sidebar_divider_idx = None;
    for (idx, clipped) in out.shapes.iter().enumerate() {
        match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == light_tokens.app_bg && rect_shape.rect.width() > 800.0 =>
            {
                central_min_y = Some(rect_shape.rect.min.y);
                central_max_y = Some(rect_shape.rect.max.y);
                central_idx = Some(idx);
            }
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == light_tokens.panel_bg
                    && (rect_shape.rect.height() - PALETTE_HEIGHT).abs() < 0.01
                    && rect_shape.rect.width() > 800.0 =>
            {
                palette_rect = Some(rect_shape.rect);
            }
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == light_tokens.panel_bg
                    && (rect_shape.rect.height() - 56.0).abs() < 0.01 =>
            {
                footer_min_y = Some(rect_shape.rect.min.y);
            }
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == light_tokens.panel_bg
                    && (rect_shape.rect.height() - 32.0).abs() < 0.01
                    && rect_shape.rect.width() > 800.0 =>
            {
                status_min_y = Some(rect_shape.rect.min.y);
                status_stroke = Some(rect_shape.stroke);
            }
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == light_tokens.border && stroke.width == 1.0 =>
            {
                if (points[0].y - points[1].y).abs() < 0.01 && (points[1].x - points[0].x) > 800.0 {
                    if status_min_y
                        .is_some_and(|status_y| (points[0].y - (status_y + 0.5)).abs() < 0.5)
                    {
                        status_divider_idx = Some(idx);
                    } else if palette_rect
                        .is_some_and(|pal_rect| (points[0].y - (pal_rect.max.y - 0.5)).abs() < 0.5)
                    {
                        palette_divider_idx = Some(idx);
                    } else {
                        footer_divider_idx = Some(idx);
                    }
                } else if (points[0].x - points[1].x).abs() < 0.01
                    && (points[1].y - points[0].y) > 500.0
                {
                    sidebar_divider_idx = Some(idx);
                }
            }
            _ => {}
        }
    }
    let palette_rect = palette_rect.expect("palette panel fill");
    let central_min_y = central_min_y.expect("central panel min y");
    let central_max_y = central_max_y.expect("central panel fill");
    let footer_min_y = footer_min_y.expect("footer panel fill");
    assert!((palette_rect.max.y - central_min_y).abs() < 0.01);
    assert!((central_max_y - footer_min_y).abs() < 0.01);
    assert_eq!(status_stroke, Some(Stroke::NONE));
    let central_idx = central_idx.expect("central panel index");
    assert!(palette_divider_idx.expect("palette divider") > central_idx);
    assert!(status_divider_idx.expect("status divider") > central_idx);
    assert!(footer_divider_idx.expect("footer divider") > central_idx);
    assert!(sidebar_divider_idx.expect("sidebar divider") > central_idx);
}

#[test]
fn status_bar_is_quiet_when_idle_or_busy_and_clears_stale_messages_on_edit() {
    use egui::Key;

    // Idle launch has empty status and renders only the static vector bridge indicator dot.
    let mut app = super::helpers::app();
    app.bridge_ready = true;
    assert!(app.status.is_empty());

    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let collect_texts = |out: &egui::FullOutput| -> Vec<String> {
        out.shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) => Some(text_shape.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    };
    let collect_circles = |out: &egui::FullOutput| -> Vec<egui::epaint::CircleShape> {
        out.shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Circle(circle) => Some(*circle),
                _ => None,
            })
            .collect()
    };

    let mut idle_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
    idle_out.textures_delta.clear();
    assert!(collect_texts(&idle_out).is_empty());
    let idle_circles = collect_circles(&idle_out);
    assert_eq!(idle_circles.len(), 1);
    assert_ne!(idle_circles[0].fill, Color32::TRANSPARENT);

    // Busy state does not animate or add "Working…" / spinner shapes in draw_status_bar.
    for profile in [GpuProfile::Native, GpuProfile::Software] {
        app.gpu_profile = profile;
        app.busy = true;
        let mut busy_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        busy_out.textures_delta.clear();
        assert!(collect_texts(&busy_out).is_empty());
        assert_eq!(collect_circles(&busy_out).len(), 1);
        assert_eq!(busy_out.shapes.len(), idle_out.shapes.len());
    }
    app.busy = false;
    app.gpu_profile = GpuProfile::Native;

    // Disconnected bridge renders a hollow stroked circle.
    app.bridge_ready = false;
    let mut disconnected_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
    disconnected_out.textures_delta.clear();
    let disconnected_circles = collect_circles(&disconnected_out);
    assert_eq!(disconnected_circles.len(), 1);
    assert_eq!(disconnected_circles[0].fill, Color32::TRANSPARENT);
    assert!(disconnected_circles[0].stroke.width > 0.0);
    app.bridge_ready = true;

    // Vector readiness dot and status text are vertically centered inside the 32px status bar.
    app.status = "Saved.".into();
    let shell_out = run_ui_pass_sized(&ctx, &mut app, Vec2::new(1100.0, 650.0));
    let status_bar_rect = shell_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if (rect_shape.rect.height() - 32.0).abs() < 0.1
                    && rect_shape.rect.max.y > 640.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("32px bottom status bar rect");
    let status_mid_y = status_bar_rect.center().y;
    let dot_circle = shell_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Circle(circle) if status_bar_rect.contains(circle.center) => Some(*circle),
            _ => None,
        })
        .expect("vector status dot inside status bar");
    let saved_text_mid_y = shell_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == "Saved." => {
                Some(text_shape.pos.y + text_shape.galley.size().y / 2.0)
            }
            _ => None,
        })
        .expect("Saved. status label");
    assert!(
        (dot_circle.center.y - status_mid_y).abs() <= 1.0,
        "dot center y={} vs status mid y={status_mid_y}",
        dot_circle.center.y
    );
    assert!(
        (saved_text_mid_y - status_mid_y).abs() <= 1.5,
        "text mid y={saved_text_mid_y} vs status mid y={status_mid_y}"
    );
    app.status.clear();

    // Routine LaTeX command commit, Escape cancel, and custom matrix insert leave status empty.
    type_canvas(&mut app, r"\alpha");
    canvas_key(&mut app, Key::Enter);
    assert!(app.status.is_empty());

    type_canvas(&mut app, r"\be");
    canvas_key(&mut app, Key::Escape);
    assert!(app.command_input.is_none());
    assert!(app.status.is_empty());

    app.insert_custom_matrix(&MatrixDialog {
        rows: 2,
        columns: 2,
        fence: "none",
    });
    assert!(app.status.is_empty());

    // Subsequent edits clear stale notices like "Saved." or matrix guidance.
    app.status = "Saved.".into();
    type_canvas(&mut app, "x");
    assert!(app.status.is_empty());

    app.status = "Place the caret inside a matrix first.".into();
    app.mark_source_changed(Instant::now());
    assert!(app.status.is_empty());

    app.status = "Saved.".into();
    type_canvas(&mut app, r"\");
    assert!(app.command_input.is_some());
    assert!(app.status.is_empty());
    canvas_key(&mut app, Key::Escape);

    // Office session sets the concise notice after load and clears on the next edit.
    let mut session_app = super::helpers::app();
    session_app.loading_session = Some("office-1".into());
    session_app
        .tx
        .send(Event::Session(
            "office-1".into(),
            Ok(serde_json::json!({
                "state": "waiting",
                "mathml": "<math><mi>x</mi></math>",
            })),
        ))
        .unwrap();
    session_app.process_events(&egui::Context::default());
    assert_eq!(session_app.status, "Office session — Save to return");
    type_canvas(&mut session_app, "+1");
    assert!(session_app.status.is_empty());

    // Failed load_math retains its error message.
    assert!(!session_app.load_math("<math><unclosed>", None, None));
    assert!(session_app.status.contains("Could not load equation"));
}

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
    let mut app = super::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.bridge_ready = true;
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

        app.bridge_ready = true;
        let mut ready_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        ready_out.textures_delta.clear();
        assert_eq!(collect_status_dot(&ready_out).fill, default_tokens.accent);
        assert!(ready_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Text(text_shape)
                if text_shape.galley.text() == "Saved."
                    && text_shape.override_text_color != Some(default_tokens.accent)
        )));

        app.bridge_ready = false;
        let mut off_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        off_out.textures_delta.clear();
        let off_dot = collect_status_dot(&off_out);
        assert_eq!(off_dot.fill, Color32::TRANSPARENT);
        assert_eq!(off_dot.stroke.color, default_tokens.accent);
    }

    app.latex_error = Some("unexpected token".into());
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
    app.latex_error = None;

    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.background_accent.expect("cyan accent seed");
    app.bridge_ready = true;
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        ctx.set_theme(theme);
        let default_tokens = ThemeTokens::for_mode(dark_mode);
        let adaptive_tokens = ThemeTokens::for_mode_with_accent(dark_mode, Some(seed));
        assert_ne!(adaptive_tokens.accent, default_tokens.accent);

        app.background_accent_enabled = true;
        let mut adaptive_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        adaptive_out.textures_delta.clear();
        assert_eq!(
            collect_status_dot(&adaptive_out).fill,
            adaptive_tokens.accent
        );

        app.background_accent_enabled = false;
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
    let mut app = super::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.background_accent.expect("emerald accent seed");

    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let dark_mode = theme == egui::Theme::Dark;
        ctx.set_theme(theme);
        app.background_mode = BackgroundMode::Image;
        app.background_accent_enabled = true;

        let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let adaptive_tokens = ThemeTokens::for_mode_with_accent(dark_mode, Some(seed));
        let default_tokens = ThemeTokens::for_mode(dark_mode);
        assert_ne!(adaptive_tokens.primary_bg, default_tokens.primary_bg);

        let style = ctx.style_of(theme);
        assert_eq!(style.visuals.hyperlink_color, adaptive_tokens.accent);
        assert_eq!(
            style.visuals.text_cursor.stroke.color,
            adaptive_tokens.accent
        );
        assert_eq!(style.visuals.selection.bg_fill, adaptive_tokens.selected_bg);

        let save_pos = find_text_center(&out, |text| text == "Save MathML");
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

        app.background_mode = BackgroundMode::Solid;
        let solid_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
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
    let mut app = super::helpers::app().with_settings_path(settings_path, Some(&ctx));
    app.set_background_image_from_path(&img_path, &ctx);
    let seed = app.background_accent.expect("cyan accent seed");
    app.files = vec![
        batch::BatchItem::from_folder(folder.join("a.docx"), folder.clone()),
        batch::BatchItem::from_folder(folder.join("b.docx"), folder),
    ];
    app.sync_batch_row_state();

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
        app.background_mode = mode;
        app.background_accent_enabled = use_adaptive;
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let dark_mode = theme == egui::Theme::Dark;
            ctx.set_theme(theme);
            let expected = ThemeTokens::for_mode_with_background_and_accent(
                dark_mode,
                mode == BackgroundMode::Image,
                app.background_opacity,
                if use_adaptive { Some(seed) } else { None },
            );

            // 1. Enabled footer target buttons use borderless selectable styling matching Settings.
            app.tab = 0;
            app.target = "omml".into();
            app.draft_dirty = false;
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
            assert_eq!(app.target, "mathtype");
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
            app.draft_dirty = true;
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
            assert_eq!(app.target, "omml");
            let _ = run_frame(&mut app, click_events(dirty_mt_rect.center()));
            assert_eq!(app.target, "mathtype");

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
            assert_eq!(app.target, "mathtype");
            app.matrix_dialog = None;
            app.draft_dirty = false;
            let _ = run_frame(&mut app, vec![]);

            // 3. Hovered non-selected control stays borderless with control_hover_bg while Batch tree lines stay neutral border_hover.
            let batch_pos = find_text_center(&editor_out, |text| text == "Batch DOCX");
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

            app.tab = 1;
            app.batch_selection_mode = batch::BatchSelectionMode::FolderTree;
            let _ = run_frame(&mut app, vec![]);
            let batch_out = run_frame(&mut app, vec![]);
            let expected_row_divider = expected.border.gamma_multiply(0.85);
            let tree_lines: Vec<_> = batch_out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::LineSegment { stroke, .. }
                        if (stroke.width - 1.25).abs() <= 0.05 =>
                    {
                        Some(stroke.color)
                    }
                    _ => None,
                })
                .collect();
            assert!(!tree_lines.is_empty());
            assert!(tree_lines.iter().all(|col| *col == expected.border_hover));
            assert!(batch_out.shapes.iter().any(|clipped| matches!(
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
            app.batch_selection_mode = batch::BatchSelectionMode::FlatList;
            let flat_out = run_frame(&mut app, vec![]);
            assert!(flat_out.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::LineSegment { stroke, .. }
                    if (stroke.width - 1.0).abs() <= 0.05 && stroke.color == expected_row_divider
            )));
            app.batch_selection_mode = batch::BatchSelectionMode::FolderTree;

            // 4. Footer DragValue enters edit focus with active accent stroke and updates when mode changes.
            app.tab = 0;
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
            app.background_mode = alt_mode;
            app.background_accent_enabled = alt_adaptive;
            let alt_expected = ThemeTokens::for_mode_with_background_and_accent(
                dark_mode,
                alt_mode == BackgroundMode::Image,
                app.background_opacity,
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
            app.background_mode = mode;
            app.background_accent_enabled = use_adaptive;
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
fn canvas_opacity_updates_equation_canvas_and_latex_box_without_affecting_solid_mode() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    let img = egui::ColorImage::filled([32, 32], Color32::from_rgb(40, 120, 210));
    app.background_texture =
        Some(ctx.load_texture("bg-canvas-op", img, egui::TextureOptions::LINEAR));
    app.background_mode = BackgroundMode::Image;
    app.background_opacity = 0.70;

    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_theme(theme);

        // 100% default keeps Equation Canvas and LaTeX box opaque.
        app.canvas_opacity = 1.0;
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
            app.canvas_opacity = opacity;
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
        app.background_mode = BackgroundMode::Solid;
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
        app.background_mode = BackgroundMode::Image;
    }
}

#[test]
fn equation_canvas_dims_behind_modals_but_stays_opaque_for_draft_dirty() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let mut app = super::helpers::app();
    app.editor.insert_text("x");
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
    app.draft_dirty = true;
    let draft_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_full_canvas_frame(&draft_out));
    app.draft_dirty = false;

    // Modal dialogs dim the Equation Canvas uniformly with surrounding panels.
    app.pending = Some(Intent::Close);
    let pending_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!has_full_canvas_frame(&pending_out));
    assert!(has_dimmed_canvas_frame(&pending_out));
    app.pending = None;

    app.matrix_dialog = Some(MatrixDialog::default());
    let matrix_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!has_full_canvas_frame(&matrix_out));
    assert!(has_dimmed_canvas_frame(&matrix_out));
}

#[test]
fn primary_and_standard_buttons_render_distinct_focus_borders_in_light_and_dark_modes() {
    for (theme, dark_mode) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        let tokens = ThemeTokens::for_mode(dark_mode);
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(theme);

        let mut primary_id = egui::Id::NULL;
        let mut standard_id = egui::Id::NULL;
        let mut unfocused = ctx.run_ui(egui::RawInput::default(), |ui| {
            primary_id = crate::ui::widgets::primary_button_with(ui, tokens, true, |ui| {
                ui.add(egui::Button::new("Save"))
            })
            .id;
            standard_id = crate::ui::widgets::standard_button(ui, "Cancel").id;
        });
        unfocused.textures_delta.clear();
        assert!(unfocused.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.primary_bg
                        && rect_shape.stroke == Stroke::NONE
            )
        }));

        ctx.memory_mut(|mem| mem.request_focus(primary_id));
        let mut focused_primary = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = crate::ui::widgets::primary_button_with(ui, tokens, true, |ui| {
                ui.add(egui::Button::new("Save"))
            });
            let _ = crate::ui::widgets::standard_button(ui, "Cancel");
        });
        focused_primary.textures_delta.clear();
        let expected_focus_border = if dark_mode {
            tokens.text_primary
        } else {
            tokens.primary_fg
        };
        assert!(focused_primary.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.primary_active_bg
                        && rect_shape.stroke.color == expected_focus_border
                        && rect_shape.stroke.width >= 1.0
            )
        }));

        ctx.memory_mut(|mem| mem.request_focus(standard_id));
        let mut focused_standard = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = crate::ui::widgets::primary_button_with(ui, tokens, true, |ui| {
                ui.add(egui::Button::new("Save"))
            });
            let _ = crate::ui::widgets::standard_button(ui, "Cancel");
        });
        focused_standard.textures_delta.clear();
        assert!(focused_standard.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(rect_shape)
                    if rect_shape.fill == tokens.control_active_bg
                        && rect_shape.stroke.color == tokens.accent
            )
        }));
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
        let mut app = super::helpers::app().with_settings_path(path.clone(), Some(&ctx));
        ctx.set_theme(theme);
        app.font_pt = 39.0; // midpoint of 6.0..=72.0 (50%)
        app.zoom = 2.75; // midpoint of 1.5..=4.0 (50%)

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
                                && (rect_shape.rect.left() - track.left()).abs() <= 0.5
                                && (rect_shape.rect.center().y - track.center().y).abs() <= 0.5
                                && (rect_shape.rect.height() - track.height()).abs() <= 0.5 =>
                        {
                            Some(rect_shape.rect)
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
        assert_eq!(app.font_pt, 40.0);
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
        assert_eq!(app.zoom, 2.7);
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
        assert_eq!(app.zoom, 2.6);
        assert_eq!(Settings::load_from_path(&path).zoom, 2.6);

        // Editor focus remains on Equation canvas after wheeling without clicking.
        assert!(ctx.memory(|mem| mem.has_focus(egui::Id::unique("equation-canvas"))));

        // draft_dirty keeps Zoom wheel stepping active (while disabling Undo/Redo); modals disable Zoom.
        app.editor.insert_text("x");
        app.mark_canvas_changed();
        app.draft_dirty = true;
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
        assert_eq!(app.zoom, 2.7);
        let undo_tex_id = app.ui_icons.get("arrow-back-up").expect("undo icon").id();
        let undo_icon_rect = dirty_zoom_out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == undo_tex_id) =>
                {
                    Some(rect_shape.rect)
                }
                _ => None,
            })
            .expect("Undo icon rect");
        let _ = run_ui_pass_frame(&ctx, &mut app, click_events(undo_icon_rect.center()));
        assert_eq!(app.editor.math().to_latex(), "x");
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
        assert_eq!(app.zoom, 2.6);
        app.draft_dirty = false;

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
        assert_eq!(app.zoom, 2.6);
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
fn equation_canvas_ctrl_wheel_zooms_syncs_footer_persists_and_respects_disable_gates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app().with_settings_path(path.clone(), Some(&ctx));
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
                    && rect_shape.rect.width() > 100.0 =>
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
    assert_eq!(app.zoom, 2.0);

    // Ctrl+Wheel up steps by +10% (200% -> 210%), persists, and syncs footer without changing latex_font_pt.
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
    );
    assert_eq!(app.zoom, 2.1);
    assert_eq!(app.latex_font_pt, settings::DEFAULT_LATEX_FONT_PT);
    assert_eq!(Settings::load_from_path(&path).zoom, 2.1);
    let settled = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_rendered_text(&settled, "210%"));

    // Smooth Point deltas accumulate across frames without jumping until threshold.
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Point, 8.0),
    );
    assert_eq!(app.zoom, 2.1);
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Point, 8.0),
    );
    assert_eq!(app.zoom, 2.2);

    // Clamps cleanly to 150%..=400% (1.5..=4.0).
    for _ in 0..10 {
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, -1.0),
        );
    }
    assert_eq!(app.zoom, 1.5);
    assert_eq!(Settings::load_from_path(&path).zoom, 1.5);

    for _ in 0..30 {
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
        );
    }
    assert_eq!(app.zoom, 4.0);
    assert_eq!(Settings::load_from_path(&path).zoom, 4.0);

    // Dirty draft and active modal suppress Equation Canvas Ctrl+Wheel.
    app.zoom = 2.0;
    app.persisted.zoom = 2.0;
    app.draft_dirty = true;
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
    );
    assert_eq!(app.zoom, 2.0);
    app.draft_dirty = false;

    app.matrix_dialog = Some(MatrixDialog::default());
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(canvas_rect.center(), egui::MouseWheelUnit::Line, 1.0),
    );
    assert_eq!(app.zoom, 2.0);
    app.matrix_dialog = None;

    // Hovering over the open inline \command popup blocks canvas Ctrl+Wheel.
    app.handle_canvas_text("\\");
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup_pos = find_text_center(&popup_out, |text| text.contains("Enter insert"));
    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        ctrl_wheel(popup_pos, egui::MouseWheelUnit::Line, -1.0),
    );
    assert_eq!(app.zoom, 2.0);
}

#[test]
fn equation_canvas_ctrl_wheel_anchors_zoom_at_pointer_and_avoids_plain_scroll() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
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
                    && rect_shape.rect.width() > 100.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("canvas frame");
    let tex_id = app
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
    let old_scale = app.zoom * 96.0 / 72.0;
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
    assert_eq!(app.zoom, 2.1);
    let new_scale = app.zoom * 96.0 / 72.0;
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
    assert_eq!(app.zoom, 2.0);
    let origin_after_out = eq_rect(&zoom_out_out).min;
    let screen_after_out = origin_after_out + eq_point * old_scale;
    assert!(
        (screen_after_out - anchor_pos).length() <= 1.0,
        "expected zoom-out anchor {anchor_pos:?}, got {screen_after_out:?}"
    );

    // At the minimum zoom clamp, Ctrl+Wheel does not accidentally scroll the canvas.
    app.zoom = 1.5;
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
    assert_eq!(app.zoom, 1.5);
    assert_eq!(eq_rect(&clamped_after).min, origin_clamped_before);
}

#[test]
fn latex_box_ctrl_wheel_scales_font_size_independently_across_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    app.latex = "alpha + beta\nline2\nline3".into();
    app.draft_dirty = true;

    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let latex_rect = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == pal.bg
                    && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                    && rect_shape.stroke == Stroke::NONE
                    && rect_shape.rect.width() > 300.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("latex frame");
    assert!((latex_rect.height() - LATEX_INPUT_HEIGHT).abs() <= 0.5);

    let rendered_latex_font = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape)
                    if text_shape.galley.text().contains("alpha + beta") =>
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
            .expect("rendered latex galley")
    };
    assert_eq!(
        rendered_latex_font(&out),
        egui::FontId::monospace(settings::DEFAULT_LATEX_FONT_PT)
    );

    let ctrl_wheel = |pos: Pos2, delta_y: f32| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, delta_y),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::CTRL,
            },
        ]
    };

    // Ctrl+Wheel up scales LaTeX source by +0.5 pt even while draft_dirty is true.
    let zoomed_out = run_ui_pass_frame(&ctx, &mut app, ctrl_wheel(latex_rect.center(), 1.0));
    assert_eq!(app.latex_font_pt, 13.5);
    assert_eq!(app.zoom, settings::DEFAULT_ZOOM);
    assert_eq!(app.font_pt, settings::DEFAULT_FONT_PT);
    assert_eq!(Settings::load_from_path(&path).latex_font_pt, 13.5);
    assert_eq!(
        rendered_latex_font(&zoomed_out),
        egui::FontId::monospace(13.5)
    );
    assert!((latex_rect.height() - LATEX_INPUT_HEIGHT).abs() <= 0.5);
    let first_line_y = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape)
                    if text_shape.galley.text().contains("alpha + beta") =>
                {
                    Some(text_shape.pos.y)
                }
                _ => None,
            })
            .expect("latex text pos")
    };
    assert!((first_line_y(&zoomed_out) - first_line_y(&out)).abs() <= 0.5);

    // Clamps across 8.0..=32.0 pt in 0.5 pt increments.
    for _ in 0..20 {
        let _ = run_ui_pass_frame(&ctx, &mut app, ctrl_wheel(latex_rect.center(), -1.0));
    }
    let min_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.latex_font_pt, 8.0);
    assert_eq!(rendered_latex_font(&min_out), egui::FontId::monospace(8.0));

    for _ in 0..60 {
        let _ = run_ui_pass_frame(&ctx, &mut app, ctrl_wheel(latex_rect.center(), 1.0));
    }
    let max_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.latex_font_pt, 32.0);
    assert_eq!(rendered_latex_font(&max_out), egui::FontId::monospace(32.0));
    assert_eq!(Settings::load_from_path(&path).latex_font_pt, 32.0);

    // Modals suppress LaTeX box Ctrl+Wheel.
    app.matrix_dialog = Some(MatrixDialog::default());
    let _ = run_ui_pass_frame(&ctx, &mut app, ctrl_wheel(latex_rect.center(), -1.0));
    assert_eq!(app.latex_font_pt, 32.0);
    app.matrix_dialog = None;

    // Adjusting footer Font size and Zoom never alters latex_font_pt.
    app.draft_dirty = false;
    let footer_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let font_pos = find_text_center(&footer_out, |text| text.ends_with(" pt") || text == "12.0");
    let zoom_pos = find_text_center(&footer_out, |text| text == "200%");
    for pos in [font_pos, zoom_pos] {
        let _ = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    assert_eq!(app.font_pt, 13.0);
    assert_eq!(app.zoom, 2.1);
    assert_eq!(app.latex_font_pt, 32.0);
    assert_eq!(Settings::load_from_path(&path).latex_font_pt, 32.0);

    // Inline \command popup keeps TextStyle::Monospace (UI_FONT_SIZE), isolated from latex_font_pt.
    app.command_input = Some(commands::Input::opened());
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let popup_font = popup_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == "\\" => text_shape
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.font_id.clone()),
            _ => None,
        })
        .expect("command popup prefix");
    assert_eq!(popup_font, egui::FontId::monospace(theme::UI_FONT_SIZE));

    // Empty hint text also follows latex_font_pt monospace scaling on Ctrl+Wheel.
    app.command_input = None;
    app.latex.clear();
    let empty_hint_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let empty_hint_font = empty_hint_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == "Type LaTeX here…" => {
                text_shape
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.font_id.clone())
            }
            _ => None,
        })
        .expect("empty hint text shape");
    assert_eq!(empty_hint_font, egui::FontId::monospace(32.0));
}

#[test]
fn palette_panel_uses_panel_bg_with_overlay_opacity_and_bottom_divider() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = super::helpers::app();
    let img = egui::ColorImage::filled([32, 32], Color32::from_rgb(40, 120, 210));
    app.background_texture =
        Some(ctx.load_texture("bg-palette-panel", img, egui::TextureOptions::LINEAR));

    // At minimum 1056x560 in Solid mode, palette panel sits at y=0..PALETTE_HEIGHT with 8px top/bottom
    // padding and Equation Canvas begins 8px below the palette divider.
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        ctx.set_theme(theme);
        app.background_mode = BackgroundMode::Solid;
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
                        && rect_shape.rect.width() > 500.0 =>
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
                        && rect_shape.corner_radius == theme::CONTROL_CORNER_RADIUS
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
        app.draft_dirty = true;
        let draft_out = run_ui_pass_sized(&ctx, &mut app, Vec2::from(MIN_WINDOW_SIZE));
        assert!(draft_out.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect_shape)
                if rect_shape.fill == tokens.panel_bg
                    && (rect_shape.rect.height() - PALETTE_HEIGHT).abs() < 0.01
                    && rect_shape.rect.width() > 800.0
        )));
        app.draft_dirty = false;

        // In Image mode, palette panel_bg scales translucency with Overlay opacity just like sidebar/footer.
        app.background_mode = BackgroundMode::Image;
        for opacity in [0.38_f32, 0.70_f32, 1.0_f32] {
            app.background_opacity = opacity;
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
        app.background_mode = BackgroundMode::Solid;
    }
}
