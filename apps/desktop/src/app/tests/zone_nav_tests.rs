use super::{super::*, helpers::*};
use crate::app::zone_nav::ZoneKind;
use crate::settings::{BackgroundMode, StartupFocus};

fn key_event(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn tap_alt(ctx: &egui::Context, app: &mut App, key: egui::Key) -> egui::FullOutput {
    run_ui_pass_frame(
        ctx,
        app,
        vec![
            egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            key_event(key, true, egui::Modifiers::ALT),
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            key_event(key, false, egui::Modifiers::NONE),
        ],
    )
}

fn press_key(
    ctx: &egui::Context,
    app: &mut App,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> egui::FullOutput {
    run_ui_pass_frame(ctx, app, vec![key_event(key, true, modifiers)])
}

fn has_rect_shape(
    output: &egui::FullOutput,
    predicate: impl Fn(&egui::epaint::RectShape) -> bool,
) -> bool {
    fn check_shape(
        shape: &egui::Shape,
        predicate: &impl Fn(&egui::epaint::RectShape) -> bool,
    ) -> bool {
        match shape {
            egui::Shape::Rect(rect) => predicate(rect),
            egui::Shape::Vec(shapes) => shapes.iter().any(|inner| check_shape(inner, predicate)),
            _ => false,
        }
    }
    output
        .shapes
        .iter()
        .any(|clipped| check_shape(&clipped.shape, &predicate))
}

fn setup_context(dark_mode: bool) -> egui::Context {
    let ctx = egui::Context::default();
    crate::app::gpu::register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

#[test]
fn editor_alt_tap_opens_overlay_with_red_active_badge_and_chords_do_not_open() {
    for dark_mode in [false, true] {
        let ctx = setup_context(dark_mode);
        let mut app = crate::app::tests::helpers::app();
        run_ui_pass_frame(&ctx, &mut app, vec![]);
        let canvas_id = App::editor_focus_id(StartupFocus::Canvas);
        assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

        // Alt+F chord does not open overlay.
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                key_event(egui::Key::AltLeft, true, egui::Modifiers::ALT),
                key_event(egui::Key::F, true, egui::Modifiers::ALT),
                key_event(egui::Key::AltLeft, false, egui::Modifiers::NONE),
            ],
        );
        assert!(!app.navigation.zone_nav.overlay_open);

        // Ctrl+Alt+V chord does not open overlay.
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::ModifiersChanged(egui::Modifiers::CTRL),
                egui::Event::ModifiersChanged(egui::Modifiers::CTRL | egui::Modifiers::ALT),
                key_event(
                    egui::Key::V,
                    true,
                    egui::Modifiers::CTRL | egui::Modifiers::ALT,
                ),
                egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            ],
        );
        assert!(!app.navigation.zone_nav.overlay_open);

        // Alt+Tab (WindowFocused(false)) does not open overlay.
        run_ui_pass_frame(
            &ctx,
            &mut app,
            vec![
                key_event(egui::Key::AltLeft, true, egui::Modifiers::ALT),
                egui::Event::WindowFocused(false),
                key_event(egui::Key::AltLeft, false, egui::Modifiers::NONE),
            ],
        );
        assert!(!app.navigation.zone_nav.overlay_open);

        // Standalone Alt tap opens the 6-zone overlay with badge 3 (Equation Canvas) highlighted in red.
        let overlay = tap_alt(&ctx, &mut app, egui::Key::AltLeft);
        assert!(app.navigation.zone_nav.overlay_open);
        assert_eq!(app.navigation.zone_nav.snapshot.zones.len(), 6);
        for num in ["1", "2", "3", "4", "5", "6"] {
            assert!(
                has_rendered_text(&overlay, num),
                "missing zone badge {num} in overlay"
            );
        }
        let expected_red = if dark_mode {
            egui::Color32::from_rgb(235, 77, 75)
        } else {
            egui::Color32::from_rgb(214, 48, 49)
        };
        let three_pos = find_text_center(&overlay, |text| text == "3");
        assert!(has_rect_shape(&overlay, |shape| {
            shape.fill == expected_red && shape.rect.contains(three_pos)
        }));
    }
}

#[test]
fn overlay_tab_enter_number_jump_and_cancel_preserve_option_a_semantics() {
    let ctx = setup_context(false);
    let mut app = crate::app::tests::helpers::app();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let canvas_id = App::editor_focus_id(StartupFocus::Canvas);
    let latex_id = App::editor_focus_id(StartupFocus::Latex);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Open overlay (starts at zone 3 = index 2).
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);

    // Tab -> highlight 4 (canvas keeps underlying focus), Shift+Tab -> 3, Tab -> 4.
    let step_forward = press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    let four_pos = find_text_center(&step_forward, |text| text == "4");
    assert!(has_rect_shape(&step_forward, |shape| {
        shape.fill == egui::Color32::from_rgb(214, 48, 49) && shape.rect.contains(four_pos)
    }));
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Enter confirms focus move to LaTeX Source (zone 4) and closes overlay.
    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!app.navigation.zone_nav.overlay_open);
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));

    // Esc cancels overlay and keeps focus on LaTeX Source.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);
    press_key(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!app.navigation.zone_nav.overlay_open);
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));

    // Second Alt tap cancels overlay and keeps focus on LaTeX Source.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);
    tap_alt(&ctx, &mut app, egui::Key::AltRight);
    assert!(!app.navigation.zone_nav.overlay_open);
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));

    // Pointer click cancels overlay.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);
    run_ui_pass_frame(&ctx, &mut app, click_events(Pos2::new(10.0, 10.0)));
    assert!(!app.navigation.zone_nav.overlay_open);

    // Number key 2 jumps directly to Palette and closes overlay.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(app.navigation.zone_nav.overlay_open);
    press_key(&ctx, &mut app, egui::Key::Num2, egui::Modifiers::NONE);
    assert!(!app.navigation.zone_nav.overlay_open);
    let focused = ctx.memory(|mem| mem.focused());
    assert_eq!(
        app.navigation.zone_nav.snapshot.zone_for_focus(focused),
        Some(ZoneKind::Palette)
    );
}

#[test]
fn ctrl_tab_and_ctrl_shift_tab_cycle_all_six_editor_zones_with_wraparound() {
    let ctx = setup_context(false);
    let mut app = crate::app::tests::helpers::app();
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    let current_zone = |ctx: &egui::Context, app: &App| {
        let focused = ctx.memory(|mem| mem.focused());
        app.navigation.zone_nav.snapshot.zone_for_focus(focused)
    };
    assert_eq!(current_zone(&ctx, &app), Some(ZoneKind::EquationCanvas));

    // Ctrl+Shift+Tab from Canvas -> Palette.
    press_key(
        &ctx,
        &mut app,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert!(!app.navigation.zone_nav.overlay_open);
    assert_eq!(current_zone(&ctx, &app), Some(ZoneKind::Palette));

    // Ctrl+Shift+Tab -> Sidebar -> wraps to StatusBar.
    press_key(
        &ctx,
        &mut app,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert_eq!(current_zone(&ctx, &app), Some(ZoneKind::Sidebar));
    press_key(
        &ctx,
        &mut app,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert_eq!(current_zone(&ctx, &app), Some(ZoneKind::StatusBar));

    // Ctrl+Tab from StatusBar wraps back to Sidebar (zone 1).
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&ctx, &app), Some(ZoneKind::Sidebar));
}

#[test]
fn zone_scoped_tab_traps_footer_and_status_bar_while_keeping_canvas_and_latex_locked() {
    let ctx = setup_context(false);
    let mut app = crate::app::tests::helpers::app();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let canvas_id = App::editor_focus_id(StartupFocus::Canvas);
    let latex_id = App::editor_focus_id(StartupFocus::Latex);

    // Canvas Tab/Shift+Tab remain focus-locked no-ops.
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    assert!(app.source.latex.is_empty());

    // Jump to LaTeX Source -> Tab/Shift+Tab remain focus-locked no-ops without inserting '\t'.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num4, egui::Modifiers::NONE);
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));
    run_ui_pass_frame(
        &ctx,
        &mut app,
        vec![
            key_event(egui::Key::Tab, true, egui::Modifiers::NONE),
            egui::Event::Text("\t".into()),
        ],
    );
    assert!(ctx.memory(|mem| mem.has_focus(latex_id)));
    assert!(app.source.latex.is_empty());

    // Jump to Footer (5): Tab cycles strictly through Footer controls and wraps; ArrowUp adjusts Font size.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num5, egui::Modifiers::NONE);
    let footer_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .expect("footer zone")
        .control_ids
        .clone();
    assert!(footer_ids.len() >= 5);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(footer_ids[0]));

    for &expected_id in footer_ids.iter().skip(1) {
        press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(expected_id));
    }
    // Wrap from last Footer control back to first.
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(footer_ids[0]));

    // Shift+Tab wraps backward to last Footer control.
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert_eq!(
        ctx.memory(|mem| mem.focused()),
        Some(*footer_ids.last().unwrap())
    );

    // Move to Font size DragValue and verify ArrowUp adjusts value while keeping focus on Font size.
    let font_before = app.font_pt();
    let font_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids[2];
    ctx.memory_mut(|mem| mem.request_focus(font_id));
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    press_key(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(font_id));
    assert!(app.font_pt() > font_before);

    // Jump to Status bar (6): Tab cycles strictly among enabled Status bar controls and wraps.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num6, egui::Modifiers::NONE);
    let status_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::StatusBar)
        .expect("status zone")
        .control_ids
        .clone();
    assert!(status_ids.len() >= 5);
    for expected_idx in 1..=status_ids.len() {
        press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(
            ctx.memory(|mem| mem.focused()),
            Some(status_ids[expected_idx % status_ids.len()])
        );
    }
}

#[test]
fn palette_2d_arrows_auto_scroll_remember_last_tile_and_restore_editor_focus() {
    let ctx = setup_context(false);
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "LogicSetsSymbols".into();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let canvas_id = App::editor_focus_id(StartupFocus::Canvas);

    // Jump to Palette (2) and move right across many columns so horizontal scroll advances.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num2, egui::Modifiers::NONE);
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone_for_focus(ctx.memory(|mem| mem.focused())),
        Some(ZoneKind::Palette)
    );

    for _ in 0..22 {
        press_key(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
    }
    press_key(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    let focused_tile_id = ctx
        .memory(|mem| mem.focused())
        .expect("focused palette tile");
    let palette_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Palette)
        .expect("palette zone")
        .control_ids
        .clone();
    let focused_tile_pos = palette_ids
        .iter()
        .position(|id| *id == focused_tile_id)
        .expect("focused tile in palette");
    assert!(focused_tile_pos > 20);

    // Verify the palette scrolled horizontally to keep the focused tile visible.
    let scroll_offset_x = crate::perf::wheel::test_support::HorizontalWheelRegion::load(&ctx)
        .expect("palette horizontal wheel region")
        .offset;
    assert!(
        scroll_offset_x > 50.0,
        "expected palette horizontal scroll > 50.0, got {scroll_offset_x}"
    );

    // Activating the tile inserts its template and restores focus to Canvas.
    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));
    assert!(!app.source.latex.is_empty());

    // Pressing Ctrl+Shift+Tab returns directly to the remembered Palette tile.
    press_key(
        &ctx,
        &mut app,
        egui::Key::Tab,
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
    );
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(focused_tile_id));

    // Switch to MatricesAndBoxes and verify 2D arrow traversal reaches the trailing matrix tool block.
    app.persisted.category = "MatricesAndBoxes".into();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num2, egui::Modifiers::NONE);
    for _ in 0..16 {
        press_key(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
    }
    let custom_out = press_key(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
    let custom_center = find_text_center(&custom_out, |text| text == "Custom");
    let custom_id = ctx
        .memory(|mem| mem.focused())
        .expect("custom matrix button");
    let after_down = press_key(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    let plus_row_center = find_text_center(&after_down, |text| text == "+ row");
    assert!(plus_row_center.y > custom_center.y);
    let after_right = press_key(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
    let minus_row_center = find_text_center(&after_right, |text| text == "− row");
    assert!(minus_row_center.x > plus_row_center.x);
    press_key(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(custom_id));
    press_key(&ctx, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
    assert_ne!(ctx.memory(|mem| mem.focused()), Some(custom_id));
}

#[test]
fn sidebar_arrows_and_keyboard_vs_pointer_activation_preserve_expected_focus() {
    let ctx = setup_context(false);
    let mut app = crate::app::tests::helpers::app();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let canvas_id = App::editor_focus_id(StartupFocus::Canvas);

    // Jump to Sidebar (1): default focus lands on currently selected category (index 0).
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num1, egui::Modifiers::NONE);
    let sidebar_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Sidebar)
        .expect("sidebar zone")
        .control_ids
        .clone();
    assert_eq!(sidebar_ids.len(), crate::palette::UI_GROUPS.len());
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(sidebar_ids[0]));

    // ArrowUp wraps to the last category; ArrowDown moves forward.
    press_key(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(
        ctx.memory(|mem| mem.focused()),
        Some(*sidebar_ids.last().unwrap())
    );
    press_key(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(sidebar_ids[0]));
    press_key(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(sidebar_ids[1]));

    // Keyboard Enter activates category and keeps keyboard focus on that category button.
    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.persisted.category, crate::palette::UI_GROUPS[1].id);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(sidebar_ids[1]));
    assert!(app.navigation.zone_nav.keyboard_focus_visible);

    // Pointer click on a Sidebar button clears keyboard focus ring and restores Canvas focus.
    let first_cat_pos = find_text_center(&run_ui_pass_frame(&ctx, &mut app, vec![]), |text| {
        text == crate::palette::UI_GROUPS[0].label
    });
    run_ui_pass_frame(&ctx, &mut app, click_events(first_cat_pos));
    assert_eq!(app.persisted.category, crate::palette::UI_GROUPS[0].id);
    assert!(!app.navigation.zone_nav.keyboard_focus_visible);
    assert!(ctx.memory(|mem| mem.has_focus(canvas_id)));

    // Activating Footer MathType/OMML via keyboard Enter keeps focus on the toggle button.
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    press_key(&ctx, &mut app, egui::Key::Num5, egui::Modifiers::NONE);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    let omml_id = ctx.memory(|mem| mem.focused()).expect("omml button id");
    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.persisted.target, crate::settings::DocumentTarget::Omml);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(omml_id));
}

#[test]
fn focus_rings_render_in_light_dark_and_image_background_modes() {
    for (dark_mode, bg_mode, seed) in [
        (false, BackgroundMode::Solid, None),
        (true, BackgroundMode::Solid, None),
        (true, BackgroundMode::Image, Some([64, 160, 255])),
    ] {
        let ctx = setup_context(dark_mode);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.background_mode = bg_mode;
        app.persisted.background_accent = seed;
        if bg_mode == BackgroundMode::Image {
            app.background.background_texture = Some(ctx.load_texture(
                "test-bg",
                egui::ColorImage::filled([2, 2], egui::Color32::from_rgb(32, 96, 180)),
                egui::TextureOptions::LINEAR,
            ));
        }
        let tokens = ThemeTokens::for_mode_with_background_and_accent(
            dark_mode,
            bg_mode == BackgroundMode::Image,
            app.persisted.background_opacity,
            seed,
        );
        run_ui_pass_frame(&ctx, &mut app, vec![]);

        // Focus a standard Sidebar button via Alt -> 1 -> verifies accent ring.
        tap_alt(&ctx, &mut app, egui::Key::AltLeft);
        let sidebar_frame = press_key(&ctx, &mut app, egui::Key::Num1, egui::Modifiers::NONE);
        assert!(has_rect_shape(&sidebar_frame, |shape| {
            shape.stroke.color == tokens.accent && shape.stroke.width >= 2.0
        }));

        // Navigate to Footer Save button -> verifies high-contrast primary focus border.
        tap_alt(&ctx, &mut app, egui::Key::AltLeft);
        press_key(&ctx, &mut app, egui::Key::Num5, egui::Modifiers::NONE);
        let save_frame = press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::SHIFT);
        let focused_save_id = ctx
            .memory(|mem| mem.focused())
            .expect("save format menu or save");
        assert!(app
            .navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::Footer)
            .unwrap()
            .control_ids
            .contains(&focused_save_id));
        assert!(has_rect_shape(&save_frame, |shape| {
            shape.stroke.color == tokens.primary_fg && shape.stroke.width >= 2.0
        }));
    }
}

#[test]
fn modals_popups_and_shortcut_capture_suppress_alt_overlay_and_ctrl_tab() {
    let ctx = setup_context(false);
    let mut app = crate::app::tests::helpers::app();
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    // 1. Blocking modal (MatrixDialog) suppresses Alt-tap and Ctrl+Tab while keeping ModalInput Tab trap.
    app.matrix_dialog = Some(MatrixDialog::default());
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    let modal_focus_before = ctx.memory(|mem| mem.focused());
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_ne!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_key(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.matrix_dialog.is_none());
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(ctx.memory(|mem| mem.has_focus(App::editor_focus_id(StartupFocus::Canvas))));

    // 2. Inline \command popup suppresses Alt-tap and Ctrl+Tab.
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text(r"\alp".into())]);
    assert!(app.canvas_input.command_input.is_some());
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert!(app.canvas_input.command_input.is_some());
    app.dismiss_command_input();

    // 3. Save format menu and pin picker suppress Alt-tap and Ctrl+Tab.
    app.office.save_format_menu_open = true;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    let focus_before_menu = ctx.memory(|mem| mem.focused());
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), focus_before_menu);
    app.office.save_format_menu_open = false;

    app.open_pins();
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    assert!(app.is_pin_picker_open());
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert!(!app.navigation.zone_nav.overlay_open);
    app.dismiss_pin_picker(&ctx);

    // 4. Settings shortcut capture suppresses Alt-tap and Ctrl+Tab.
    app.navigation.tab = AppTab::Settings;
    app.shortcut_ui.shortcut_capture = Some(r"\frac{#?}{#?}");
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app, egui::Key::AltLeft);
    assert!(!app.navigation.zone_nav.overlay_open);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert!(!app.navigation.zone_nav.overlay_open);
}
