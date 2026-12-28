use super::*;
use crate::app::AppTab;

fn find_node(node: &eqntide_editor::Node, tag: &str) -> Option<u64> {
    if node.tag == tag {
        return Some(node.id);
    }
    node.children.iter().find_map(|child| find_node(child, tag))
}

fn prepared() -> (App, egui::Context, egui::Pos2) {
    let mut app = app();
    app.document.editor.replace(&formula(r"x+\frac{a}{b}+z"));
    let fraction = find_node(app.document.editor.root(), "mfrac").unwrap();
    app.document.editor.select_node(fraction);
    app.canvas_render.rendered = Some(crate::Rendered {
        preview: eqntide::render::render_interactive(&app.document.editor.math(), 12.0).unwrap(),
        placeholders: vec![],
        image: egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
    });
    app.canvas_render.requested_key = app.canvas_render.render_key;
    let context = egui::Context::default();
    crate::theme::ThemeTokens::apply_style(&context);
    for _ in 0..2 {
        full_frame(&mut app, &context, vec![]);
    }
    let canvas = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let origin = canvas.min + egui::vec2(4.0, 8.0);
    let position = app
        .selection_rect(origin, app.persisted.zoom * 96.0 / 72.0)
        .unwrap()
        .center();
    (app, context, position)
}

fn start_drag(app: &mut App, context: &egui::Context, position: egui::Pos2) {
    full_frame(
        app,
        context,
        vec![egui::Event::PointerMoved(position), pointer(position, true)],
    );
    assert!(!app.is_selection_pin_dragging());
    full_frame(
        app,
        context,
        vec![egui::Event::PointerMoved(position + egui::vec2(30.0, 20.0))],
    );
    assert!(app.is_selection_pin_dragging());
}

fn release(app: &mut App, context: &egui::Context, position: egui::Pos2) {
    full_frame(
        app,
        context,
        vec![
            egui::Event::PointerMoved(position),
            pointer(position, false),
        ],
    );
}

#[test]
fn dragging_a_partial_selection_saves_once_and_preserves_equation_history() {
    let (mut app, context, position) = prepared();
    let snapshot = normalize(app.document.editor.selected_math().unwrap());
    let original = app.document.editor.math();
    let caret = app.document.editor.caret();
    let selected = app.document.editor.selected_math();
    let revision = app.document.editor.revision();
    start_drag(&mut app, &context, position);
    assert_eq!(app.document.editor.math(), original);
    assert_eq!(app.document.editor.caret(), caret);
    assert_eq!(app.document.editor.selected_math(), selected);
    let target = app.pins.toolbar.unwrap().center();
    release(&mut app, &context, target);
    assert_eq!(app.pins.store.slots[0], Some(snapshot));
    assert_eq!(app.pins.store.slots.iter().flatten().count(), 1);
    assert_eq!(app.document.editor.math(), original);
    assert_eq!(app.document.editor.caret(), caret);
    assert_eq!(app.document.editor.selected_math(), selected);
    assert_eq!(app.document.editor.revision(), revision);
    assert!(!app.is_selection_pin_dragging() && !app.pins.open);
    full_frame(&mut app, &context, vec![]);
    assert_eq!(app.pins.store.slots.iter().flatten().count(), 1);
    app.document.editor.undo();
    assert!(app.document.editor.math().children.is_empty());
}

#[test]
fn clicking_below_threshold_and_dragging_outside_selection_keep_normal_selection() {
    let (mut app, context, position) = prepared();
    let original = app.document.editor.math();
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(position), pointer(position, true)],
    );
    release(&mut app, &context, position);
    assert!(app.pins.selection_drag.is_none());
    assert!(app.pins.store.slots.iter().all(Option::is_none));
    assert_eq!(app.document.editor.math(), original);
    let canvas = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let outside = canvas.min + egui::vec2(5.0, 12.0);
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(outside), pointer(outside, true)],
    );
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(position + egui::vec2(50.0, 0.0))],
    );
    assert!(!app.is_selection_pin_dragging());
    assert!(app.document.editor.selected_math().is_some());
}

#[test]
fn shift_selection_does_not_start_a_pin_drag() {
    let (mut app, context, position) = prepared();
    let shifted = |pressed| egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::SHIFT,
    };
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(position), shifted(true)],
    );
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(position + egui::vec2(30.0, 0.0))],
    );
    assert!(!app.is_selection_pin_dragging());
    full_frame(&mut app, &context, vec![shifted(false)]);
    assert!(app.pins.store.slots.iter().all(Option::is_none));
}

#[test]
fn drag_duplicate_gap_and_full_replacement_use_existing_pin_rules() {
    for mode in 0..3 {
        let (mut app, context, position) = prepared();
        let snapshot = normalize(app.document.editor.selected_math().unwrap());
        match mode {
            0 => app.pins.store.slots[4] = Some(snapshot.clone()),
            1 => app.pins.store.slots[0] = Some(formula("q")),
            _ => {
                for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
                    *slot = Some(formula(&format!("x_{index}")));
                }
            }
        }
        start_drag(&mut app, &context, position);
        let target = app.pins.toolbar.unwrap().center();
        release(&mut app, &context, target);
        match mode {
            0 => {
                assert_eq!(app.pins.store.slots.iter().flatten().count(), 1);
                assert_eq!(app.pins.store.slots[4], Some(snapshot));
            }
            1 => assert_eq!(app.pins.store.slots[1], Some(snapshot)),
            _ => {
                assert!(app.pins.open && app.pins.pending == Some(snapshot.clone()));
                assert!(app.pins.placement == Placement::Footer);
                app.activate_pin(3);
                assert_eq!(app.pins.store.slots[3], Some(snapshot));
                assert!(!app.pins.open);
            }
        }
    }
}

#[test]
fn cancelled_and_outside_drags_never_save_or_change_the_original_selection() {
    for mode in 0..5 {
        let (mut app, context, position) = prepared();
        let selected = app.document.editor.selected_math();
        let caret = app.document.editor.caret();
        start_drag(&mut app, &context, position);
        match mode {
            0 => release(&mut app, &context, position),
            1 => {
                full_frame(&mut app, &context, vec![key_event(egui::Key::Escape)]);
            }
            2 => {
                full_frame(&mut app, &context, vec![egui::Event::PointerGone]);
            }
            3 => {
                app.navigation.tab = AppTab::Batch;
                full_frame(&mut app, &context, vec![]);
                app.navigation.tab = AppTab::Editor;
            }
            _ => {
                app.office.busy = true;
                full_frame(&mut app, &context, vec![]);
                app.office.busy = false;
            }
        }
        assert!(!app.is_selection_pin_dragging());
        let target = app.pins.toolbar.unwrap().center();
        release(&mut app, &context, target);
        full_frame(&mut app, &context, vec![]);
        assert!(app.pins.store.slots.iter().all(Option::is_none));
        assert_eq!(app.document.editor.selected_math(), selected);
        assert_eq!(app.document.editor.caret(), caret);
    }
}

#[test]
fn nested_selection_drag_keeps_only_the_nested_fragment() {
    let (mut app, context, _) = prepared();
    let fraction = find_node(app.document.editor.root(), "mfrac").unwrap();
    let numerator = app.document.editor.node(fraction).unwrap().children[0].id;
    app.document.editor.select_node(numerator);
    full_frame(&mut app, &context, vec![]);
    let canvas = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let position = app
        .selection_rect(
            canvas.min + egui::vec2(4.0, 8.0),
            app.persisted.zoom * 96.0 / 72.0,
        )
        .unwrap()
        .center();
    let snapshot = normalize(app.document.editor.selected_math().unwrap());
    start_drag(&mut app, &context, position);
    let target = app.pins.toolbar.unwrap().center();
    release(&mut app, &context, target);
    assert_eq!(app.pins.store.slots[0], Some(snapshot));
    assert_eq!(app.pins.store.slots[0].as_ref().unwrap().to_latex(), "a");
}

#[test]
fn failed_drag_save_and_full_replacement_cancel_preserve_slots() {
    let directory = tempfile::tempdir().unwrap();
    for full in [false, true] {
        let (mut app, context, position) = prepared();
        if full {
            for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
                *slot = Some(formula(&format!("z_{index}")));
            }
        } else {
            app.pins.store = Store::protected(directory.path().join("protected.json"));
        }
        let original = app.document.editor.math();
        let selected = app.document.editor.selected_math();
        let slots = app.pins.store.slots.clone();
        start_drag(&mut app, &context, position);
        let target = app.pins.toolbar.unwrap().center();
        release(&mut app, &context, target);
        if full {
            assert!(app.pins.pending.is_some());
            app.handle_pin_key(egui::Key::Escape, egui::Modifiers::NONE);
        } else {
            assert!(!app.status.is_empty());
        }
        assert_eq!(app.pins.store.slots, slots);
        assert_eq!(app.document.editor.math(), original);
        assert_eq!(app.document.editor.selected_math(), selected);
    }
}

#[test]
fn focus_loss_modal_and_revision_changes_cancel_without_replaying_the_drop() {
    for mode in 0..3 {
        let (mut app, context, position) = prepared();
        start_drag(&mut app, &context, position);
        match mode {
            0 => {
                let mut output = context.run_ui(
                    egui::RawInput {
                        focused: false,
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100.0, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.draw_ui(ui),
                );
                output.textures_delta.clear();
            }
            1 => {
                app.matrix_dialog = Some(crate::app::MatrixDialog::default());
                full_frame(&mut app, &context, vec![]);
                app.matrix_dialog = None;
            }
            _ => {
                app.document.editor.replace(&formula("new"));
                full_frame(&mut app, &context, vec![]);
            }
        }
        assert!(!app.is_selection_pin_dragging());
        let target = app.pins.toolbar.unwrap().center();
        release(&mut app, &context, target);
        assert!(app.pins.store.slots.iter().all(Option::is_none));
    }
}

#[test]
fn combined_command_hold_drag_replacement_and_source_recall_keep_focus_and_content() {
    let mut app = app();
    let context = egui::Context::default();
    let frame = |app: &mut App, time, events| {
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 800.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        output.textures_delta.clear();
    };
    frame(&mut app, 0.0, vec![]);
    frame(&mut app, 0.1, vec![egui::Event::Text(r"\l".into())]);
    assert!(crate::commands::suggestions("l").len() > 8);
    frame(&mut app, 0.2, vec![key_event(egui::Key::ArrowDown)]);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 1);
    frame(&mut app, 0.549, vec![]);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 1);
    frame(&mut app, 0.55, vec![]);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().selected, 2);
    let release_key = egui::Event::Key {
        key: egui::Key::ArrowDown,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut app, 0.56, vec![release_key]);
    app.canvas_input
        .command_input
        .as_mut()
        .unwrap()
        .set_name_end(r"frac{1}{2}");
    frame(&mut app, 0.6, vec![key_event(egui::Key::Enter)]);
    assert!(app.canvas_input.command_input.is_none());
    app.document.editor.select_all();
    let equation = app.document.editor.math();
    let selected = app.document.editor.selected_math();
    for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
        *slot = Some(formula(&format!("x_{index}")));
    }
    frame(&mut app, 0.7, vec![]);
    let canvas = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let position = app
        .selection_rect(
            canvas.min + egui::vec2(4.0, 8.0),
            app.persisted.zoom * 96.0 / 72.0,
        )
        .unwrap()
        .center();
    frame(
        &mut app,
        0.8,
        vec![egui::Event::PointerMoved(position), pointer(position, true)],
    );
    frame(
        &mut app,
        0.9,
        vec![egui::Event::PointerMoved(position + egui::vec2(30.0, 20.0))],
    );
    assert!(app.is_selection_pin_dragging());
    let target = app.pins.toolbar.unwrap().center();
    frame(
        &mut app,
        1.0,
        vec![egui::Event::PointerMoved(target), pointer(target, false)],
    );
    assert!(app.pins.pending.is_some());
    frame(&mut app, 1.1, vec![key_event(egui::Key::Enter)]);
    assert!(!app.pins.open);
    assert_eq!(app.document.editor.math(), equation);
    assert_eq!(app.document.editor.selected_math(), selected);
    frame(&mut app, 1.2, vec![]);
    assert!(context.memory(|memory| memory.has_focus(egui::Id::unique("equation-canvas"))));
    prepare_source(&mut app, &context, "x+", 2, 2);
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
    assert!(!app.pins.open);
    assert_eq!(app.source.latex, r"x+\frac{1}{2}");
    assert!(context.memory(|memory| memory.has_focus(egui::Id::unique("latex-source"))));
}
