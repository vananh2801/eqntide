use super::*;
fn app() -> App {
    let (sender, receiver) = std::sync::mpsc::channel();
    App::from_parts(None, crate::EventSender::new(sender), receiver, vec![])
}
use eqntide::mathml::MathNode;

fn formula(text: &str) -> MathNode {
    normalize(eqntide::latex::parse_latex_to_mathml(text).unwrap())
}

#[test]
fn stable_storage_restart_gaps_and_stale_writes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pinned-formulas.json");
    let mut saved = Store::load(path.clone()).unwrap();
    let mut slots = saved.slots.clone();
    slots[0] = Some(formula("x"));
    slots[9] = Some(formula("y"));
    saved.commit(slots.clone()).unwrap();
    let mut stale = Store::load(path.clone()).unwrap();
    slots.swap(0, 4);
    saved.commit(slots.clone()).unwrap();
    assert!(stale.commit(Default::default()).is_err());
    let restored = Store::load(path).unwrap();
    assert_eq!(restored.slots, slots);
    assert!(restored.slots[0].is_none());
}

#[test]
fn invalid_entries_do_not_shift_and_unknown_version_is_protected() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pins.json");
    std::fs::write(
        &path,
        r#"{"version":1,"slots":["<math><mi>x</mi></math>","<",null,"<math><mi>y</mi></math>"]}"#,
    )
    .unwrap();
    let saved = Store::load(path.clone()).unwrap();
    assert!(saved.slots[0].is_some());
    assert!(saved.slots[1].is_none());
    assert!(saved.slots[3].is_some());
    std::fs::write(&path, r#"{"version":99,"slots":[]}"#).unwrap();
    assert!(Store::load(path.clone()).is_err());
    let mut protected = Store::protected(path);
    assert!(protected.commit(Default::default()).is_err());
}

#[test]
fn save_failure_does_not_publish() {
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("file");
    std::fs::write(&parent, "file").unwrap();
    let mut saved = Store::default();
    saved.path = Some(parent.join("pins.json"));
    let mut slots = saved.slots.clone();
    slots[0] = Some(formula("x"));
    assert!(saved.commit(slots).is_err());
    assert!(saved.slots.iter().all(Option::is_none));
}

#[test]
fn pin_capacity_move_swap_and_cancel() {
    let mut app = app();
    for index in 0..10 {
        app.document
            .editor
            .replace(&formula(&format!("x_{{{index}}}")));
        app.document.editor.select_all();
        app.pin_selection();
    }
    assert_eq!(app.pins.store.slots.iter().flatten().count(), 10);
    app.document.editor.replace(&formula("z"));
    app.document.editor.select_all();
    app.pin_selection();
    assert!(app.pins.pending.is_some());
    let before = app.pins.store.slots.clone();
    app.handle_pin_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(app.pins.store.slots, before);
    app.open_pins();
    app.pins.moving = Some(0);
    app.activate_pin(3);
    assert_eq!(app.pins.store.slots[3], before[0]);
    app.remove_pin(9);
    assert!(app.confirm_pin_removal());
    app.pins.moving = Some(3);
    app.activate_pin(9);
    assert!(app.pins.store.slots[3].is_none());
    assert_eq!(app.pins.store.slots[9], before[0]);
}

#[test]
fn quick_recall_replacement_and_undo_keep_snapshot() {
    let mut app = app();
    app.document.editor.replace(&formula(r"\frac{a}{b}"));
    app.document.editor.select_all();
    app.pin_selection();
    let snapshot = app.pins.store.slots[0].clone();
    app.pin_selection();
    assert!(!app.has_pin_removal_confirmation());
    assert_eq!(app.pins.store.slots[0], snapshot);
    app.document.editor.replace(&formula("z"));
    app.document.editor.select_all();
    app.handle_canvas_text(r"\pin1");
    assert!(!app.pins.open);
    assert_eq!(
        app.document.editor.math().to_latex(),
        snapshot.clone().unwrap().to_latex()
    );
    app.document.editor.undo();
    assert_eq!(app.document.editor.math().to_latex(), "z");
    assert_eq!(app.pins.store.slots[0], snapshot);
}

#[test]
fn empty_digit_backspace_and_pi() {
    let mut app = app();
    app.handle_canvas_text(r"\pin0");
    assert!(app.pins.open);
    assert_eq!(app.pins.selected, 9);
    assert!(app.document.editor.math().children.is_empty());
    app.handle_pin_key(egui::Key::Backspace, egui::Modifiers::NONE);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().name, "pi");
    assert!(app.commit_command());
    assert!(app.document.editor.math().to_latex().contains(r"\pi"));
}

fn frame(app: &mut App, context: &egui::Context, events: Vec<egui::Event>) {
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 700.0),
            )),
            events,
            ..Default::default()
        },
        |ui| {
            app.navigation.keyboard_handled = false;
            app.draw_pin_toolbar(ui);
        },
    );
    output.textures_delta.clear();
}

fn pointer(position: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn pointer_swap_move_and_trash_keep_other_slots() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.pins.store.slots[1] = Some(formula("y"));
    app.open_pins();
    let context = egui::Context::default();
    frame(&mut app, &context, vec![]);
    frame(&mut app, &context, vec![]);
    let source = app.pins.handles[0].unwrap().center();
    let target = app.pins.rows[1].unwrap().center();
    frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(source), pointer(source, true)],
    );
    frame(&mut app, &context, vec![egui::Event::PointerMoved(target)]);
    frame(&mut app, &context, vec![pointer(target, false)]);
    assert_eq!(app.pins.store.slots[1], Some(formula("x")));
    assert_eq!(app.pins.store.slots[0], Some(formula("y")));
    assert!(app.pins.open);
    let source = app.pins.handles[1].unwrap().center();
    let target = app.pins.rows[2].unwrap().center();
    frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(source), pointer(source, true)],
    );
    frame(&mut app, &context, vec![egui::Event::PointerMoved(target)]);
    frame(&mut app, &context, vec![pointer(target, false)]);
    assert!(app.pins.store.slots[1].is_none());
    assert_eq!(app.pins.store.slots[2], Some(formula("x")));
    frame(&mut app, &context, vec![]);
    let trash = app.pins.trash[2].unwrap().center();
    frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(trash), pointer(trash, true)],
    );
    frame(&mut app, &context, vec![pointer(trash, false)]);
    assert!(app.pins.store.slots[2].is_some());
    assert!(app.pins.removal.is_some());
    assert!(app.confirm_pin_removal());
    assert!(app.pins.store.slots[2].is_none());
    assert!(app.document.editor.math().children.is_empty());
}

#[test]
fn keyboard_move_digit_and_theme_previews() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.open_pins();
    let context = egui::Context::default();
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        context.set_theme(theme);
        frame(&mut app, &context, vec![]);
    }
    assert!(!app.pins.previews.is_empty());
    assert!(app.handle_pin_key(egui::Key::M, egui::Modifiers::CTRL));
    assert!(app.handle_pin_key(egui::Key::ArrowDown, egui::Modifiers::NONE));
    assert!(app.handle_pin_key(egui::Key::Enter, egui::Modifiers::NONE));
    assert!(app.pins.store.slots[0].is_none());
    assert!(app.pins.store.slots[1].is_some());
    app.handle_pin_text("2");
    assert_eq!(app.document.editor.math().to_latex(), "x");
    assert!(!app.pins.open);
}

#[test]
fn partial_selection_and_non_math_input_do_not_capture_whole_equation() {
    let mut app = app();
    app.document.editor.replace(&formula("a+b"));
    let row = app.document.editor.root().children[0].id;
    app.document.editor.set_caret(
        eqntide_editor::Caret {
            node: row,
            offset: 0,
        },
        false,
    );
    app.document.editor.set_caret(
        eqntide_editor::Caret {
            node: row,
            offset: 1,
        },
        true,
    );
    app.pin_selection();
    assert_eq!(app.pins.store.slots[0].as_ref().unwrap().to_latex(), "a");
    app.document.editor.replace(&formula(r"\text{hello}"));
    let text = app.document.editor.root().children[0].id;
    app.document.editor.set_caret(
        eqntide_editor::Caret {
            node: text,
            offset: 0,
        },
        false,
    );
    app.handle_canvas_text(r"\pin1");
    assert!(app.canvas_input.command_input.is_none());
    assert!(!app.pins.open);
}

#[test]
fn fixed_pin_shortcut_rejects_palette_assignment_and_ignores_legacy_customization() {
    let mut app = app();
    app.document.editor.replace(&formula("x"));
    app.document.editor.select_all();
    let chord = PIN_SELECTION_SHORTCUT;
    assert_eq!(
        crate::shortcuts::reserved_system_action(chord),
        Some(crate::i18n::TextKey::ShortcutsSystemPinSelection)
    );
    assert_eq!(
        app.shortcut_ui
            .shortcuts
            .check_assignment(r"\frac{#?}{#?}", chord),
        Err(crate::shortcuts::ShortcutConflict::System(
            crate::i18n::TextKey::ShortcutsSystemPinSelection
        ))
    );
    let legacy = serde_json::json!({"pin_shortcut":"Ctrl+Alt+D", "palette_shortcuts":{r"\frac{#?}{#?}":"Ctrl+D"}});
    app.apply_settings(
        crate::settings::Settings::merge_from_object(legacy.as_object().unwrap()),
        None,
    );
    assert!(app.shortcut_ui.shortcuts.source_for(chord).is_none());
    let mut modifiers = egui::Modifiers::COMMAND;
    modifiers.alt = true;
    assert!(!app.handle_pin_key(egui::Key::D, modifiers));
    assert!(app.handle_pin_key(egui::Key::D, egui::Modifiers::COMMAND));
    assert!(app.pins.store.slots[0].is_some());
}

#[test]
fn character_events_and_combined_recall_preserve_following_text() {
    let mut app = app();
    app.pins.store.slots[9] = Some(formula("z"));
    for character in r"\pin0x".chars() {
        app.handle_canvas_text(&character.to_string());
    }
    assert_eq!(app.document.editor.math().to_latex(), "zx");
    app.document.editor.replace(&formula(""));
    app.handle_canvas_text(r"\pin0y");
    assert_eq!(app.document.editor.math().to_latex(), "zy");
}

#[test]
fn cancel_pointer_drag_and_replacement_preserve_saved_state() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    let before = app.pins.store.slots.clone();
    app.open_pins();
    app.pins.dragging = Some(0);
    app.handle_pin_key(egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(app.pins.store.slots, before);
    assert!(app.pins.open);
    app.pins.pending = Some(formula("y"));
    app.activate_pin(0);
    assert_eq!(app.pins.store.slots[0], Some(formula("y")));
    assert!(app.pins.pending.is_none());
    assert!(app.document.editor.math().children.is_empty());
}

fn full_frame(
    app: &mut App,
    context: &egui::Context,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 800.0),
            )),
            events,
            ..Default::default()
        },
        |ui| app.draw_ui(ui),
    );
    output.textures_delta.clear();
    output
}

fn key_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn complete_shell_digit_key_and_text_insert_exactly_once() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    full_frame(&mut app, &context, vec![]);
    assert!(app.pins.open);
    full_frame(
        &mut app,
        &context,
        vec![key_event(egui::Key::Num1), egui::Event::Text("1".into())],
    );
    assert_eq!(app.document.editor.math().to_latex(), "x");
    assert!(!app.pins.open);
    assert!(app.canvas_input.command_input.is_none());
}

#[test]
fn complete_shell_backspace_restores_pi_buffer() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    full_frame(&mut app, &context, vec![]);
    full_frame(&mut app, &context, vec![key_event(egui::Key::Backspace)]);
    assert_eq!(app.canvas_input.command_input.as_ref().unwrap().name, "pi");
}

#[test]
fn adaptive_picker_expands_for_long_formulas_and_keeps_rows_aligned() {
    let mut app = app();
    let context = egui::Context::default();
    app.pins.store.slots[0] = Some(formula("x"));
    app.open_pins();
    frame(&mut app, &context, vec![]);
    frame(&mut app, &context, vec![]);
    let short = app.pins.popup.unwrap();
    let empty = app.pins.rows[1].unwrap();
    assert!(empty.height() <= 30.0);
    app.pins.store.slots[0] = Some(formula("a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r+s+t+u+v"));
    app.pins.previews.clear();
    frame(&mut app, &context, vec![]);
    frame(&mut app, &context, vec![]);
    let wide = app.pins.popup.unwrap();
    assert!(wide.width() > short.width() + 100.0, "{short:?} {wide:?}");
    assert!(wide.width() <= 800.0);
    let row = app.pins.rows[0].unwrap();
    let trash = app.pins.trash[0].unwrap();
    let handle = app.pins.handles[0].unwrap();
    assert!((row.center().y - trash.center().y).abs() <= 2.0);
    assert!((row.center().y - handle.center().y).abs() <= 2.0);
    assert!(trash.right() < handle.left());
}

#[test]
fn footer_pin_controls_follow_zoom_and_match_standard_button_height() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    full_frame(&mut app, &context, vec![]);
    let toolbar = app.pins.toolbar.unwrap();
    assert_eq!(toolbar.height(), crate::theme::BUTTON_HEIGHT);
    assert!(toolbar.left() > 500.0, "{toolbar:?}");
    app.open_pins();
    full_frame(&mut app, &context, vec![]);
    full_frame(&mut app, &context, vec![]);
    let popup = app.pins.popup.unwrap();
    assert!(
        (popup.right() - toolbar.right()).abs() < 3.0,
        "{popup:?} {toolbar:?}"
    );
    assert!(popup.bottom() <= toolbar.top());
}

#[test]
fn clipped_rows_cannot_receive_a_drop_over_footer_hints() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.open_pins();
    let context = egui::Context::default();
    crate::app::register_fonts(&context);
    crate::theme::ThemeTokens::apply_style(&context);
    frame(&mut app, &context, vec![]);
    frame(&mut app, &context, vec![]);
    let source = app.pins.handles[0].unwrap().center();
    let hidden = app.pins.rows[9].unwrap().center();
    frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(source), pointer(source, true)],
    );
    frame(&mut app, &context, vec![egui::Event::PointerMoved(hidden)]);
    frame(&mut app, &context, vec![pointer(hidden, false)]);
    assert_eq!(app.pins.store.slots[0], Some(formula("x")));
    assert!(app.pins.store.slots[9].is_none());
}

#[test]
fn tall_preview_preserves_readable_math_size() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula(r"\frac{1}{2}x^2+\int_a^b f(x)dx-F(\frac{x}{2})=0"));
    app.open_pins();
    let context = egui::Context::default();
    frame(&mut app, &context, vec![]);
    frame(&mut app, &context, vec![]);
    let preview = app.pins.previews.values().next().unwrap();
    assert!(
        preview.texture.size_vec2().y > 40.0,
        "tall math must not be compressed into the old 40px limit"
    );
    assert!(app.pins.rows[0].unwrap().height() > 48.0);
}

#[test]
fn preview_and_action_icons_paint_at_exact_device_pixels() {
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        let mut app = app();
        app.pins.store.slots[0] = Some(formula(r"\frac{x^2}{1+y}"));
        app.open_pins();
        let context = egui::Context::default();
        crate::theme::ThemeTokens::apply_style(&context);
        context.set_pixels_per_point(scale);
        frame(&mut app, &context, vec![]);
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| app.draw_pin_toolbar(ui),
        );
        let primitives = context.tessellate(output.shapes.clone(), output.pixels_per_point);
        output.textures_delta.clear();
        let textures = [
            app.pins.previews.values().next().unwrap().texture.id(),
            app.palette.ui_icons.get("trash").unwrap().id(),
            app.palette.ui_icons.get("grip-vertical").unwrap().id(),
        ];
        let manager = context.tex_manager();
        let manager = manager.read();
        for texture in textures {
            let metadata = manager.meta(texture).unwrap();
            let bounds = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape)
                        if shape
                            .brush
                            .as_ref()
                            .is_some_and(|brush| brush.fill_texture_id == texture) =>
                    {
                        Some(shape.rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    let mesh = primitives
                        .iter()
                        .find_map(|primitive| match &primitive.primitive {
                            egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == texture => {
                                Some(mesh)
                            }
                            _ => None,
                        })
                        .expect("formula or icon should be painted");
                    let mut bounds = egui::Rect::NOTHING;
                    for vertex in &mesh.vertices {
                        bounds.extend_with(vertex.pos);
                    }
                    bounds
                });
            let origin = bounds.min.to_vec2() * scale;
            assert!(
                (origin.x - origin.x.round()).abs() < 0.001,
                "horizontal blur at {scale}: {}",
                metadata.name
            );
            assert!(
                (origin.y - origin.y.round()).abs() < 0.001,
                "vertical blur at {scale}: {}",
                metadata.name
            );
            let pixels = bounds.size() * scale;
            assert_eq!(
                [pixels.x.round() as usize, pixels.y.round() as usize],
                metadata.size
            );
        }
    }
}

#[test]
fn headerless_rows_reserve_number_gutter_and_clear_action_spacing() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r+s+t"));
    app.open_pins();
    let context = egui::Context::default();
    crate::app::register_fonts(&context);
    crate::theme::ThemeTokens::apply_style(&context);
    frame(&mut app, &context, vec![]);
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 700.0),
            )),
            ..Default::default()
        },
        |ui| app.draw_pin_toolbar(ui),
    );
    output.textures_delta.clear();
    assert!(!output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Text(text) if text.galley.text().contains("Pinned formulas") || text.galley.text() == r"\pin")));
    let row = app.pins.rows[0].unwrap();
    let highlight = app.pins.highlights[0].unwrap();
    let image = app.pins.images[0].unwrap();
    let trash = app.pins.trash[0].unwrap();
    assert!(highlight.left() >= row.left() + 16.0);
    assert!(image.left() >= highlight.left() + 3.0);
    assert!(
        image.right() <= highlight.right() - 3.0,
        "{image:?} {highlight:?}"
    );
    assert!(
        trash.left() >= highlight.right() + 5.0,
        "{trash:?} {highlight:?}"
    );
}

#[test]
fn outside_click_cancels_command_picker_without_changing_selection() {
    let mut app = app();
    app.document.editor.replace(&formula("a+b"));
    app.document.editor.select_all();
    let original = app.document.editor.selected_math();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    full_frame(&mut app, &context, vec![]);
    assert!(app.pins.open);
    let outside = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect
        .right_bottom()
        - egui::vec2(12.0, 12.0);
    assert!(!app.pins.popup.unwrap().contains(outside));
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(outside), pointer(outside, true)],
    );
    full_frame(&mut app, &context, vec![pointer(outside, false)]);
    assert!(!app.pins.open);
    assert!(app.canvas_input.command_input.is_none());
    assert_eq!(app.document.editor.selected_math(), original);
    full_frame(&mut app, &context, vec![]);
    assert!(!app.pins.open);
}

#[test]
fn outside_click_cancels_pending_replacement_and_movement() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.pins.pending = Some(formula("y"));
    app.pins.moving = Some(0);
    app.open_pins();
    let original = app.pins.store.slots.clone();
    let context = egui::Context::default();
    frame(&mut app, &context, vec![]);
    frame(&mut app, &context, vec![]);
    let outside = egui::pos2(790.0, 690.0);
    frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(outside), pointer(outside, true)],
    );
    frame(&mut app, &context, vec![pointer(outside, false)]);
    assert!(!app.pins.open);
    assert!(app.pins.pending.is_none());
    assert!(app.pins.moving.is_none());
    assert_eq!(app.pins.store.slots, original);
}

#[test]
fn delete_confirmation_matches_modal_layout_and_requires_explicit_approval() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.open_pins();
    let context = egui::Context::default();
    crate::app::register_fonts(&context);
    crate::theme::ThemeTokens::apply_style(&context);
    full_frame(&mut app, &context, vec![]);
    app.handle_pin_key(egui::Key::Delete, egui::Modifiers::NONE);
    full_frame(&mut app, &context, vec![]);
    let output = full_frame(&mut app, &context, vec![]);
    assert!(app.pins.store.slots[0].is_some());
    assert!(!output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Text(text) if text.galley.text() == "Undo removal")));
    let modal_id = egui::Id::unique("remove-pinned-formula-dialog");
    let state = crate::ui::modal::read_focus_state(&context, modal_id).unwrap();
    assert_eq!(context.memory(|memory| memory.focused()), state.default_id);
    let remove = context.read_response(state.button_ids[0]).unwrap().rect;
    let cancel = context.read_response(state.button_ids[1]).unwrap().rect;
    assert_eq!(remove.height(), crate::theme::BUTTON_HEIGHT);
    assert_eq!(cancel.height(), crate::theme::BUTTON_HEIGHT);
    assert!((remove.center().y - cancel.center().y).abs() < 1.0);
    assert!(
        ((remove.left() + cancel.right()) * 0.5 - 550.0).abs() < 2.0,
        "{remove:?} {cancel:?}"
    );
    full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
    assert!(app.pins.removal.is_none());
    assert!(app.pins.store.slots[0].is_none());
    assert!(app.pins.open);
}

#[test]
fn removal_modal_backdrop_does_not_cancel_and_escape_preserves_pin() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.open_pins();
    app.remove_pin(0);
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    full_frame(&mut app, &context, vec![]);
    let outside = egui::pos2(20.0, 20.0);
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(outside), pointer(outside, true)],
    );
    full_frame(&mut app, &context, vec![pointer(outside, false)]);
    assert!(app.has_pin_removal_confirmation());
    assert!(app.pins.store.slots[0].is_some());
    full_frame(&mut app, &context, vec![key_event(egui::Key::Escape)]);
    assert!(!app.has_pin_removal_confirmation());
    assert!(app.pins.store.slots[0].is_some());
    assert!(app.pins.open);
}

#[test]
fn modal_cancel_and_confirm_buttons_support_pointer_input() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    let context = egui::Context::default();
    for approve in [false, true] {
        app.remove_pin(0);
        full_frame(&mut app, &context, vec![]);
        full_frame(&mut app, &context, vec![]);
        let state = crate::ui::modal::read_focus_state(
            &context,
            egui::Id::unique("remove-pinned-formula-dialog"),
        )
        .unwrap();
        let button_id = state.button_ids[usize::from(!approve)];
        let position = context.read_response(button_id).unwrap().rect.center();
        full_frame(
            &mut app,
            &context,
            vec![egui::Event::PointerMoved(position), pointer(position, true)],
        );
        full_frame(&mut app, &context, vec![pointer(position, false)]);
        assert!(!app.has_pin_removal_confirmation());
        assert_eq!(app.pins.store.slots[0].is_none(), approve);
    }
}

#[test]
fn removal_failure_preserves_confirmation_and_saved_snapshot() {
    let mut app = app();
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("file");
    std::fs::write(&parent, "file").unwrap();
    app.pins.store.path = Some(parent.join("pins.json"));
    app.pins.store.slots[0] = Some(formula("x"));
    app.remove_pin(0);
    assert!(!app.confirm_pin_removal());
    assert!(app.has_pin_removal_confirmation());
    assert_eq!(app.pins.store.slots[0], Some(formula("x")));
}

#[test]
fn star_only_pins_selection_or_opens_picker_without_unpinning() {
    let mut app = app();
    app.document.editor.replace(&formula("x"));
    app.document.editor.select_all();
    app.pin_selection();
    let snapshot = app.pins.store.slots.clone();
    app.pin_selection();
    assert!(!app.has_pin_removal_confirmation());
    assert_eq!(app.pins.store.slots, snapshot);
    assert!(!app.pins.open);
    app.document.editor.replace(&formula("y"));
    app.pin_selection();
    assert!(app.pins.open);
    assert_eq!(app.pins.store.slots, snapshot);
}

#[test]
fn action_columns_remain_stable_across_hover_and_selection_frames() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut app = app();
        app.pins.store.slots[0] = Some(formula(r"\frac{a}{b}"));
        app.pins.store.slots[1] = Some(formula("a+b+c+d+e+f+g+h+i+j"));
        app.pins.store.slots[2] = Some(formula(r"\int_a^b f(x)dx"));
        app.open_pins();
        let context = egui::Context::default();
        crate::theme::ThemeTokens::apply_style(&context);
        context.set_pixels_per_point(scale);
        for _ in 0..4 {
            full_frame(&mut app, &context, vec![]);
        }
        let trash = app.pins.trash;
        let handles = app.pins.handles;
        let width = app.pins.popup.unwrap().width();
        for tick in 0..30 {
            app.pins.selected = tick % 3;
            let position = if tick % 2 == 0 {
                trash[0].unwrap().center()
            } else {
                handles[1].unwrap().center()
            };
            full_frame(
                &mut app,
                &context,
                vec![egui::Event::PointerMoved(position)],
            );
            assert_eq!(
                app.pins.trash, trash,
                "trash moved at scale {scale}, frame {tick}"
            );
            assert_eq!(
                app.pins.handles, handles,
                "handle moved at scale {scale}, frame {tick}"
            );
            assert_eq!(app.pins.popup.unwrap().width(), width);
        }
    }
}

#[test]
fn row_gaps_and_empty_height_match_latex_suggestion_rows() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x"));
    app.open_pins();
    let context = egui::Context::default();
    crate::app::register_fonts(&context);
    crate::theme::ThemeTokens::apply_style(&context);
    let mut expected_height = 0.0;
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        expected_height = ui.selectable_label(false, "LaTeX command").rect.height();
    });
    output.textures_delta.clear();
    full_frame(&mut app, &context, vec![]);
    full_frame(&mut app, &context, vec![]);
    let row = app.pins.rows[0].unwrap();
    let empty = app.pins.rows[1].unwrap();
    let following = app.pins.rows[2].unwrap();
    let gap = context.style_of(context.theme()).spacing.item_spacing.y;
    assert!((empty.top() - row.bottom() - gap).abs() < 0.01);
    assert!((following.top() - empty.bottom() - gap).abs() < 0.01);
    assert!(
        (empty.height() - expected_height).abs() < 0.05,
        "{} {expected_height}",
        empty.height()
    );
}

#[test]
fn removal_heading_identifies_slot_without_subtitle() {
    let mut app = app();
    app.pins.store.slots[9] = Some(formula("x"));
    app.remove_pin(9);
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    let output = full_frame(&mut app, &context, vec![]);
    let labels: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text()),
            _ => None,
        })
        .collect();
    assert!(labels.contains(&"Remove pinned formula 0?"));
    assert!(!labels
        .iter()
        .any(|label| label.contains("will become empty")));
}

#[test]
fn single_wide_pin_has_centered_artwork_and_no_dropdown_icon() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    let output = full_frame(&mut app, &context, vec![]);
    let button = app.pins.toolbar.unwrap();
    assert_eq!(button.width(), 68.0);
    assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::LineSegment { points, .. } if
            (points[0].x - points[1].x).abs() < 0.01 &&
            points[0].x < button.left() &&
            button.left() - points[0].x < 24.0 &&
            (points[1].y - points[0].y).abs() >= 20.0)));

    for name in ["chevron-down", "caret-down", "caret-up"] {
        if let Some(icon) = app.palette.ui_icons.get(name) {
            assert!(!output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::Shape::Rect(shape) if shape.rect.intersects(button)
                    && shape.brush.as_ref().is_some_and(|brush| brush.fill_texture_id == icon.id()))));
        }
    }
    let texture = app.palette.ui_icons.get("pin").unwrap().id();
    let icon = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == texture) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .unwrap();
    assert!((icon.center().x - button.center().x).abs() <= 0.5);
    assert!((icon.center().y - button.center().y).abs() <= 0.5);
    let position = button.center();
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(position), pointer(position, true)],
    );
    full_frame(&mut app, &context, vec![pointer(position, false)]);
    assert!(app.pins.open);
}

#[test]
fn pin_picker_suspends_canvas_caret_blink_until_dismissed() {
    let mut app = app();
    let context = egui::Context::default();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        assert!(app.is_canvas_caret_visible(ui));
        app.open_pins();
        assert!(!app.is_canvas_caret_visible(ui));
        assert!(app.canvas_input.caret_blink.is_none());
    });
    output.textures_delta.clear();
    for time in [0.4, 1.0, 1.6] {
        let mut output = context.run_ui(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                assert!(!app.is_canvas_caret_visible(ui));
                assert!(app.canvas_input.caret_blink.is_none());
            },
        );
        output.textures_delta.clear();
    }
    app.dismiss_pin_navigation();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        assert!(app.is_canvas_caret_visible(ui))
    });
    output.textures_delta.clear();
}

#[test]
fn both_canvas_mouse_buttons_preserve_caret_and_selection_during_picker_dismissal() {
    for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
        let mut app = app();
        app.document.editor.replace(&formula("a+b+c"));
        app.document.editor.select_all();
        app.canvas_render.rendered = Some(crate::Rendered {
            preview: eqntide::render::render_interactive(&app.document.editor.math(), 12.0)
                .unwrap(),
            placeholders: vec![],
            image: egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
        });
        app.canvas_render.requested_key = app.canvas_render.render_key;
        let context = egui::Context::default();
        full_frame(&mut app, &context, vec![]);
        app.open_pins();
        full_frame(&mut app, &context, vec![]);
        assert_eq!(
            app.canvas_render.requested_key,
            app.canvas_render.render_key
        );
        let caret = app.document.editor.caret();
        let selected = app.document.editor.selected_math();
        let canvas = context
            .read_response(egui::Id::unique("equation-canvas"))
            .unwrap()
            .rect;
        let position = canvas.min + egui::vec2(12.0, 16.0);
        assert!(!app.pins.popup.unwrap().contains(position));
        for pressed in [true, false] {
            full_frame(
                &mut app,
                &context,
                vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            assert_eq!(app.document.editor.caret(), caret);
            assert_eq!(app.document.editor.selected_math(), selected);
        }
        assert!(!egui::Popup::is_any_open(&context));
    }
}

#[test]
fn paste_while_hovering_source_box_routes_away_from_pin_picker() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    app.open_pins();
    full_frame(&mut app, &context, vec![]);
    let source_id = egui::Id::unique("latex-source");
    let position = context
        .read_response(source_id)
        .unwrap()
        .rect
        .right_bottom()
        - egui::vec2(20.0, 12.0);
    assert!(!app.pins.popup.unwrap().contains(position));
    let previous = app.document.editor.math();
    let latex = r"\frac{a}{b}+\sqrt{x}";
    full_frame(
        &mut app,
        &context,
        vec![
            egui::Event::PointerMoved(position),
            egui::Event::Paste(latex.into()),
        ],
    );
    assert!(!app.pins.open);
    assert_eq!(app.source.latex, latex);
    assert_eq!(app.document.editor.math(), previous);
    assert!(app.source.draft_dirty);
    assert!(context.memory(|memory| memory.has_focus(source_id)));
}

#[test]
fn focused_source_box_accepts_raw_latex_paste() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    let source_id = egui::Id::unique("latex-source");
    context.memory_mut(|memory| memory.request_focus(source_id));
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::Paste(r"\int_0^1 x dx".into())],
    );
    assert_eq!(app.source.latex, r"\int_0^1 x dx");
    assert!(app.source.draft_dirty);
    assert!(app.canvas_input.command_input.is_none());
}

#[test]
fn command_popup_paste_edits_buffer_before_enter_inserts() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
    full_frame(&mut app, &context, vec![egui::Event::Text("\\".into())]);
    full_frame(&mut app, &context, vec![]);
    assert!(context.memory(|memory| memory.has_focus(egui::Id::unique("canvas-command-input"))));
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::Paste(r"\frac{a}{b}".into())],
    );
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        r"frac{a}{b}"
    );
    assert!(app.document.editor.math().children.is_empty());
    full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
    assert!(app.canvas_input.command_input.is_none());
    assert_eq!(app.document.editor.math().to_latex(), r"\frac{a}{b}");
}

#[test]
fn paste_on_first_command_frame_is_buffered_exactly_once() {
    let mut app = app();
    app.canvas_input.command_input = Some(crate::commands::Input::opened());
    let context = egui::Context::default();
    let mut output = context.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Paste(r"\sqrt{x}".into())],
            ..Default::default()
        },
        |ui| app.handle_canvas_keyboard(ui),
    );
    output.textures_delta.clear();
    assert_eq!(
        app.canvas_input.command_input.as_ref().unwrap().name,
        "sqrt{x}"
    );
    assert!(app.document.editor.math().children.is_empty());
}

#[test]
fn source_focus_enables_star_and_opens_source_picker() {
    let mut app = app();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    let source = egui::Id::unique("latex-source");
    context.memory_mut(|memory| memory.request_focus(source));
    full_frame(&mut app, &context, vec![]);
    assert!(app.pins.toolbar_enabled);
    let position = app.pins.toolbar.unwrap().center();
    for pressed in [true, false] {
        full_frame(
            &mut app,
            &context,
            vec![
                egui::Event::PointerMoved(position),
                pointer(position, pressed),
            ],
        );
    }
    assert!(app.pins.open);
    assert!(app.pins.store.slots.iter().all(Option::is_none));
    assert!(app.pins.source.is_some());
}

#[test]
fn hovering_source_keeps_star_and_pin_shortcut_enabled() {
    let mut app = app();
    app.document.editor.replace(&formula("x"));
    app.document.editor.select_all();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    let position = context
        .read_response(egui::Id::unique("latex-source"))
        .unwrap()
        .rect
        .center();
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(position)],
    );
    assert!(app.pins.toolbar_enabled);
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::Key {
            key: egui::Key::D,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    assert_eq!(app.pins.store.slots[0].as_ref().unwrap().to_latex(), "x");
    let canvas = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect
        .center();
    full_frame(&mut app, &context, vec![egui::Event::PointerMoved(canvas)]);
    assert!(app.pins.toolbar_enabled);
}

#[test]
fn source_focus_never_pins_stale_canvas_selection() {
    let mut app = app();
    app.document.editor.replace(&formula("x"));
    app.document.editor.select_all();
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    context.memory_mut(|memory| memory.request_focus(egui::Id::unique("latex-source")));
    full_frame(&mut app, &context, vec![]);
    app.pin_selection();
    app.open_pins();
    assert!(app.pins.open);
    assert!(app.pins.source.is_some());
    assert!(app.pins.store.slots.iter().all(Option::is_none));
}

#[test]
fn source_hover_keeps_pin_command_recall_enabled() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("z"));
    let context = egui::Context::default();
    full_frame(&mut app, &context, vec![]);
    let position = context
        .read_response(egui::Id::unique("latex-source"))
        .unwrap()
        .rect
        .center();
    full_frame(
        &mut app,
        &context,
        vec![
            egui::Event::PointerMoved(position),
            egui::Event::Text(r"\pin1".into()),
        ],
    );
    assert_eq!(app.document.editor.math().to_latex(), "z");
    assert!(!app.pins.open);
    assert!(app.pins.toolbar_enabled);
}

#[test]
fn fixed_pin_shortcut_is_read_only_in_taller_system_shortcuts_column() {
    let mut app = app();
    let context = egui::Context::default();
    crate::app::register_fonts(&context);
    crate::theme::ThemeTokens::apply_style(&context);
    let tokens = crate::theme::ThemeTokens::for_mode(false);
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1100.0, 800.0),
            )),
            ..Default::default()
        },
        |ui| app.draw_keyboard_shortcuts_card(ui, tokens),
    );
    output.textures_delta.clear();
    let text_rect = |label: &str| {
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(clipped.shape.visual_bounding_rect())
                }
                _ => None,
            })
            .expect(label)
    };
    let pin = text_rect("Pin selection");
    let chord = text_rect("Ctrl+D");
    let previous = text_rect("Close popup / Exit");
    assert!(pin.center().x < 330.0);
    assert!(pin.center().y > previous.center().y);
    assert!((pin.center().y - chord.center().y).abs() < 3.0);
    assert!(!output.shapes.iter().any(|clipped| matches!(&clipped.shape, egui::Shape::Text(text)
        if text.galley.text() == "Apply shortcut" || text.galley.text() == "Pin selection shortcut")));
    let left = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(frame)
                if frame.fill == tokens.panel_bg
                    && frame.rect.width() < 400.0
                    && frame.rect.contains(pin.center())
                    && frame.rect.height() > 400.0 =>
            {
                Some(frame.rect)
            }
            _ => None,
        })
        .expect("system shortcut column should fit fourteen fixed rows");
    assert!(pin.bottom() + 12.0 <= left.bottom());
}

fn prepare_source(app: &mut App, context: &egui::Context, text: &str, first: usize, last: usize) {
    full_frame(app, context, vec![]);
    app.source.latex = text.into();
    let source = egui::Id::unique("latex-source");
    context.memory_mut(|memory| memory.request_focus(source));
    full_frame(app, context, vec![]);
    let mut state = egui::TextEdit::load_state(context, source).unwrap();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(first),
            egui::text::CCursor::new(last),
        )));
    state.store(context, source);
    full_frame(app, context, vec![]);
}

#[test]
fn typed_source_pin_opens_immediately_and_enter_replaces_trigger_with_undo() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula(r"\frac{1}{2}"));
    let context = egui::Context::default();
    prepare_source(&mut app, &context, "α+", 2, 2);
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    assert!(app.pins.open);
    assert!(app.pins.source.is_some());
    assert_eq!(app.source.latex, r"α+\pin");
    full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
    assert_eq!(app.source.latex, r"α+\frac{1}{2}");
    assert!(!app.pins.open);
    assert!(context.memory(|memory| memory.has_focus(egui::Id::unique("latex-source"))));
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::Key {
            key: egui::Key::Z,
            pressed: true,
            repeat: false,
            physical_key: None,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    assert_eq!(app.source.latex, "α+");
    assert!(!app.pins.open);
}

#[test]
fn source_picker_cancel_removes_only_the_newly_typed_trigger() {
    for mouse in [false, true] {
        let mut app = app();
        let context = egui::Context::default();
        let original = r"\pin+x+";
        prepare_source(
            &mut app,
            &context,
            original,
            original.chars().count(),
            original.chars().count(),
        );
        full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
        assert!(app.pins.open);
        if mouse {
            let outside = egui::pos2(900.0, 180.0);
            for pressed in [true, false] {
                full_frame(
                    &mut app,
                    &context,
                    vec![
                        egui::Event::PointerMoved(outside),
                        pointer(outside, pressed),
                    ],
                );
            }
        } else {
            full_frame(&mut app, &context, vec![key_event(egui::Key::Escape)]);
        }
        assert!(!app.pins.open);
        assert_eq!(app.source.latex, original);
    }
}

#[test]
fn source_pin_insert_does_not_validate_surrounding_command() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("xy"));
    let context = egui::Context::default();
    prepare_source(&mut app, &context, r"\int", 3, 3);
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    assert!(app.pins.open);
    full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
    assert!(!app.pins.open);
    let expected = format!(r"\in{}t", formula("xy").to_latex());
    assert_eq!(app.source.latex, expected);
    let (generation, source) = app
        .take_latex_request(std::time::Instant::now() + std::time::Duration::from_secs(1))
        .unwrap();
    let result = App::parse_desktop_latex(&source);
    assert!(result.is_err());
    app.tx
        .send(crate::Event::Latex(generation, result))
        .unwrap();
    let output = full_frame(&mut app, &context, vec![]);
    assert!(app.source.latex_error.is_some());
    assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Text(text) if text.galley.text().starts_with("LaTeX error:"))));
}

#[test]
fn source_selection_is_validated_before_pinning_without_canvas_fallback() {
    let mut app = app();
    app.document.editor.replace(&formula("old"));
    app.document.editor.select_all();
    let context = egui::Context::default();
    let valid = r"a+\frac{1}{2}+b";
    prepare_source(&mut app, &context, valid, 2, 13);
    app.pin_selection();
    assert_eq!(
        app.pins.store.slots[0].as_ref().unwrap().to_latex(),
        r"\frac{1}{2}"
    );
    let saved = app.pins.store.slots.clone();
    let invalid = r"\frac{1}{";
    prepare_source(&mut app, &context, invalid, 0, invalid.len());
    app.pin_selection();
    assert_eq!(app.pins.store.slots, saved);
    assert!(app
        .status
        .localized(crate::i18n::Language::En)
        .contains("Cannot pin selection"));
    let output = full_frame(&mut app, &context, vec![]);
    assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
        egui::Shape::Text(text) if text.galley.text().contains("Cannot pin selection"))));
    app.mark_source_changed(std::time::Instant::now());
    assert!(app.source_pin_error().is_none());
    assert!(!app
        .status
        .localized(crate::i18n::Language::En)
        .contains("Cannot pin selection"));
}

#[test]
fn combined_source_pin_digit_and_source_shortcut_use_source_context() {
    let mut app = app();
    app.pins.store.slots[9] = Some(formula("z"));
    let context = egui::Context::default();
    prepare_source(&mut app, &context, "x+", 2, 2);
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin0".into())]);
    full_frame(&mut app, &context, vec![]);
    assert_eq!(app.source.latex, "x+z");
    assert!(!app.pins.open);
    prepare_source(&mut app, &context, r"\sqrt{x}", 0, 8);
    let original = app.source.latex.clone();
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::Key {
            key: egui::Key::D,
            pressed: true,
            repeat: false,
            physical_key: None,
            modifiers: egui::Modifiers::COMMAND,
        }],
    );
    assert_eq!(app.source.latex, original);
    assert!(app
        .pins
        .store
        .slots
        .iter()
        .flatten()
        .any(|math| math.to_latex() == r"\sqrt{x}"));
}

#[test]
fn source_picker_mouse_insertion_sets_cursor_for_backspace() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula(r"\sqrt{x}"));
    let context = egui::Context::default();
    prepare_source(&mut app, &context, "x+", 2, 2);
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    full_frame(&mut app, &context, vec![]);
    let position = app.pins.highlights[0].unwrap().center();
    for pressed in [true, false] {
        full_frame(
            &mut app,
            &context,
            vec![
                egui::Event::PointerMoved(position),
                pointer(position, pressed),
            ],
        );
    }
    assert_eq!(app.source.latex, r"x+\sqrt{x}");
    assert!(!app.pins.open);
    full_frame(&mut app, &context, vec![key_event(egui::Key::Backspace)]);
    assert_eq!(app.source.latex, r"x+\sqrt{x");
}

#[test]
fn source_full_capacity_replacement_preserves_selected_source() {
    let mut app = app();
    for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
        *slot = Some(formula(&format!("x_{{{index}}}")));
    }
    let context = egui::Context::default();
    prepare_source(&mut app, &context, r"\sqrt{x}", 0, 8);
    app.pin_selection();
    assert!(app.pins.pending.is_some());
    assert!(app.pins.open);
    full_frame(&mut app, &context, vec![]);
    full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
    assert_eq!(app.source.latex, r"\sqrt{x}");
    assert_eq!(
        app.pins.store.slots[0].as_ref().unwrap().to_latex(),
        r"\sqrt{x}"
    );
    assert!(!app.pins.open);
}

#[test]
fn escaped_backslash_before_pin_does_not_open_source_pin_picker() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("xy"));
    let context = egui::Context::default();

    for escaped in [r"a \\pin", r"a \\\\pin", r"a \\pin1"] {
        prepare_source(&mut app, &context, "a ", 2, 2);
        let suffix = &escaped[2..];
        full_frame(&mut app, &context, vec![egui::Event::Text(suffix.into())]);
        assert!(
            !app.pins.open && app.pins.source.is_none(),
            "escaped `{escaped}` must not open pin picker"
        );
        assert_eq!(app.source.latex, escaped);
    }

    // Even preceding backslashes (`\\` row break + `\pin`) still open the pin picker.
    prepare_source(&mut app, &context, r"a \\", 4, 4);
    full_frame(&mut app, &context, vec![egui::Event::Text(r"\pin".into())]);
    assert!(app.pins.open);
    assert!(app.pins.source.is_some());
}

#[test]
fn source_and_canvas_selection_share_duplicate_identity() {
    let mut app = app();
    app.document.editor.replace(&formula(r"\frac{1}{2}+x"));
    app.document.editor.select_all();
    app.pin_selection();
    let saved = app.pins.store.slots.clone();
    let context = egui::Context::default();
    let text = r"\frac{1}{2}+x";
    prepare_source(&mut app, &context, text, 0, text.len());
    app.pin_selection();
    assert_eq!(app.pins.store.slots, saved);
    assert!(app
        .status
        .localized(crate::i18n::Language::En)
        .contains("already pinned"));
    full_frame(&mut app, &context, vec![]);
    assert!(app.palette.ui_icons.get("pin-pinned").is_some());
}

#[test]
fn handle_drag_scrolls_to_hidden_slots_and_preserves_swap_or_gap() {
    for (source, target, occupied) in [(8, 9, true), (8, 9, false), (9, 0, true)] {
        let mut app = app();
        for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
            *slot = Some(formula(&format!(
                r"x_{{{index}}}+\frac{{\frac{{1}}{{2}}}}{{3}}"
            )));
        }
        if !occupied {
            app.pins.store.slots[target] = None;
        }
        let before = app.pins.store.slots.clone();
        app.open_pins();
        app.pins.selected = source;
        let context = egui::Context::default();
        for _ in 0..30 {
            frame(&mut app, &context, vec![]);
        }
        let viewport = app.pins.scroll_viewport.unwrap();
        let handle = app.pins.handles[source].unwrap().center();
        assert!(viewport.contains(handle));
        assert!(!viewport.contains(app.pins.rows[target].unwrap().center()));
        frame(
            &mut app,
            &context,
            vec![egui::Event::PointerMoved(handle), pointer(handle, true)],
        );
        let edge = egui::pos2(
            handle.x,
            if target > source {
                viewport.bottom() - 2.0
            } else {
                viewport.top() + 2.0
            },
        );
        frame(&mut app, &context, vec![egui::Event::PointerMoved(edge)]);
        assert_eq!(app.pins.dragging, Some(source));
        let mut reached = false;
        for _ in 0..400 {
            frame(&mut app, &context, vec![]);
            if viewport.contains(app.pins.rows[target].unwrap().center()) {
                reached = true;
                break;
            }
        }
        assert!(reached, "drag from {source} never reached hidden {target}");
        assert_eq!(app.pins.store.slots, before);
        let destination = app.pins.rows[target].unwrap().center();
        frame(
            &mut app,
            &context,
            vec![
                egui::Event::PointerMoved(destination),
                pointer(destination, false),
            ],
        );
        let mut expected = before;
        expected.swap(source, target);
        assert_eq!(app.pins.store.slots, expected);
        assert!(app.pins.dragging.is_none());
        assert!(app.pins.open);
        assert!(app.document.editor.math().children.is_empty());
        frame(&mut app, &context, vec![]);
        let stopped = app.pins.rows[0].unwrap().top();
        for _ in 0..8 {
            frame(&mut app, &context, vec![]);
        }
        assert_eq!(app.pins.rows[0].unwrap().top(), stopped);
    }
}

#[test]
fn drag_scroll_pauses_away_from_edges_and_escape_cancels() {
    let mut app = app();
    for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
        *slot = Some(formula(&format!("x_{{{index}}}")));
    }
    let before = app.pins.store.slots.clone();
    app.open_pins();
    let context = egui::Context::default();
    for _ in 0..3 {
        frame(&mut app, &context, vec![]);
    }
    let viewport = app.pins.scroll_viewport.unwrap();
    let handle = app.pins.handles[0].unwrap().center();
    frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(handle), pointer(handle, true)],
    );
    let edge = egui::pos2(handle.x, viewport.bottom() - 2.0);
    frame(&mut app, &context, vec![egui::Event::PointerMoved(edge)]);
    for _ in 0..8 {
        frame(&mut app, &context, vec![]);
    }
    assert!(app.pins.rows[0].unwrap().top() < viewport.top());
    for position in [
        viewport.center(),
        egui::pos2(viewport.right() + 100.0, viewport.center().y),
        egui::pos2(-10.0, edge.y),
    ] {
        frame(
            &mut app,
            &context,
            vec![egui::Event::PointerMoved(position)],
        );
        frame(&mut app, &context, vec![]);
        let stopped = app.pins.rows[0].unwrap().top();
        for _ in 0..8 {
            frame(&mut app, &context, vec![]);
        }
        assert_eq!(app.pins.rows[0].unwrap().top(), stopped);
    }
    frame(&mut app, &context, vec![key_event(egui::Key::Escape)]);
    assert!(app.pins.dragging.is_none());
    frame(&mut app, &context, vec![egui::Event::PointerMoved(edge)]);
    let stopped = app.pins.rows[0].unwrap().top();
    for _ in 0..8 {
        frame(&mut app, &context, vec![]);
    }
    assert_eq!(app.pins.rows[0].unwrap().top(), stopped);
    assert_eq!(app.pins.store.slots, before);
}

#[test]
fn drag_scrolls_far_outside_list_across_window_width() {
    for (source, target, occupied) in [(8, 9, true), (8, 9, false), (9, 0, true)] {
        let mut app = app();
        for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
            *slot = Some(formula(&format!(
                r"x_{{{index}}}+\frac{{\frac{{1}}{{2}}}}{{3}}"
            )));
        }
        if !occupied {
            app.pins.store.slots[target] = None;
        }
        let before = app.pins.store.slots.clone();
        app.open_pins();
        app.pins.selected = source;
        let context = egui::Context::default();
        for _ in 0..30 {
            full_frame(&mut app, &context, vec![]);
        }
        let viewport = app.pins.scroll_viewport.unwrap();
        let handle = app.pins.handles[source].unwrap().center();
        assert!(viewport.contains(handle));
        assert!(!viewport.contains(app.pins.rows[target].unwrap().center()));
        full_frame(
            &mut app,
            &context,
            vec![egui::Event::PointerMoved(handle), pointer(handle, true)],
        );
        let popup = app.pins.popup.unwrap();
        let outside = egui::pos2(
            if popup.left() > 80.0 {
                popup.left() - 60.0
            } else {
                popup.right() + 60.0
            },
            if target > source {
                viewport.bottom() + 40.0
            } else {
                viewport.top() - 80.0
            },
        );
        assert!(!viewport.expand(28.0).contains(outside));
        assert!(
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1100.0, 800.0)).contains(outside),
            "viewport: {viewport:?}, pointer: {outside:?}"
        );
        full_frame(&mut app, &context, vec![egui::Event::PointerMoved(outside)]);
        assert_eq!(app.pins.dragging, Some(source));
        let mut reached = false;
        for _ in 0..400 {
            full_frame(&mut app, &context, vec![]);
            if viewport.contains(app.pins.rows[target].unwrap().center()) {
                reached = true;
                break;
            }
        }
        assert!(reached, "outside drag from {source} never reached {target}");
        assert_eq!(app.pins.store.slots, before);
        let destination = app.pins.rows[target].unwrap().center();
        full_frame(
            &mut app,
            &context,
            vec![
                egui::Event::PointerMoved(destination),
                pointer(destination, false),
            ],
        );
        let mut expected = before;
        expected.swap(source, target);
        assert_eq!(app.pins.store.slots, expected);
        assert!(app.pins.open);
        assert!(app.pins.dragging.is_none());
        assert!(app.document.editor.math().children.is_empty());
    }
}

fn pin_shortcut_event() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::D,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    }
}

fn assert_picker_near_caret(app: &App, caret: egui::Rect) {
    let popup = app.pins.popup.unwrap();
    if app.pins.placement == Placement::Canvas
        && caret.height() > crate::ui::popup::TALL_CARET_HEIGHT_THRESHOLD
    {
        let anchor_y = caret.center().y;
        assert!(
            (popup.top() - anchor_y).abs() <= 1.5
                || (popup.bottom() - anchor_y).abs() <= 1.5
                || (popup.top() <= anchor_y && popup.bottom() >= anchor_y),
            "tall canvas popup: {popup:?}, caret: {caret:?}"
        );
        if popup.left() >= caret.right() + crate::ui::popup::CARET_GAP - 1.5 {
            assert!(!popup.contains(caret.center()));
        } else {
            assert!(
                popup.right() >= 1100.0 - crate::ui::popup::VIEWPORT_MARGIN - 2.0,
                "tall canvas popup: {popup:?}, caret: {caret:?}"
            );
        }
    } else {
        assert!(
            (popup.top() - caret.bottom() - 6.0).abs() < 2.0
                || (caret.top() - popup.bottom() - 6.0).abs() < 2.0,
            "popup: {popup:?}, caret: {caret:?}"
        );
        assert!(popup.left() <= caret.left() + 2.0, "{popup:?} {caret:?}");
        assert!(popup.right() >= caret.right() - 2.0, "{popup:?} {caret:?}");
        assert!(!popup.contains(caret.center()));
    }
    assert!(popup.left() >= 0.0 && popup.right() <= 1100.0);
    assert!(popup.top() >= 0.0 && popup.bottom() <= 800.0);
}

#[test]
fn canvas_keyboard_pickers_use_current_caret_and_pin_reopens_at_footer() {
    for typed in [true, false] {
        for zoom in [1.0, 2.0] {
            let mut app = app();
            app.persisted.zoom = zoom;
            app.document.editor.replace(&formula(r"\frac{1}{2}+x"));
            app.document
                .editor
                .move_caret(eqntide_editor::Move::End, false);
            app.canvas_render.rendered = Some(crate::Rendered {
                preview: eqntide::render::render_interactive(&app.document.editor.math(), 12.0)
                    .unwrap(),
                placeholders: vec![],
                image: egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
            });
            app.canvas_render.requested_key = app.canvas_render.render_key;
            let context = egui::Context::default();
            for _ in 0..2 {
                full_frame(&mut app, &context, vec![]);
            }
            context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
            let before = app.pins.canvas_caret.unwrap();
            let events = if typed {
                vec![egui::Event::Text(r"\pin".into())]
            } else {
                vec![key_event(egui::Key::Home), pin_shortcut_event()]
            };
            full_frame(&mut app, &context, events);
            assert!(app.pins.open);
            assert!(app.pins.placement == Placement::Canvas);
            assert_picker_near_caret(&app, app.pins.canvas_caret.unwrap());
            if !typed {
                assert_ne!(app.pins.canvas_caret, Some(before));
            }
            let popup = app.pins.popup.unwrap();
            full_frame(&mut app, &context, vec![]);
            assert_eq!(app.pins.popup, Some(popup));
            full_frame(&mut app, &context, vec![key_event(egui::Key::Escape)]);
            assert!(!app.pins.open);
            let star = app.pins.toolbar.unwrap().center();
            full_frame(
                &mut app,
                &context,
                vec![egui::Event::PointerMoved(star), pointer(star, true)],
            );
            full_frame(&mut app, &context, vec![pointer(star, false)]);
            full_frame(&mut app, &context, vec![]);
            assert!(app.pins.open);
            assert!(app.pins.placement == Placement::Footer);
            let popup = app.pins.popup.unwrap();
            let toolbar = app.pins.toolbar.unwrap();
            assert!((popup.right() - toolbar.right()).abs() < 3.0);
            assert!(popup.bottom() <= toolbar.top());
        }
    }
}

#[test]
fn source_keyboard_pickers_use_wrapped_scrolled_text_caret_and_flip_above() {
    for typed in [true, false] {
        let mut app = app();
        let context = egui::Context::default();
        let text = format!("{}\nβ+", "α+".repeat(300));
        let end = text.chars().count();
        prepare_source(&mut app, &context, &text, end, end);
        for _ in 0..3 {
            full_frame(&mut app, &context, vec![]);
        }
        let before = app.pins.source_caret.unwrap();
        let source = context
            .read_response(egui::Id::unique("latex-source"))
            .unwrap()
            .rect;
        assert!(source.contains(before.center()));
        let event = if typed {
            egui::Event::Text(r"\pin".into())
        } else {
            pin_shortcut_event()
        };
        full_frame(&mut app, &context, vec![event]);
        assert!(app.pins.open);
        assert!(app.pins.placement == Placement::Source);
        let caret = app.pins.source_caret.unwrap();
        assert_picker_near_caret(&app, caret);
        assert!(app.pins.popup.unwrap().bottom() < caret.top());
        if typed {
            assert!(caret.left() > before.left());
        } else {
            assert_eq!(caret, before);
        }
        full_frame(&mut app, &context, vec![]);
        let popup = app.pins.popup.unwrap();
        full_frame(&mut app, &context, vec![]);
        assert_eq!(app.pins.popup, Some(popup));
    }
}

#[test]
fn caret_picker_flips_and_clamps_at_window_edges() {
    let mut app = app();
    let context = egui::Context::default();
    for height in [24.0_f32, 60.0] {
        for position in [
            egui::pos2(1070.0, 720.0),
            egui::pos2(1070.0, 50.0),
            egui::pos2(12.0, 50.0),
        ] {
            app.dismiss_pin_navigation();
            app.open_pins();
            app.pins.placement = Placement::Canvas;
            let caret = egui::Rect::from_min_size(position, egui::vec2(1.0, height));
            app.pins.canvas_caret = Some(caret);
            for _ in 0..3 {
                let mut output = context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_max(
                            egui::Pos2::ZERO,
                            egui::pos2(1100.0, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.draw_pin_popup(ui),
                );
                output.textures_delta.clear();
            }
            assert_picker_near_caret(&app, caret);
            let popup = app.pins.popup.unwrap();
            if height > crate::ui::popup::TALL_CARET_HEIGHT_THRESHOLD {
                if position.y > 700.0 {
                    assert!(
                        (popup.bottom() - caret.center().y).abs() <= 1.5,
                        "{popup:?}"
                    );
                } else {
                    assert!((popup.top() - caret.center().y).abs() <= 1.5, "{popup:?}");
                }
                if position.x < 100.0 {
                    assert!(
                        (popup.left() - (caret.right() + crate::ui::popup::CARET_GAP)).abs() <= 1.5,
                        "{popup:?} {caret:?}"
                    );
                }
            } else if position.y > 700.0 {
                assert!(
                    (popup.bottom() - (caret.top() - crate::ui::popup::CARET_GAP)).abs() <= 1.5,
                    "{popup:?} {caret:?}"
                );
            } else {
                assert!(
                    (popup.top() - (caret.bottom() + crate::ui::popup::CARET_GAP)).abs() <= 1.5,
                    "{popup:?} {caret:?}"
                );
            }
        }
    }
}

fn caret_popup_frame(
    app: &mut App,
    context: &egui::Context,
    size: egui::Vec2,
    events: Vec<egui::Event>,
    source: bool,
) -> egui::FullOutput {
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| {
            app.draw_pin_removal_dialog(ui.ctx());
            app.draw_editor_pin_popup(ui, source);
        },
    );
    output.textures_delta.clear();
    output
}

#[test]
fn removing_wide_formula_near_right_edge_keeps_caret_picker_locked() {
    for (height, expect_below, position) in [
        (24.0_f32, true, egui::pos2(1060.0, 120.0)),
        (24.0_f32, false, egui::pos2(1060.0, 720.0)),
        (60.0_f32, true, egui::pos2(1060.0, 120.0)),
        (60.0_f32, false, egui::pos2(1060.0, 720.0)),
    ] {
        let mut app = app();
        app.pins.store.slots[0] = Some(formula("a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r+s+t+u+v"));
        app.pins.store.slots[1] = Some(formula("x"));
        let caret = egui::Rect::from_min_size(position, egui::vec2(2.0, height));
        app.pins.canvas_caret = Some(caret);
        app.pins.placement = Placement::Canvas;
        app.open_pins();

        let context = egui::Context::default();
        let viewport = egui::vec2(1100.0, 800.0);
        caret_popup_frame(&mut app, &context, viewport, vec![], false);
        caret_popup_frame(&mut app, &context, viewport, vec![], false);

        let initial_popup = app.pins.popup.unwrap();
        let initial_locked = app.pins.locked_placement.unwrap();
        assert!(initial_popup.width() > 400.0, "{initial_popup:?}");
        let expected_y = if height > crate::ui::popup::TALL_CARET_HEIGHT_THRESHOLD {
            caret.center().y
        } else if expect_below {
            caret.bottom() + crate::ui::popup::CARET_GAP
        } else {
            caret.top() - crate::ui::popup::CARET_GAP
        };
        if expect_below {
            assert_eq!(initial_locked.1, egui::Align2::LEFT_TOP);
            assert!(
                (initial_popup.top() - expected_y).abs() <= 1.5,
                "{initial_popup:?} {caret:?}"
            );
        } else {
            assert_eq!(initial_locked.1, egui::Align2::LEFT_BOTTOM);
            assert!(
                (initial_popup.bottom() - expected_y).abs() <= 1.5,
                "{initial_popup:?} {caret:?}"
            );
        }

        // Click slot 0 trash button to open removal confirmation.
        let trash = app.pins.trash[0].unwrap().center();
        caret_popup_frame(
            &mut app,
            &context,
            viewport,
            vec![egui::Event::PointerMoved(trash), pointer(trash, true)],
            false,
        );
        caret_popup_frame(
            &mut app,
            &context,
            viewport,
            vec![pointer(trash, false)],
            false,
        );
        assert!(app.has_pin_removal_confirmation());
        assert_eq!(app.pins.locked_placement, Some(initial_locked));

        // Confirm removal via the modal Remove button (or Enter while focused).
        caret_popup_frame(&mut app, &context, viewport, vec![], false);
        caret_popup_frame(&mut app, &context, viewport, vec![], false);
        let modal_state = crate::ui::modal::read_focus_state(
            &context,
            egui::Id::unique("remove-pinned-formula-dialog"),
        )
        .unwrap();
        assert_eq!(context.memory(|mem| mem.focused()), modal_state.default_id);
        caret_popup_frame(
            &mut app,
            &context,
            viewport,
            vec![key_event(egui::Key::Enter)],
            false,
        );
        assert!(!app.has_pin_removal_confirmation());
        assert!(app.pins.store.slots[0].is_none());
        assert!(app.pins.open);

        // Render narrowed picker and verify locked anchor and side do not shift.
        caret_popup_frame(&mut app, &context, viewport, vec![], false);
        caret_popup_frame(&mut app, &context, viewport, vec![], false);
        let after_popup = app.pins.popup.unwrap();
        assert!(
            after_popup.width() < initial_popup.width() - 100.0,
            "initial={initial_popup:?}, after={after_popup:?}"
        );
        assert_eq!(app.pins.locked_placement, Some(initial_locked));
        assert_eq!(after_popup.left(), initial_popup.left());
        if expect_below {
            assert_eq!(after_popup.top(), initial_popup.top());
            assert!(
                (after_popup.top() - expected_y).abs() <= 1.5,
                "{after_popup:?} {caret:?}"
            );
        } else {
            assert_eq!(after_popup.bottom(), initial_popup.bottom());
            assert!(
                (after_popup.bottom() - expected_y).abs() <= 1.5,
                "{after_popup:?} {caret:?}"
            );
        }
    }
}

#[test]
fn canvas_pin_picker_clips_tall_scrolled_caret_to_canvas_viewport() {
    let mut app = app();
    app.pins.store.slots[0] = Some(formula("x+y"));
    let tall_matrix = formula(
        r"\begin{pmatrix} a \\ b \\ c \\ d \\ e \\ f \\ g \\ h \\ i \\ j \\ k \\ l \end{pmatrix}",
    );
    app.document.editor.replace(&tall_matrix);
    app.persisted.zoom = 3.5;
    app.mark_canvas_changed();

    let context = egui::Context::default();
    crate::theme::ThemeTokens::apply_style(&context);
    for _ in 0..3 {
        full_frame(&mut app, &context, vec![]);
    }

    let canvas_rect = context
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;

    // Scroll down slightly so the top of the tall root caret is cropped by the canvas top border.
    let hover = canvas_rect.center();
    for _ in 0..3 {
        full_frame(
            &mut app,
            &context,
            vec![
                egui::Event::PointerMoved(hover),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::Vec2::new(0.0, -40.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    for _ in 0..20 {
        full_frame(&mut app, &context, vec![]);
    }
    let settled = full_frame(&mut app, &context, vec![]);
    let full_caret = settled
        .platform_output
        .ime
        .expect("tall matrix caret")
        .cursor_rect;
    let clipped_caret = app.pins.canvas_caret.expect("clipped canvas caret");
    assert!(
        clipped_caret.top() > full_caret.top() + 10.0
            && clipped_caret.bottom() <= full_caret.bottom() + 0.5,
        "expected canvas_caret clipped to visible canvas viewport: full={full_caret:?}, clipped={clipped_caret:?}"
    );

    context.memory_mut(|memory| memory.request_focus(egui::Id::unique("equation-canvas")));
    full_frame(&mut app, &context, vec![pin_shortcut_event()]);
    full_frame(&mut app, &context, vec![]);
    assert!(app.pins.open);
    assert!(app.pins.placement == Placement::Canvas);

    let popup = app.pins.popup.expect("canvas pin popup rect");
    let locked = app.pins.locked_placement.expect("locked placement");
    assert!(
        (popup.left() - (clipped_caret.right() + crate::ui::popup::CARET_GAP)).abs() <= 1.5,
        "expected popup left at clipped_caret.right() + gap, got popup={popup:?} caret={clipped_caret:?}"
    );
    match locked.1 {
        egui::Align2::LEFT_TOP => {
            assert!(
                (popup.top() - clipped_caret.center().y).abs() <= 1.5
                    || popup.bottom() <= 800.0 - crate::ui::popup::VIEWPORT_MARGIN + 1.0,
                "popup={popup:?} caret={clipped_caret:?}"
            );
        }
        egui::Align2::LEFT_BOTTOM => {
            assert!(
                (popup.bottom() - clipped_caret.center().y).abs() <= 1.5
                    || popup.top() >= crate::ui::popup::VIEWPORT_MARGIN - 1.0,
                "popup={popup:?} caret={clipped_caret:?}"
            );
        }
        other => panic!("unexpected pivot {other:?}"),
    }
}

#[test]
fn source_pin_picker_clears_active_text_line_across_latex_font_pt_and_dpi() {
    let min_pt = *crate::settings::LATEX_FONT_PT_RANGE.start();
    let max_pt = *crate::settings::LATEX_FONT_PT_RANGE.end();
    for scale in [1.0_f32, 1.5, 2.0] {
        for font_pt in [min_pt, crate::theme::UI_FONT_SIZE, max_pt] {
            let mut app = app();
            app.persisted.latex_font_pt = font_pt;
            app.pins.store.slots[0] = Some(formula("x+y"));
            let context = egui::Context::default();
            context.set_pixels_per_point(scale);
            crate::theme::ThemeTokens::apply_style(&context);

            let text = "g y p q α ∫ + ".to_string();
            let end = text.chars().count();
            prepare_source(&mut app, &context, &text, end, end);
            for _ in 0..3 {
                full_frame(&mut app, &context, vec![]);
            }
            let caret = app.pins.source_caret.expect("source_caret");
            full_frame(&mut app, &context, vec![pin_shortcut_event()]);
            full_frame(&mut app, &context, vec![]);

            assert!(app.pins.open);
            assert!(app.pins.placement == Placement::Source);
            let popup = app.pins.popup.expect("source pin popup rect");
            assert!(
                popup.bottom() <= caret.top() - crate::ui::popup::CARET_GAP + 1.0,
                "scale={scale} font_pt={font_pt}: popup {popup:?} overlapped source caret {caret:?}"
            );
        }
    }
}

#[test]
fn viewport_resize_reclamps_caret_picker_without_flipping_sides() {
    for (source, expect_below, position) in [
        (false, true, egui::pos2(920.0, 120.0)),
        (false, false, egui::pos2(920.0, 720.0)),
        (true, false, egui::pos2(920.0, 740.0)),
    ] {
        let mut app = app();
        app.pins.store.slots[0] = Some(formula("a+b+c+d+e+f+g+h+i+j"));
        let caret = egui::Rect::from_min_size(position, egui::vec2(2.0, 24.0));
        if source {
            app.pins.source_caret = Some(caret);
            app.pins.placement = Placement::Source;
        } else {
            app.pins.canvas_caret = Some(caret);
            app.pins.placement = Placement::Canvas;
        }
        app.open_pins();

        let context = egui::Context::default();
        let initial_size = egui::vec2(1100.0, 800.0);
        caret_popup_frame(&mut app, &context, initial_size, vec![], source);
        caret_popup_frame(&mut app, &context, initial_size, vec![], source);

        let initial_locked = app.pins.locked_placement.unwrap();
        let expected_pivot = if expect_below {
            egui::Align2::LEFT_TOP
        } else {
            egui::Align2::LEFT_BOTTOM
        };
        assert_eq!(initial_locked.1, expected_pivot);

        // Shrink viewport both horizontally and vertically.
        let resized = egui::vec2(620.0, 360.0);
        caret_popup_frame(&mut app, &context, resized, vec![], source);
        caret_popup_frame(&mut app, &context, resized, vec![], source);

        let popup = app.pins.popup.unwrap();
        assert_eq!(app.pins.locked_placement.unwrap().1, expected_pivot);
        assert!(popup.left() >= 0.0, "{popup:?}");
        assert!(popup.right() <= resized.x, "{popup:?}");
        assert!(popup.top() >= 0.0, "{popup:?}");
        assert!(popup.bottom() <= resized.y, "{popup:?}");
        assert!(
            popup.left() < initial_locked.0.x,
            "{popup:?} {initial_locked:?}"
        );
        if expect_below {
            assert!(
                popup.top() < initial_locked.0.y,
                "{popup:?} {initial_locked:?}"
            );
        } else {
            assert!(
                popup.bottom() < initial_locked.0.y,
                "{popup:?} {initial_locked:?}"
            );
        }
    }
}

fn placeholder_template() -> MathNode {
    normalize(
        MathNode::parse(
            "<math><msubsup><mo>∫</mo><mrow/><mrow/></msubsup><msqrt/><mi>d</mi><mi>x</mi></math>",
        )
        .unwrap(),
    )
}

#[test]
fn template_previews_preserve_slots_and_draw_dashed_boxes_in_list_and_drag() {
    use eframe::egui::emath::GuiRounding as _;
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for dark in [true, false] {
            let mut app = app();
            let template = placeholder_template();
            app.pins.store.slots[0] = Some(template.clone());
            app.open_pins();
            let context = egui::Context::default();
            context.set_pixels_per_point(scale);
            context.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            for _ in 0..20 {
                full_frame(&mut app, &context, vec![]);
            }
            let output = full_frame(&mut app, &context, vec![]);
            let preview = app.pins.previews.values().next().unwrap();
            assert_eq!(preview.placeholders.len(), 3);
            let slots = preview.placeholders.clone();
            let size = preview.texture.size_vec2() / scale;
            let image = app.pins.images[0].unwrap();
            let palette = app.active_canvas_palette(dark);
            for slot in &slots {
                assert!(slot.width() > 0.0 && slot.height() > 0.0);
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size)
                    .expand(0.1)
                    .contains_rect(*slot));
                let target = slot.translate(image.min.to_vec2());
                assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                    egui::Shape::LineSegment { points, stroke } if
                        stroke.color == palette.placeholder_stroke
                        && target.expand(1.0).contains(points[0])
                        && target.expand(1.0).contains(points[1]))));
            }
            let handle = app.pins.handles[0].unwrap().center();
            full_frame(
                &mut app,
                &context,
                vec![egui::Event::PointerMoved(handle), pointer(handle, true)],
            );
            let position = app.pins.rows[1].unwrap().center();
            let output = full_frame(
                &mut app,
                &context,
                vec![egui::Event::PointerMoved(position)],
            );
            assert_eq!(app.pins.dragging, Some(0));
            let origin = (position + egui::Vec2::splat(12.0)).round_to_pixels(scale);
            for slot in slots {
                let target = slot.translate(origin.to_vec2());
                assert!(output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                    egui::Shape::LineSegment { points, stroke } if
                        stroke.color == palette.placeholder_stroke.gamma_multiply(0.7)
                        && target.expand(1.0).contains(points[0])
                        && target.expand(1.0).contains(points[1]))));
            }
            assert_eq!(app.pins.store.slots[0], Some(template));
            assert!(!app.pins.store.slots[0]
                .as_ref()
                .unwrap()
                .to_xml()
                .contains(crate::app::PLACEHOLDER_ATTR));
        }
    }
}

#[test]
fn matrix_and_long_template_preview_bounds_include_empty_cells() {
    let context = egui::Context::default();
    context.set_pixels_per_point(2.0);
    let matrix = normalize(MathNode::parse(
        "<math><mtable><mtr><mtd/><mtd><mrow/></mtd></mtr><mtr><mtd/><mtd/></mtr></mtable></math>"
    ).unwrap());
    let mut long = placeholder_template();
    for _ in 0..60 {
        long.children.push(MathNode::leaf("mi", "x"));
    }
    for (math, count) in [(&matrix, 4), (&long, 3)] {
        let preview =
            previews::Preview::render(&context, math, 120.0, 2.0, eqntide::SymbolNotation::Ams)
                .unwrap();
        assert_eq!(preview.placeholders.len(), count);
        let size = preview.texture.size_vec2() / 2.0;
        assert!(size.x <= 120.5 && size.y <= 128.5, "{size:?}");
        let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, size).expand(0.1);
        assert!(preview
            .placeholders
            .iter()
            .all(|slot| bounds.contains_rect(*slot)));
    }
    let literal = normalize(MathNode::leaf("mi", "□"));
    let preview =
        previews::Preview::render(&context, &literal, 120.0, 2.0, eqntide::SymbolNotation::Ams)
            .unwrap();
    assert!(preview.placeholders.is_empty());
}

#[test]
fn template_pin_restart_and_insertion_keep_empty_slots_and_single_step_undo() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pins.json");
    let mut stored = Store::load(path.clone()).unwrap();
    let template = placeholder_template();
    let mut slots = stored.slots.clone();
    slots[0] = Some(template.clone());
    stored.commit(slots.clone()).unwrap();
    let mut app = app();
    app.pins.store = Store::load(path).unwrap();
    assert_eq!(app.pins.store.slots, slots);
    for replace in [false, true] {
        app.document.editor.replace(&normalize(
            MathNode::parse("<math><mfrac><mrow/><mrow/></mfrac><mi>z</mi></math>").unwrap(),
        ));
        app.document
            .editor
            .move_caret(eqntide_editor::Move::End, false);
        if replace {
            app.document.editor.select_all();
        }
        let before = app.document.editor.math();
        let selected = app.document.editor.selected_math();
        let previous_caret = app.document.editor.caret();
        app.activate_pin(0);
        let start = if replace { 0 } else { 2 };
        let lower = app.document.editor.id_at_path(&[start, 1]).unwrap();
        let upper = app.document.editor.id_at_path(&[start, 2]).unwrap();
        assert_eq!(app.document.editor.caret().node, lower);
        app.document
            .editor
            .move_caret(eqntide_editor::Move::NextPlaceholder, false);
        assert_eq!(app.document.editor.caret().node, upper);
        app.document
            .editor
            .move_caret(eqntide_editor::Move::NextPlaceholder, false);
        let radical = app
            .document
            .editor
            .node(app.document.editor.caret().node)
            .unwrap();
        assert!(
            radical.tag == "msqrt"
                || app
                    .document
                    .editor
                    .path(radical.id)
                    .unwrap()
                    .starts_with(&[start + 1])
        );
        app.document
            .editor
            .move_caret(eqntide_editor::Move::PreviousPlaceholder, false);
        assert_eq!(app.document.editor.caret().node, upper);
        assert_eq!(app.pins.store.slots[0], Some(template.clone()));
        app.document.editor.undo();
        assert_eq!(app.document.editor.math(), before);
        assert_eq!(app.document.editor.selected_math(), selected);
        assert_eq!(app.document.editor.caret(), previous_caret);
        app.document.editor.redo();
        assert_eq!(app.document.editor.caret().node, upper);
    }
}

fn replacement_app() -> App {
    let mut app = app();
    for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
        *slot = Some(formula(&format!("x_{{{index}}}")));
    }
    app.document.editor.replace(&formula("z"));
    app.mark_canvas_changed();
    app.document.editor.select_all();
    app.pin_selection();
    assert!(app.pins.pending.is_some() && app.pins.open);
    app
}

fn action_shapes(
    output: &egui::FullOutput,
    target: egui::Rect,
) -> Vec<(egui::Rect, egui::Color32, egui::Stroke)> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if target.expand(1.0).contains_rect(shape.rect) => {
                Some((shape.rect, shape.fill, shape.stroke))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn replacement_disables_management_and_has_only_replacement_hints() {
    let mut app = replacement_app();
    let before = app.pins.store.slots.clone();
    let pending = app.pins.pending.clone();
    let selected = app.document.editor.selected_math();
    let context = egui::Context::default();
    for _ in 0..20 {
        full_frame(&mut app, &context, vec![]);
    }
    let idle = full_frame(&mut app, &context, vec![]);
    let labels: Vec<_> = idle
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(labels
        .iter()
        .any(|text| text == "All 10 slots are full. Select a formula to replace."));
    assert!(labels
        .iter()
        .any(|text| text == "↑↓ select · Enter replace · Esc cancel"));
    assert!(!labels
        .iter()
        .any(|text| text.contains("Ctrl+M") || text.contains("Delete unpin")));
    assert!(app.handle_pin_key(egui::Key::M, egui::Modifiers::CTRL));
    assert!(app.handle_pin_key(egui::Key::Delete, egui::Modifiers::NONE));
    assert!(app.pins.moving.is_none() && app.pins.removal.is_none());
    for target in [app.pins.trash[0].unwrap(), app.pins.handles[0].unwrap()] {
        let hover = full_frame(
            &mut app,
            &context,
            vec![egui::Event::PointerMoved(target.center())],
        );
        let normal = action_shapes(&idle, target);
        assert!(!normal.is_empty());
        assert_eq!(action_shapes(&hover, target), normal);
        assert_ne!(hover.platform_output.cursor_icon, egui::CursorIcon::Grab);
        for pressed in [true, false] {
            full_frame(&mut app, &context, vec![pointer(target.center(), pressed)]);
        }
        assert!(app.pins.open);
        assert!(app.pins.removal.is_none() && app.pins.dragging.is_none());
    }
    let handle = app.pins.handles[0].unwrap().center();
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(handle), pointer(handle, true)],
    );
    let destination = app.pins.rows[1].unwrap().center();
    full_frame(
        &mut app,
        &context,
        vec![egui::Event::PointerMoved(destination)],
    );
    full_frame(&mut app, &context, vec![pointer(destination, false)]);
    assert!(app.pins.dragging.is_none());
    assert_eq!(app.pins.store.slots, before);
    assert_eq!(app.pins.pending, pending);
    assert_eq!(app.document.editor.selected_math(), selected);
}

#[test]
fn canvas_replacement_closes_on_enter_or_preview_click_without_editing_equation() {
    for keyboard in [true, false] {
        let mut app = replacement_app();
        let original = app.document.editor.math();
        let selected = app.document.editor.selected_math();
        let before = app.pins.store.slots.clone();
        let context = egui::Context::default();
        for _ in 0..3 {
            full_frame(&mut app, &context, vec![]);
        }
        if keyboard {
            full_frame(&mut app, &context, vec![key_event(egui::Key::Enter)]);
        } else {
            let target = app.pins.highlights[0].unwrap().center();
            full_frame(
                &mut app,
                &context,
                vec![egui::Event::PointerMoved(target), pointer(target, true)],
            );
            full_frame(&mut app, &context, vec![pointer(target, false)]);
        }
        assert!(!app.pins.open && app.pins.pending.is_none());
        assert_eq!(app.pins.store.slots[0], Some(formula("z")));
        assert_eq!(app.pins.store.slots[1..], before[1..]);
        assert_eq!(app.document.editor.math(), original);
        assert_eq!(app.document.editor.selected_math(), selected);
        let output = full_frame(&mut app, &context, vec![]);
        assert!(context
            .memory(|memory| memory
                .has_focus(App::editor_focus_id(crate::settings::StartupFocus::Canvas))));
        assert!(!output.shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Text(text) if text.galley.text().contains("Enter replace") || text.galley.text().contains("Select a formula to replace"))));
    }
}

#[test]
fn replacement_save_failure_keeps_pending_formula_and_picker_for_retry() {
    let mut app = replacement_app();
    let before = app.pins.store.slots.clone();
    let pending = app.pins.pending.clone();
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("file");
    std::fs::write(&parent, "file").unwrap();
    app.pins.store.path = Some(parent.join("pins.json"));
    app.activate_pin(0);
    assert!(app.pins.open);
    assert_eq!(app.pins.pending, pending);
    assert_eq!(app.pins.store.slots, before);
    app.pins.store.path = None;
    app.activate_pin(0);
    assert!(!app.pins.open && app.pins.pending.is_none());
}

#[test]
fn canvas_context_pin_uses_canvas_selection_after_source_focus_even_when_full() {
    for full in [false, true] {
        let mut app = app();
        let context = egui::Context::default();
        app.document.editor.replace(&formula("x"));
        app.document.editor.select_all();
        let selected = normalize(app.document.editor.selected_math().unwrap());
        if full {
            for (index, slot) in app.pins.store.slots.iter_mut().enumerate() {
                *slot = Some(formula(&format!("a_{{{index}}}")));
            }
        }
        prepare_source(&mut app, &context, "y", 0, 1);
        assert!(app.navigation.active_editor_focus == crate::settings::StartupFocus::Latex);
        let canvas = context
            .read_response(App::editor_focus_id(crate::settings::StartupFocus::Canvas))
            .unwrap()
            .rect
            .center();
        for pressed in [true, false] {
            full_frame(
                &mut app,
                &context,
                vec![
                    egui::Event::PointerMoved(canvas),
                    egui::Event::PointerButton {
                        pos: canvas,
                        button: egui::PointerButton::Secondary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        let output = full_frame(&mut app, &context, vec![]);
        let pin = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "Pin selection" => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("canvas context action");
        for pressed in [true, false] {
            full_frame(
                &mut app,
                &context,
                vec![egui::Event::PointerMoved(pin), pointer(pin, pressed)],
            );
        }
        assert_eq!(app.source.latex, "y");
        assert!(app.navigation.active_editor_focus == crate::settings::StartupFocus::Canvas);
        if full {
            assert!(app.pins.open);
            assert_eq!(app.pins.pending, Some(selected));
            assert!(app.pins.source.is_none());
        } else {
            assert_eq!(app.pins.store.slots[0], Some(selected));
        }
    }
}

#[test]
fn packed_digit_input_performs_only_one_picker_action() {
    for mode in 0..3 {
        let mut app = app();
        app.pins.store.slots[0] = Some(formula("a"));
        app.pins.store.slots[1] = Some(formula("b"));
        app.document.editor.replace(&formula("z"));
        app.document.editor.select_all();
        let original = app.document.editor.math();
        app.open_pins();
        if mode == 1 {
            app.pins.pending = Some(formula("c"));
        } else if mode == 2 {
            app.pins.moving = Some(1);
        }
        assert!(app.handle_pin_text("12"));
        match mode {
            0 => assert_eq!(app.document.editor.math().to_latex(), "a"),
            1 => {
                assert_eq!(app.document.editor.math(), original);
                assert_eq!(app.pins.store.slots[0], Some(formula("c")));
                assert_eq!(app.pins.store.slots[1], Some(formula("b")));
                assert!(!app.pins.open && app.pins.pending.is_none());
            }
            _ => {
                assert_eq!(app.document.editor.math(), original);
                assert_eq!(app.pins.store.slots[0], Some(formula("b")));
                assert_eq!(app.pins.store.slots[1], Some(formula("a")));
                assert!(app.pins.open && app.pins.moving.is_none());
            }
        }
    }
}

#[test]
fn clear_previews_and_notation_render_differ_for_textbook_geometry() {
    let ctx = egui::Context::default();
    let math = formula(r"A \backsim B \parallel C");
    let ams = previews::Preview::render(&ctx, &math, 240.0, 1.0, eqntide::SymbolNotation::Ams)
        .expect("ams pin preview");
    let textbook =
        previews::Preview::render(&ctx, &math, 240.0, 1.0, eqntide::SymbolNotation::Textbook)
            .expect("textbook pin preview");
    assert_ne!(ams.texture.id(), textbook.texture.id());
    assert_ne!(
        ams.texture.size_vec2(),
        egui::Vec2::ZERO,
        "non-empty ams preview"
    );
    assert_ne!(
        textbook.texture.size_vec2(),
        egui::Vec2::ZERO,
        "non-empty textbook preview"
    );

    let mut textures = ctx.tex_manager().write().take_delta();
    let image_for = |texture_id| &textures.set.get(&texture_id).unwrap()[0].image;
    let geometry_differs = image_for(ams.texture.id()) != image_for(textbook.texture.id());
    textures.clear();
    assert!(geometry_differs, "geometry preview pixels should switch");

    let sim = formula(r"A \sim B");
    let sim_previews: Vec<_> = [
        eqntide::SymbolNotation::Ams,
        eqntide::SymbolNotation::Textbook,
    ]
    .into_iter()
    .map(|notation| previews::Preview::render(&ctx, &sim, 240.0, 1.0, notation).unwrap())
    .collect();
    let mut sim_textures = ctx.tex_manager().write().take_delta();
    let sim_image_for = |texture_id| &sim_textures.set.get(&texture_id).unwrap()[0].image;
    let sim_is_invariant =
        sim_image_for(sim_previews[0].texture.id()) == sim_image_for(sim_previews[1].texture.id());
    sim_textures.clear();
    assert!(sim_is_invariant, "sim preview pixels should stay identical");

    let mut app = app();
    let mut store = Store::default();
    store.slots[0] = Some(math.clone());
    app.pins.store = store;
    app.pins.previews.insert(
        format!("{}@1@{:?}", math.to_xml(), eqntide::SymbolNotation::Ams),
        ams,
    );
    app.pins.clear_previews();
    assert!(app.pins.previews.is_empty());
}

#[test]
fn reopening_and_mode_switching_pins_render_exact_frame_one_without_snap_or_idle_repaints() {
    fn visit_text(shape: &egui::Shape, needle: &str) -> bool {
        match shape {
            egui::Shape::Text(text_shape) => text_shape.galley.text().contains(needle),
            egui::Shape::Vec(children) => children.iter().any(|child| visit_text(child, needle)),
            _ => false,
        }
    }
    let has_text = |output: &egui::FullOutput, needle: &str| {
        output
            .shapes
            .iter()
            .any(|clipped| visit_text(&clipped.shape, needle))
    };

    for scale in [1.0_f32, 1.5, 2.0] {
        for placement in [Placement::Footer, Placement::Canvas, Placement::Source] {
            let mut app = app();
            let empty_label = app.tr(TextKey::PinsEmpty).to_owned();
            let full_label = app.tr(TextKey::PinsSlotsFull).to_owned();
            app.pins.store.slots[0] = Some(formula("x"));
            let context = egui::Context::default();
            context.set_pixels_per_point(scale);
            crate::theme::ThemeTokens::apply_style(&context);
            let mut time = 1.0_f64;

            let timed_full_frame = |app: &mut App, current_time: f64| -> egui::FullOutput {
                let mut output = context.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1100.0, 800.0),
                        )),
                        time: Some(current_time),
                        ..Default::default()
                    },
                    |ui| app.draw_ui(ui),
                );
                output.textures_delta.clear();
                output
            };

            let prepare_open = |app: &mut App| {
                app.pins.placement = placement;
                match placement {
                    Placement::Footer => {}
                    Placement::Canvas => {
                        app.pins.canvas_caret = Some(egui::Rect::from_min_size(
                            egui::pos2(900.0, 620.0),
                            egui::vec2(2.0, 24.0),
                        ));
                    }
                    Placement::Source => {
                        app.pins.source_caret = Some(egui::Rect::from_min_size(
                            egui::pos2(200.0, 720.0),
                            egui::vec2(2.0, 24.0),
                        ));
                    }
                }
                app.open_pins();
            };

            // Warm up toolbar anchor in Footer mode.
            timed_full_frame(&mut app, time);

            // 1. Open short picker: Frame 0 paints immediately and matches Frame 1.
            prepare_open(&mut app);
            time += 0.02;
            let short_f0 = timed_full_frame(&mut app, time);
            assert!(
                has_text(&short_f0, &empty_label),
                "scale={scale}: pin rows must render on Frame 0 without sizing pass"
            );
            let short_rect0 = app.pins.popup.expect("short Frame 0 rect");
            time += 0.02;
            let _ = timed_full_frame(&mut app, time);
            let short_rect1 = app.pins.popup.expect("short Frame 1 rect");
            assert!(
                (short_rect0.min - short_rect1.min).length() <= 0.5
                    && (short_rect0.max - short_rect1.max).length() <= 0.5,
                "scale={scale}: short Frame 0 {short_rect0:?} != Frame 1 {short_rect1:?}"
            );

            // 2. Dismiss, replace slot 0 with wide formula, reopen: Frame 0 matches Frame 1 with zero snap.
            app.dismiss_pin_navigation();
            app.pins.store.slots[0] = Some(formula("a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r+s+t+u+v"));
            app.pins.previews.clear();
            prepare_open(&mut app);
            time += 0.02;
            let wide_f0 = timed_full_frame(&mut app, time);
            assert!(has_text(&wide_f0, &empty_label));
            let wide_rect0 = app.pins.popup.expect("wide Frame 0 rect");
            assert!(wide_rect0.width() > short_rect0.width() + 100.0);
            time += 0.02;
            let _ = timed_full_frame(&mut app, time);
            let wide_rect1 = app.pins.popup.expect("wide Frame 1 rect");
            assert!(
                (wide_rect0.min - wide_rect1.min).length() <= 0.5
                    && (wide_rect0.max - wide_rect1.max).length() <= 0.5,
                "scale={scale}: wide reopen snapped Frame 0 {wide_rect0:?} -> Frame 1 {wide_rect1:?}"
            );

            // 3. Reopen in replacement mode (taller due to PinsSlotsFull header): Frame 0 matches Frame 1.
            app.dismiss_pin_navigation();
            app.pins.pending = Some(formula("z"));
            prepare_open(&mut app);
            time += 0.02;
            let rep_f0 = timed_full_frame(&mut app, time);
            assert!(has_text(&rep_f0, &full_label));
            let rep_rect0 = app.pins.popup.expect("replacement Frame 0 rect");
            assert!(rep_rect0.height() > wide_rect0.height() + 4.0);
            time += 0.02;
            let _ = timed_full_frame(&mut app, time);
            let rep_rect1 = app.pins.popup.expect("replacement Frame 1 rect");
            assert!(
                (rep_rect0.min - rep_rect1.min).length() <= 0.5
                    && (rep_rect0.max - rep_rect1.max).length() <= 0.5,
                "scale={scale}: replacement snapped Frame 0 {rep_rect0:?} -> Frame 1 {rep_rect1:?}"
            );

            // 4. Settled pins picker produces zero immediate idle repaints.
            for _ in 0..12 {
                time += 0.02;
                let _ = timed_full_frame(&mut app, time);
            }
            let idle = timed_full_frame(&mut app, time + 0.2);
            assert!(
                idle.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                    >= std::time::Duration::from_secs(1),
                "scale={scale}: unexpected idle repaint while pins open: {:?}",
                idle.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            );
        }
    }
}

mod drag_capture_tests;
mod interaction_tests;
mod selection_drag_tests;

#[test]
fn blocked_pin_picker_stops_before_keyboard_reveal() {
    let mut app = app();
    app.pins.store.slots.fill(Some(formula(r"\frac{1}{2}")));
    app.open_pins();
    let ctx = egui::Context::default();
    for _ in 0..4 {
        frame(&mut app, &ctx, vec![]);
    }
    let first = app.pins.rows[0].unwrap();
    let pointer = first.center();
    assert!(app.pins.popup.unwrap().contains(pointer));
    for _ in 0..3 {
        frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(pointer),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0., 1.),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let mut raw = egui::RawInput::default();
        app.prepare_wheel_input(&ctx, &mut raw);
        frame(&mut app, &ctx, raw.events);
        assert!(!ctx.input(|input| input.is_scrolling()));
        assert_eq!(app.pins.rows[0].unwrap(), first);
    }
    assert!(app.handle_pin_key(egui::Key::ArrowUp, egui::Modifiers::NONE));
    assert_eq!(app.pins.selected, 9);
    for _ in 0..30 {
        frame(&mut app, &ctx, vec![]);
    }
    assert!(app
        .pins
        .scroll_viewport
        .unwrap()
        .contains(app.pins.rows[9].unwrap().center()));
}
