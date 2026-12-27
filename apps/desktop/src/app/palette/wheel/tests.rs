use super::*;
use eframe::egui::{Modifiers, MouseWheelSource, MouseWheelUnit, Pos2, TouchPhase};

fn new_app() -> App {
    let (sender, receiver) = std::sync::mpsc::channel();
    App::from_parts(None, crate::EventSender::new(sender), receiver, vec![])
}

fn wheel(delta: Vec2, unit: MouseWheelUnit, source: MouseWheelSource) -> Event {
    Event::MouseWheel {
        unit,
        delta,
        phase: TouchPhase::Move,
        source,
        modifiers: Modifiers::NONE,
    }
}

fn frame(app: &mut App, ctx: &egui::Context, time: f64, events: Vec<Event>) {
    let mut raw = egui::RawInput {
        time: Some(time),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1058.0, 570.0))),
        events,
        ..Default::default()
    };
    app.prepare_wheel_input(ctx, &mut raw);
    ctx.run_ui(raw, |ui| app.draw_shell(ui))
        .textures_delta
        .clear();
}

fn region(ctx: &egui::Context) -> PaletteWheelRegion {
    ctx.data(|data| data.get_temp(egui::Id::unique(PALETTE_WHEEL_ID)))
        .unwrap()
}

#[test]
fn fitting_and_boundary_wheels_stop_smoothing_without_moving_the_pointer() {
    for dpi in [1.0, 1.25, 2.0] {
        for category in ["Fractions", "LogicSetsSymbols"] {
            for right_edge in [false, true] {
                for unit in [MouseWheelUnit::Line, MouseWheelUnit::Point] {
                    let ctx = egui::Context::default();
                    ctx.set_pixels_per_point(dpi);
                    let mut app = new_app();
                    app.category = category.into();
                    frame(&mut app, &ctx, 0.0, vec![]);
                    let mut layout = region(&ctx);
                    if right_edge {
                        layout.offset = layout.max_offset;
                    }
                    // Isolate the input boundary from ScrollArea's own stored offset.
                    ctx.data_mut(|data| {
                        data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), layout.clone())
                    });
                    let position = layout.viewport.center();
                    let direction = if right_edge { -1.0 } else { 1.0 };
                    let mut raw = egui::RawInput {
                        events: vec![
                            Event::PointerMoved(position),
                            wheel(
                                Vec2::new(0.0, direction * 120.0),
                                unit,
                                MouseWheelSource::Unknown,
                            ),
                        ],
                        ..Default::default()
                    };
                    app.prepare_wheel_input(&ctx, &mut raw);
                    assert!(matches!(
                        raw.events[1],
                        Event::MouseWheel {
                            phase: TouchPhase::Cancel,
                            ..
                        }
                    ));
                    ctx.run_ui(raw, |_| {}).textures_delta.clear();
                    assert!(!ctx.input(|input| input.is_scrolling()));
                    assert_eq!(ctx.input(|input| input.smooth_scroll_delta()), Vec2::ZERO);
                }
            }
        }
    }
}

#[test]
fn reaching_an_edge_cancels_old_motion_before_accepting_the_first_inward_event() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "LogicSetsSymbols".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let mut layout = region(&ctx);
    assert!(layout.max_offset > 0.0);
    layout.offset = layout.max_offset;
    layout.wheel_delta = -40.0;
    let position = layout.viewport.center();
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), layout));
    for source in [MouseWheelSource::Unknown, MouseWheelSource::Trackpad] {
        for delta in [Vec2::new(40.0, 0.0), Vec2::new(0.0, 40.0)] {
            let pass_nr = ctx.cumulative_pass_nr().saturating_sub(1);
            ctx.data_mut(|data| {
                let mut layout = data
                    .get_temp::<PaletteWheelRegion>(egui::Id::unique(PALETTE_WHEEL_ID))
                    .unwrap();
                layout.pass_nr = pass_nr;
                data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), layout);
            });
            let mut raw = egui::RawInput {
                events: vec![
                    Event::PointerMoved(position),
                    wheel(delta, MouseWheelUnit::Point, source),
                ],
                ..Default::default()
            };
            app.prepare_wheel_input(&ctx, &mut raw);
            assert!(matches!(
                raw.events[0],
                Event::MouseWheel {
                    phase: TouchPhase::Cancel,
                    ..
                }
            ));
            assert!(matches!(
                raw.events[2],
                Event::MouseWheel {
                    phase: TouchPhase::Move,
                    ..
                }
            ));
            ctx.run_ui(raw, |_| {}).textures_delta.clear();
            assert!(
                ctx.input(|input| input.smooth_scroll_delta().x + input.smooth_scroll_delta().y)
                    > 0.0
            );
        }
    }
}

#[test]
fn unrelated_input_and_stale_or_disabled_palette_geometry_are_preserved() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "Fractions".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let layout = region(&ctx);
    let event = wheel(
        Vec2::new(0.0, -120.0),
        MouseWheelUnit::Point,
        MouseWheelSource::Unknown,
    );
    for position in [layout.viewport.center(), Pos2::new(400.0, 400.0)] {
        for modifiers in [Modifiers::CTRL, Modifiers::COMMAND] {
            let mut raw = egui::RawInput {
                events: vec![
                    Event::ModifiersChanged(modifiers),
                    Event::PointerMoved(position),
                    event.clone(),
                ],
                ..Default::default()
            };
            app.prepare_wheel_input(&ctx, &mut raw);
            assert_eq!(raw.events[2], event);
        }
    }
    for state in 0..5 {
        let mut raw = egui::RawInput {
            events: vec![Event::PointerMoved(layout.viewport.center()), event.clone()],
            ..Default::default()
        };
        match state {
            0 => raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
            1 => app.category = "Greek".into(),
            2 => app.draft_dirty = true,
            3 => app.busy = true,
            _ => raw.focused = false,
        }
        app.prepare_wheel_input(&ctx, &mut raw);
        assert_eq!(raw.events[1], event);
        app.category = "Fractions".into();
        app.draft_dirty = false;
        app.busy = false;
    }
}

#[test]
fn repeated_fitting_wheels_and_idle_frames_do_not_retain_scroll_motion() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "Fractions".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let position = region(&ctx).viewport.center();
    for index in 1..30 {
        frame(
            &mut app,
            &ctx,
            f64::from(index) * 0.1,
            vec![
                Event::PointerMoved(position),
                wheel(
                    Vec2::new(0.0, -120.0),
                    MouseWheelUnit::Line,
                    MouseWheelSource::Unknown,
                ),
            ],
        );
        assert!(!ctx.input(|input| input.is_scrolling()));
        assert_eq!(region(&ctx).offset, 0.0);
        assert!(app.editor.math().children.is_empty());
    }
    frame(&mut app, &ctx, 4.0, vec![]);
    assert_eq!(ctx.input(|input| input.smooth_scroll_delta()), Vec2::ZERO);
}

#[test]
fn overlay_disabled_region_and_terminal_phases_keep_their_original_events() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "Fractions".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let mut layout = region(&ctx);
    layout.enabled = false;
    let position = layout.viewport.center();
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), layout.clone());
    });
    let event = wheel(
        Vec2::new(0.0, -40.0),
        MouseWheelUnit::Point,
        MouseWheelSource::Trackpad,
    );
    let mut raw = egui::RawInput {
        events: vec![Event::PointerMoved(position), event.clone()],
        ..Default::default()
    };
    app.prepare_wheel_input(&ctx, &mut raw);
    assert_eq!(raw.events[1], event);
    layout.enabled = true;
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), layout));
    for phase in [TouchPhase::Start, TouchPhase::End, TouchPhase::Cancel] {
        let terminal = Event::MouseWheel {
            phase,
            unit: MouseWheelUnit::Point,
            delta: Vec2::ZERO,
            source: MouseWheelSource::Trackpad,
            modifiers: Modifiers::NONE,
        };
        let mut raw = egui::RawInput {
            events: vec![Event::PointerMoved(position), terminal.clone()],
            ..Default::default()
        };
        app.prepare_wheel_input(&ctx, &mut raw);
        assert_eq!(raw.events[1], terminal);
    }
    for _ in 0..3 {
        ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::Area::new(egui::Id::unique("palette-test-overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(position - Vec2::splat(20.0))
                .show(ui.ctx(), |ui| {
                    let _ = ui.add_sized(Vec2::splat(80.0), egui::Button::new("Overlay"));
                });
        })
        .textures_delta
        .clear();
    }
    let pass_nr = ctx.cumulative_pass_nr().saturating_sub(1);
    ctx.data_mut(|data| {
        let mut layout = data
            .get_temp::<PaletteWheelRegion>(egui::Id::unique(PALETTE_WHEEL_ID))
            .unwrap();
        layout.pass_nr = pass_nr;
        data.insert_temp(egui::Id::unique(PALETTE_WHEEL_ID), layout);
    });
    assert_eq!(
        ctx.layer_id_at(position).unwrap().order,
        egui::Order::Foreground
    );
    let mut raw = egui::RawInput {
        events: vec![Event::PointerMoved(position), event.clone()],
        ..Default::default()
    };
    app.prepare_wheel_input(&ctx, &mut raw);
    assert_eq!(raw.events[1], event);
}

#[test]
fn wheel_motion_started_outside_the_palette_is_never_cancelled_by_a_fitting_category() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "Fractions".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let position = Pos2::new(400.0, 300.0);
    frame(
        &mut app,
        &ctx,
        0.1,
        vec![
            Event::PointerMoved(position),
            wheel(
                Vec2::new(0.0, -120.0),
                MouseWheelUnit::Line,
                MouseWheelSource::Unknown,
            ),
        ],
    );
    assert_eq!(region(&ctx).wheel_delta, 0.0);
    let mut raw = egui::RawInput::default();
    app.prepare_wheel_input(&ctx, &mut raw);
    assert!(raw.events.is_empty());
}

#[test]
fn tooltip_resumes_after_a_blocked_wheel_without_pointer_motion() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "Fractions".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let position = region(&ctx).viewport.min + Vec2::new(23.0, 16.0);
    frame(
        &mut app,
        &ctx,
        0.1,
        vec![
            Event::PointerMoved(position),
            wheel(
                Vec2::new(0.0, -120.0),
                MouseWheelUnit::Line,
                MouseWheelSource::Unknown,
            ),
        ],
    );
    let &(_, label, source) = crate::palette::items_for_ui_group("Fractions")[0];
    let tooltip_label = app
        .shortcuts
        .binding_for(source)
        .map_or_else(|| label.to_owned(), |chord| format!("{label} ({chord})"));
    let mut found = false;
    for time in [0.2, 0.8, 1.0, 1.2] {
        let mut raw = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        app.prepare_wheel_input(&ctx, &mut raw);
        let mut output = ctx.run_ui(raw, |ui| app.draw_shell(ui));
        found |= output.shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape, egui::Shape::Text(text) if text.galley.text() == tooltip_label
            )
        });
        output.textures_delta.clear();
    }
    assert!(
        found,
        "the original tile tooltip must resume after wheel input stops"
    );
}

#[test]
fn a_batch_can_reverse_motion_accepted_away_from_a_boundary() {
    let ctx = egui::Context::default();
    let mut app = new_app();
    app.category = "LogicSetsSymbols".into();
    frame(&mut app, &ctx, 0.0, vec![]);
    let layout = region(&ctx);
    assert_eq!(layout.offset, 0.0);
    let inward = wheel(
        Vec2::new(0.0, -20.0),
        MouseWheelUnit::Point,
        MouseWheelSource::Trackpad,
    );
    let outward = wheel(
        Vec2::new(0.0, 20.0),
        MouseWheelUnit::Point,
        MouseWheelSource::Trackpad,
    );
    let mut raw = egui::RawInput {
        events: vec![
            Event::PointerMoved(layout.viewport.center()),
            inward.clone(),
            outward.clone(),
        ],
        ..Default::default()
    };
    app.prepare_wheel_input(&ctx, &mut raw);
    assert_eq!(raw.events[1], inward);
    assert_eq!(raw.events[2], outward);
}

#[test]
fn consumed_zoom_stops_smoothing_once_and_preserves_new_scroll() {
    let ctx = egui::Context::default();
    let app = new_app();
    for reverse in [false, true] {
        let mut zoom = wheel(
            Vec2::new(0.0, 1.0),
            MouseWheelUnit::Line,
            MouseWheelSource::Unknown,
        );
        if let Event::MouseWheel { modifiers, .. } = &mut zoom {
            *modifiers = Modifiers::CTRL;
        }
        ctx.run_ui(
            egui::RawInput {
                events: vec![zoom],
                ..Default::default()
            },
            |ui| {
                assert_eq!(
                    crate::ui::scroll::ctrl_wheel_steps(ui, egui::Id::unique("zoom-test")),
                    1
                );
            },
        )
        .textures_delta
        .clear();
        let mut raw = egui::RawInput::default();
        if reverse {
            raw.events.push(wheel(
                Vec2::new(0.0, -1.0),
                MouseWheelUnit::Line,
                MouseWheelSource::Unknown,
            ));
        }
        app.prepare_wheel_input(&ctx, &mut raw);
        assert_eq!(raw.events[0], cancel_wheel());
        ctx.run_ui(raw, |_| {}).textures_delta.clear();
        if reverse {
            assert!(ctx.input(|input| input.smooth_scroll_delta().y < 0.0));
        } else {
            assert!(!ctx.input(|input| input.is_scrolling()));
        }
        let mut idle = egui::RawInput::default();
        app.prepare_wheel_input(&ctx, &mut idle);
        assert!(idle.events.is_empty());
    }
}

#[test]
fn vertical_list_stops_at_top_and_preserves_immediate_reversal() {
    let ctx = egui::Context::default();
    let app = new_app();
    let mut offset = 0.0;
    for (index, direction) in [0.0, 1.0, -1.0].into_iter().enumerate() {
        let mut raw = egui::RawInput {
            time: Some(index as f64 / 60.0),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(200.0))),
            events: vec![Event::PointerMoved(Pos2::new(25.0, 25.0))],
            ..Default::default()
        };
        if direction != 0.0 {
            raw.events.push(wheel(
                Vec2::new(0.0, direction),
                MouseWheelUnit::Line,
                MouseWheelSource::Unknown,
            ));
        }
        app.prepare_wheel_input(&ctx, &mut raw);
        if direction < 0.0 {
            assert_eq!(raw.events[0], cancel_wheel());
        }
        ctx.run_ui(raw, |ui| {
            let output = egui::ScrollArea::vertical()
                .max_height(100.0)
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(150.0, 500.0));
                });
            offset = output.state.clamped_offset().y;
            crate::ui::scroll::stop_blocked_wheel(ui, &output);
        })
        .textures_delta
        .clear();
    }
    assert!(offset > 0.0);
}

#[test]
fn leaving_a_scrolling_popup_cancels_only_old_motion() {
    let ctx = egui::Context::default();
    let app = new_app();
    let raw = egui::RawInput {
        events: vec![Event::PointerMoved(Pos2::new(12.0, 12.0))],
        ..Default::default()
    };
    for _ in 0..2 {
        ctx.run_ui(raw.clone(), |ui| {
            let response = ui.allocate_response(Vec2::splat(50.0), egui::Sense::hover());
            crate::ui::scroll::record_menu_motion(&response, None, 12.0);
        })
        .textures_delta
        .clear();
    }
    let mut next = egui::RawInput {
        events: vec![
            Event::PointerMoved(Pos2::new(125.0, 125.0)),
            wheel(
                Vec2::new(0.0, -3.0),
                MouseWheelUnit::Point,
                MouseWheelSource::Trackpad,
            ),
        ],
        ..Default::default()
    };
    let fresh = next.events.clone();
    app.prepare_wheel_input(&ctx, &mut next);
    assert_eq!(next.events[0], cancel_wheel());
    assert_eq!(&next.events[1..], fresh);
}

#[test]
fn transferring_menu_motion_keeps_new_gesture_phases_and_zoom_modifiers() {
    for modifiers in [Modifiers::NONE, Modifiers::CTRL, Modifiers::COMMAND] {
        let ctx = egui::Context::default();
        let app = new_app();
        let inside = Pos2::new(12., 12.);
        for _ in 0..2 {
            let input = egui::RawInput {
                events: vec![
                    Event::PointerMoved(inside),
                    wheel(
                        egui::vec2(0., -1.),
                        MouseWheelUnit::Line,
                        MouseWheelSource::Wheel,
                    ),
                ],
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                let response = ui.allocate_response(Vec2::splat(50.), egui::Sense::hover());
                crate::ui::scroll::record_menu_motion(&response, None, -1.);
            })
            .textures_delta
            .clear();
        }
        assert!(ctx.input(|input| input.is_scrolling()));
        let mut events = vec![
            Event::PointerMoved(Pos2::new(125., 125.)),
            Event::ModifiersChanged(modifiers),
        ];
        for phase in [TouchPhase::Start, TouchPhase::Move, TouchPhase::End] {
            events.push(Event::MouseWheel {
                phase,
                unit: MouseWheelUnit::Point,
                delta: if phase == TouchPhase::Move {
                    egui::vec2(0., 4.)
                } else {
                    Vec2::ZERO
                },
                source: MouseWheelSource::Trackpad,
                modifiers,
            });
        }
        let end = events.pop().unwrap();
        let mut raw = egui::RawInput {
            events: events.clone(),
            ..Default::default()
        };
        let fresh = egui::Context::default();
        fresh.run_ui(raw.clone(), |_| {}).textures_delta.clear();
        app.prepare_wheel_input(&ctx, &mut raw);
        assert_eq!(raw.events[0], cancel_wheel());
        assert_eq!(raw.events[1..], events);
        ctx.run_ui(raw, |_| {}).textures_delta.clear();
        let motion = |input: &egui::InputState| (input.smooth_scroll_delta(), input.zoom_delta());
        assert_eq!(ctx.input(motion), fresh.input(motion));
        let mut last = egui::RawInput {
            events: vec![end.clone()],
            ..Default::default()
        };
        app.prepare_wheel_input(&ctx, &mut last);
        assert_eq!(last.events, vec![end]);
        ctx.run_ui(last, |_| {}).textures_delta.clear();
        assert!(!ctx.input(|input| input.is_scrolling()));
    }
}
