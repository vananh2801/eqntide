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
    trigger_matching(output, app, label, |rect_width| rect_width == width)
}

fn trigger_at_least(output: &egui::FullOutput, app: &App, label: &str, min_width: f32) -> Rect {
    trigger_matching(output, app, label, |rect_width| rect_width >= min_width)
}

fn trigger_matching(
    output: &egui::FullOutput,
    app: &App,
    label: &str,
    width_matches: impl Fn(f32) -> bool,
) -> Rect {
    let pos = find_text_center(output, |text| text == label);
    let button = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Rect(shape)
                if shape.rect.contains(pos)
                    && shape.rect.height() == theme::BUTTON_HEIGHT
                    && width_matches(shape.rect.width()) =>
            {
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
    assert!(
        !text.galley.rows.iter().any(|row| row.text().contains('…')),
        "dropdown label {label:?} truncated inside {button:?}"
    );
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
            let target = trigger_at_least(&frame, &app, batch::target_label(language, 0), 185.0);
            let size = trigger_at_least(&frame, &app, app.tr(TextKey::BatchAuto), 85.0);
            if language == Language::En {
                assert_eq!(target.width(), 185.0);
                assert_eq!(size.width(), 85.0);
            }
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

fn key_with_mods(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn tap_alt(ctx: &egui::Context, app: &mut App) -> egui::FullOutput {
    run_ui_pass_frame(
        ctx,
        app,
        vec![
            egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            key_with_mods(egui::Key::AltLeft, true, egui::Modifiers::ALT),
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            key_with_mods(egui::Key::AltLeft, false, egui::Modifiers::NONE),
        ],
    )
}

fn has_focus_ring_around_point(
    output: &egui::FullOutput,
    point: Pos2,
    color: egui::Color32,
    corner_radius: egui::CornerRadius,
) -> bool {
    fn check_shape(
        shape: &Shape,
        point: Pos2,
        color: egui::Color32,
        corner_radius: egui::CornerRadius,
    ) -> bool {
        match shape {
            Shape::Rect(rect) => {
                rect.stroke.color == color
                    && rect.stroke.width >= 2.0
                    && rect.corner_radius == corner_radius
                    && rect.rect.contains(point)
            }
            Shape::Vec(shapes) => shapes
                .iter()
                .any(|inner| check_shape(inner, point, color, corner_radius)),
            _ => false,
        }
    }
    output
        .shapes
        .iter()
        .any(|clipped| check_shape(&clipped.shape, point, color, corner_radius))
}

fn find_last_text_center(output: &egui::FullOutput, predicate: impl Fn(&str) -> bool) -> Pos2 {
    output
        .shapes
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text_shape) if predicate(text_shape.galley.text()) => {
                Some(clipped.shape.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("expected matching popup text shape")
}

#[test]
fn keyboard_dropdown_flow_across_workspaces() {
    let ctx = context(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let mut app = crate::app::tests::helpers::app();

    // 1. Batch Target dropdown (BatchFooter).
    app.navigation.tab = AppTab::Batch;
    app.persisted.batch_target = 0;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app);
    let focused_frame = run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Num2)]);
    let target_id = ctx.memory(|mem| mem.focused()).expect("batch target id");
    let target_pos = find_text_center(&focused_frame, |text| {
        text == batch::target_label(app.persisted.language, 0)
    });
    assert!(has_focus_ring_around_point(
        &focused_frame,
        target_pos,
        tokens.accent,
        theme::CONTROL_CORNER_RADIUS,
    ));

    // Enter opens list and focuses the selected option; ArrowUp wraps to the last option.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(egui::Popup::is_any_open(&ctx));
    let opened_batch = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let first_pos = find_last_text_center(&opened_batch, |text| {
        text == batch::target_label(app.persisted.language, 0)
    });
    assert!(has_focus_ring_around_point(
        &opened_batch,
        first_pos,
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowUp)]);
    let last_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let last_label = batch::target_label(app.persisted.language, batch::TARGETS.len() - 1);
    let last_pos = find_text_center(&last_open, |text| text == last_label);
    assert!(has_focus_ring_around_point(
        &last_open,
        last_pos,
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));

    // Esc hides list without changing selection and restores keyboard focus to the trigger.
    let after_esc = run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.persisted.batch_target, 0);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(target_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);
    assert!(has_focus_ring_around_point(
        &after_esc,
        target_pos,
        tokens.accent,
        theme::CONTROL_CORNER_RADIUS,
    ));

    // Enter opens on selected first option -> Tab/Shift+Tab trapped -> ArrowDown -> Enter selects second option.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(egui::Popup::is_any_open(&ctx));
    let first_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let first_focus_id = ctx.memory(|mem| mem.focused());
    assert!(has_focus_ring_around_point(
        &first_open,
        find_last_text_center(&first_open, |text| {
            text == batch::target_label(app.persisted.language, 0)
        }),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Tab)]);
    assert_eq!(ctx.memory(|mem| mem.focused()), first_focus_id);
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_with_mods(egui::Key::Tab, true, egui::Modifiers::SHIFT)],
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), first_focus_id);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let second_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let second_label = batch::target_label(app.persisted.language, 1);
    let second_pos = find_text_center(&second_open, |text| text == second_label);
    assert!(has_focus_ring_around_point(
        &second_open,
        second_pos,
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.persisted.batch_target, 1);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(target_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);
    let closed_batch = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &closed_batch,
        find_text_center(&closed_batch, |text| text == second_label),
        tokens.accent,
        theme::CONTROL_CORNER_RADIUS,
    ));

    // 2. TikZ Engine dropdown (TikzFooter).
    app.navigation.tab = AppTab::Tikz;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(
        app.persisted.tikz_engine,
        eqntide::tikz::TikzEngine::Pdflatex
    );
    tap_alt(&ctx, &mut app);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Num4)]);
    let engine_id = ctx.memory(|mem| mem.focused()).expect("tikz engine id");

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(egui::Popup::is_any_open(&ctx));
    let tikz_first = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &tikz_first,
        find_last_text_center(&tikz_first, |text| text == "pdfLaTeX"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    let tikz_after_esc = run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(
        app.persisted.tikz_engine,
        eqntide::tikz::TikzEngine::Pdflatex
    );
    assert!(has_rendered_text(&tikz_after_esc, "pdfLaTeX"));
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(engine_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(
        app.persisted.tikz_engine,
        eqntide::tikz::TikzEngine::Xelatex
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(engine_id));
    let tikz_closed = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_rendered_text(&tikz_closed, "XeLaTeX"));
    assert!(has_focus_ring_around_point(
        &tikz_closed,
        find_text_center(&tikz_closed, |text| text == "XeLaTeX"),
        tokens.accent,
        theme::CONTROL_CORNER_RADIUS,
    ));

    // 3. Settings Category Filter dropdown (SettingsContent).
    app.navigation.tab = AppTab::Settings;
    app.shortcut_ui.shortcut_filter = ShortcutCategoryFilter::All;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Num1)]);
    let filter_label = app.tr(TextKey::ShortcutsAllCategories).to_owned();
    let mut filter_id = None;
    for _ in 0..30 {
        let frame = run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Tab)]);
        let pos = frame
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text_shape) if text_shape.galley.text() == filter_label => {
                    Some(clipped.shape.visual_bounding_rect().center())
                }
                _ => None,
            });
        if let Some(pos) = pos {
            if has_focus_ring_around_point(&frame, pos, tokens.accent, theme::CONTROL_CORNER_RADIUS)
            {
                filter_id = ctx.memory(|mem| mem.focused());
                break;
            }
        }
    }
    let filter_id = filter_id.expect("focused shortcut category filter via zone nav");

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(egui::Popup::is_any_open(&ctx));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowUp)]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_ne!(ctx.memory(|mem| mem.focused()), Some(filter_id));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(app.shortcut_ui.shortcut_filter == ShortcutCategoryFilter::All);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(filter_id));

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let assigned_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let assigned_pos = find_text_center(&assigned_open, |text| {
        text == app.tr(TextKey::ShortcutsAssignedOnly)
    });
    assert!(has_focus_ring_around_point(
        &assigned_open,
        assigned_pos,
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(app.shortcut_ui.shortcut_filter == ShortcutCategoryFilter::AssignedOnly);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(filter_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);
}

#[test]
fn upward_dropdown_arrows_wrap_and_trap_tab_on_batch_target_and_tikz_engine() {
    let ctx = context(egui::Theme::Dark);
    let tokens = ThemeTokens::for_mode(true);
    let mut app = crate::app::tests::helpers::app();

    // 1. Batch Target (RectAlign::TOP_START) with non-first option preselected.
    app.navigation.tab = AppTab::Batch;
    app.persisted.batch_target = 1;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Num2)]);
    let target_id = ctx
        .memory(|mem| mem.focused())
        .expect("batch target trigger");

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(egui::Popup::is_any_open(&ctx));
    let opened = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let second_label = batch::target_label(app.persisted.language, 1);
    assert!(has_focus_ring_around_point(
        &opened,
        find_last_text_center(&opened, |text| text == second_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    let second_option_id = ctx.memory(|mem| mem.focused()).expect("selected option id");

    // Tab and Shift+Tab stay trapped on the focused option.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Tab)]);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(second_option_id));
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_with_mods(egui::Key::Tab, true, egui::Modifiers::SHIFT)],
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(second_option_id));

    // ArrowDown cycles across remaining options and wraps around to index 0.
    let total_targets = batch::TARGETS.len();
    for step in 2..total_targets {
        run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
        let frame = run_ui_pass_frame(&ctx, &mut app, vec![]);
        let label = batch::target_label(app.persisted.language, step);
        assert!(has_focus_ring_around_point(
            &frame,
            find_last_text_center(&frame, |text| text == label),
            tokens.accent,
            theme::COMPACT_CORNER_RADIUS,
        ));
    }
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let wrapped_first = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &wrapped_first,
        find_last_text_center(&wrapped_first, |text| {
            text == batch::target_label(app.persisted.language, 0)
        }),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));

    // ArrowUp wraps back to last option.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowUp)]);
    let wrapped_last = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let last_label = batch::target_label(app.persisted.language, total_targets - 1);
    assert!(has_focus_ring_around_point(
        &wrapped_last,
        find_last_text_center(&wrapped_last, |text| text == last_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));

    // Esc dismisses without changing value and restores focus to trigger.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.persisted.batch_target, 1);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(target_id));

    // Re-open, ArrowDown once wraps from index 1 to index 0 -> selects index 0, restores focus.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(app.persisted.batch_target, 0);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(target_id));

    // 2. TikZ Engine (RectAlign::TOP_START) with ArrowDown/ArrowUp wraparound and Tab trap.
    app.persisted.tikz_engine = eqntide::tikz::TikzEngine::Xelatex;
    app.activate_tikz_tab();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Num4)]);
    let engine_id = ctx
        .memory(|mem| mem.focused())
        .expect("tikz engine trigger");

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(egui::Popup::is_any_open(&ctx));
    let tikz_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &tikz_open,
        find_last_text_center(&tikz_open, |text| text == "XeLaTeX"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    let xelatex_opt_id = ctx.memory(|mem| mem.focused()).expect("xelatex option id");
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Tab)]);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(xelatex_opt_id));

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let lua_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &lua_open,
        find_last_text_center(&lua_open, |text| text == "LuaLaTeX"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let pdf_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &pdf_open,
        find_last_text_center(&pdf_open, |text| text == "pdfLaTeX"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowUp)]);
    let back_to_lua = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &back_to_lua,
        find_last_text_center(&back_to_lua, |text| text == "LuaLaTeX"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert_eq!(
        app.persisted.tikz_engine,
        eqntide::tikz::TikzEngine::Lualatex
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(engine_id));
}

#[test]
fn standalone_save_split_format_menus_support_full_keyboard_flow_on_editor_and_tikz() {
    use crate::app::zone_nav::ZoneKind;
    use crate::settings::{StandaloneSaveFormat, TikzSaveFormat};

    let ctx = context(egui::Theme::Dark);
    ctx.enable_accesskit();
    let tokens = ThemeTokens::for_mode(true);
    let mut app = crate::app::tests::helpers::app();

    // 1. Standalone Editor Save split format menu.
    app.navigation.tab = AppTab::Editor;
    app.persisted.save_format = StandaloneSaveFormat::Png;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let editor_caret_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .expect("editor footer zone")
        .control_ids
        .last()
        .copied()
        .expect("editor save caret id");
    ctx.memory_mut(|mem| mem.request_focus(editor_caret_id));
    app.mark_keyboard_focus_visible(&ctx);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    // Enter opens menu and focuses selected option (PNG).
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(app.office.save_format_menu_open);
    let editor_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &editor_open,
        find_last_text_center(&editor_open, |text| text == "PNG"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    let png_opt_id = ctx.memory(|mem| mem.focused()).expect("png option id");

    // Tab / Shift+Tab stay trapped inside the menu.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Tab)]);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(png_opt_id));
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![key_with_mods(egui::Key::Tab, true, egui::Modifiers::SHIFT)],
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(png_opt_id));

    // ArrowDown cycles PNG -> EMF -> MathML -> PNG, ArrowUp wraps back to MathML.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let emf_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &emf_open,
        find_last_text_center(&emf_open, |text| text == "EMF"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let mathml_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &mathml_open,
        find_last_text_center(&mathml_open, |text| text == "MathML"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let wrapped_png = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &wrapped_png,
        find_last_text_center(&wrapped_png, |text| text == "PNG"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowUp)]);
    let wrapped_mathml = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &wrapped_mathml,
        find_last_text_center(&wrapped_mathml, |text| text == "MathML"),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));

    // Esc closes without changing format and restores focus cleanly to the Save caret button.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
    assert!(!app.office.save_format_menu_open);
    assert_eq!(app.persisted.save_format, StandaloneSaveFormat::Png);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_caret_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_caret_id));

    // Re-open with Space -> ArrowDown -> Enter selects EMF and restores focus to the caret button.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Space)]);
    assert!(app.office.save_format_menu_open);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!app.office.save_format_menu_open);
    assert_eq!(app.persisted.save_format, StandaloneSaveFormat::Emf);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_caret_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(editor_caret_id));

    // 2. Standalone TikZ Save split format menu.
    app.persisted.tikz_save_format = TikzSaveFormat::Png;
    app.activate_tikz_tab();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let tikz_caret_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .expect("tikz footer zone")
        .control_ids
        .last()
        .copied()
        .expect("tikz save caret id");
    ctx.memory_mut(|mem| mem.request_focus(tikz_caret_id));
    app.mark_keyboard_focus_visible(&ctx);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(app.tikz.save_menu_open);
    let tikz_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let png_label = app.tr(TextKey::TikzSavePng).to_owned();
    let svg_label = app.tr(TextKey::TikzSaveSvg).to_owned();
    let tex_label = app.tr(TextKey::TikzSaveTex).to_owned();
    assert!(has_focus_ring_around_point(
        &tikz_open,
        find_last_text_center(&tikz_open, |text| text == png_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    let tikz_png_opt = ctx.memory(|mem| mem.focused()).expect("tikz png option id");
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Tab)]);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(tikz_png_opt));

    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let svg_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &svg_open,
        find_last_text_center(&svg_open, |text| text == svg_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let tex_open = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &tex_open,
        find_last_text_center(&tex_open, |text| text == tex_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    let tikz_wrapped = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &tikz_wrapped,
        find_last_text_center(&tikz_wrapped, |text| text == png_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowUp)]);
    let tikz_up_wrapped = run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(has_focus_ring_around_point(
        &tikz_up_wrapped,
        find_last_text_center(&tikz_up_wrapped, |text| text == tex_label),
        tokens.accent,
        theme::COMPACT_CORNER_RADIUS,
    ));

    // Esc closes without changing format and restores focus to the TikZ caret button.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Escape)]);
    assert!(!app.tikz.save_menu_open);
    assert_eq!(app.persisted.tikz_save_format, TikzSaveFormat::Png);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(tikz_caret_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);

    // Re-open -> ArrowDown -> Enter selects SVG and restores focus to the TikZ caret button.
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::ArrowDown)]);
    run_ui_pass_frame(&ctx, &mut app, vec![press(egui::Key::Enter)]);
    assert!(!app.tikz.save_menu_open);
    assert_eq!(app.persisted.tikz_save_format, TikzSaveFormat::Svg);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(tikz_caret_id));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);
}
