use super::*;
use crate::app::AppTab;

#[test]
fn office_editor_footer_hides_in_settings_and_about_and_returns_with_the_session() {
    for operation in ["insert", "edit"] {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        ctx.enable_accesskit();
        let mut app = crate::app::tests::helpers::app();
        app.office.loading_session = Some("office".into());
        app.tx
            .send(Event::Session(
                "office".into(),
                Ok(serde_json::json!({
                    "state": "waiting",
                    "operation": operation,
                    "latex": "x",
                })),
            ))
            .unwrap();
        let mut output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        app.document.editor.insert_text("y");
        app.mark_canvas_changed();
        let math = app.document.editor.math();
        let latex = app.source.latex.clone();

        for (label, tab) in [("Settings", AppTab::Settings), ("About", AppTab::About)] {
            assert!(has_rendered_text(&output, "Save & Return to Document"));
            assert!(has_rendered_text(&output, "Zoom"));
            let button = accessible_button_rect(&output, label);
            output = run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
            assert_eq!(app.navigation.tab, tab);
            for control in ["Save & Return to Document", "Zoom"] {
                assert!(
                    !has_rendered_text(&output, control),
                    "{operation}: {control} rendered in {label}"
                );
            }

            let back = find_text_center(&output, |text| text == "Back");
            let _ = run_ui_pass_frame(&ctx, &mut app, click_events(back));
            output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            assert_eq!(app.navigation.tab, AppTab::Editor);
            assert_eq!(app.office.session.as_deref(), Some("office"));
            assert_eq!(app.office.session_operation.as_deref(), Some(operation));
            assert_eq!(app.document.editor.math(), math);
            assert_eq!(app.source.latex, latex);
        }
        assert!(has_rendered_text(&output, "Save & Return to Document"));
    }
}

#[test]
fn sidebar_category_tooltips_follow_label_visibility_and_preserve_accessible_names() {
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ThemeTokens::apply_style(&ctx);
        ctx.set_theme(mode);
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut app = crate::app::tests::helpers::app();
        let mut time = 0.0;
        let mut run_frame = |app: &mut App, events| {
            // Advance past egui's suppression of tooltips immediately after a click.
            time += 0.25;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| app.draw_ui(ui),
            );
            output.textures_delta.clear();
            output
        };
        let mut output = run_frame(&mut app, vec![]);
        for collapsed in [false, true, false] {
            if app.persisted.sidebar_collapsed != collapsed {
                let toggle_label = if collapsed {
                    "Hide sidebar labels"
                } else {
                    "Show sidebar labels"
                };
                let toggle = accessible_button_rect(&output, toggle_label);
                output = run_frame(&mut app, click_events(toggle.center()));
            }
            assert_eq!(app.persisted.sidebar_collapsed, collapsed);
            for group in palette::UI_GROUPS {
                let button = accessible_button_rect(&output, group.label);
                for pointer in [
                    Pos2::new(button.left() + theme::SPACE_LG + 10.0, button.center().y),
                    button.center(),
                ] {
                    for _ in 0..3 {
                        output = run_frame(&mut app, vec![egui::Event::PointerMoved(pointer)]);
                    }
                    let has_tooltip = ctx.memory(|memory| {
                        memory
                            .areas()
                            .visible_layer_ids()
                            .iter()
                            .any(|layer| layer.order == egui::Order::Tooltip)
                    });
                    assert_eq!(has_tooltip, collapsed, "{mode:?}: {}", group.label);
                    if collapsed {
                        let _ = find_text_center(&output, |text| text == group.label);
                    }
                    let _ = accessible_button_rect(&output, group.label);
                }
            }
        }
    }
}

#[test]
fn sidebar_labels_toggle_with_balanced_icon_padding_and_persist_across_restarts() {
    for dark_mode in [false, true] {
        for dpi in [1.0, 1.5, 2.0] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            let ctx = egui::Context::default();
            gpu::register_fonts(&ctx);
            ctx.enable_accesskit();
            let mut app =
                crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
            ctx.set_theme(if dark_mode {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            app.document.editor.insert_text("x");
            app.mark_canvas_changed();
            let equation = app.document.editor.math();
            let source = app.source.latex.clone();
            let run_frame = |app: &mut App, events| {
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
                    events,
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(dpi);
                let mut output = ctx.run_ui(input, |ui| app.draw_ui(ui));
                output.textures_delta.clear();
                output
            };
            let expanded = run_frame(&mut app, vec![]);
            assert!(!app.persisted.sidebar_collapsed);
            let toggle = accessible_button_rect(&expanded, "Hide sidebar labels");
            let collapsed = run_frame(&mut app, click_events(toggle.center()));
            assert!(app.persisted.sidebar_collapsed);
            assert!(Settings::load_from_path(&path).sidebar_collapsed);
            let restored = crate::app::tests::helpers::app().with_settings_path(path.clone(), None);
            assert!(restored.persisted.sidebar_collapsed);
            for group in palette::UI_GROUPS {
                assert!(!collapsed.shapes.iter().any(|clipped| matches!(
                    &clipped.shape, egui::Shape::Text(text) if text.galley.text() == group.label
                )));
                let button = accessible_button_rect(&collapsed, group.label);
                assert!(
                    (button.width() - (SIDEBAR_COLLAPSED_WIDTH - 2.0 * theme::SPACE_LG)).abs()
                        <= 0.5
                );
                assert!((button.height() - SIDEBAR_BUTTON_HEIGHT).abs() <= 0.5);
                let icon = find_icon_shape(&collapsed, &app, group.icons[0]);
                let rect = icon.shape.visual_bounding_rect();
                assert!(icon.clip_rect.contains_rect(rect));
                assert!((rect.left() - button.left() - theme::SPACE_LG).abs() <= 0.5);
                assert!((button.right() - rect.right() - theme::SPACE_LG).abs() <= 0.5);
            }
            let scripts = accessible_button_rect(&collapsed, "Scripts");
            let selected = run_frame(&mut app, click_events(scripts.center()));
            assert_eq!(app.persisted.category, "Scripts");
            assert!(
                ctx.memory(|memory| memory.has_focus(App::editor_focus_id(StartupFocus::Canvas)))
            );
            let toggle = accessible_button_rect(&selected, "Show sidebar labels");
            let expanded = run_frame(&mut app, click_events(toggle.center()));
            assert!(!app.persisted.sidebar_collapsed);
            assert!(!Settings::load_from_path(&path).sidebar_collapsed);
            for group in palette::UI_GROUPS {
                let _ = find_text_center(&expanded, |text| text == group.label);
            }
            assert_eq!(app.persisted.category, "Scripts");
            assert_eq!(app.document.editor.math(), equation);
            assert_eq!(app.source.latex, source);
        }
    }
}

#[test]
fn status_navigation_orders_controls_and_highlights_the_active_tab() {
    for office in [false, true] {
        for mode in [egui::Theme::Light, egui::Theme::Dark] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(mode);
            let tokens = ThemeTokens::for_mode(mode == egui::Theme::Dark);
            let mut app = crate::app::tests::helpers::app();
            app.office.bridge_ready = true;
            app.status = "status-marker".into();
            if office {
                app.office.session = Some("office".into());
            }
            let mut output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            for tab in [
                AppTab::Editor,
                AppTab::Batch,
                AppTab::Tikz,
                AppTab::Settings,
                AppTab::About,
            ] {
                if tab != AppTab::Editor {
                    let label = match tab {
                        AppTab::Editor => unreachable!(),
                        AppTab::Batch => "Batch DOCX",
                        AppTab::Tikz => "TikZ",
                        AppTab::Settings => "Settings",
                        AppTab::About => "About",
                    };
                    let button = accessible_button_rect(&output, label);
                    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
                }
                assert_eq!(app.navigation.tab, tab);
                output =
                    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(Pos2::ZERO)]);
                let status = Rect::from_min_max(
                    Pos2::new(0.0, MIN_WINDOW_SIZE[1] - STATUS_BAR_HEIGHT),
                    Pos2::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1]),
                );
                let mut previous_right = theme::SPACE_LG - theme::SPACE_XS;
                for (button_tab, label, icon) in [
                    (
                        AppTab::Editor,
                        if tab == AppTab::Editor {
                            "Hide sidebar labels"
                        } else {
                            "Back to editor"
                        },
                        if tab == AppTab::Editor {
                            "layout-sidebar-left-collapse"
                        } else {
                            "pencil"
                        },
                    ),
                    (AppTab::Batch, "Batch DOCX", "file-type-docx"),
                    (AppTab::Tikz, "TikZ", "geometry"),
                    (AppTab::Settings, "Settings", "settings"),
                    (AppTab::About, "About", "info-circle"),
                ] {
                    let button = accessible_button_rect(&output, label);
                    assert!(status.contains_rect(button));
                    if button_tab == AppTab::Batch {
                        assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                            egui::Shape::LineSegment { points, stroke }
                                if points[0].x == points[1].x && stroke.color == tokens.border
                                    && points[0].x > previous_right && points[0].x < button.left()
                                    && status.contains(points[0]) && status.contains(points[1])
                                    && ((points[1].y - points[0].y).abs() - 20.0).abs() <= 0.5
                                    && ((points[0].y + points[1].y) * 0.5 - status.center().y).abs() <= 0.5
                        )));
                    } else {
                        assert!((button.left() - previous_right - theme::SPACE_XS).abs() <= 0.5);
                    }
                    assert!((button.center().y - status.center().y).abs() <= 0.5);
                    assert!((button.height() - 28.0).abs() <= 0.5);
                    assert!((button.width() - 28.0).abs() <= 0.5);
                    let selected = button_tab != AppTab::Editor && button_tab == tab;
                    let filled = output
                        .shapes
                        .iter()
                        .find_map(|clipped| match &clipped.shape {
                            egui::Shape::Rect(shape)
                                if shape.brush.is_none() && shape.rect == button =>
                            {
                                Some(shape.fill)
                            }
                            _ => None,
                        });
                    if selected {
                        assert_eq!(filled, Some(tokens.selected_bg));
                    } else {
                        assert!(filled.is_none_or(|fill| fill == Color32::TRANSPARENT));
                    }
                    let shape = find_icon_shape(&output, &app, icon);
                    let egui::Shape::Rect(icon_shape) = &shape.shape else {
                        unreachable!()
                    };
                    assert_eq!(icon_shape.fill, tokens.icon_tint(selected, true));
                    let hovered = run_ui_pass_frame(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(button.center())],
                    );
                    let hover_fill = if selected {
                        tokens.selected_bg
                    } else {
                        tokens.control_hover_bg
                    };
                    assert!(
                        hovered.shapes.iter().any(|clipped| matches!(&clipped.shape,
                            egui::Shape::Rect(shape)
                                if shape.brush.is_none() && shape.rect == button
                                    && shape.fill == hover_fill
                                    && shape.corner_radius == theme::CONTROL_CORNER_RADIUS
                        )),
                        "{mode:?} tab {tab:?}: {label} must have a compact rounded-square hover background"
                    );
                    previous_right = button.right();
                }
                let circle = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Circle(circle) if status.contains(circle.center) => {
                            Some(circle)
                        }
                        _ => None,
                    })
                    .expect("bridge readiness circle");
                assert!(circle.center.x > previous_right);
                assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                    egui::Shape::LineSegment { points, stroke }
                        if points[0].x == points[1].x && stroke.color == tokens.border
                            && points[0].x > previous_right && points[0].x < circle.center.x
                            && status.contains(points[0]) && status.contains(points[1])
                                    && ((points[1].y - points[0].y).abs() - 20.0).abs() <= 0.5
                                    && ((points[0].y + points[1].y) * 0.5 - status.center().y).abs() <= 0.5
                )));
                if tab == AppTab::Tikz {
                    assert!(
                        !output.shapes.iter().any(|clipped| matches!(
                            &clipped.shape,
                            egui::Shape::Text(shape) if status.contains_rect(shape.visual_bounding_rect())
                        )),
                        "TikZ tab status bar should not show status text"
                    );
                } else {
                    let message = find_text_center(&output, |text| text == "status-marker");
                    assert!(message.x > circle.center.x);
                    assert!((message.y - status.center().y).abs() <= 1.0);
                }
            }
        }
    }
}

#[test]
fn localized_editor_zoom_stays_on_editor_at_minimum_width() {
    use crate::i18n::{Language, TextKey};
    for &language in Language::ALL {
        let ctx = egui::Context::default();
        ThemeTokens::apply_style(&ctx);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.language = language;
        for tab in [
            AppTab::Editor,
            AppTab::Batch,
            AppTab::Settings,
            AppTab::About,
            AppTab::Editor,
        ] {
            app.navigation.tab = tab;
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            assert_eq!(
                has_rendered_text(&output, app.tr(TextKey::ShellZoom)),
                tab == AppTab::Editor,
                "{language:?}, tab {tab:?}"
            );
        }
    }
}

#[test]
fn secondary_views_align_back_button_and_margins_while_preserving_editor_padding() {
    let about_title = format!("EqnTide {}", crate::version::app_version());
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        let dark = mode == egui::Theme::Dark;
        let tokens = ThemeTokens::for_mode(dark);
        let canvas_palette = crate::theme::CanvasPalette::for_mode(dark);
        for size in [Vec2::from(MIN_WINDOW_SIZE), Vec2::new(1360.0, 820.0)] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            ThemeTokens::apply_style(&ctx);
            ctx.set_theme(mode);
            let mut app = crate::app::tests::helpers::app();

            // Editor preserves 8px (CONTENT_PADDING) vertical margin on top and bottom.
            app.navigation.tab = AppTab::Editor;
            let _ = run_ui_pass_sized(&ctx, &mut app, size);
            let editor_out = run_ui_pass_sized(&ctx, &mut app, size);
            let canvas_rect = editor_out
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(frame)
                        if frame.fill == canvas_palette.bg
                            && frame.stroke == Stroke::NONE
                            && frame.corner_radius == theme::SURFACE_CORNER_RADIUS
                            && frame.rect.width() > 100.0
                            && frame.rect.height() > LATEX_INPUT_HEIGHT + 1.0 =>
                    {
                        Some(frame.rect)
                    }
                    _ => None,
                })
                .expect("editor canvas surface");
            assert!(
                (canvas_rect.top() - (PALETTE_HEIGHT + CONTENT_PADDING as f32)).abs() <= 0.5,
                "{mode:?} {size:?}: canvas top {} != {}",
                canvas_rect.top(),
                PALETTE_HEIGHT + CONTENT_PADDING as f32
            );
            let source_rect = ctx
                .read_response(egui::Id::unique("latex-source"))
                .expect("latex source rect")
                .rect;
            let expected_editor_bottom = size.y - STATUS_BAR_HEIGHT - 56.0 - CONTENT_PADDING as f32;
            assert!(
                (source_rect.bottom() - expected_editor_bottom).abs() <= 0.5,
                "{mode:?} {size:?}: source bottom {} != {expected_editor_bottom}",
                source_rect.bottom()
            );

            // Secondary views share Back at (12, 12..42), first content at top = 54, and 12px bottom margin.
            for (tab, first_card_title) in [
                (AppTab::Batch, "Add files…"),
                (AppTab::Settings, "Appearance"),
                (AppTab::About, about_title.as_str()),
            ] {
                app.navigation.tab = tab;
                let _ = run_ui_pass_sized(&ctx, &mut app, size);
                let out = run_ui_pass_sized(&ctx, &mut app, size);
                let back_rect = accessible_button_rect(&out, "Back");
                assert!(
                    (back_rect.left() - theme::SPACE_LG).abs() <= 0.5,
                    "{mode:?} tab {tab:?} {size:?}: back left {:?}",
                    back_rect
                );
                assert!(
                    (back_rect.top() - theme::SPACE_LG).abs() <= 0.5,
                    "{mode:?} tab {tab:?} {size:?}: back top {:?}",
                    back_rect
                );
                assert!(
                    (back_rect.bottom() - (theme::SPACE_LG + theme::BUTTON_HEIGHT)).abs() <= 0.5,
                    "{mode:?} tab {tab:?} {size:?}: back bottom {:?}",
                    back_rect
                );

                let card_pos = find_text_center(&out, |text| text == first_card_title);
                let (card_rect, card_clip) = out
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect_shape)
                            if rect_shape.fill == tokens.card_bg
                                && rect_shape.corner_radius == theme::SURFACE_CORNER_RADIUS
                                && rect_shape.rect.contains(card_pos) =>
                        {
                            Some((rect_shape.rect, clipped.clip_rect))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing first card for tab {tab:?}"));
                assert!(
                    (card_rect.left() - theme::SPACE_LG).abs() <= 0.5,
                    "{mode:?} tab {tab:?} {size:?}: card left {:?}",
                    card_rect
                );
                assert!(
                    (card_rect.top() - 54.0).abs() <= 0.5,
                    "{mode:?} tab {tab:?} {size:?}: card top {:?} (expected 54.0)",
                    card_rect
                );

                if tab == AppTab::Batch {
                    let workspace = app.batch.file_drag.target.expect("batch workspace target");
                    assert!(
                        (workspace.top() - 54.0).abs() <= 0.5,
                        "{mode:?} {size:?}: batch workspace top {:?}",
                        workspace
                    );
                    assert!(
                        (workspace.left() - theme::SPACE_LG).abs() <= 0.5,
                        "{mode:?} {size:?}: batch workspace left {:?}",
                        workspace
                    );
                    assert!(
                        ((size.x - theme::SPACE_LG) - workspace.right()).abs() <= 0.5,
                        "{mode:?} {size:?}: batch workspace right {:?}",
                        workspace
                    );
                    let expected_bottom = size.y - STATUS_BAR_HEIGHT - 56.0 - theme::SPACE_LG;
                    assert!(
                        (workspace.bottom() - expected_bottom).abs() <= 0.5,
                        "{mode:?} {size:?}: batch workspace bottom {:?} != {expected_bottom}",
                        workspace
                    );
                } else {
                    let expected_bottom = size.y - STATUS_BAR_HEIGHT - theme::SPACE_LG;
                    assert!(
                        card_rect.right() <= size.x - theme::SPACE_LG + 0.5,
                        "{mode:?} tab {tab:?} {size:?}: card right {:?}",
                        card_rect
                    );
                    assert!(
                        (card_clip.top() - 54.0).abs() <= 0.5,
                        "{mode:?} tab {tab:?} {size:?}: scroll viewport top {:?}",
                        card_clip
                    );
                    assert!(
                        (card_clip.bottom() - expected_bottom).abs() <= 0.5,
                        "{mode:?} tab {tab:?} {size:?}: scroll viewport bottom {:?} != {expected_bottom}",
                        card_clip
                    );
                }
            }
        }
    }
}
