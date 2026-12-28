use super::super::*;
use super::helpers::*;
use crate::app::AppTab;
use crate::i18n::{Language, TextKey};
use crate::{batch, theme};
use egui::Shape;

fn context(mode: egui::Theme) -> egui::Context {
    let ctx = egui::Context::default();
    crate::app::gpu::register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(mode);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

fn press(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn trigger(output: &egui::FullOutput, app: &App, label: &str, width: f32) -> Rect {
    let pos = find_text_center(output, |text| text == label);
    let button = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Rect(shape) if shape.rect.contains(pos) && shape.rect.width() == width => {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("dropdown background");
    assert_eq!(button.height(), theme::BUTTON_HEIGHT);
    let text = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(shape) if shape.galley.text() == label && button.contains(shape.pos) => {
                Some(shape)
            }
            _ => None,
        })
        .unwrap();
    assert!((text.pos.x - button.left() - 10.0).abs() < 1.0);
    assert!(text.pos.x + text.galley.size().x <= button.right() - 29.0);
    assert_caret(output, app, button, "caret-down");
    button
}

#[track_caller]
fn assert_caret(output: &egui::FullOutput, app: &App, button: Rect, name: &str) {
    let texture = app.palette.ui_icons.get(name).unwrap().id();
    let icons: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(shape)
                if button.contains(shape.rect.center())
                    && shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == texture) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(icons.len(), 1, "expected {name} inside {button:?}");
    assert_eq!(icons[0].size(), Vec2::splat(16.0));
    assert!(
        icons[0]
            .center()
            .distance(button.right_center() - egui::vec2(15.0, 0.0))
            < 1.0
    );
}

#[test]
fn batch_dropdown_geometry_selection_and_disabled_state() {
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        for language in [Language::En, Language::Vi, Language::Ru] {
            let ctx = context(mode);
            let mut app = crate::app::tests::helpers::app();
            app.navigation.tab = AppTab::Batch;
            app.persisted.language = language;
            app.persisted.batch_target = 0;
            let frame = run_ui_pass_frame(&ctx, &mut app, vec![]);
            let target = trigger(&frame, &app, batch::target_label(language, 0), 185.0);
            let size = trigger(&frame, &app, app.tr(TextKey::BatchAuto), 85.0);
            assert!(target.right() < size.left());
            for (button, click, next) in [
                (
                    target,
                    target.left_center() + egui::vec2(12.0, 0.0),
                    batch::target_label(language, 1),
                ),
                (
                    size,
                    size.right_center() - egui::vec2(15.0, 0.0),
                    app.tr(TextKey::BatchFixed),
                ),
            ] {
                run_ui_pass_frame(&ctx, &mut app, click_events(click));
                let open = run_ui_pass_frame(&ctx, &mut app, vec![]);
                assert!(button.contains(find_icon_center(&open, &app, "caret-up")));
                let option = find_text_center(&open, |text| text == next);
                let popup = open
                    .shapes
                    .iter()
                    .flat_map(|clipped| match &clipped.shape {
                        Shape::Vec(shapes) => shapes.as_slice(),
                        shape => std::slice::from_ref(shape),
                    })
                    .find_map(|shape| match shape {
                        Shape::Rect(shape)
                            if shape.rect.contains(option)
                                && shape.fill
                                    == ThemeTokens::for_mode(mode == egui::Theme::Dark)
                                        .control_bg
                                && shape.corner_radius == theme::SURFACE_CORNER_RADIUS =>
                        {
                            Some(shape.rect)
                        }
                        _ => None,
                    })
                    .expect("popup surface");
                assert!(
                    (button.top() - popup.bottom() - 6.0).abs() < 1.0,
                    "{button:?} {popup:?}"
                );
                run_ui_pass_frame(&ctx, &mut app, click_events(option));
                let closed = run_ui_pass_frame(&ctx, &mut app, vec![]);
                assert!(!egui::Popup::is_any_open(&ctx));
                assert_eq!(button, trigger(&closed, &app, next, button.width()));
            }
            assert_eq!(app.persisted.batch_target, 1);
            assert_eq!(
                app.persisted.batch_font_pt,
                Some(app.batch.batch_fixed_font_pt)
            );
            app.batch.batch_run.running = true;
            run_ui_pass_frame(&ctx, &mut app, vec![]);
            for button in [target, size] {
                run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
                assert!(!egui::Popup::is_any_open(&ctx));
            }
        }
    }
}

#[test]
fn matrix_dropdown_escape_only_dismisses_list() {
    for (mode, language) in [
        (egui::Theme::Dark, Language::Ru),
        (egui::Theme::Light, Language::Vi),
    ] {
        let ctx = context(mode);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.language = language;
        app.matrix_dialog = Some(MatrixDialog::default());
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let frame = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let button = trigger(&frame, &app, app.tr(TextKey::MatrixParentheses), 156.0);
        run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
        let open = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let option = find_text_center(&open, |text| text == app.tr(TextKey::MatrixBrackets));
        assert!(option.y > button.bottom());
        assert_caret(&open, &app, button, "caret-down");
        run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let focus = ctx.memory(|memory| memory.focused());
        run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert_ne!(focus, ctx.memory(|memory| memory.focused()));
        run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
        assert!(!egui::Popup::is_any_open(&ctx));
        assert!(app.matrix_dialog.is_some());
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
        let open = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(egui::Popup::is_any_open(&ctx));
        let brackets = find_text_center(&open, |text| text == app.tr(TextKey::MatrixBrackets));
        run_ui_pass_frame(&ctx, &mut app, click_events(brackets));
        assert_eq!(app.matrix_dialog.unwrap().fence, "brackets");
    }
}

#[test]
fn shortcut_dropdown_escape_and_selection() {
    for (mode, language) in [
        (egui::Theme::Dark, Language::Vi),
        (egui::Theme::Light, Language::Ru),
    ] {
        let ctx = context(mode);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.language = language;
        app.navigation.tab = AppTab::Settings;
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
        let mut time = 0.2;
        let left = Pos2::new(120.0, 280.0);
        run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)]);
        let frame = super::shortcut_tests::run_wheel_and_settle(
            &ctx, &mut app, screen, &mut time, left, -600.0,
        );
        let button = trigger(&frame, &app, app.tr(TextKey::ShortcutsAllCategories), 196.0);
        assert!(screen.contains_rect(button));
        run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
        let open = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let first_option =
            find_text_center(&open, |text| text == app.tr(TextKey::ShortcutsAssignedOnly));
        let caret = if first_option.y < button.top() {
            "caret-up"
        } else {
            "caret-down"
        };
        assert_caret(&open, &app, button, caret);
        time += 0.3;
        let scrolled = super::shortcut_tests::run_wheel_and_settle(
            &ctx,
            &mut app,
            screen,
            &mut time,
            first_option,
            -20.0,
        );
        let moved = find_text_center(&scrolled, |text| {
            text == app.tr(TextKey::ShortcutsAssignedOnly)
        });
        assert!(moved.y < first_option.y);
        super::shortcut_tests::run_wheel_and_settle(
            &ctx,
            &mut app,
            screen,
            &mut time,
            first_option,
            40.0,
        );
        run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
        assert!(!egui::Popup::is_any_open(&ctx));
        assert!(app.shortcut_ui.shortcut_filter == ShortcutCategoryFilter::All);
        let closed = run_ui_pass_frame(&ctx, &mut app, vec![]);
        assert!(button.contains(find_icon_center(&closed, &app, "caret-down")));
        run_ui_pass_frame(&ctx, &mut app, click_events(button.center()));
        let open = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let assigned =
            find_text_center(&open, |text| text == app.tr(TextKey::ShortcutsAssignedOnly));
        run_ui_pass_frame(&ctx, &mut app, click_events(assigned));
        assert!(app.shortcut_ui.shortcut_filter == ShortcutCategoryFilter::AssignedOnly);
    }
}

#[test]
fn dropdown_caret_follows_the_list_when_it_flips_above_the_trigger() {
    let ctx = context(egui::Theme::Light);
    let mut app = crate::app::tests::helpers::app();
    let frame = |app: &mut App, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                ui.add_space(245.0);
                crate::ui::dropdown::Selector::new(
                    ui,
                    &mut app.palette.ui_icons,
                    ThemeTokens::for_mode(false),
                    "edge",
                    150.0,
                    "Trigger",
                )
                .show(egui::RectAlign::BOTTOM_START, |ui| {
                    ui.label("First option");
                    ui.label("Last option");
                });
            },
        );
        output.textures_delta.clear();
        output
    };
    let closed = frame(&mut app, vec![]);
    let button = trigger(&closed, &app, "Trigger", 150.0);
    frame(&mut app, click_events(button.center()));
    let open = frame(&mut app, vec![]);
    assert!(find_text_center(&open, |text| text == "Last option").y < button.top());
    assert_caret(&open, &app, button, "caret-up");
}
