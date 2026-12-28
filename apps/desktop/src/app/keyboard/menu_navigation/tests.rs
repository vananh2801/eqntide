use super::*;

fn arrow(key: Key, pressed: bool, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn hold_timing_ignores_native_repeats_and_stalled_frame_backlog() {
    let mut navigation = MenuNavigation::default();
    let owner = Some(MenuOwner::Command(0, 4, "left".into()));
    let mut step = |frame, time, events: Vec<Event>| {
        let mut events = events;
        let result = navigation.advance(owner.clone(), frame, time, true, &mut events);
        assert!(events.is_empty());
        result
    };
    assert_eq!(
        step(0, 0.0, vec![arrow(Key::ArrowDown, true, false)]),
        vec![Key::ArrowDown]
    );
    assert!(step(1, 0.1, vec![arrow(Key::ArrowDown, true, true)]).is_empty());
    assert!(step(2, 0.349, vec![]).is_empty());
    assert_eq!(step(3, 0.350, vec![]), vec![Key::ArrowDown]);
    assert!(step(4, 0.449, vec![]).is_empty());
    assert_eq!(step(5, 0.450, vec![]), vec![Key::ArrowDown]);
    assert_eq!(step(6, 2.0, vec![]), vec![Key::ArrowDown]);
    assert!(step(6, 2.0, vec![]).is_empty());
    assert!(step(7, 2.099, vec![]).is_empty());
    assert!(step(8, 2.1, vec![arrow(Key::ArrowDown, false, false)]).is_empty());
    assert!(step(9, 3.0, vec![]).is_empty());
}

#[test]
fn ownership_focus_edits_and_direction_changes_reset_the_hold() {
    let mut navigation = MenuNavigation::default();
    let command = Some(MenuOwner::Command(0, 1, "l".into()));
    let mut events = vec![arrow(Key::ArrowDown, true, false)];
    assert_eq!(
        navigation.advance(command.clone(), 0, 0.0, true, &mut events),
        vec![Key::ArrowDown]
    );
    let mut events = vec![arrow(Key::ArrowUp, true, false)];
    assert_eq!(
        navigation.advance(command.clone(), 1, 0.2, true, &mut events),
        vec![Key::ArrowUp]
    );
    assert!(navigation
        .advance(command.clone(), 2, 0.35, true, &mut vec![])
        .is_empty());
    assert_eq!(
        navigation.advance(command.clone(), 3, 0.55, true, &mut vec![]),
        vec![Key::ArrowUp]
    );
    let mut events = vec![arrow(Key::ArrowUp, false, false)];
    assert!(navigation
        .advance(command.clone(), 4, 0.6, true, &mut events)
        .is_empty());
    assert!(navigation
        .advance(command.clone(), 5, 1.0, true, &mut vec![])
        .is_empty());
    for (index, owner) in [
        Some(MenuOwner::Pins(0)),
        Some(MenuOwner::Pins(1)),
        Some(MenuOwner::Command(0, 3, "lef".into())),
        None,
        command.clone(),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(navigation
            .advance(
                owner,
                index as u64 + 6,
                index as f64 + 2.0,
                true,
                &mut vec![]
            )
            .is_empty());
    }
    let mut events = vec![arrow(Key::ArrowDown, true, false)];
    navigation.advance(command.clone(), 20, 10.0, true, &mut events);
    assert!(navigation
        .advance(command.clone(), 21, 10.4, false, &mut vec![])
        .is_empty());
    assert!(navigation
        .advance(command, 22, 11.0, true, &mut vec![])
        .is_empty());
}

#[test]
fn focused_popup_and_canvas_routes_share_one_timed_selection() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut app = App::from_parts(None, crate::EventSender::new(sender), receiver, vec![]);
    app.canvas_input.command_input = Some(crate::commands::Input::opened());
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("lef");
    let context = egui::Context::default();
    let frame = |app: &mut App, time, events| {
        let mut output = context.run_ui(
            egui::RawInput {
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                app.route_menu_navigation(ui);
                app.route_menu_navigation(ui);
                app.draw_command_popup(
                    ui,
                    egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(1.0, 24.0)),
                );
            },
        );
        output.textures_delta.clear();
        app.canvas_input.command_input.as_ref().unwrap().selected
    };
    assert_eq!(frame(&mut app, 0.0, vec![]), 0);
    assert_eq!(
        frame(&mut app, 0.1, vec![arrow(Key::ArrowDown, true, false)]),
        1
    );
    assert_eq!(
        frame(&mut app, 0.2, vec![arrow(Key::ArrowDown, true, true)]),
        1
    );
    assert_eq!(frame(&mut app, 0.449, vec![]), 1);
    assert_eq!(frame(&mut app, 0.450, vec![]), 2);
    assert_eq!(frame(&mut app, 0.550, vec![]), 3);
    assert_eq!(
        frame(&mut app, 0.551, vec![arrow(Key::ArrowDown, false, false)]),
        3
    );
    assert_eq!(frame(&mut app, 1.0, vec![]), 3);
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end("left");
    assert_eq!(frame(&mut app, 1.1, vec![]), 0);
    assert_eq!(
        frame(&mut app, 1.2, vec![arrow(Key::ArrowUp, true, false)]),
        crate::commands::suggestions("left").len() - 1
    );
}

#[test]
fn releasing_an_arrow_after_a_modifier_change_stops_repeating() {
    let mut navigation = MenuNavigation::default();
    let owner = Some(MenuOwner::Pins(0));
    navigation.advance(
        owner.clone(),
        0,
        0.0,
        true,
        &mut vec![arrow(Key::ArrowDown, true, false)],
    );
    let mut release = arrow(Key::ArrowDown, false, false);
    if let Event::Key { modifiers, .. } = &mut release {
        *modifiers = egui::Modifiers::SHIFT;
    }
    assert!(navigation
        .advance(owner.clone(), 1, 0.2, true, &mut vec![release])
        .is_empty());
    assert!(navigation
        .advance(owner, 2, 1.0, true, &mut vec![])
        .is_empty());
}

#[test]
fn closed_suggestions_release_menu_ownership_and_nested_token_edits_reset_hold() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut app = App::from_parts(None, crate::EventSender::new(sender), receiver, vec![]);
    let mut input = crate::commands::Input::opened();
    input.set_name_end(r"lim_{x \l");
    app.canvas_input.command_input = Some(input);

    let context = egui::Context::default();
    let frame = |app: &mut App, time, events| {
        let mut output = context.run_ui(
            egui::RawInput {
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                app.route_menu_navigation(ui);
                app.draw_command_popup(
                    ui,
                    egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(1.0, 24.0)),
                );
            },
        );
        output.textures_delta.clear();
        app.canvas_input.command_input.as_ref().unwrap().selected
    };

    // Nested `\l` owns MenuNavigation and advances on ArrowDown.
    assert_eq!(frame(&mut app, 0.0, vec![]), 0);
    assert_eq!(
        frame(&mut app, 0.1, vec![arrow(Key::ArrowDown, true, false)]),
        1
    );

    // Editing the nested token (`\l` -> `\le`) resets hold and selection.
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .insert_char('e');
    assert_eq!(frame(&mut app, 0.45, vec![]), 0);

    // Closing suggestions releases MenuNavigation ownership so ArrowDown does not advance selection.
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .suggestions_open = false;
    assert_eq!(
        frame(&mut app, 0.5, vec![arrow(Key::ArrowDown, true, false)]),
        0
    );
}
