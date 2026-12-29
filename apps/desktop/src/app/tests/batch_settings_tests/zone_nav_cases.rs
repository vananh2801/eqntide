use super::*;
use crate::app::zone_nav::ZoneKind;
use crate::app::AppTab;
use std::path::PathBuf;

fn key_event(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn setup_batch_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::app::gpu::register_fonts(&ctx);
    ThemeTokens::apply_style(&ctx);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    ctx
}

fn tap_alt(ctx: &egui::Context, app: &mut App) -> egui::FullOutput {
    run_ui_pass_frame(
        ctx,
        app,
        vec![
            egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            key_event(egui::Key::AltLeft, true, egui::Modifiers::ALT),
            egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            key_event(egui::Key::AltLeft, false, egui::Modifiers::NONE),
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

fn has_focus_ring_on(output: &egui::FullOutput, rect: Rect, color: egui::Color32) -> bool {
    fn check(shape: &egui::Shape, rect: Rect, color: egui::Color32) -> bool {
        match shape {
            egui::Shape::Rect(shape) => {
                shape.stroke.color == color
                    && shape.stroke.width >= 2.0
                    && shape.rect.intersects(rect)
            }
            egui::Shape::Vec(shapes) => shapes.iter().any(|inner| check(inner, rect, color)),
            _ => false,
        }
    }
    output
        .shapes
        .iter()
        .any(|clipped| check(&clipped.shape, rect, color))
}

#[test]
fn batch_empty_and_drag_active_omit_file_queue_for_three_zones() {
    let ctx = setup_batch_ctx();
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    let zones: Vec<(usize, ZoneKind)> = app
        .navigation
        .zone_nav
        .snapshot
        .zones
        .iter()
        .map(|entry| (entry.number, entry.kind))
        .collect();
    assert_eq!(
        zones,
        vec![
            (1, ZoneKind::BatchToolbar),
            (2, ZoneKind::Footer),
            (3, ZoneKind::StatusBar),
        ]
    );
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::BatchToolbar)
            .unwrap()
            .control_ids
            .len(),
        3
    );
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::Footer)
            .unwrap()
            .control_ids
            .len(),
        3
    );

    let overlay = tap_alt(&ctx, &mut app);
    for num in ["1", "2", "3"] {
        assert!(has_rendered_text(&overlay, num));
    }
    assert!(!has_rendered_text(&overlay, "4"));
    press_key(&ctx, &mut app, egui::Key::Num1, egui::Modifiers::NONE);

    let current_zone = |app: &App| {
        app.navigation
            .zone_nav
            .snapshot
            .zone_for_focus(ctx.memory(|mem| mem.focused()))
    };
    assert_eq!(current_zone(&app), Some(ZoneKind::BatchToolbar));
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app), Some(ZoneKind::Footer));
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app), Some(ZoneKind::StatusBar));
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(current_zone(&app), Some(ZoneKind::BatchToolbar));

    // Even with queued items, active file drag omits BatchFileQueue and leaves only [Back].
    app.push_batch_item(batch::BatchItem::file(PathBuf::from("sample.docx")));
    let mut drag_out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
            hovered_files: vec![egui::HoveredFile {
                path: Some(PathBuf::from("offer.docx")),
                ..Default::default()
            }],
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    drag_out.textures_delta.clear();
    assert!(app.batch.file_drag.active);
    let drag_zones: Vec<(usize, ZoneKind)> = app
        .navigation
        .zone_nav
        .snapshot
        .zones
        .iter()
        .map(|entry| (entry.number, entry.kind))
        .collect();
    assert_eq!(
        drag_zones,
        vec![
            (1, ZoneKind::BatchToolbar),
            (2, ZoneKind::Footer),
            (3, ZoneKind::StatusBar),
        ]
    );
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(ZoneKind::BatchToolbar)
            .unwrap()
            .control_ids
            .len(),
        1
    );
}

#[test]
fn batch_queued_four_zones_scoped_tab_left_to_right_order_and_focus_rings() {
    let ctx = setup_batch_ctx();
    let tokens = ThemeTokens::for_mode(false);
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.persisted.batch_font_pt = Some(14.0);
    app.push_batch_item(batch::BatchItem::from_folder(
        PathBuf::from("Documents/lesson.docx"),
        PathBuf::from("Documents"),
    ));
    app.batch.batch_entries[0].outcome = batch::BatchOutcome::Completed {
        counts: [4, 4, 0, 0],
        output_path: PathBuf::from("/tmp/out/lesson.docx"),
    };
    app.batch.batch_entries[0].state.last_output = Some(batch::BatchRowOutput {
        file_dir: PathBuf::from("/tmp/out"),
        root_output_dir: None,
    });
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    let zones: Vec<(usize, ZoneKind)> = app
        .navigation
        .zone_nav
        .snapshot
        .zones
        .iter()
        .map(|entry| (entry.number, entry.kind))
        .collect();
    assert_eq!(
        zones,
        vec![
            (1, ZoneKind::BatchToolbar),
            (2, ZoneKind::BatchFileQueue),
            (3, ZoneKind::Footer),
            (4, ZoneKind::StatusBar),
        ]
    );

    // Zone 1 (BatchToolbar): [Back, Add files, Add folder, Select all, Deselect all, Clear all].
    tap_alt(&ctx, &mut app);
    press_key(&ctx, &mut app, egui::Key::Num1, egui::Modifiers::NONE);
    let toolbar_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchToolbar)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(toolbar_ids.len(), 6);
    let toolbar_row_lefts: Vec<f32> = toolbar_ids[1..]
        .iter()
        .map(|id| ctx.read_response(*id).unwrap().rect.left())
        .collect();
    assert!(
        toolbar_row_lefts.windows(2).all(|pair| pair[0] < pair[1]),
        "expected left-to-right toolbar order, got {toolbar_row_lefts:?}"
    );
    for &expected in toolbar_ids.iter().skip(1) {
        press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(expected));
    }
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(toolbar_ids[0]));

    // Zone 2 (BatchFileQueue): [group_disclosure, group_checkbox, file_checkbox, Details, Open folder].
    tap_alt(&ctx, &mut app);
    let disclosure_frame = press_key(&ctx, &mut app, egui::Key::Num2, egui::Modifiers::NONE);
    let queue_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(queue_ids.len(), 5);
    let disclosure_rect = ctx.read_response(queue_ids[0]).unwrap().rect;
    assert!(has_focus_ring_on(
        &disclosure_frame,
        disclosure_rect,
        tokens.accent
    ));

    let checkbox_frame = press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(queue_ids[1]));
    let group_checkbox_rect = ctx.read_response(queue_ids[1]).unwrap().rect;
    assert!(has_focus_ring_on(
        &checkbox_frame,
        group_checkbox_rect,
        tokens.accent
    ));

    for &expected in &queue_ids[2..] {
        press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(expected));
    }
    let details_left = ctx.read_response(queue_ids[3]).unwrap().rect.left();
    let open_folder_left = ctx.read_response(queue_ids[4]).unwrap().rect.left();
    assert!(
        details_left < open_folder_left,
        "expected Details left of Open folder ({details_left} < {open_folder_left})"
    );
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(queue_ids[0]));

    // While batch run is active, checkboxes are skipped in BatchFileQueue.
    app.batch.batch_run.running = true;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let running_queue_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(
        running_queue_ids,
        vec![queue_ids[0], queue_ids[3], queue_ids[4]]
    );
    app.batch.batch_run.running = false;
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    // Zone 3 (BatchFooter): [batch-target, batch-font-mode, DragValue, Overwrite, Convert].
    tap_alt(&ctx, &mut app);
    press_key(&ctx, &mut app, egui::Key::Num3, egui::Modifiers::NONE);
    let footer_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids
        .clone();
    assert_eq!(footer_ids.len(), 5);
    let footer_lefts: Vec<f32> = footer_ids
        .iter()
        .map(|id| ctx.read_response(*id).unwrap().rect.left())
        .collect();
    assert!(
        footer_lefts.windows(2).all(|pair| pair[0] < pair[1]),
        "expected left-to-right batch footer order, got {footer_lefts:?}"
    );
    for &expected in footer_ids.iter().skip(1) {
        press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(expected));
    }
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(footer_ids[0]));
}

#[test]
fn batch_virtualized_queue_tab_and_shift_tab_scroll_offscreen_rows() {
    let ctx = setup_batch_ctx();
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    for index in 0..30 {
        app.push_batch_item(batch::BatchItem::file(PathBuf::from(format!(
            "doc-{index:02}.docx"
        ))));
    }
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    let initial_edge = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .virtual_edge
        .clone()
        .expect("virtual edge");
    assert_eq!(initial_edge.row_range.start, 0);
    assert!(initial_edge.row_range.end < initial_edge.total_rows);
    let initial_end = initial_edge.row_range.end;
    let first_control = initial_edge.first_control.unwrap();
    let last_visible_control = initial_edge.last_control.unwrap();

    // Focus the last visible control and Tab into the off-screen row below.
    app.mark_keyboard_focus_visible(&ctx);
    ctx.memory_mut(|mem| mem.request_focus(last_visible_control));
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    let after_down = run_ui_pass_frame(&ctx, &mut app, vec![]);
    let focused_after_down = ctx.memory(|mem| mem.focused()).expect("focused next row");
    assert_ne!(focused_after_down, first_control);
    assert_ne!(focused_after_down, last_visible_control);
    let edge_after_down = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .virtual_edge
        .clone()
        .unwrap();
    assert!(edge_after_down.row_range.contains(&initial_end));
    let next_row_rect = ctx.read_response(focused_after_down).unwrap().rect;
    assert!(after_down.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Rect(shape) if shape.rect.intersects(next_row_rect) && shape.stroke.width >= 2.0
    )));

    // Step backward with Shift+Tab across row_range.start if scrolled past row 0.
    while app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .virtual_edge
        .as_ref()
        .unwrap()
        .row_range
        .start
        == 0
    {
        press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    }
    let scrolled_edge = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .virtual_edge
        .clone()
        .unwrap();
    assert!(scrolled_edge.row_range.start > 0);
    let edge_top_control = scrolled_edge.first_control.unwrap();
    ctx.memory_mut(|mem| mem.request_focus(edge_top_control));
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    let prev_target_row = scrolled_edge.row_range.start - 1;
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::SHIFT);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    let focused_after_up = ctx.memory(|mem| mem.focused()).expect("focused prev row");
    assert_ne!(focused_after_up, edge_top_control);
    let edge_after_up = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .virtual_edge
        .clone()
        .unwrap();
    assert!(edge_after_up.row_range.contains(&prev_target_row));
}

#[test]
fn batch_details_modal_and_dropdown_popup_take_precedence_over_zone_nav() {
    let ctx = setup_batch_ctx();
    let mut app = crate::app::tests::helpers::app();
    app.navigation.tab = AppTab::Batch;
    app.push_batch_item(batch::BatchItem::file(PathBuf::from("report.docx")));
    app.batch.batch_entries[0].outcome = batch::BatchOutcome::Completed {
        counts: [2, 2, 0, 0],
        output_path: PathBuf::from("/tmp/report.docx"),
    };
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    let details_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::BatchFileQueue)
        .unwrap()
        .control_ids[1];
    app.batch.batch_details = Some((0, details_id));
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    // Details modal blocks Alt overlay and Ctrl+Tab, keeps modal Tab/Esc, and restores focus.
    tap_alt(&ctx, &mut app);
    assert!(!app.navigation.zone_nav.overlay_open);
    let modal_focus_before = ctx.memory(|mem| mem.focused());
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    assert_ne!(ctx.memory(|mem| mem.focused()), modal_focus_before);
    press_key(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(app.batch.batch_details.is_none());
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(details_id));

    // Open batch-target dropdown popup suppresses Alt overlay and Ctrl+Tab until dismissed.
    tap_alt(&ctx, &mut app);
    press_key(&ctx, &mut app, egui::Key::Num3, egui::Modifiers::NONE);
    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(egui::Popup::is_any_open(&ctx));
    tap_alt(&ctx, &mut app);
    assert!(!app.navigation.zone_nav.overlay_open);
    let focus_in_popup = ctx.memory(|mem| mem.focused());
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::CTRL);
    assert_eq!(ctx.memory(|mem| mem.focused()), focus_in_popup);
    press_key(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&ctx));
}

#[test]
fn workspace_numeric_controls_support_two_mode_adjust_commit_and_escape_revert() {
    let dir = tempfile::tempdir().unwrap();
    let bg_png = dir.path().join("bg.png");
    let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([120, 120, 120, 255]));
    image::DynamicImage::ImageRgba8(img)
        .save_with_format(&bg_png, image::ImageFormat::Png)
        .unwrap();

    let ctx = setup_batch_ctx();
    let tokens = ThemeTokens::for_mode(false);
    let mut app = crate::app::tests::helpers::app();
    app.set_background_image_from_path(&bg_png, &ctx);
    app.persisted.background_accent_enabled = false;
    app.persisted.font_pt = 12.0;
    app.persisted.batch_font_pt = Some(14.0);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);

    // 1. Editor Font size (Footer control_ids[2]): Mode A adjust -> Enter -> commit -> Enter -> Esc revert.
    tap_alt(&ctx, &mut app);
    press_key(&ctx, &mut app, egui::Key::Num5, egui::Modifiers::NONE);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    let font_focus_frame = press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    let font_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids[2];
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(font_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    let font_rect = ctx.read_response(font_id).unwrap().rect;
    assert!(has_focus_ring_on(
        &font_focus_frame,
        font_rect,
        tokens.accent
    ));

    press_key(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(app.font_pt(), 13.0);
    press_key(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
    assert_eq!(app.font_pt(), 14.0);
    press_key(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.font_pt(), 13.0);
    press_key(&ctx, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
    assert_eq!(app.font_pt(), 12.0);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(font_id));

    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("24".into())]);
    assert_eq!(app.font_pt(), 24.0);
    let font_commit_frame = press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.font_pt(), 24.0);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(font_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    assert!(has_focus_ring_on(
        &font_commit_frame,
        font_rect,
        tokens.accent
    ));

    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("48".into())]);
    assert_eq!(app.font_pt(), 48.0);
    let font_revert_frame = press_key(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(app.font_pt(), 24.0);
    assert!(app.office.pending.is_none());
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(font_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    assert!(has_focus_ring_on(
        &font_revert_frame,
        font_rect,
        tokens.accent
    ));

    // 2. Settings Overlay opacity (SettingsContent control_ids[13]): Mode A arrows + Enter/Esc.
    app.navigation.tab = AppTab::Settings;
    let tall = Vec2::new(MIN_WINDOW_SIZE[0], 900.0);
    run_ui_pass_sized(&ctx, &mut app, tall);
    run_ui_pass_sized(&ctx, &mut app, tall);
    let settings_ids = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::SettingsContent)
        .unwrap()
        .control_ids
        .clone();
    let overlay_id = settings_ids[13];
    app.mark_keyboard_focus_visible(&ctx);
    ctx.memory_mut(|mem| mem.request_focus(overlay_id));
    let overlay_a = run_ui_pass_sized(&ctx, &mut app, tall);
    let overlay_rect = ctx.read_response(overlay_id).unwrap().rect;
    assert!(has_focus_ring_on(&overlay_a, overlay_rect, tokens.accent));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));

    let press_tall = |app: &mut App, key: egui::Key| {
        run_ui_pass_sized_events(
            &ctx,
            app,
            tall,
            vec![key_event(key, true, egui::Modifiers::NONE)],
        )
    };
    press_tall(&mut app, egui::Key::ArrowUp);
    assert!((app.persisted.background_opacity - 0.82).abs() < 1e-5);
    press_tall(&mut app, egui::Key::ArrowRight);
    assert!((app.persisted.background_opacity - 0.83).abs() < 1e-5);
    press_tall(&mut app, egui::Key::ArrowDown);
    assert!((app.persisted.background_opacity - 0.82).abs() < 1e-5);
    press_tall(&mut app, egui::Key::ArrowLeft);
    assert!((app.persisted.background_opacity - 0.81).abs() < 1e-5);

    press_tall(&mut app, egui::Key::Enter);
    assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    run_ui_pass_sized_events(&ctx, &mut app, tall, vec![egui::Event::Text("60".into())]);
    assert!((app.persisted.background_opacity - 0.60).abs() < 1e-5);
    press_tall(&mut app, egui::Key::Enter);
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(overlay_id));
    assert!((app.persisted.background_opacity - 0.60).abs() < 1e-5);

    press_tall(&mut app, egui::Key::Enter);
    run_ui_pass_sized_events(&ctx, &mut app, tall, vec![egui::Event::Text("90".into())]);
    assert!((app.persisted.background_opacity - 0.90).abs() < 1e-5);
    let overlay_revert = press_tall(&mut app, egui::Key::Escape);
    assert!((app.persisted.background_opacity - 0.60).abs() < 1e-5);
    assert_eq!(app.navigation.tab, AppTab::Settings);
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(overlay_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    assert!(has_focus_ring_on(
        &overlay_revert,
        overlay_rect,
        tokens.accent
    ));

    // 3. Batch fixed font pt (Footer control_ids[2]): Mode A arrows + Enter/Esc.
    app.navigation.tab = AppTab::Batch;
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    run_ui_pass_frame(&ctx, &mut app, vec![]);
    tap_alt(&ctx, &mut app);
    press_key(&ctx, &mut app, egui::Key::Num2, egui::Modifiers::NONE);
    press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    let batch_focus = press_key(&ctx, &mut app, egui::Key::Tab, egui::Modifiers::NONE);
    let batch_font_id = app
        .navigation
        .zone_nav
        .snapshot
        .zone(ZoneKind::Footer)
        .unwrap()
        .control_ids[2];
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(batch_font_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    let batch_rect = ctx.read_response(batch_font_id).unwrap().rect;
    assert!(has_focus_ring_on(&batch_focus, batch_rect, tokens.accent));

    press_key(&ctx, &mut app, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(app.persisted.batch_font_pt, Some(15.0));
    press_key(&ctx, &mut app, egui::Key::ArrowRight, egui::Modifiers::NONE);
    assert_eq!(app.persisted.batch_font_pt, Some(16.0));
    press_key(&ctx, &mut app, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(app.persisted.batch_font_pt, Some(15.0));
    press_key(&ctx, &mut app, egui::Key::ArrowLeft, egui::Modifiers::NONE);
    assert_eq!(app.persisted.batch_font_pt, Some(14.0));

    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("20".into())]);
    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(app.persisted.batch_font_pt, Some(20.0));
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(batch_font_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));

    press_key(&ctx, &mut app, egui::Key::Enter, egui::Modifiers::NONE);
    run_ui_pass_frame(&ctx, &mut app, vec![egui::Event::Text("36".into())]);
    assert_eq!(app.persisted.batch_font_pt, Some(36.0));
    let batch_revert = press_key(&ctx, &mut app, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(app.persisted.batch_font_pt, Some(20.0));
    assert_eq!(ctx.memory(|mem| mem.focused()), Some(batch_font_id));
    assert!(!crate::ui::focus::is_numeric_manual_edit_active(&ctx));
    assert!(has_focus_ring_on(&batch_revert, batch_rect, tokens.accent));
}
