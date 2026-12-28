use super::helpers::*;
use crate::app::AppTab;
use crate::{
    app::App,
    i18n::{Language, TextKey},
    settings::{Settings, StandaloneSaveFormat},
    theme::{self, ThemeTokens},
};
use eframe::egui::{self, epaint::RectShape, Color32, CornerRadius, Rect, Shape, Stroke};

#[test]
fn all_save_formats_and_office_fit_the_minimum_footer_in_each_language() {
    for language in [Language::En, Language::Vi, Language::Ru] {
        let ctx = test_context();
        let mut app = crate::app::tests::helpers::app();
        app.persisted.language = language;
        ctx.set_theme(if language == Language::Vi {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        });

        for (format, key) in [
            (StandaloneSaveFormat::Png, TextKey::SessionSavePng),
            (StandaloneSaveFormat::Emf, TextKey::SessionSaveEmf),
            (StandaloneSaveFormat::Mathml, TextKey::SessionSaveMathml),
        ] {
            app.persisted.save_format = format;
            let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let label = app.tr(key);
            let label_rect = accessible_button_rect(&output, label);
            let menu_rect =
                accessible_button_rect(&output, app.tr(TextKey::SessionSaveFormatTooltip));
            assert_eq!(label_rect.right(), menu_rect.left());
            assert_eq!(label_rect.height(), theme::BUTTON_HEIGHT);
            assert_eq!(menu_rect.height(), theme::BUTTON_HEIGHT);
            assert_eq!(menu_rect.width(), theme::BUTTON_HEIGHT);
            let menu_icon = find_icon_center(&output, &app, "caret-down");
            assert!(menu_rect.contains(menu_icon));
            let text_pos = find_text_center(&output, |text| text == label);
            assert!(label_rect.contains(text_pos));
            assert_footer_fit(&output, &app, label_rect.union(menu_rect));
            let popup = open_menu(&ctx, &mut app, menu_rect.center());
            assert!(menu_rect.contains(find_icon_center(&popup, &app, "caret-up")));
            run_ui_pass_frame(&ctx, &mut app, click_events(Pos2::new(2.0, 2.0)));
            let closed = run_ui_pass_frame(&ctx, &mut app, vec![]);
            assert!(menu_rect.contains(find_icon_center(&closed, &app, "caret-down")));
        }

        app.office.session = Some("office".into());
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_footer_fit(
            &output,
            &app,
            accessible_button_rect(&output, app.tr(TextKey::SessionSaveReturn)),
        );
        assert!(output
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .iter()
            .all(|(_, node)| { node.label() != Some(app.tr(TextKey::SessionSaveFormatTooltip)) }));
    }
}

#[test]
fn split_segments_and_popup_use_theme_geometry_and_hover_colors() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = test_context();
        ctx.set_theme(theme);
        let tokens = ThemeTokens::for_mode(theme == egui::Theme::Dark);
        let mut app = crate::app::tests::helpers::app();
        let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let primary = accessible_button_rect(&output, "Save PNG");
        let menu = accessible_button_rect(&output, "Choose save format");
        let hovered = run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(menu.center())],
        );
        assert_eq!(
            rect_with_fill(&hovered, primary.center(), tokens.primary_bg).corner_radius,
            CornerRadius {
                nw: 6,
                sw: 6,
                ne: 0,
                se: 0
            }
        );
        assert_eq!(
            rect_with_fill(&hovered, menu.center(), tokens.primary_hover_bg).corner_radius,
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: 6,
                se: 6
            }
        );
        assert!(hovered.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::LineSegment { points, stroke }
                if *stroke == Stroke::new(1.0, tokens.primary_fg.gamma_multiply(0.3))
                    && points[0] == menu.left_top() && points[1] == menu.left_bottom())
        }));

        let mut press_events = click_events(menu.center());
        let release = press_events.pop().unwrap();
        let pressed = run_ui_pass_frame(&ctx, &mut app, press_events);
        assert_eq!(
            rect_with_fill(&pressed, menu.center(), tokens.primary_active_bg).stroke,
            Stroke::new(
                1.0,
                if tokens.dark_mode {
                    tokens.text_primary
                } else {
                    tokens.primary_fg
                },
            )
        );
        let _ = run_ui_pass_frame(&ctx, &mut app, vec![release]);
        assert!(app.office.save_format_menu_open);
        let popup = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(menu.contains(find_icon_center(&popup, &app, "caret-up")));
        let selected = find_text_center(&popup, |text| text == "PNG");
        let frame = popup
            .shapes
            .iter()
            .flat_map(|clipped| match &clipped.shape {
                Shape::Vec(shapes) => shapes.as_slice(),
                shape => std::slice::from_ref(shape),
            })
            .find_map(|shape| match shape {
                Shape::Rect(frame)
                    if frame.corner_radius == theme::SURFACE_CORNER_RADIUS
                        && frame.rect.contains(selected)
                        && (frame.rect.bottom() - menu.top() + 6.0).abs() <= 1.0 =>
                {
                    Some(frame)
                }
                _ => None,
            })
            .expect("format menu frame 6px above the split button");
        assert!((frame.rect.right() - menu.right()).abs() <= 1.0);
        assert_eq!(
            rect_with_fill(&popup, selected, tokens.selected_bg).corner_radius,
            theme::COMPACT_CORNER_RADIUS
        );

        let emf = find_text_center(&popup, |text| text == "EMF");
        let hover = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(emf)]);
        let row = rect_with_fill(&hover, emf, tokens.control_hover_bg);
        assert_eq!(row.stroke, Stroke::NONE);
        assert_eq!(row.corner_radius, theme::COMPACT_CORNER_RADIUS);
        assert_eq!(
            hover.platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );

        let hover = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(selected)]);
        assert_eq!(
            rect_with_fill(&hover, selected, tokens.selected_hover_bg).corner_radius,
            theme::COMPACT_CORNER_RADIUS
        );
    }
}

#[test]
fn choosing_a_format_updates_and_persists_without_saving_the_equation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let ctx = test_context();
    let mut app = crate::app::tests::helpers::app().with_settings_path(path.clone(), Some(&ctx));
    let menu = menu_center(&ctx, &mut app);

    for (format, row, label) in [
        (StandaloneSaveFormat::Emf, "EMF", "Save EMF"),
        (StandaloneSaveFormat::Mathml, "MathML", "Save MathML"),
        (StandaloneSaveFormat::Png, "PNG", "Save PNG"),
    ] {
        let popup = open_menu(&ctx, &mut app, menu);
        let row = find_text_center(&popup, |text| text == row);
        let _ = run_ui_pass_frame(&ctx, &mut app, click_events(row));
        assert!(!app.office.save_format_menu_open);
        assert!(!app.office.save_clicked && !app.office.busy);
        assert_eq!(app.persisted.save_format, format);
        assert_eq!(Settings::load_from_path(&path).save_format, format);
        let updated = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(has_rendered_text(&updated, label));
        assert!(find_icon_center(&updated, &app, "caret-down").distance(menu) < 1.0);
    }

    let saved_file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    saved_file
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000))
        .unwrap();
    let saved_at = saved_file.metadata().unwrap().modified().unwrap();
    drop(saved_file);

    let popup = open_menu(&ctx, &mut app, menu);
    let png = find_text_center(&popup, |text| text == "PNG");
    let _ = run_ui_pass_frame(&ctx, &mut app, click_events(png));
    assert!(!app.office.save_format_menu_open);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        saved_at
    );
}

#[test]
fn format_menu_dismisses_and_keeps_canvas_keyboard_input_out() {
    let ctx = test_context();
    let mut app = crate::app::tests::helpers::app();
    let menu = menu_center(&ctx, &mut app);
    open_menu(&ctx, &mut app, menu);
    let canvas = egui::Id::unique("equation-canvas");
    ctx.memory_mut(|memory| memory.request_focus(canvas));
    let math = app.document.editor.math();
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("x".into())]);
    assert_eq!(app.document.editor.math(), math);

    let _ = run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!app.office.save_format_menu_open);
    assert!(app.office.pending.is_none() && !app.office.allow_close);
    assert!(ctx.memory(|memory| memory.has_focus(canvas)));

    for position in [Pos2::new(2.0, 2.0), menu] {
        open_menu(&ctx, &mut app, menu);
        let _ = run_ui_pass_frame(&ctx, &mut app, click_events(position));
        assert!(!app.office.save_format_menu_open);
    }

    open_menu(&ctx, &mut app, menu);
    app.source.draft_dirty = true;
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!app.office.save_format_menu_open);
    app.source.draft_dirty = false;
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);

    open_menu(&ctx, &mut app, menu);
    app.navigation.tab = AppTab::Settings;
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!app.office.save_format_menu_open);
    app.navigation.tab = AppTab::Editor;
    let _ = run_ui_pass_frame(&ctx, &mut app, vec![]);

    open_menu(&ctx, &mut app, menu);
    app.office.loading_session = Some("office".into());
    app.tx
        .send(crate::Event::Session(
            "office".into(),
            Ok(serde_json::json!({ "state": "waiting", "latex": "x" })),
        ))
        .unwrap();
    let output = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(!app.office.save_format_menu_open);
    assert!(has_rendered_text(&output, "Save & Return to Document"));
    assert_eq!(app.persisted.save_format, StandaloneSaveFormat::Png);
}

fn test_context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::app::gpu::register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx.enable_accesskit();
    ctx
}

fn menu_center(ctx: &egui::Context, app: &mut App) -> Pos2 {
    accessible_button_rect(&run_ui_pass_frame(ctx, app, vec![]), "Choose save format").center()
}

#[track_caller]
fn open_menu(ctx: &egui::Context, app: &mut App, menu: Pos2) -> egui::FullOutput {
    let _ = run_ui_pass_frame(ctx, app, click_events(menu));
    assert!(app.office.save_format_menu_open);
    run_ui_pass_frame(ctx, app, vec![])
}

fn assert_footer_fit(output: &egui::FullOutput, app: &App, save: Rect) {
    let pin = find_icon_center(output, app, "pin");
    assert!(
        save.left() + 0.5 >= pin.x + super::super::pins::PIN_BUTTON_WIDTH / 2.0,
        "pin at {pin:?}, save at {save:?}, language {:?}, format {:?}, office {}",
        app.persisted.language,
        app.persisted.save_format,
        app.office.session.is_some()
    );
    assert!((save.center().y - pin.y).abs() <= 1.0);
    assert!((save.right() - (super::super::MIN_WINDOW_SIZE[0] - theme::SPACE_LG)).abs() <= 1.0);
}

#[track_caller]
fn rect_with_fill(output: &egui::FullOutput, pos: Pos2, fill: Color32) -> &RectShape {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.fill == fill && rect.rect.contains(pos) => Some(rect),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing fill {fill:?} at {pos:?}"))
}

#[test]
fn fitting_save_menu_stops_wheel_without_changing_format() {
    let ctx = test_context();
    let mut app = crate::app::tests::helpers::app();
    let initial = app.persisted.save_format;
    let menu = menu_center(&ctx, &mut app);
    let popup = open_menu(&ctx, &mut app, menu);
    let position = find_text_center(&popup, |text| text == "EMF");
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(position)]);
    for direction in [-1.0, 1.0] {
        let event = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, direction),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        };
        let current = run_ui_pass_frame(&ctx, &mut app, vec![event]);
        assert_eq!(find_text_center(&current, |text| text == "EMF"), position);
        assert!(app.office.save_format_menu_open);
        assert_eq!(app.persisted.save_format, initial);
        let mut raw = egui::RawInput::default();
        app.prepare_wheel_input(&ctx, &mut raw);
        assert!(matches!(
            raw.events.first(),
            Some(egui::Event::MouseWheel {
                phase: egui::TouchPhase::Cancel,
                ..
            })
        ));
        ctx.run_ui(raw, |_| {}).textures_delta.clear();
        assert!(!ctx.input(|input| input.is_scrolling()));
        if direction < 0.0 {
            run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(position)]);
        }
    }
}
