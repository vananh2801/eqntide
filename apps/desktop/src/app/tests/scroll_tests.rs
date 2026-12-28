use super::super::*;
use super::helpers::*;
use crate::app::AppTab;
use crate::theme;
use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};

fn wheel(direction: f32) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: egui::vec2(0.0, direction),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }
}

fn frame(ctx: &egui::Context, app: &mut App, events: Vec<Event>) -> egui::FullOutput {
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
        events,
        ..Default::default()
    };
    app.prepare_wheel_input(ctx, &mut input);
    let mut output = ctx.run_ui(input, |ui| app.draw_ui(ui));
    output.textures_delta.clear();
    output
}

#[track_caller]
pub(super) fn check_top(ctx: &egui::Context, app: &mut App, pointer: Pos2) {
    frame(ctx, app, vec![Event::PointerMoved(pointer)]);
    for _ in 0..3 {
        frame(ctx, app, vec![wheel(1.0)]);
        frame(ctx, app, vec![]);
        assert!(
            !ctx.input(|input| input.is_scrolling()),
            "smoothing at {pointer:?}"
        );
    }
}

#[test]
fn blocked_settings_and_shortcuts_stop_without_moving_parent() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Settings;
    let left = Pos2::new(120.0, 280.0);
    frame(&ctx, &mut app, vec![]);
    check_top(&ctx, &mut app, left);
    let mut time = 1.0;
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
    let open = super::shortcut_tests::run_wheel_and_settle(
        &ctx, &mut app, screen, &mut time, left, -600.0,
    );
    let first = find_text_center(&open, |text| text == "Set shortcut");
    let parent = find_text_center(&open, |text| text == "Save equation");
    check_top(&ctx, &mut app, first);
    let settled = frame(&ctx, &mut app, vec![]);
    assert_eq!(
        find_text_center(&settled, |text| text == "Save equation"),
        parent
    );
    assert_eq!(
        find_text_center(&settled, |text| text == "Set shortcut"),
        first
    );
}

#[test]
fn blocked_canvas_suggestions_stop_at_first_row() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![Event::Text(r"\left".into())]);
    let open = frame(&ctx, &mut app, vec![]);
    let row = find_text_center(&open, |text| text.contains("Square brackets"));
    check_top(&ctx, &mut app, row);
    let after = frame(&ctx, &mut app, vec![]);
    assert_eq!(
        find_text_center(&after, |text| text.contains("Square brackets")),
        row
    );
}

#[test]
fn dropdown_scrollbar_drag_dismiss_and_reopen_preserve_selection() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Settings;
    let left = Pos2::new(120.0, 280.0);
    frame(&ctx, &mut app, vec![Event::PointerMoved(left)]);
    let mut time = 0.2;
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
    let settings = super::shortcut_tests::run_wheel_and_settle(
        &ctx, &mut app, screen, &mut time, left, -600.0,
    );
    let trigger = find_text_center(&settings, |text| {
        text == app.tr(crate::i18n::TextKey::ShortcutsAllCategories)
    });
    frame(&ctx, &mut app, click_events(trigger));
    let open = frame(&ctx, &mut app, vec![]);
    let row = find_text_center(&open, |text| {
        text == app.tr(crate::i18n::TextKey::ShortcutsAssignedOnly)
    });
    let track = scroll_tracks(
        &open,
        ThemeTokens::for_mode(false).scrollbar_colors().track,
        theme::EDITOR_SCROLLBAR_WIDTH,
    )
    .into_iter()
    .find(|rect| {
        rect.left() > row.x
            && rect.contains(egui::pos2(rect.center().x, row.y))
            && rect.height() < 250.0
    })
    .expect("menu track");
    frame(&ctx, &mut app, vec![Event::PointerMoved(row), wheel(-1.0)]);
    assert!(ctx.input(|input| input.is_scrolling()));
    let start = track.center_top() + egui::vec2(0., 30.);
    let end = track.center_bottom() - egui::vec2(0., 10.);
    let mut press = click_events(start);
    press.pop();
    frame(&ctx, &mut app, press);
    assert!(!ctx.input(|input| input.is_scrolling()));
    frame(&ctx, &mut app, vec![Event::PointerMoved(end)]);
    frame(&ctx, &mut app, vec![click_events(end).pop().unwrap()]);
    let moved = frame(&ctx, &mut app, vec![]);
    assert!(egui::Popup::is_any_open(&ctx));
    let label = app.tr(crate::i18n::TextKey::ShortcutsAssignedOnly);
    assert!(!moved.shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Text(text)
            if text.galley.text() == label && shape.clip_rect.contains(text.pos))
    }));
    frame(&ctx, &mut app, vec![Event::PointerMoved(row), wheel(1.0)]);
    assert!(ctx.input(|input| input.is_scrolling()));
    frame(&ctx, &mut app, click_events(left));
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(!ctx.input(|input| input.is_scrolling()));
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, click_events(trigger));
    frame(&ctx, &mut app, vec![]);
    assert!(egui::Popup::is_any_open(&ctx));
    assert!(app.shortcut_ui.shortcut_filter == ShortcutCategoryFilter::All);
    assert!(!ctx.input(|input| input.is_scrolling()));
}

#[test]
fn shortcut_preview_pages_survive_small_scrolls_and_reversals() {
    use super::shortcut_tests::run_wheel_and_settle;
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Settings;
    frame(&ctx, &mut app, vec![]);
    let mut time = 1.0;
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
    let open = run_wheel_and_settle(
        &ctx,
        &mut app,
        screen,
        &mut time,
        Pos2::new(120., 280.),
        -600.,
    );
    let point = find_text_center(&open, |text| text == "Set shortcut");
    let initial = app.palette_texture_ids();
    assert!(!initial.is_empty());
    run_wheel_and_settle(&ctx, &mut app, screen, &mut time, point, -120.);
    assert_eq!(app.palette_texture_ids(), initial);
    run_wheel_and_settle(&ctx, &mut app, screen, &mut time, point, -640.);
    assert_ne!(app.palette_texture_ids(), initial);
    run_wheel_and_settle(&ctx, &mut app, screen, &mut time, point, 640.);
    assert_eq!(app.palette_texture_ids(), initial);
}

fn timed_frame(
    ctx: &egui::Context,
    app: &mut App,
    time: &mut f64,
    events: Vec<Event>,
) -> egui::FullOutput {
    *time += 1.0 / 60.0;
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
        time: Some(*time),
        predicted_dt: 1.0 / 60.0,
        events,
        ..Default::default()
    };
    app.prepare_wheel_input(ctx, &mut input);
    let mut output = ctx.run_ui(input, |ui| app.draw_ui(ui));
    output.textures_delta.clear();
    output
}

fn key_press(key: egui::Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn dropdown_keyboard_and_programmatic_dismissal_stop_residual_wheel_motion() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Settings;
    let mut time = 0.2;
    let left = Pos2::new(120.0, 280.0);
    timed_frame(&ctx, &mut app, &mut time, vec![Event::PointerMoved(left)]);
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE));
    let settings = super::shortcut_tests::run_wheel_and_settle(
        &ctx, &mut app, screen, &mut time, left, -600.0,
    );
    let trigger = find_text_center(&settings, |text| {
        text == app.tr(crate::i18n::TextKey::ShortcutsAllCategories)
    });
    let underlying_pos = find_text_center(&settings, |text| text == "Set shortcut");

    // 1. Keyboard dismissal (ArrowDown + Enter) while wheel smoothing is active.
    timed_frame(&ctx, &mut app, &mut time, click_events(trigger));
    let open = timed_frame(&ctx, &mut app, &mut time, vec![]);
    assert!(egui::Popup::is_any_open(&ctx));
    let row = find_text_center(&open, |text| {
        text == app.tr(crate::i18n::TextKey::ShortcutsAssignedOnly)
    });
    let track = scroll_tracks(
        &open,
        ThemeTokens::for_mode(false).scrollbar_colors().track,
        theme::EDITOR_SCROLLBAR_WIDTH,
    )
    .into_iter()
    .find(|rect| {
        rect.left() > row.x
            && rect.contains(egui::pos2(rect.center().x, row.y))
            && rect.height() < 250.0
    })
    .expect("menu track");

    // Wheeling over the scrollbar track (outside the inner scroll viewport) stops smoothing.
    timed_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![Event::PointerMoved(track.center()), wheel(-1.0)],
    );
    assert!(ctx.input(|input| input.is_scrolling()));
    let after_track_wheel = timed_frame(&ctx, &mut app, &mut time, vec![]);
    assert!(!ctx.input(|input| input.is_scrolling()));
    assert_eq!(
        find_text_center(&after_track_wheel, |text| text == "Set shortcut"),
        underlying_pos
    );

    // Wheeling inside the overflowing list keeps smoothing active, then Enter dismisses cleanly.
    timed_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![
            Event::PointerMoved(row),
            wheel(-1.0),
            key_press(egui::Key::ArrowDown),
        ],
    );
    assert!(ctx.input(|input| input.is_scrolling()));
    timed_frame(&ctx, &mut app, &mut time, vec![key_press(egui::Key::Enter)]);
    assert!(!egui::Popup::is_any_open(&ctx));
    let after_enter = timed_frame(&ctx, &mut app, &mut time, vec![]);
    assert!(!ctx.input(|input| input.is_scrolling()));
    assert_eq!(
        find_text_center(&after_enter, |text| text == "Set shortcut"),
        underlying_pos
    );

    // 2. Programmatic dismissal while wheel smoothing is active.
    app.shortcut_ui.shortcut_filter = ShortcutCategoryFilter::All;
    timed_frame(&ctx, &mut app, &mut time, click_events(trigger));
    let reopened = timed_frame(&ctx, &mut app, &mut time, vec![]);
    assert!(egui::Popup::is_any_open(&ctx));
    let row = find_text_center(&reopened, |text| {
        text == app.tr(crate::i18n::TextKey::ShortcutsAssignedOnly)
    });
    timed_frame(
        &ctx,
        &mut app,
        &mut time,
        vec![Event::PointerMoved(row), wheel(-1.0)],
    );
    assert!(ctx.input(|input| input.is_scrolling()));
    egui::Popup::close_all(&ctx);
    let after_close = timed_frame(&ctx, &mut app, &mut time, vec![]);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(!ctx.input(|input| input.is_scrolling()));
    assert_eq!(
        find_text_center(&after_close, |text| text == "Set shortcut"),
        underlying_pos
    );
}
