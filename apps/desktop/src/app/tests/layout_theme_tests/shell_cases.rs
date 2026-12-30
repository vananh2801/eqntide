use super::*;
use crate::app::AppTab;

#[test]
fn fixed_layout_keeps_save_and_source_visible_across_sizes_and_themes() {
    for office in [false, true] {
        let minimum = Vec2::from(MIN_WINDOW_SIZE);
        for (size, dpi) in [
            (minimum, 1.0),
            (minimum, 1.25),
            (minimum, 1.5),
            (minimum, 2.0),
            (Vec2::new(1440.0, 900.0), 1.0),
        ] {
            for theme in [egui::Theme::Light, egui::Theme::Dark] {
                let mut app = crate::app::tests::helpers::app();
                app.office.bridge_ready = true;
                app.source.latex = "source-marker".into();
                if office {
                    app.office.session = Some("office".into());
                }
                let ctx = egui::Context::default();
                gpu::register_fonts(&ctx);
                ThemeTokens::apply_style(&ctx);
                ctx.set_theme(theme);
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                // Run twice to cover initial panel sizing and the settled layout.
                for _ in 0..2 {
                    let mut input = egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    };
                    input
                        .viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(dpi);
                    let mut output = ctx.run_ui(input, |ui| app.draw_shell(ui));
                    output.textures_delta.clear();
                    let label = if office {
                        "Save & Return to Document"
                    } else {
                        "Save PNG"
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
                                        && frame.rect.height() > LATEX_INPUT_HEIGHT + 1.0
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
                    let segment = |center| {
                        output
                            .shapes
                            .iter()
                            .find_map(|clipped| match &clipped.shape {
                                egui::Shape::Rect(shape)
                                    if shape.brush.is_none()
                                        && shape.rect.contains(center)
                                        && (shape.rect.height() - theme::BUTTON_HEIGHT).abs()
                                            <= 0.5 =>
                                {
                                    Some(shape.rect)
                                }
                                _ => None,
                            })
                            .expect("Save segment")
                    };
                    let primary = segment(find_text_center(&output, |text| text == label));
                    let save_rect = if office {
                        primary
                    } else {
                        primary.union(segment(find_icon_center(&output, &app, "caret-down")))
                    };
                    for icon in ["arrow-back-up", "arrow-forward-up"] {
                        assert!(
                            app.palette.ui_icons.get(icon).is_none(),
                            "removed footer icon {icon}"
                        );
                    }
                    let zoom_center = find_text_center(&output, |text| text.ends_with('%'));
                    assert!(zoom_center.x + theme::SPACE_MD < save_rect.left());
                    assert!((save_rect.right() - (screen.right() - theme::SPACE_LG)).abs() <= 1.0);
                }
            }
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
                Vec2::from(MIN_WINDOW_SIZE) + Vec2::new(40.0, 40.0),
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
fn button_height_tiers_align_footer_tabs_and_compact_controls() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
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

    // Footer standard buttons and DragValue share BUTTON_HEIGHT (30px) and vertical centerline.
    let mt_rect = button_rect_in(&out, "MathType");
    let omml_rect = button_rect_in(&out, "OMML");
    let save_rect = button_rect_in(&out, "Save PNG");
    assert!((mt_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);
    assert!((omml_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);
    assert!((omml_rect.left() - mt_rect.right() - theme::SPACE_MD).abs() <= 0.5);
    assert!((mt_rect.center().y - save_rect.center().y).abs() <= 0.5);
    assert!((omml_rect.center().y - save_rect.center().y).abs() <= 0.5);
    assert!((save_rect.height() - theme::BUTTON_HEIGHT).abs() <= 0.5);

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
        assert!((rect.height() - crate::app::palette::MATRIX_ACTION_BUTTON_HEIGHT).abs() <= 0.5);
        assert!((rect.height() - crate::app::PALETTE_BUTTON_SIZE.y).abs() <= 0.5);
    }

    // Custom Matrix button sits on top of the trailing tool block at the same row height and opens MatrixDialog.
    let custom_rect = button_rect_in(&dots_out, "Custom");
    assert!((custom_rect.width() - crate::app::palette::MATRIX_TOOL_BLOCK_WIDTH).abs() <= 0.5);
    assert!((custom_rect.height() - crate::app::palette::MATRIX_CUSTOM_BUTTON_HEIGHT).abs() <= 0.5);
    assert!((custom_rect.height() - crate::app::PALETTE_BUTTON_SIZE.y).abs() <= 0.5);
    assert!(app.matrix_dialog.is_none());
    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(custom_rect.center()));
    assert!(app.matrix_dialog.is_some());
}

#[test]
fn status_navigation_exposes_tooltips_and_accessible_buttons() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.enable_accesskit();
    let mut app = crate::app::tests::helpers::app();
    let run_frame = |app: &mut App, time, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| app.draw_shell(ui),
        );
        output.textures_delta.clear();
        output
    };

    let output = run_frame(&mut app, 0.0, vec![]);
    let nodes = output.platform_output.accesskit_update.as_ref().unwrap();
    for label in ["Batch DOCX", "Settings", "About"] {
        assert!(nodes.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Button && node.label() == Some(label)
        }));
        assert!(!output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == label)
        }));
    }
    let about = find_icon_center(&output, &app, "info-circle");
    let _ = run_frame(&mut app, 0.1, vec![egui::Event::PointerMoved(about)]);
    let _ = run_frame(&mut app, 0.4, vec![]);
    let hovered = run_frame(&mut app, 0.5, vec![]);
    let _ = find_text_center(&hovered, |text| text == "About");
}

#[test]
fn status_navigation_handles_drafts_blocking_states_and_secondary_views() {
    for session in [None, Some("office".into())] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.sidebar_collapsed = session.is_some();
        let sidebar_collapsed = app.persisted.sidebar_collapsed;
        app.persisted.startup_focus = StartupFocus::Latex;
        app.office.session = session;
        app.document.editor.insert_text("x");
        app.mark_canvas_changed();
        app.source.latex = r"rac{".into();
        app.source.draft_dirty = true;
        let equation = app.document.editor.math();
        for (tab, icon) in [
            (AppTab::Batch, "file-type-docx"),
            (AppTab::Settings, "settings"),
            (AppTab::About, "info-circle"),
        ] {
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let pos = find_icon_center(&output, &app, icon);
            app.office.busy = true;
            let _ = run_ui_pass_frame(&ctx, &mut app, click_events(pos));
            assert_eq!(app.navigation.tab, AppTab::Editor);
            app.office.busy = false;
            app.matrix_dialog = Some(MatrixDialog::default());
            let _ = run_ui_pass_frame(&ctx, &mut app, click_events(pos));
            assert_eq!(app.navigation.tab, AppTab::Editor);
            app.matrix_dialog = None;
            let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);

            let secondary = run_ui_pass_frame(&ctx, &mut app, click_events(pos));
            assert_eq!(app.navigation.tab, tab);
            for nav_icon in ["file-type-docx", "settings", "info-circle"] {
                let shape = find_icon_shape(&secondary, &app, nav_icon);
                assert!(shape
                    .clip_rect
                    .contains_rect(shape.shape.visual_bounding_rect()));
            }
            let secondary = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let back = find_icon_center(&secondary, &app, "pencil");
            let _ = run_ui_pass_frame(&ctx, &mut app, click_events(back));
            assert_eq!(app.navigation.tab, AppTab::Editor);
            let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
            assert!(
                ctx.memory(|memory| memory.has_focus(App::editor_focus_id(StartupFocus::Latex)))
            );
            assert_eq!(app.persisted.sidebar_collapsed, sidebar_collapsed);
            assert_eq!(app.document.editor.math(), equation);
            assert_eq!(app.source.latex, r"rac{");
            assert!(app.source.draft_dirty);
        }
    }
}

#[test]
fn about_cards_span_full_central_panel_width() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::About;

    for width in [MIN_WINDOW_SIZE[0], 1400.0] {
        let size = Vec2::new(width, MIN_WINDOW_SIZE[1]);
        let _ = run_ui_pass_sized(&ctx, &mut app, size);
        let out = run_ui_pass_sized(&ctx, &mut app, size);
        let expected_width = width - 2.0 * theme::SPACE_LG;
        let expected_title = format!("EqnTide {}", crate::version::app_version());
        let cards = card_rects_for_section_titles(
            &out,
            tokens,
            &[
                expected_title.as_str(),
                "Updates",
                "Support & error reports",
            ],
        );
        for card in &cards {
            assert!((card.width() - cards[0].width()).abs() <= 0.5);
            assert!((card.left() - theme::SPACE_LG).abs() <= 1.0);
        }
        for pair in cards.windows(2) {
            assert!(pair[1].top() > pair[0].bottom());
        }
        for (card_index, caption) in [
            (1, "Check for updates"),
            (2, "Report an Issue on GitHub"),
            (2, "Open folder"),
            (2, "Choose folder…"),
            (2, "Reset default"),
        ] {
            let position = find_text_center(&out, |text| text == caption);
            assert!(
                cards[card_index].contains(position),
                "{caption} outside its card"
            );
        }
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
        let github_pos = find_text_center(&out, |text| text == "GitHub");
        assert!(
            rect.contains(github_pos),
            "About metadata should sit inside full-width card {rect:?}"
        );
        let logo_tex = app
            .updates
            .logo_texture
            .as_ref()
            .expect("about logo texture")
            .id();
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
        let metadata_rect = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text_shape) if text_shape.galley.text() == "GitHub" => {
                    Some(clipped.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect("about metadata rect");
        assert!(metadata_rect.top() > desc_rect.bottom());
        assert!(metadata_rect.left() > logo_rect.right());
        assert!(metadata_rect.bottom() <= logo_rect.bottom() + 1.0);
        let author_pos = find_text_center(&out, |text| text == env!("CARGO_PKG_AUTHORS"));
        let license_pos = find_text_center(&out, |text| {
            text == concat!(env!("CARGO_PKG_LICENSE"), " License")
        });
        assert!(author_pos.x > logo_rect.right());
        assert!((author_pos.y - github_pos.y).abs() <= 1.0);
        assert!((license_pos.y - github_pos.y).abs() <= 1.0);
        let text_mid_y = (title_rect.top() + metadata_rect.bottom()) * 0.5;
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
        let mut app = crate::app::tests::helpers::app();

        // Editor status navigation icons.
        let editor_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        for icon in ["file-type-docx", "settings", "info-circle"] {
            assert_painted(&app, &editor_out, icon, tokens.text_primary);
        }

        // Batch DOCX view (empty drop-zone + buttons).
        app.navigation.tab = AppTab::Batch;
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
        app.navigation.tab = AppTab::Settings;
        let settings_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_painted(&app, &settings_out, "chevron-left", tokens.text_primary);

        // About view.
        app.navigation.tab = AppTab::About;
        let about_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_painted(&app, &about_out, "chevron-left", tokens.text_primary);
        for icon in ["user", "license", "brand-github"] {
            assert_painted(&app, &about_out, icon, tokens.text_muted);
        }
    }
}

#[test]
fn panel_dividers_draw_over_opaque_fills_and_clear_color_matches_theme() {
    let base_app = crate::app::tests::helpers::app();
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
    let mut app = crate::app::tests::helpers::app();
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
                    && (rect_shape.rect.height() - STATUS_BAR_HEIGHT).abs() < 0.01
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
    let mut app = crate::app::tests::helpers::app();
    app.office.bridge_ready = true;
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
        app.office.busy = true;
        let mut busy_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
        busy_out.textures_delta.clear();
        assert!(collect_texts(&busy_out).is_empty());
        assert_eq!(collect_circles(&busy_out).len(), 1);
        assert_eq!(busy_out.shapes.len(), idle_out.shapes.len());
    }
    app.office.busy = false;
    app.gpu_profile = GpuProfile::Native;

    // Disconnected bridge renders a hollow stroked circle.
    app.office.bridge_ready = false;
    let mut disconnected_out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw_status_bar(ui));
    disconnected_out.textures_delta.clear();
    let disconnected_circles = collect_circles(&disconnected_out);
    assert_eq!(disconnected_circles.len(), 1);
    assert_eq!(disconnected_circles[0].fill, Color32::TRANSPARENT);
    assert!(disconnected_circles[0].stroke.width > 0.0);
    app.office.bridge_ready = true;

    // Vector readiness dot and status text are vertically centered inside the status bar.
    app.status = "Saved.".into();
    let shell_out = run_ui_pass_sized(&ctx, &mut app, Vec2::new(1100.0, 650.0));
    let status_bar_rect = shell_out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect_shape)
                if (rect_shape.rect.height() - STATUS_BAR_HEIGHT).abs() < 0.1
                    && rect_shape.rect.max.y > 640.0 =>
            {
                Some(rect_shape.rect)
            }
            _ => None,
        })
        .expect("bottom status bar rect");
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
    canvas_key(&mut app, Key::Enter);
    assert!(app.status.is_empty());

    type_canvas(&mut app, r"\be");
    canvas_key(&mut app, Key::Escape);
    canvas_key(&mut app, Key::Escape);
    assert!(app.canvas_input.command_input.is_none());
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
    assert!(app.canvas_input.command_input.is_some());
    assert!(app.status.is_empty());
    canvas_key(&mut app, Key::Escape);
    canvas_key(&mut app, Key::Escape);

    // Office session sets the concise notice after load and clears on the next edit.
    let mut session_app = crate::app::tests::helpers::app();
    session_app.office.loading_session = Some("office-1".into());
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
    assert_eq!(session_app.status_text(), "Office session — Save to return");
    type_canvas(&mut session_app, "+1");
    assert!(session_app.status.is_empty());

    // Failed load_math retains its error message.
    assert!(!session_app.load_math("<math><unclosed>", None, None));
    assert!(session_app
        .status_text()
        .contains("Could not load equation"));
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
            primary_id = crate::ui::buttons::primary_button_with(ui, tokens, true, |ui| {
                ui.add(egui::Button::new("Save"))
            })
            .id;
            standard_id = crate::ui::buttons::standard_button(ui, "Cancel").id;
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
            let _ = crate::ui::buttons::primary_button_with(ui, tokens, true, |ui| {
                ui.add(egui::Button::new("Save"))
            });
            let _ = crate::ui::buttons::standard_button(ui, "Cancel");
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
            let _ = crate::ui::buttons::primary_button_with(ui, tokens, true, |ui| {
                ui.add(egui::Button::new("Save"))
            });
            let _ = crate::ui::buttons::standard_button(ui, "Cancel");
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
fn latex_box_ctrl_wheel_scales_font_size_independently_across_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    app.source.latex = "alpha + beta\nline2\nline3".into();
    app.source.draft_dirty = true;

    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let latex_rect = out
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
    assert_eq!(app.persisted.latex_font_pt, 13.5);
    assert_eq!(app.persisted.zoom, settings::DEFAULT_ZOOM);
    assert_eq!(app.font_pt(), settings::DEFAULT_FONT_PT);
    app.finish_zoom_saves();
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
    assert_eq!(app.persisted.latex_font_pt, 8.0);
    assert_eq!(rendered_latex_font(&min_out), egui::FontId::monospace(8.0));

    for _ in 0..60 {
        let _ = run_ui_pass_frame(&ctx, &mut app, ctrl_wheel(latex_rect.center(), 1.0));
    }
    let max_out = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.persisted.latex_font_pt, 32.0);
    assert_eq!(rendered_latex_font(&max_out), egui::FontId::monospace(32.0));
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).latex_font_pt, 32.0);

    // Modals suppress LaTeX box Ctrl+Wheel.
    app.matrix_dialog = Some(MatrixDialog::default());
    let _ = run_ui_pass_frame(&ctx, &mut app, ctrl_wheel(latex_rect.center(), -1.0));
    assert_eq!(app.persisted.latex_font_pt, 32.0);
    app.matrix_dialog = None;

    // Adjusting footer Font size and Zoom never alters latex_font_pt.
    app.source.draft_dirty = false;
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
    assert_eq!(app.font_pt(), 13.0);
    assert_eq!(app.persisted.zoom, 2.1);
    assert_eq!(app.persisted.latex_font_pt, 32.0);
    app.finish_zoom_saves();
    assert_eq!(Settings::load_from_path(&path).latex_font_pt, 32.0);

    // Inline \command popup keeps TextStyle::Monospace (UI_FONT_SIZE), isolated from latex_font_pt.
    app.canvas_input.command_input = Some(commands::Input::opened());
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
    app.canvas_input.command_input = None;
    app.source.latex.clear();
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
