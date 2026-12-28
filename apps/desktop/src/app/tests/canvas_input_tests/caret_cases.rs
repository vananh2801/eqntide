use super::*;

#[test]
fn canvas_caret_switches_to_the_active_text_color_without_moving() {
    let mut app = crate::app::tests::helpers::app();
    type_canvas(&mut app, r"\text{ngày đến}");
    canvas_key(&mut app, egui::Key::Enter);
    type_canvas(&mut app, "=x");
    let text = app.document.editor.root().children[0].id;
    let math_caret = Caret {
        node: app.document.editor.root().id,
        offset: 1,
    };
    for (theme, dark) in [(egui::Theme::Light, false), (egui::Theme::Dark, true)] {
        let ctx = egui::Context::default();
        ctx.set_theme(theme);
        let pal = app.active_canvas_palette(dark);
        let mut ends = Vec::new();
        for (caret, ink) in [
            (math_caret, pal.caret),
            (
                Caret {
                    node: text,
                    offset: 8,
                },
                pal.text_caret,
            ),
        ] {
            app.document.editor.set_caret(caret, false);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.memory_mut(|mem| mem.request_focus(App::editor_focus_id(StartupFocus::Canvas)));
                app.draw_canvas(ui);
            });
            output.textures_delta.clear();
            let caret_x = output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if stroke.color == ink && points[0].x == points[1].x =>
                {
                    Some(points[0].x)
                }
                _ => None,
            });
            ends.push(caret_x.expect("a visible caret with the active palette color"));
        }
        assert_eq!(ends[0], ends[1]);
    }
}

#[test]
fn canvas_arrow_navigation_a2_fraction_deletion_and_table_row_selection() {
    let ctx = egui::Context::default();
    let key_input = |key: egui::Key| egui::RawInput {
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };

    // 1) \frac{1}{} with caret in empty denominator: Backspace selects fraction, 2nd deletes it.
    let mut app = crate::app::tests::helpers::app();
    app.insert_template(r"\frac{#?}{#?}");
    app.handle_canvas_text("1");
    app.document
        .editor
        .move_caret(eqntide_editor::Move::NextPlaceholder, false);
    app.mark_canvas_changed();
    let frac_id = app.document.editor.root().children[0].id;
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.document.editor.selected_ids(), vec![frac_id]);
    assert_eq!(app.document.editor.math().children.len(), 1);
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert!(app.document.editor.math().children.is_empty());
    assert_eq!(app.source.latex, "");

    // 2) Single-press ArrowRight traverses `\frac{1}{2}` and `(x)` without duplicate stalls.
    app.load_math(
        "<math><mfrac><mrow><mn>1</mn></mrow><mrow><mn>2</mn></mrow></mfrac><mrow><mo stretchy=\"true\" form=\"prefix\">(</mo><mrow><mi>x</mi></mrow><mo stretchy=\"true\" form=\"postfix\">)</mo></mrow></math>",
        None,
        None,
    );
    app.document
        .editor
        .move_caret(eqntide_editor::Move::Home, false);
    let num_mn = app.document.editor.root().children[0].children[0].children[0].id;
    let den_mn = app.document.editor.root().children[0].children[1].children[0].id;
    let fence_x = app.document.editor.root().children[1].children[1].children[0].id;
    let expected = [
        Caret {
            node: num_mn,
            offset: 0,
        },
        Caret {
            node: num_mn,
            offset: 1,
        },
        Caret {
            node: den_mn,
            offset: 0,
        },
        Caret {
            node: den_mn,
            offset: 1,
        },
        Caret {
            node: app.document.editor.root().id,
            offset: 1,
        },
        Caret {
            node: fence_x,
            offset: 0,
        },
        Caret {
            node: fence_x,
            offset: 1,
        },
        Caret {
            node: app.document.editor.root().id,
            offset: 2,
        },
    ];
    for caret in expected {
        ctx.run_ui(key_input(egui::Key::ArrowRight), |ui| {
            app.handle_canvas_keyboard(ui)
        })
        .textures_delta
        .clear();
        assert_eq!(app.document.editor.caret(), caret);
    }

    // 3) Partially filled 2x2 matrix row selects row first, then deletes; drag-selecting an
    // empty 2x2 row removes the <mtr> cleanly and updates LaTeX.
    app.load_math(
        "<math><mtable><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr><mtr><mtd/><mtd><mi>z</mi></mtd></mtr></mtable></math>",
        None,
        None,
    );
    let r1_c0 = app.document.editor.root().children[0].children[1].children[0].id;
    let r1_c1 = app.document.editor.root().children[0].children[1].children[1].id;
    app.document.editor.set_caret(
        Caret {
            node: r1_c0,
            offset: 0,
        },
        false,
    );
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.document.editor.selected_ids(), vec![r1_c0, r1_c1]);
    ctx.run_ui(key_input(egui::Key::Backspace), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.document.editor.math().children[0].children.len(), 1);
    assert_eq!(app.source.latex, r"\begin{matrix} x & y \end{matrix}");

    app.load_math(
        "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd/><mtd/></mtr></mtable></math>",
        None,
        None,
    );
    let empty_c0 = app.document.editor.root().children[0].children[1].children[0].id;
    let empty_c1 = app.document.editor.root().children[0].children[1].children[1].id;
    app.document.editor.set_caret(
        Caret {
            node: empty_c0,
            offset: 0,
        },
        false,
    );
    app.document.editor.set_caret(
        Caret {
            node: empty_c1,
            offset: 0,
        },
        true,
    );
    ctx.run_ui(key_input(egui::Key::Delete), |ui| {
        app.handle_canvas_keyboard(ui)
    })
    .textures_delta
    .clear();
    assert_eq!(app.document.editor.math().children[0].children.len(), 1);
    assert_eq!(app.source.latex, r"\begin{matrix} a & b \end{matrix}");
}

#[test]
fn vertical_navigation_moves_between_fraction_slots_instead_of_the_root() {
    let mut app = crate::app::tests::helpers::app();
    app.load_math(
        "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>",
        None,
        None,
    );
    let preview = eqntide::render::render_interactive(&app.document.editor.math(), 12.0).unwrap();
    app.canvas_render.rendered = Some(Rendered {
        placeholders: vec![],
        preview,
        image: egui::ColorImage::filled([1, 1], Color32::WHITE),
    });
    let numerator = app.document.editor.root().children[0].children[0].id;
    let denominator = app.document.editor.root().children[0].children[1].id;
    app.document.editor.set_caret(
        Caret {
            node: numerator,
            offset: 0,
        },
        false,
    );
    app.move_caret_vertically(true, false);
    assert_eq!(app.document.editor.caret().node, denominator);
    app.move_caret_vertically(false, false);
    assert_eq!(app.document.editor.caret().node, numerator);
}

#[test]
fn canvas_caret_blinks_when_idle_and_resets_on_activity() {
    let ctx = egui::Context::default();
    ThemeTokens::apply_style(&ctx);
    let mut app = crate::app::tests::helpers::app();
    let caret_stroke = theme::CanvasPalette::for_mode(ctx.theme() == egui::Theme::Dark).caret;
    let run_at = |app: &mut App, time: f64, events: Vec<egui::Event>| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 650.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| app.draw_ui(ui),
        );
        out.textures_delta.clear();
        out.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::LineSegment { stroke, .. }
                if stroke.color == caret_stroke && (stroke.width - 1.5).abs() <= 0.1)
        })
    };

    // Initial frame focuses canvas and shows caret ON.
    assert!(run_at(&mut app, 0.0, vec![]));
    let cursor_style = ctx.style_of(ctx.theme()).visuals.text_cursor.clone();
    let (on_dur, off_dur) = (
        f64::from(cursor_style.on_duration),
        f64::from(cursor_style.off_duration),
    );
    // Midway through OFF phase -> caret hidden.
    assert!(!run_at(&mut app, on_dur + off_dur * 0.5, vec![]));
    // Typing resets blink phase immediately to ON even inside what was OFF window.
    assert!(run_at(
        &mut app,
        on_dur + off_dur * 0.6,
        vec![egui::Event::Text("x".into())]
    ));
    // After full on + off period from the activity timestamp -> ON again.
    assert!(run_at(
        &mut app,
        on_dur + off_dur * 0.6 + on_dur + off_dur + 0.05,
        vec![]
    ));
}

#[test]
fn caret_rect_aligns_consistently_across_tokens_and_row_stops() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    let math = MathNode::with_children(
        "math",
        vec![
            MathNode::leaf("mi", "x"),
            MathNode::leaf("mo", "+"),
            MathNode::leaf("mn", "1"),
        ],
    );
    app.document.editor.replace(&math);
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let origin = Pos2::new(20.0, 40.0);
    let scale = 2.0 * 96.0 / 72.0;

    let root_id = app.document.editor.root().id;
    let x_id = app.document.editor.root().children[0].id;
    let plus_id = app.document.editor.root().children[1].id;
    let one_id = app.document.editor.root().children[2].id;

    let mut rects = Vec::new();
    for caret in [
        Caret {
            node: root_id,
            offset: 0,
        },
        Caret {
            node: x_id,
            offset: 0,
        },
        Caret {
            node: x_id,
            offset: 1,
        },
        Caret {
            node: plus_id,
            offset: 0,
        },
        Caret {
            node: plus_id,
            offset: 1,
        },
        Caret {
            node: one_id,
            offset: 0,
        },
        Caret {
            node: one_id,
            offset: 1,
        },
        Caret {
            node: root_id,
            offset: 3,
        },
    ] {
        app.document.editor.set_caret(caret, false);
        rects.push(app.caret_rect(origin, scale).expect("caret rect"));
    }

    let first = rects[0];
    for rect in &rects[1..] {
        assert!((rect.top() - first.top()).abs() < 0.01);
        assert!((rect.bottom() - first.bottom()).abs() < 0.01);
    }
    // End of <mn>1</mn> and end of <math> share the exact same X and Y coordinates.
    let end_of_one = rects[6];
    let end_of_root = rects[7];
    assert!((end_of_one.left() - end_of_root.left()).abs() < 0.01);
    assert!((end_of_one.top() - end_of_root.top()).abs() < 0.01);
    assert!((end_of_one.bottom() - end_of_root.bottom()).abs() < 0.01);

    // Subscript caret scales down proportionally to script size.
    let sub_math = eqntide::latex::parse_latex_to_mathml("x_2").unwrap();
    app.document.editor.replace(&sub_math);
    app.mark_canvas_changed();
    app.sync_render(&ctx);
    app.document.editor.move_caret(Move::Left, false);
    let sub_rect = app.caret_rect(origin, scale).expect("subscript caret rect");
    assert!(sub_rect.height() < first.height() * 0.8);
}

#[test]
fn canvas_drag_selection_caret_stays_locked_to_selection_edge_across_operator_gap() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.load_math(
        "<math><mfrac><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mn>2</mn></msup><mo>-</mo><mn>2</mn><mi>x</mi><mo>+</mo><mn>1</mn><mo>=</mo><mn>0</mn></math>",
        None,
        None,
    );
    app.sync_render(&ctx);

    let msup_id = app.document.editor.root().children[1].id;
    let base_x_id = app.document.editor.root().children[1].children[0].id;
    let minus_id = app.document.editor.root().children[2].id;
    let two_id = app.document.editor.root().children[3].id;
    let var_x_id = app.document.editor.root().children[4].id;
    let plus_id = app.document.editor.root().children[5].id;
    let one_id = app.document.editor.root().children[6].id;

    let base_x_region = app.hit_region(base_x_id).unwrap();
    let var_x_region = app.hit_region(var_x_id).unwrap();
    let plus_region = app.hit_region(plus_id).unwrap();
    let one_region = app.hit_region(one_id).unwrap();
    let scale = app.persisted.zoom * 96.0 / 72.0;

    let run_pointer = |app: &mut App, events: Vec<egui::Event>| {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
                events,
                ..Default::default()
            },
            |ui| {
                app.draw_canvas(ui);
            },
        )
        .textures_delta
        .clear();
    };
    run_pointer(&mut app, vec![]);

    let canvas_rect = ctx
        .read_response(egui::Id::unique("equation-canvas"))
        .unwrap()
        .rect;
    let origin = canvas_rect.min + Vec2::new(4.0, 8.0);
    let midpoint_y = (var_x_region.y + var_x_region.height * 0.5) * scale;
    let var_x_right_pt = var_x_region.x + var_x_region.width;
    assert!(plus_region.x - var_x_right_pt > 2.5);

    // Clicking inside the left half of the inter-token gap keeps the caret on `x` instead of jumping to `+`.
    let gap_left_pos = origin + Vec2::new((var_x_right_pt + 1.2) * scale, midpoint_y);
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(gap_left_pos),
            egui::Event::PointerButton {
                pos: gap_left_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: gap_left_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    assert_eq!(
        app.document.editor.caret(),
        Caret {
            node: var_x_id,
            offset: 1,
        }
    );

    // Dragging across `x^2 - 2x` into the gap and left quarter of `+` keeps both the selection
    // and the caret bar locked to the right edge of `x`.
    let press_pos = origin
        + Vec2::new(
            (base_x_region.x + base_x_region.width * 0.2) * scale,
            (base_x_region.y + base_x_region.height * 0.5) * scale,
        );
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(press_pos),
            egui::Event::PointerButton {
                pos: press_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let mut locked_right: Option<f32> = None;
    for point_x in [
        var_x_region.x + var_x_region.width * 0.85,
        var_x_right_pt + 1.2,
        (var_x_right_pt + plus_region.x) * 0.5 + 0.3,
        plus_region.x + plus_region.width * 0.25,
    ] {
        let drag_pos = origin + Vec2::new(point_x * scale, midpoint_y);
        run_pointer(&mut app, vec![egui::Event::PointerMoved(drag_pos)]);
        assert_eq!(
            app.document.editor.selected_ids(),
            vec![msup_id, minus_id, two_id, var_x_id]
        );
        let selection_rect = app.selection_rect(origin, scale).unwrap();
        let caret_rect = app.caret_rect(origin, scale).unwrap();
        assert!((caret_rect.left() - selection_rect.right()).abs() < 0.01);
        if let Some(expected) = locked_right {
            assert!((caret_rect.left() - expected).abs() < 0.01);
        } else {
            locked_right = Some(caret_rect.left());
        }
    }
    run_pointer(
        &mut app,
        vec![egui::Event::PointerButton {
            pos: origin
                + Vec2::new(
                    (plus_region.x + plus_region.width * 0.25) * scale,
                    midpoint_y,
                ),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );

    // Dragging backward from `1` across `+` locks the caret bar to the left edge of `+`.
    let back_press =
        origin + Vec2::new((one_region.x + one_region.width * 0.8) * scale, midpoint_y);
    run_pointer(
        &mut app,
        vec![
            egui::Event::PointerMoved(back_press),
            egui::Event::PointerButton {
                pos: back_press,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let mut locked_left: Option<f32> = None;
    for point_x in [
        plus_region.x + plus_region.width * 0.2,
        var_x_right_pt + 1.2,
        var_x_region.x + var_x_region.width * 0.85,
    ] {
        let drag_pos = origin + Vec2::new(point_x * scale, midpoint_y);
        run_pointer(&mut app, vec![egui::Event::PointerMoved(drag_pos)]);
        assert_eq!(app.document.editor.selected_ids(), vec![plus_id, one_id]);
        let selection_rect = app.selection_rect(origin, scale).unwrap();
        let caret_rect = app.caret_rect(origin, scale).unwrap();
        assert!((caret_rect.left() - selection_rect.left()).abs() < 0.01);
        if let Some(expected) = locked_left {
            assert!((caret_rect.left() - expected).abs() < 0.01);
        } else {
            locked_left = Some(caret_rect.left());
        }
    }
}

#[test]
fn trailing_empty_canvas_click_stays_in_active_non_fence_row_and_exits_closed_fence() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.insert_template(r"\sum\limits_{#?}^{#?} #?");
    app.handle_canvas_text("i=1");
    app.document.editor.move_caret(Move::NextPlaceholder, false);
    app.handle_canvas_text("n");
    app.document.editor.move_caret(Move::NextPlaceholder, false);
    app.handle_canvas_text("f(x_n");
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let rendered = app
        .canvas_render
        .rendered
        .as_ref()
        .expect("rendered sum equation");
    let scale = app.persisted.zoom * 96.0 / 72.0;
    let origin = Pos2::new(40.0, 40.0);
    let empty_right_pos = origin
        + Vec2::new(
            (rendered.preview.preview.width_pt + 24.0) * scale,
            rendered.preview.preview.height_pt * 0.5 * scale,
        );
    let caret = app
        .hit_test_caret(empty_right_pos, origin, scale)
        .expect("trailing caret");
    let body_id = app.document.editor.root().children[0].children[1].id;
    assert_eq!(caret.node, body_id);
    app.document.editor.set_caret(caret, false);
    app.handle_canvas_text(")");
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let body = &app.document.editor.math().children[0].children[1];
    assert_eq!(
        body.children
            .iter()
            .map(|child| child.tag.as_str())
            .collect::<Vec<_>>(),
        vec!["mi", "mo", "msub", "mo"]
    );
    assert_eq!(body.children[1].text, "(");
    assert_eq!(body.children[3].text, ")");

    let open_id = app.document.editor.root().children[0].children[1].children[1].id;
    let close_id = app.document.editor.root().children[0].children[1].children[3].id;
    let open_region = app.hit_region(open_id).expect("open paren hit");
    let close_region = app.hit_region(close_id).expect("close paren hit");
    assert!(
        (open_region.height - close_region.height).abs() < 0.05,
        "expected matching '(' and ')' heights, got open={}, close={}",
        open_region.height,
        close_region.height
    );

    // Clicking empty space to the right of a closed `\left(...\right)` places caret outside the fence.
    app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">(</mo><mrow><mi>x</mi></mrow><mo stretchy="true" form="postfix">)</mo></mrow></math>"#,
        None,
        None,
    );
    app.sync_render(&ctx);
    let fence_rendered = app.canvas_render.rendered.as_ref().expect("rendered fence");
    let after_fence_pos = origin
        + Vec2::new(
            (fence_rendered.preview.preview.width_pt + 24.0) * scale,
            fence_rendered.preview.preview.height_pt * 0.5 * scale,
        );
    let outside_caret = app
        .hit_test_caret(after_fence_pos, origin, scale)
        .expect("caret after closed fence");
    assert_eq!(
        outside_caret,
        Caret {
            node: app.document.editor.root().id,
            offset: 1,
        }
    );
}

#[test]
fn caret_after_wrapped_dfrac_stays_on_main_baseline_across_omml_and_mtef_roundtrips() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);
    let parsed = eqntide::latex::parse_latex_to_mathml(r"\dfrac{1}{2}").unwrap();
    let direct_wrapped = MathNode::parse(
        r#"<math><mrow><mfrac displaystyle="true"><mn>1</mn><mn>2</mn></mfrac></mrow></math>"#,
    )
    .unwrap();
    let omml_roundtrip =
        eqntide::omml::omml_to_mathml(&eqntide::omml::mathml_to_omml(&parsed).unwrap()).unwrap();
    let mtef_bytes = eqntide::mathml_to_mtef_bytes(&parsed).unwrap();
    let mtef_roundtrip = eqntide::mtef_to_mathml(&eqntide::mtef::build_mtef(&mtef_bytes))
        .expect("decode MTEF dfrac");

    for (label, math) in [
        ("direct wrapped <math><mrow><mfrac>", direct_wrapped),
        ("OMML round-trip", omml_roundtrip),
        ("MTEF round-trip", mtef_roundtrip),
    ] {
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math(&math.to_xml(), None, None), "{label}");
        app.sync_render(&ctx);
        let scale = app.persisted.zoom * 96.0 / 72.0;

        // Navigate right past the fraction to the trailing stop.
        app.document.editor.move_caret(Move::End, false);
        let caret_rect = app
            .caret_rect(origin, scale)
            .unwrap_or_else(|| panic!("{label}: missing trailing caret_rect"));

        let root_region = app
            .hit_region(app.document.editor.root().id)
            .expect("root HitRegion");
        fn find_tag<'a>(
            node: &'a eqntide_editor::Node,
            tag: &str,
        ) -> Option<&'a eqntide_editor::Node> {
            if node.tag == tag {
                return Some(node);
            }
            node.children.iter().find_map(|child| find_tag(child, tag))
        }
        let frac_node = find_tag(app.document.editor.root(), "mfrac").unwrap_or_else(|| {
            panic!(
                "{label}: missing <mfrac> node in {}",
                app.document.editor.math().to_xml()
            )
        });
        let num_region = app
            .hit_region(frac_node.children[0].id)
            .expect("numerator HitRegion");
        let den_region = app
            .hit_region(frac_node.children[1].id)
            .expect("denominator HitRegion");

        let frac_region = app.hit_region(frac_node.id).expect("fraction HitRegion");
        let main_baseline_screen = origin.y + root_region.baseline * scale;
        let num_baseline_screen = origin.y + num_region.baseline * scale;
        let den_baseline_screen = origin.y + den_region.baseline * scale;
        let caret_mid_y = caret_rect.center().y;
        let (frac_top, frac_bottom) = app.region_vertical_band(frac_node.id, &frac_region);
        let expected_top = origin.y + frac_top * scale;
        let expected_bottom = origin.y + frac_bottom * scale;

        assert!(
            (caret_rect.top() - expected_top).abs() < 1.5
                && (caret_rect.bottom() - expected_bottom).abs() < 1.5,
            "{label}: trailing caret [{}, {}] must match fraction band [{expected_top}, {expected_bottom}] (main={main_baseline_screen}, num={num_baseline_screen}, den={den_baseline_screen})",
            caret_rect.top(),
            caret_rect.bottom()
        );
        assert!(
            caret_mid_y > num_baseline_screen && caret_mid_y < den_baseline_screen,
            "{label}: caret center y ({caret_mid_y}) must lie between numerator ({num_baseline_screen}) and denominator ({den_baseline_screen})"
        );
        assert!(
            caret_rect.left() >= origin.x + (frac_region.x + frac_region.width - 1.0) * scale,
            "{label}: trailing caret x ({}) must sit to the right of fraction bar ({})",
            caret_rect.left(),
            origin.x + (frac_region.x + frac_region.width) * scale
        );
    }

    // Verify `hit_region` fallback baseline merging prefers the shallowest matching descendant.
    let mut fallback_app = crate::app::tests::helpers::app();
    assert!(fallback_app.load_math(
        "<math><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>x</mi></mrow></math>",
        None,
        None,
    ));
    fallback_app.sync_render(&ctx);
    let mrow_id = fallback_app.document.editor.root().children[0].id;
    let x_id = fallback_app.document.editor.root().children[0].children[1].id;
    let num_id = fallback_app.document.editor.root().children[0].children[0].children[0].id;
    let x_baseline = fallback_app.hit_region(x_id).unwrap().baseline;
    let num_baseline = fallback_app.hit_region(num_id).unwrap().baseline;
    // Remove the exact `[0]` hit region to exercise fallback merging directly.
    fallback_app
        .canvas_render
        .rendered
        .as_mut()
        .unwrap()
        .preview
        .regions
        .retain(|region| region.path != [0]);
    let merged_mrow = fallback_app
        .hit_region(mrow_id)
        .expect("merged fallback HitRegion");
    assert!(
        (merged_mrow.baseline - x_baseline).abs() < 0.05
            && (merged_mrow.baseline - num_baseline).abs() > 2.0,
        "fallback merged baseline ({}) must pick shallowest descendant ({x_baseline}) instead of deep numerator ({num_baseline})",
        merged_mrow.baseline
    );
}

#[test]
fn caret_before_zero_hit_sibling_resolves_from_adjacent_visible_sibling() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);

    // 1. Single-sided fence `\left\{ x \right.` with empty postfix `<mo>`
    let mut fence_app = crate::app::tests::helpers::app();
    assert!(fence_app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">{</mo><mi>x</mi><mo stretchy="true" form="postfix"></mo></mrow></math>"#,
        None,
        None,
    ));
    fence_app.sync_render(&ctx);
    let scale = fence_app.persisted.zoom * 96.0 / 72.0;
    let fence_row_id = fence_app.document.editor.root().children[0].id;
    let x_id = fence_app.document.editor.root().children[0].children[1].id;
    let x_region = fence_app.hit_region(x_id).expect("x region");
    let fence_region = fence_app.hit_region(fence_row_id).expect("fence region");
    fence_app.document.editor.set_caret(
        Caret {
            node: fence_row_id,
            offset: 2,
        },
        false,
    );
    let caret_rect = fence_app.caret_rect(origin, scale).expect("caret rect");
    let caret_x_pt = (caret_rect.left() - origin.x) / scale;
    assert!(
        (caret_x_pt - (x_region.x + x_region.width)).abs() < 0.25,
        "caret before empty postfix delimiter ({caret_x_pt}) must resolve to x right edge ({}), not row left ({})",
        x_region.x + x_region.width,
        fence_region.x
    );

    // 2. `\begin{cases}` with empty postfix `<mo>` after `<mtable>`
    let mut cases_app = crate::app::tests::helpers::app();
    assert!(cases_app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">{</mo><mtable><mtr><mtd><mi>x</mi></mtd></mtr><mtr><mtd><mi>y</mi></mtd></mtr></mtable><mo stretchy="true" form="postfix"></mo></mrow></math>"#,
        None,
        None,
    ));
    cases_app.sync_render(&ctx);
    let cases_scale = cases_app.persisted.zoom * 96.0 / 72.0;
    let cases_row_id = cases_app.document.editor.root().children[0].id;
    let table_id = cases_app.document.editor.root().children[0].children[1].id;
    let table_region = cases_app.hit_region(table_id).expect("table region");
    cases_app.document.editor.set_caret(
        Caret {
            node: cases_row_id,
            offset: 2,
        },
        false,
    );
    let cases_caret = cases_app
        .caret_rect(origin, cases_scale)
        .expect("cases caret rect");
    let cases_caret_x = (cases_caret.left() - origin.x) / cases_scale;
    assert!(
        (cases_caret_x - (table_region.x + table_region.width)).abs() < 0.25,
        "caret before empty cases delimiter ({cases_caret_x}) must resolve to table right edge ({})",
        table_region.x + table_region.width
    );

    // 3. OMML function `<mrow><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi></mrow>`
    let mut fn_app = crate::app::tests::helpers::app();
    assert!(fn_app.load_math(
        "<math><mrow><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi></mrow></math>",
        None,
        None,
    ));
    fn_app.sync_render(&ctx);
    let fn_scale = fn_app.persisted.zoom * 96.0 / 72.0;
    let fn_row_id = fn_app.document.editor.root().children[0].id;
    let sin_id = fn_app.document.editor.root().children[0].children[0].id;
    let sin_region = fn_app.hit_region(sin_id).expect("sin region");
    fn_app.document.editor.set_caret(
        Caret {
            node: fn_row_id,
            offset: 1,
        },
        false,
    );
    let fn_caret = fn_app.caret_rect(origin, fn_scale).expect("fn caret rect");
    let fn_caret_x = (fn_caret.left() - origin.x) / fn_scale;
    assert!(
        (fn_caret_x - (sin_region.x + sin_region.width)).abs() < 0.25,
        "caret before invisible U+2061 ({fn_caret_x}) must resolve to sin right edge ({}), not row left ({})",
        sin_region.x + sin_region.width,
        sin_region.x
    );
}

#[test]
fn caret_font_pt_matches_math_context_scaling_and_selection_caret_x_exempts_nested_slots() {
    let ctx = egui::Context::default();
    let constants = eqntide::render::font::fonts().constants();
    let script_pt = CANVAS_FONT_PT * constants.script_percent_scale_down;
    let script_script_pt = CANVAS_FONT_PT * constants.script_script_percent_scale_down;

    // 1. Display/text fraction stays full size (including under `\sqrt` and nested fractions).
    let mut app = crate::app::tests::helpers::app();
    assert!(app.load_math(
        r#"<math><msqrt><mfrac><mn>1</mn><mfrac><mn>2</mn><mn>3</mn></mfrac></mfrac></msqrt></math>"#,
        None,
        None,
    ));
    let num_one_id = app.document.editor.root().children[0].children[0].children[0].id;
    let nested_two_id =
        app.document.editor.root().children[0].children[0].children[1].children[0].id;
    assert!((app.caret_font_pt(num_one_id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(nested_two_id) - CANVAS_FONT_PT).abs() < 0.05);

    // 2. Inline `displaystyle="false"` fraction and fraction inside superscript scale to `Script`.
    assert!(app.load_math(
        r#"<math><mfrac displaystyle="false"><mn>1</mn><mn>2</mn></mfrac><msup><mi>x</mi><mfrac><mn>3</mn><mn>4</mn></mfrac></msup></math>"#,
        None,
        None,
    ));
    let inline_num_id = app.document.editor.root().children[0].children[0].id;
    let sup_frac_num_id = app.document.editor.root().children[1].children[1].children[0].id;
    assert!((app.caret_font_pt(inline_num_id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(sup_frac_num_id) - script_pt).abs() < 0.05);

    // 3. `<mroot>` degree uses `ScriptScript`, radicand stays full size.
    assert!(app.load_math(
        "<math><mroot><mi>x</mi><mn>3</mn></mroot></math>",
        None,
        None
    ));
    let radicand_id = app.document.editor.root().children[0].children[0].id;
    let degree_id = app.document.editor.root().children[0].children[1].id;
    assert!((app.caret_font_pt(radicand_id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(degree_id) - script_script_pt).abs() < 0.05);

    // 4. `<mmultiscripts>` scripts scale to `Script`, base stays full size.
    assert!(app.load_math(
        "<math><mmultiscripts><mi>X</mi><mi>b</mi><mi>a</mi><mprescripts/><mi>d</mi><mi>c</mi></mmultiscripts></math>",
        None,
        None,
    ));
    let multi = &app.document.editor.root().children[0];
    assert!((app.caret_font_pt(multi.children[0].id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[1].id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[2].id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[4].id) - script_pt).abs() < 0.05);
    assert!((app.caret_font_pt(multi.children[5].id) - script_pt).abs() < 0.05);

    // 5. Explicit scriptlevel is ignored, matching the current renderer.
    assert!(app.load_math(
        r#"<math><mstyle scriptlevel="1"><mi>a</mi></mstyle><mstyle scriptlevel="2"><mi>b</mi></mstyle></math>"#,
        None,
        None,
    ));
    let level1_id = app.document.editor.root().children[0].children[0].id;
    let level2_id = app.document.editor.root().children[1].children[0].id;
    assert!((app.caret_font_pt(level1_id) - CANVAS_FONT_PT).abs() < 0.05);
    assert!((app.caret_font_pt(level2_id) - CANVAS_FONT_PT).abs() < 0.05);

    // 6. `selection_caret_x` exempts nested script and table slots so inner carets stay on their slot X.
    let origin = Pos2::new(40.0, 40.0);
    assert!(app.load_math(
        "<math><msup><mi>x</mi><mn>12</mn></msup><mo>+</mo><mi>y</mi></math>",
        None,
        None,
    ));
    app.sync_render(&ctx);
    let scale = app.persisted.zoom * 96.0 / 72.0;
    let sup_id = app.document.editor.root().children[0].children[1].id;
    let y_id = app.document.editor.root().children[2].id;
    app.document.editor.set_caret(
        Caret {
            node: y_id,
            offset: 1,
        },
        false,
    );
    app.document.editor.set_caret(
        Caret {
            node: sup_id,
            offset: 1,
        },
        true,
    );
    let sup_region = app.hit_region(sup_id).expect("sup region");
    let expected_inner_x = origin.x + sup_region.carets[1] * scale;
    let active_caret = app.caret_rect(origin, scale).expect("caret rect");
    assert!(
        (active_caret.left() - expected_inner_x).abs() < 0.5,
        "selection head inside superscript must stay at inner offset x ({expected_inner_x}), got {}",
        active_caret.left()
    );

    assert!(app.load_math(
        "<math><mtable><mtr><mtd><mi>ab</mi></mtd><mtd><mi>cd</mi></mtd></mtr></mtable><mo>+</mo><mi>z</mi></math>",
        None,
        None,
    ));
    app.sync_render(&ctx);
    let cell_cd_id = app.document.editor.root().children[0].children[0].children[1].children[0].id;
    let z_id = app.document.editor.root().children[2].id;
    app.document.editor.set_caret(
        Caret {
            node: z_id,
            offset: 1,
        },
        false,
    );
    app.document.editor.set_caret(
        Caret {
            node: cell_cd_id,
            offset: 1,
        },
        true,
    );
    let cell_region = app.hit_region(cell_cd_id).expect("cell region");
    let expected_cell_x = origin.x + cell_region.carets[1] * scale;
    let table_caret = app.caret_rect(origin, scale).expect("table caret rect");
    assert!(
        (table_caret.left() - expected_cell_x).abs() < 0.5,
        "selection head inside table cell must stay at cell offset x ({expected_cell_x}), got {}",
        table_caret.left()
    );
}

#[test]
fn deleting_inside_sqrt_renders_placeholder_box_and_positions_caret_under_vinculum() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);
    let mut app = crate::app::tests::helpers::app();
    assert!(app.load_math("<math><msqrt><mi>x</mi></msqrt></math>", None, None));
    app.sync_render(&ctx);

    let x_id = app.document.editor.root().children[0].children[0].id;
    app.document.editor.set_caret(
        Caret {
            node: x_id,
            offset: 1,
        },
        false,
    );
    app.document.editor.delete(true);
    app.mark_canvas_changed();
    app.sync_render(&ctx);

    let msqrt_node = &app.document.editor.root().children[0];
    assert_eq!(msqrt_node.tag, "msqrt");
    assert!(msqrt_node.children.is_empty());
    let msqrt_id = msqrt_node.id;
    assert_eq!(
        app.document.editor.caret(),
        Caret {
            node: msqrt_id,
            offset: 0,
        }
    );

    let rendered = app
        .canvas_render
        .rendered
        .as_ref()
        .expect("rendered empty sqrt");
    let slot = rendered
        .placeholders
        .iter()
        .find(|placeholder| placeholder.path == [0, 0])
        .expect("empty <msqrt/> must inject a dashed placeholder box at [0, 0]");
    let msqrt_region = app.hit_region(msqrt_id).expect("msqrt region");
    assert!(
        slot.x > msqrt_region.x + 2.0,
        "placeholder ({}) must sit to the right of the radical hook ({})",
        slot.x,
        msqrt_region.x
    );

    let scale = app.persisted.zoom * 96.0 / 72.0;
    let caret_rect = app
        .caret_rect(origin, scale)
        .expect("sqrt placeholder caret");
    let slot_left = origin.x + slot.x * scale;
    let slot_right = origin.x + (slot.x + slot.width) * scale;
    let slot_top = origin.y + slot.y * scale;
    let slot_bottom = origin.y + (slot.y + slot.height) * scale;
    assert!(
        caret_rect.left() >= slot_left && caret_rect.left() <= slot_right,
        "caret x ({}) must sit inside placeholder [{slot_left}, {slot_right}] rather than over radical hook",
        caret_rect.left()
    );
    assert!(
        caret_rect.top() >= slot_top && caret_rect.bottom() <= slot_bottom,
        "caret y [{}, {}] must sit inside placeholder [{slot_top}, {slot_bottom}]",
        caret_rect.top(),
        caret_rect.bottom()
    );

    // Clicking the placeholder lands inside `<msqrt>` and typing restores `\sqrt{y}`.
    let click_pos = Pos2::new(
        (slot_left + slot_right) * 0.5,
        (slot_top + slot_bottom) * 0.5,
    );
    let clicked = app
        .hit_test_caret(click_pos, origin, scale)
        .expect("click empty sqrt placeholder");
    assert_eq!(
        clicked,
        Caret {
            node: msqrt_id,
            offset: 0,
        }
    );
    app.document.editor.set_caret(clicked, false);
    app.handle_canvas_text("y");
    assert_eq!(app.document.editor.math().to_latex(), r"\sqrt{y}");
}

#[test]
fn hit_test_caret_canonicalizes_fences_structural_gaps_and_margin_clicks() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(60.0, 40.0);

    // 1. Clicking stretchy fence delimiters maps to canonical outside/inside boundary stops.
    let mut fence_app = crate::app::tests::helpers::app();
    assert!(fence_app.load_math(
        r#"<math><mrow><mo stretchy="true" form="prefix">(</mo><mi>x</mi><mo stretchy="true" form="postfix">)</mo></mrow></math>"#,
        None,
        None,
    ));
    fence_app.sync_render(&ctx);
    let scale = fence_app.persisted.zoom * 96.0 / 72.0;
    let root_id = fence_app.document.editor.root().id;
    let open_id = fence_app.document.editor.root().children[0].children[0].id;
    let x_id = fence_app.document.editor.root().children[0].children[1].id;
    let close_id = fence_app.document.editor.root().children[0].children[2].id;
    let open_region = fence_app.hit_region(open_id).expect("open paren region");
    let close_region = fence_app.hit_region(close_id).expect("close paren region");

    let click_pt = |pt_x: f32, pt_y: f32| origin + Vec2::new(pt_x * scale, pt_y * scale);
    let open_left = fence_app
        .hit_test_caret(
            click_pt(
                open_region.x + open_region.width * 0.2,
                open_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("open left");
    let open_right = fence_app
        .hit_test_caret(
            click_pt(
                open_region.x + open_region.width * 0.8,
                open_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("open right");
    let close_left = fence_app
        .hit_test_caret(
            click_pt(
                close_region.x + close_region.width * 0.2,
                close_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("close left");
    let close_right = fence_app
        .hit_test_caret(
            click_pt(
                close_region.x + close_region.width * 0.8,
                close_region.baseline,
            ),
            origin,
            scale,
        )
        .expect("close right");

    assert_eq!(
        open_left,
        Caret {
            node: root_id,
            offset: 0
        }
    );
    assert_eq!(
        open_right,
        Caret {
            node: x_id,
            offset: 0
        }
    );
    assert_eq!(
        close_left,
        Caret {
            node: x_id,
            offset: 1
        }
    );
    assert_eq!(
        close_right,
        Caret {
            node: root_id,
            offset: 1
        }
    );
    for caret in [open_left, open_right, close_left, close_right] {
        assert!(fence_app.document.editor.is_canonical_caret(caret));
    }

    // 2. Clicking structural container gaps resolves to a valid canonical stop (never the container).
    let structural_cases = [
        (
            "mfrac bar",
            "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>",
            vec![0],
        ),
        (
            "mtable gutter",
            "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></math>",
            vec![0],
        ),
        (
            "mroot hook",
            "<math><mroot><mi>x</mi><mn>3</mn></mroot></math>",
            vec![0],
        ),
        (
            "msup gap",
            "<math><msup><mi>x</mi><mn>2</mn></msup></math>",
            vec![0],
        ),
        (
            "msub gap",
            "<math><msub><mi>x</mi><mn>0</mn></msub></math>",
            vec![0],
        ),
        (
            "msubsup gap",
            "<math><msubsup><mi>x</mi><mn>0</mn><mn>2</mn></msubsup></math>",
            vec![0],
        ),
        (
            "menclose border",
            r#"<math><menclose notation="box"><mi>x</mi></menclose></math>"#,
            vec![0],
        ),
        (
            "mstyle wrapper",
            r#"<math><mstyle displaystyle="true"><mi>x</mi></mstyle></math>"#,
            vec![0],
        ),
        (
            "mspace gap",
            r#"<math><mi>a</mi><mspace width="1em"/><mi>b</mi></math>"#,
            vec![1],
        ),
    ];

    for (label, xml, container_path) in structural_cases {
        let mut struct_app = crate::app::tests::helpers::app();
        assert!(struct_app.load_math(xml, None, None), "{label}");
        struct_app.sync_render(&ctx);
        let struct_scale = struct_app.persisted.zoom * 96.0 / 72.0;
        let container_id = struct_app
            .document
            .editor
            .id_at_path(&container_path)
            .unwrap_or_else(|| panic!("{label}: missing container id"));
        let container_region = struct_app
            .hit_region(container_id)
            .unwrap_or_else(|| panic!("{label}: missing container region"));
        // Probe multiple points across the structural box (top-left border, center, bottom-right border).
        for (fx, fy) in [(0.05, 0.5), (0.5, 0.5), (0.5, 0.05), (0.95, 0.5)] {
            let click_pos = origin
                + Vec2::new(
                    (container_region.x + container_region.width * fx) * struct_scale,
                    (container_region.y + container_region.height * fy) * struct_scale,
                );
            let caret = struct_app
                .hit_test_caret(click_pos, origin, struct_scale)
                .unwrap_or_else(|| panic!("{label}: click ({fx}, {fy}) returned None"));
            let target = struct_app
                .document
                .editor
                .node(caret.node)
                .expect("valid node");
            assert!(
                !target.is_fence_delimiter(),
                "{label}: click must not land on fence delimiter"
            );
            assert!(
                target.is_token() || target.is_row(),
                "{label}: click must land on editable token/row, got <{}>",
                target.tag
            );
            assert_ne!(
                caret.node, container_id,
                "{label}: click must not linger on structural container <{}>",
                target.tag
            );
        }
    }

    // Clicking the evaluation bar `|` redirects to an editable stop (never `<mo>|</mo>`).
    let mut eval_app = crate::app::tests::helpers::app();
    assert!(eval_app.load_math(
        "<math><mi>x</mi><msubsup><mo>|</mo><mn>0</mn><mn>1</mn></msubsup></math>",
        None,
        None,
    ));
    eval_app.sync_render(&ctx);
    let eval_scale = eval_app.persisted.zoom * 96.0 / 72.0;
    let bar_id = eval_app.document.editor.root().children[1].children[0].id;
    let bar_region = eval_app.hit_region(bar_id).expect("eval bar region");
    let bar_click = origin
        + Vec2::new(
            (bar_region.x + bar_region.width * 0.5) * eval_scale,
            bar_region.baseline * eval_scale,
        );
    let bar_caret = eval_app
        .hit_test_caret(bar_click, origin, eval_scale)
        .expect("eval bar click");
    assert_ne!(bar_caret.node, bar_id);
    assert!(eval_app.document.editor.is_canonical_caret(bar_caret));

    // 3. Left-margin clicks map to the leading canonical stop; right-margin clicks map to trailing.
    let mut margin_app = crate::app::tests::helpers::app();
    assert!(margin_app.load_math("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>", None, None));
    margin_app.sync_render(&ctx);
    let margin_scale = margin_app.persisted.zoom * 96.0 / 72.0;
    let root_region = margin_app
        .hit_region(margin_app.document.editor.root().id)
        .expect("root region");
    let stops = margin_app.document.editor.canonical_stops();

    let left_margin = Pos2::new(
        origin.x + (root_region.x - 18.0) * margin_scale,
        origin.y + root_region.baseline * margin_scale,
    );
    let right_margin = Pos2::new(
        origin.x + (root_region.x + root_region.width + 18.0) * margin_scale,
        origin.y + root_region.baseline * margin_scale,
    );
    assert_eq!(
        margin_app.hit_test_caret(left_margin, origin, margin_scale),
        stops.first().copied(),
        "left-margin click must map to leading canonical stop"
    );
    assert_eq!(
        margin_app.hit_test_caret(right_margin, origin, margin_scale),
        stops.last().copied(),
        "right-margin click must map to trailing canonical stop"
    );

    // 4. Exact containment (`0pt`) wins over `1pt` tolerance on deeper adjacent children.
    let mut exact_app = crate::app::tests::helpers::app();
    assert!(exact_app.load_math(
        "<math><mi>x</mi><mo>+</mo><mfrac><mn>1</mn><mn>2</mn></mfrac></math>",
        None,
        None,
    ));
    exact_app.sync_render(&ctx);
    let exact_scale = exact_app.persisted.zoom * 96.0 / 72.0;
    let plus_id = exact_app.document.editor.root().children[1].id;
    let plus_region = exact_app.hit_region(plus_id).expect("plus region");
    let inside_plus = origin
        + Vec2::new(
            (plus_region.x + plus_region.width * 0.9) * exact_scale,
            plus_region.baseline * exact_scale,
        );
    let plus_caret = exact_app
        .hit_test_caret(inside_plus, origin, exact_scale)
        .expect("inside plus click");
    assert_eq!(plus_caret.node, plus_id);
}

#[test]
fn vertical_navigation_anchors_on_caret_x_skips_fences_and_enters_closest_nested_level() {
    let ctx = egui::Context::default();

    // 1. Caret-x anchoring preserves horizontal alignment near right and left ends.
    let mut frac_app = crate::app::tests::helpers::app();
    assert!(frac_app.load_math(
        "<math><mfrac><mi>abcdef</mi><mi>ghijkl</mi></mfrac></math>",
        None,
        None,
    ));
    frac_app.sync_render(&ctx);
    let num_id = frac_app.document.editor.root().children[0].children[0].id;
    let den_id = frac_app.document.editor.root().children[0].children[1].id;
    frac_app.document.editor.set_caret(
        Caret {
            node: num_id,
            offset: 5,
        },
        false,
    );
    frac_app.move_caret_vertically(true, false);
    assert_eq!(frac_app.document.editor.caret().node, den_id);
    assert!(
        frac_app.document.editor.caret().offset >= 4,
        "ArrowDown from right end of numerator must land near right end of denominator, got offset {}",
        frac_app.document.editor.caret().offset
    );

    frac_app.document.editor.set_caret(
        Caret {
            node: den_id,
            offset: 1,
        },
        false,
    );
    frac_app.move_caret_vertically(false, false);
    assert_eq!(frac_app.document.editor.caret().node, num_id);
    assert!(
        frac_app.document.editor.caret().offset <= 2,
        "ArrowUp from left end of denominator must land near left end of numerator, got offset {}",
        frac_app.document.editor.caret().offset
    );

    // 2. Nested fraction `\frac{a}{\frac{1}{2}}` enters vertically closest level first.
    let mut nested_down = crate::app::tests::helpers::app();
    assert!(nested_down.load_math(
        "<math><mfrac><mi>a</mi><mfrac><mn>1</mn><mn>2</mn></mfrac></mfrac></math>",
        None,
        None,
    ));
    nested_down.sync_render(&ctx);
    let top_a = nested_down.document.editor.root().children[0].children[0].id;
    let inner_1 = nested_down.document.editor.root().children[0].children[1].children[0].id;
    let inner_2 = nested_down.document.editor.root().children[0].children[1].children[1].id;
    nested_down.document.editor.set_caret(
        Caret {
            node: top_a,
            offset: 0,
        },
        false,
    );
    nested_down.move_caret_vertically(true, false);
    assert_eq!(
        nested_down.document.editor.caret().node,
        inner_1,
        "ArrowDown from `a` must enter vertically closer inner numerator `1`, not `2`"
    );
    nested_down.move_caret_vertically(true, false);
    assert_eq!(nested_down.document.editor.caret().node, inner_2);
    nested_down.move_caret_vertically(false, false);
    assert_eq!(nested_down.document.editor.caret().node, inner_1);
    nested_down.move_caret_vertically(false, false);
    assert_eq!(nested_down.document.editor.caret().node, top_a);

    // Symmetric upward entry: `\frac{\frac{1}{2}}{a}` from `a` enters `2` before `1`.
    let mut nested_up = crate::app::tests::helpers::app();
    assert!(nested_up.load_math(
        "<math><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>a</mi></mfrac></math>",
        None,
        None,
    ));
    nested_up.sync_render(&ctx);
    let up_inner_2 = nested_up.document.editor.root().children[0].children[0].children[1].id;
    let bot_a = nested_up.document.editor.root().children[0].children[1].id;
    nested_up.document.editor.set_caret(
        Caret {
            node: bot_a,
            offset: 0,
        },
        false,
    );
    nested_up.move_caret_vertically(false, false);
    assert_eq!(
        nested_up.document.editor.caret().node,
        up_inner_2,
        "ArrowUp from `a` must enter vertically closer inner denominator `2`, not `1`"
    );

    // 3. Vertical movement never lands on a `FenceDelimiter` token.
    let mut fenced_frac = crate::app::tests::helpers::app();
    assert!(fenced_frac.load_math(
        r#"<math><mfrac><mrow><mo stretchy="true" form="prefix">(</mo><mi>x</mi><mo stretchy="true" form="postfix">)</mo></mrow><mi>yyyyyy</mi></mfrac></math>"#,
        None,
        None,
    ));
    fenced_frac.sync_render(&ctx);
    let inner_x_id = fenced_frac.document.editor.root().children[0].children[0].children[1].id;
    let wide_den_id = fenced_frac.document.editor.root().children[0].children[1].id;
    fenced_frac.document.editor.set_caret(
        Caret {
            node: wide_den_id,
            offset: 0,
        },
        false,
    );
    fenced_frac.move_caret_vertically(false, false);
    let landed = fenced_frac.document.editor.caret();
    assert!(
        !fenced_frac
            .document
            .editor
            .node(landed.node)
            .unwrap()
            .is_fence_delimiter(),
        "ArrowUp must never land on a FenceDelimiter"
    );
    assert_eq!(landed.node, inner_x_id);

    // 4. `<mmultiscripts>` vertical navigation and visual selection ordering (prescripts -> base -> postscripts).
    let mut multi_app = crate::app::tests::helpers::app();
    assert!(multi_app.load_math(
        "<math><mmultiscripts><mi>X</mi><mi>b</mi><mi>a</mi><mprescripts/><mi>d</mi><mi>c</mi></mmultiscripts><mo>+</mo><mi>y</mi></math>",
        None,
        None,
    ));
    multi_app.sync_render(&ctx);
    let multi = &multi_app.document.editor.root().children[0];
    let post_sub_id = multi.children[1].id;
    let post_sup_id = multi.children[2].id;
    let pre_sub_id = multi.children[4].id;
    let pre_sup_id = multi.children[5].id;
    let origin = Pos2::new(40.0, 40.0);
    let multi_scale = multi_app.persisted.zoom * 96.0 / 72.0;

    // Selecting forward from prescript `d` to `+y` keeps the caret on the trailing right edge of `+y`,
    // and reversing from `y` into prescript `d` stays aligned with the inner prescript slot.
    let y_id = multi_app.document.editor.root().children[2].id;
    multi_app.document.editor.set_caret(
        Caret {
            node: pre_sub_id,
            offset: 0,
        },
        false,
    );
    multi_app.document.editor.set_caret(
        Caret {
            node: y_id,
            offset: 1,
        },
        true,
    );
    let sel_rect = multi_app
        .selection_rect(origin, multi_scale)
        .expect("selection rect from prescript to y");
    let fwd_caret = multi_app
        .caret_rect(origin, multi_scale)
        .expect("forward selection caret");
    assert!(
        (fwd_caret.left() - sel_rect.right()).abs() < 1.0,
        "forward selection from prescript to y must keep caret at selection right edge ({}), got {}",
        sel_rect.right(),
        fwd_caret.left()
    );

    multi_app.document.editor.set_caret(
        Caret {
            node: pre_sub_id,
            offset: 0,
        },
        false,
    );
    multi_app.move_caret_vertically(false, false);
    assert_eq!(multi_app.document.editor.caret().node, pre_sup_id);
    multi_app.move_caret_vertically(true, false);
    assert_eq!(multi_app.document.editor.caret().node, pre_sub_id);

    multi_app.document.editor.set_caret(
        Caret {
            node: post_sub_id,
            offset: 0,
        },
        false,
    );
    multi_app.move_caret_vertically(false, false);
    assert_eq!(multi_app.document.editor.caret().node, post_sup_id);
    multi_app.move_caret_vertically(true, false);
    assert_eq!(multi_app.document.editor.caret().node, post_sub_id);
}

#[test]
fn cross_layer_caret_invariant_sweep_across_structures_and_roundtrips() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(60.0, 50.0);

    enum CaseInput {
        Latex(&'static str),
        MathMl(&'static str),
    }

    let cases = [
        ("fraction", CaseInput::Latex(r"\frac{1}{2}")),
        ("dfrac", CaseInput::Latex(r"\dfrac{1}{2}")),
        ("nested fraction", CaseInput::Latex(r"\frac{a}{\frac{1}{2}}")),
        ("hat accent", CaseInput::Latex(r"\hat{x}")),
        ("vec accent", CaseInput::Latex(r"\vec{x}")),
        ("overline", CaseInput::Latex(r"\overline{AB}")),
        ("underbrace", CaseInput::Latex(r"\underbrace{AB}_{k}")),
        ("labeled right arrow", CaseInput::Latex(r"\xrightarrow{a}")),
        ("labeled arrow with sub/sup", CaseInput::Latex(r"\xleftarrow[b]{a}")),
        ("trailing eval bar", CaseInput::Latex(r"x|_{0}^{1}")),
        ("fenced eval bar", CaseInput::Latex(r"\left. x \right|_{0}^{1}")),
        ("function sin x", CaseInput::Latex(r"\sin x")),
        (
            "OMML function with U+2061",
            CaseInput::MathMl("<math><mrow><mi>sin</mi><mo>\u{2061}</mo><mi>x</mi></mrow></math>"),
        ),
        ("single-sided fence", CaseInput::Latex(r"\left\{ x \right.")),
        (
            "cases environment",
            CaseInput::Latex(r"\begin{cases} x & 1 \\ y & 2 \end{cases}"),
        ),
        ("nth root", CaseInput::Latex(r"\sqrt[3]{x}")),
        (
            "mmultiscripts",
            CaseInput::MathMl(
                "<math><mmultiscripts><mi>X</mi><mi>b</mi><mi>a</mi><mprescripts/><mi>d</mi><mi>c</mi></mmultiscripts></math>",
            ),
        ),
        (
            "matrix table",
            CaseInput::Latex(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"),
        ),
        ("empty msqrt", CaseInput::MathMl("<math><msqrt/></math>")),
        (
            "empty wrapped mrow",
            CaseInput::MathMl("<math><mrow/></math>"),
        ),
        (
            "whitespace mtext",
            CaseInput::MathMl(
                "<math><mi>a</mi><mtext>\u{2009}</mtext><mtext>  </mtext><mi>b</mi></math>",
            ),
        ),
    ];

    for (label, input) in cases {
        let base_math = match input {
            CaseInput::Latex(latex) => eqntide::latex::parse_latex_to_mathml(latex)
                .unwrap_or_else(|err| panic!("{label}: LaTeX parse failed: {err}")),
            CaseInput::MathMl(xml) => MathNode::parse(xml)
                .unwrap_or_else(|err| panic!("{label}: MathML parse failed: {err}")),
        };

        let mut variants: Vec<(&str, MathNode)> = vec![("direct", base_math.clone())];
        if let Ok(omml_elem) = eqntide::omml::mathml_to_omml(&base_math) {
            if let Ok(decoded) = eqntide::omml::omml_to_mathml(&omml_elem) {
                if !decoded.children.is_empty() {
                    variants.push(("OMML", decoded));
                }
            }
        }
        if let Ok(mtef_bytes) = eqntide::mathml_to_mtef_bytes(&base_math) {
            if let Some(decoded) = eqntide::mtef_to_mathml(&eqntide::mtef::build_mtef(&mtef_bytes))
            {
                if !decoded.children.is_empty() {
                    variants.push(("MTEF", decoded));
                }
            }
        }

        for (variant, math) in variants {
            let mut app = crate::app::tests::helpers::app();
            assert!(
                app.load_math(&math.to_xml(), None, None),
                "{label} ({variant}): load_math failed"
            );
            app.sync_render(&ctx);
            let scale = app.persisted.zoom * 96.0 / 72.0;
            let rendered = app
                .canvas_render
                .rendered
                .as_ref()
                .unwrap_or_else(|| panic!("{label} ({variant}): missing rendered preview"));
            let eq_w = rendered.preview.preview.width_pt * scale;
            let eq_h = rendered.preview.preview.height_pt * scale;

            // Initial caret must always be canonical.
            assert!(
                app.document
                    .editor
                    .is_canonical_caret(app.document.editor.caret()),
                "{label} ({variant}): initial caret {:?} is not canonical",
                app.document.editor.caret()
            );

            let stops = app.document.editor.canonical_stops();
            assert!(
                !stops.is_empty(),
                "{label} ({variant}): canonical_stops must not be empty"
            );

            // Forward and backward ArrowRight / ArrowLeft sweeps must traverse every stop once.
            app.document.editor.move_caret(Move::Home, false);
            let mut forward = vec![app.document.editor.caret()];
            for _ in 1..stops.len() {
                app.document.editor.move_caret(Move::Right, false);
                forward.push(app.document.editor.caret());
            }
            assert_eq!(
                forward, stops,
                "{label} ({variant}): ArrowRight sweep diverged from canonical_stops"
            );
            let mut backward = vec![app.document.editor.caret()];
            for _ in 1..stops.len() {
                app.document.editor.move_caret(Move::Left, false);
                backward.push(app.document.editor.caret());
            }
            backward.reverse();
            assert_eq!(
                backward, stops,
                "{label} ({variant}): ArrowLeft sweep did not reverse ArrowRight"
            );

            // Every canonical stop must have a valid HitRegion, non-origin caret_rect,
            // placeholder-band alignment, and valid click round-trip.
            for (stop_idx, &stop) in stops.iter().enumerate() {
                let stop_node =
                    app.document.editor.node(stop.node).unwrap_or_else(|| {
                        panic!("{label} ({variant}): stop {stop_idx} missing node")
                    });
                assert!(
                    !stop_node.is_fence_delimiter(),
                    "{label} ({variant}): canonical stop {stop_idx} landed on FenceDelimiter"
                );
                let stop_tag = stop_node.tag.clone();
                let is_placeholder = stop_node.text.is_empty() && stop_node.children.is_empty();
                let _region = app.hit_region(stop.node).unwrap_or_else(|| {
                    panic!(
                        "{label} ({variant}): stop {stop_idx} ({stop:?}, <{stop_tag}>) has no HitRegion"
                    )
                });
                app.document.editor.set_caret(stop, false);
                let rect = app.caret_rect(origin, scale).unwrap_or_else(|| {
                    panic!("{label} ({variant}): stop {stop_idx} ({stop:?}) has no caret_rect")
                });
                assert!(
                    rect.left().is_finite()
                        && rect.top().is_finite()
                        && rect.height().is_finite()
                        && rect.height() > 0.0,
                    "{label} ({variant}): stop {stop_idx} produced invalid caret_rect {rect:?}"
                );
                assert!(
                    rect.left() >= origin.x - 4.0 && rect.left() <= origin.x + eq_w + 6.0,
                    "{label} ({variant}): stop {stop_idx} ({stop:?}) caret x={} out of equation bounds [{}, {}]",
                    rect.left(),
                    origin.x,
                    origin.x + eq_w
                );
                assert!(
                    rect.bottom() >= origin.y - 4.0 && rect.top() <= origin.y + eq_h + 6.0,
                    "{label} ({variant}): stop {stop_idx} ({stop:?}) caret y=[{}, {}] out of equation bounds [{}, {}]",
                    rect.top(),
                    rect.bottom(),
                    origin.y,
                    origin.y + eq_h
                );
                if !is_placeholder {
                    let min_line_height = 0.45 * app.caret_font_pt(stop.node) * scale - 0.05;
                    assert!(
                        rect.height() >= min_line_height,
                        "{label} ({variant}): stop {stop_idx} ({stop:?}) caret {rect:?} height {} below minimum band {min_line_height}",
                        rect.height()
                    );
                }
                if stop_idx > 0 && eq_w > 2.0 {
                    let dist_from_origin = (rect.min - origin).length();
                    assert!(
                        dist_from_origin > 0.5,
                        "{label} ({variant}): stop {stop_idx} ({stop:?}) teleported to canvas origin"
                    );
                }

                // Clicking at the rendered caret must always resolve to an editable token or row.
                let clicked = app
                    .hit_test_caret(rect.center(), origin, scale)
                    .unwrap_or_else(|| {
                        panic!(
                            "{label} ({variant}): hit_test_caret at stop {stop_idx} ({:?}) returned None",
                            rect.center()
                        )
                    });
                let clicked_node = app
                    .document
                    .editor
                    .node(clicked.node)
                    .expect("clicked node must exist");
                assert!(
                    !clicked_node.is_fence_delimiter(),
                    "{label} ({variant}): click at stop {stop_idx} landed on FenceDelimiter"
                );
                assert!(
                    clicked_node.is_token() || clicked_node.is_row(),
                    "{label} ({variant}): click at stop {stop_idx} landed on structural <{}>",
                    clicked_node.tag
                );
                app.document.editor.set_caret(clicked, false);
                assert!(
                    app.caret_rect(origin, scale).is_some(),
                    "{label} ({variant}): clicked caret {clicked:?} failed to resolve caret_rect"
                );
            }
        }
    }
}

#[test]
fn embellishment_base_caret_height_fits_base_under_accent() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(60.0, 50.0);

    // 1. Wide over-accents and under-accents: inside caret matches 100% of base content band
    // (shorter than outside main-row caret which includes the decoration).
    for (label, latex) in [
        ("widehat", r"\widehat{ABC}"),
        ("overline", r"\overline{AB}"),
        ("underbrace", r"\underbrace{AB}_{n}"),
    ] {
        let math = eqntide::latex::parse_latex_to_mathml(latex).unwrap();
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math(&math.to_xml(), None, None), "{label}");
        app.sync_render(&ctx);
        let scale = app.persisted.zoom * 96.0 / 72.0;

        let wrapper_id = app.document.editor.root().children[0].id;
        let base_node = if label == "underbrace" {
            &app.document.editor.root().children[0].children[0].children[0]
        } else {
            &app.document.editor.root().children[0].children[0]
        };
        let base_id = base_node.id;
        let wrapper_region = app.hit_region(wrapper_id).expect("wrapper region");
        let base_region = app.hit_region(base_id).expect("base region");
        let (base_top, base_bottom) = app.region_vertical_band(base_id, &base_region);

        app.document.editor.move_caret(Move::Home, false);
        let outside_before = app.caret_rect(origin, scale).expect("outside before");
        app.document.editor.move_caret(Move::End, false);
        let outside_after = app.caret_rect(origin, scale).expect("outside after");

        app.document.editor.move_caret(Move::Home, false);
        app.document.editor.move_caret(Move::Right, false);
        let inside_rect = app.caret_rect(origin, scale).expect("inside base");

        assert!(
            (inside_rect.top() - (origin.y + base_top * scale)).abs() < 0.01
                && (inside_rect.bottom() - (origin.y + base_bottom * scale)).abs() < 0.01,
            "{label}: inside caret {inside_rect:?} must match base band [{}, {}]",
            origin.y + base_top * scale,
            origin.y + base_bottom * scale
        );
        assert!(
            inside_rect.height() < outside_before.height() - 0.5
                && inside_rect.height() < outside_after.height() - 0.5,
            "{label}: inside caret height ({}) must be shorter than outside ({}, {})",
            inside_rect.height(),
            outside_before.height(),
            outside_after.height()
        );
        if label == "underbrace" {
            assert!(
                inside_rect.bottom()
                    < origin.y + (wrapper_region.y + wrapper_region.height) * scale - 1.0,
                "{label}: inside caret bottom ({}) must stay above underbrace",
                inside_rect.bottom()
            );
        } else {
            assert!(
                inside_rect.top() > origin.y + wrapper_region.y * scale + 0.5,
                "{label}: inside caret top ({}) must stay below decoration top ({})",
                inside_rect.top(),
                origin.y + wrapper_region.y * scale
            );
        }
    }

    // Token-adjacent stops in `a\widehat{ABC}b` share the enclosing `<math>` row height.
    let adj_math = eqntide::latex::parse_latex_to_mathml(r"a\widehat{ABC}b").unwrap();
    let mut adj_app = crate::app::tests::helpers::app();
    assert!(adj_app.load_math(&adj_math.to_xml(), None, None));
    adj_app.sync_render(&ctx);
    let adj_scale = adj_app.persisted.zoom * 96.0 / 72.0;
    let adj_root_id = adj_app.document.editor.root().id;
    let adj_root_region = adj_app.hit_region(adj_root_id).expect("adj root region");
    let (adj_top, adj_bottom) = adj_app.region_vertical_band(adj_root_id, &adj_root_region);
    let adj_a_id = adj_app.document.editor.root().children[0].id;
    let adj_b_id = adj_app.document.editor.root().children[2].id;

    for caret in [
        Caret {
            node: adj_a_id,
            offset: 1,
        },
        Caret {
            node: adj_b_id,
            offset: 0,
        },
    ] {
        adj_app.document.editor.set_caret(caret, false);
        let rect = adj_app.caret_rect(origin, adj_scale).expect("adj caret");
        assert!((rect.top() - (origin.y + adj_top * adj_scale)).abs() < 0.01);
        assert!((rect.bottom() - (origin.y + adj_bottom * adj_scale)).abs() < 0.01);
    }

    // Labeled arrows (`\xrightarrow{a}`) keep local label height inside their label slot.
    let arrow_math = eqntide::latex::parse_latex_to_mathml(r"\xrightarrow{a}").unwrap();
    let mut arrow_app = crate::app::tests::helpers::app();
    assert!(arrow_app.load_math(&arrow_math.to_xml(), None, None));
    arrow_app.sync_render(&ctx);
    let arrow_scale = arrow_app.persisted.zoom * 96.0 / 72.0;
    arrow_app.document.editor.move_caret(Move::Home, false);
    arrow_app.document.editor.move_caret(Move::Right, false);
    let label_node_id = arrow_app.document.editor.caret().node;
    let label_region = arrow_app.hit_region(label_node_id).expect("label region");
    let (label_top, label_bottom) = arrow_app.region_vertical_band(label_node_id, &label_region);
    let label_caret = arrow_app
        .caret_rect(origin, arrow_scale)
        .expect("arrow label caret");
    assert!((label_caret.top() - (origin.y + label_top * arrow_scale)).abs() < 0.01);
    assert!((label_caret.bottom() - (origin.y + label_bottom * arrow_scale)).abs() < 0.01);
}

#[test]
fn caret_height_matches_active_region_in_fraction_and_row() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);

    // 1. `\dfrac{1}{2}`: denominator caret matches denominator height; trailing caret matches fraction selection height.
    let dfrac_math = eqntide::latex::parse_latex_to_mathml(r"\dfrac{1}{2}").unwrap();
    let mut dfrac_app = crate::app::tests::helpers::app();
    assert!(dfrac_app.load_math(&dfrac_math.to_xml(), None, None));
    dfrac_app.sync_render(&ctx);
    let dfrac_scale = dfrac_app.persisted.zoom * 96.0 / 72.0;
    let root_id = dfrac_app.document.editor.root().id;
    let frac_id = dfrac_app.document.editor.root().children[0].id;
    let den_id = dfrac_app.document.editor.root().children[0].children[1].id;
    dfrac_app.document.editor.set_caret(
        Caret {
            node: root_id,
            offset: 0,
        },
        false,
    );
    dfrac_app.document.editor.set_caret(
        Caret {
            node: root_id,
            offset: 1,
        },
        true,
    );
    let frac_selection = dfrac_app
        .selection_rect(origin, dfrac_scale)
        .expect("fraction selection");
    dfrac_app.document.editor.set_caret(
        Caret {
            node: root_id,
            offset: 1,
        },
        false,
    );
    let after_frac_caret = dfrac_app
        .caret_rect(origin, dfrac_scale)
        .expect("after fraction caret");
    assert!((after_frac_caret.top() - frac_selection.top()).abs() < 0.01);
    assert!((after_frac_caret.bottom() - frac_selection.bottom()).abs() < 0.01);

    let den_region = dfrac_app.hit_region(den_id).expect("den region");
    let (den_top, den_bottom) = dfrac_app.region_vertical_band(den_id, &den_region);
    dfrac_app.document.editor.set_caret(
        Caret {
            node: den_id,
            offset: 1,
        },
        false,
    );
    let den_caret = dfrac_app
        .caret_rect(origin, dfrac_scale)
        .expect("den caret");
    assert!((den_caret.top() - (origin.y + den_top * dfrac_scale)).abs() < 0.01);
    assert!((den_caret.bottom() - (origin.y + den_bottom * dfrac_scale)).abs() < 0.01);
    assert!(
        (den_caret.top() - (origin.y + den_region.y * dfrac_scale)).abs() < 0.01
            && (den_caret.bottom() - (origin.y + (den_region.y + den_region.height) * dfrac_scale))
                .abs()
                < 0.01,
        "denominator '2' caret {den_caret:?} must match exact glyph bounds [{}, {}]",
        origin.y + den_region.y * dfrac_scale,
        origin.y + (den_region.y + den_region.height) * dfrac_scale
    );
    assert!(den_caret.height() < after_frac_caret.height() * 0.5);

    // 2. `x+\dfrac{1}{2x}`: caret after `x`, after `+`, and after fraction all match fraction height;
    // caret inside `2x` denominator matches `2x` height.
    let expr_math = eqntide::latex::parse_latex_to_mathml(r"x+\dfrac{1}{2x}").unwrap();
    let mut expr_app = crate::app::tests::helpers::app();
    assert!(expr_app.load_math(&expr_math.to_xml(), None, None));
    expr_app.sync_render(&ctx);
    let expr_scale = expr_app.persisted.zoom * 96.0 / 72.0;
    let expr_root = expr_app.document.editor.root();
    let x_id = expr_root.children[0].id;
    let plus_id = expr_root.children[1].id;
    let expr_frac_id = expr_root.children[2].id;
    let expr_frac_region = expr_app.hit_region(expr_frac_id).expect("expr frac region");
    let (frac_top, frac_bottom) = expr_app.region_vertical_band(expr_frac_id, &expr_frac_region);
    for caret in [
        Caret {
            node: x_id,
            offset: 1,
        },
        Caret {
            node: plus_id,
            offset: 1,
        },
        Caret {
            node: expr_root.id,
            offset: 3,
        },
    ] {
        expr_app.document.editor.set_caret(caret, false);
        let rect = expr_app
            .caret_rect(origin, expr_scale)
            .expect("main row caret");
        assert!((rect.top() - (origin.y + frac_top * expr_scale)).abs() < 0.01);
        assert!((rect.bottom() - (origin.y + frac_bottom * expr_scale)).abs() < 0.01);
    }
    let den_row = &expr_app.document.editor.root().children[2].children[1];
    let den_x_id = den_row.children[1].id;
    let den_row_region = expr_app.hit_region(den_row.id).expect("den row region");
    let (den_row_top, den_row_bottom) = expr_app.region_vertical_band(den_row.id, &den_row_region);
    expr_app.document.editor.set_caret(
        Caret {
            node: den_x_id,
            offset: 1,
        },
        false,
    );
    let den_x_caret = expr_app
        .caret_rect(origin, expr_scale)
        .expect("den x caret");
    assert!((den_x_caret.top() - (origin.y + den_row_top * expr_scale)).abs() < 0.01);
    assert!((den_x_caret.bottom() - (origin.y + den_row_bottom * expr_scale)).abs() < 0.01);
    assert!(den_x_caret.height() < (frac_bottom - frac_top) * expr_scale * 0.5);

    // 3. `\text{abc}+\dfrac{1}{2}`: caret inside `<mtext>` keeps text color and matches enclosing row height.
    let mut text_app = crate::app::tests::helpers::app();
    assert!(text_app.load_math(
        r#"<math><mtext>abc</mtext><mo>+</mo><mfrac displaystyle="true"><mn>1</mn><mn>2</mn></mfrac></math>"#,
        None,
        None,
    ));
    text_app.sync_render(&ctx);
    let text_scale = text_app.persisted.zoom * 96.0 / 72.0;
    let text_id = text_app.document.editor.root().children[0].id;
    let text_frac_id = text_app.document.editor.root().children[2].id;
    let text_frac_region = text_app.hit_region(text_frac_id).expect("text frac region");
    let (text_frac_top, text_frac_bottom) =
        text_app.region_vertical_band(text_frac_id, &text_frac_region);
    text_app.document.editor.set_caret(
        Caret {
            node: text_id,
            offset: 2,
        },
        false,
    );
    assert!(text_app.is_caret_in_text());
    let text_caret = text_app.caret_rect(origin, text_scale).expect("text caret");
    assert!((text_caret.top() - (origin.y + text_frac_top * text_scale)).abs() < 0.01);
    assert!((text_caret.bottom() - (origin.y + text_frac_bottom * text_scale)).abs() < 0.01);
    let _ = frac_id;
}

#[test]
fn caret_height_inside_sqrt_matches_radicand_selection_excluding_radical_bar() {
    let ctx = egui::Context::default();
    let origin = Pos2::new(40.0, 40.0);

    for latex in [r"\sqrt{1x}", r"\sqrt{\frac{1}{2}}"] {
        let math = eqntide::latex::parse_latex_to_mathml(latex).unwrap();
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math(&math.to_xml(), None, None), "{latex}");
        app.sync_render(&ctx);
        let scale = app.persisted.zoom * 96.0 / 72.0;

        let root_id = app.document.editor.root().id;
        let sqrt_node = &app.document.editor.root().children[0];
        let sqrt_id = sqrt_node.id;
        let child_count = sqrt_node.children.len();
        let sqrt_region = app.hit_region(sqrt_id).expect("sqrt HitRegion");

        // Select all radicand children inside <msqrt>.
        app.document.editor.set_caret(
            Caret {
                node: sqrt_id,
                offset: 0,
            },
            false,
        );
        app.document.editor.set_caret(
            Caret {
                node: sqrt_id,
                offset: child_count,
            },
            true,
        );
        let radicand_selection = app
            .selection_rect(origin, scale)
            .expect("radicand selection");

        // Place caret inside the radicand (start of <msqrt> or first child).
        let inside_stop = app
            .document
            .editor
            .canonical_stops()
            .into_iter()
            .find(|stop| {
                app.document
                    .editor
                    .path(stop.node)
                    .is_some_and(|path| path.starts_with(&[0]) && !path.is_empty())
            })
            .expect("inside sqrt stop");
        if inside_stop.node == sqrt_id
            || app
                .document
                .editor
                .path(inside_stop.node)
                .is_some_and(|path| path.len() == 2)
        {
            app.document.editor.set_caret(inside_stop, false);
            let inside_caret = app.caret_rect(origin, scale).expect("inside sqrt caret");
            assert!(
                (inside_caret.top() - radicand_selection.top()).abs() < 0.01
                    && (inside_caret.bottom() - radicand_selection.bottom()).abs() < 0.01,
                "{latex}: inside caret {inside_caret:?} must match radicand selection {radicand_selection:?}"
            );
            assert!(
                inside_caret.top() > origin.y + sqrt_region.y * scale,
                "{latex}: inside caret top ({}) must stay below radical overbar ({})",
                inside_caret.top(),
                origin.y + sqrt_region.y * scale
            );
        }

        // Caret outside <msqrt> spans the full radical including the overbar.
        app.document.editor.set_caret(
            Caret {
                node: root_id,
                offset: 1,
            },
            false,
        );
        let outside_caret = app.caret_rect(origin, scale).expect("outside sqrt caret");
        assert!(
            outside_caret.height() > radicand_selection.height(),
            "{latex}: outside caret ({}) must exceed radicand height ({})",
            outside_caret.height(),
            radicand_selection.height()
        );
    }
}

#[test]
fn active_region_underline_paints_mathtype_bar_only_when_enabled_visible_and_unselected() {
    let draw_and_collect = |app: &mut App, focused: bool, time: f64| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
                focused,
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                if focused {
                    ui.memory_mut(|mem| {
                        mem.request_focus(App::editor_focus_id(StartupFocus::Canvas))
                    });
                }
                app.draw_canvas(ui);
            },
        );
        out.textures_delta.clear();
        let vertical: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if (points[0].x - points[1].x).abs() < 0.01
                        && (stroke.width - 1.5).abs() < 0.1 =>
                {
                    Some((*points, stroke.color))
                }
                _ => None,
            })
            .collect();
        let horizontal: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::LineSegment { points, stroke }
                    if (points[0].y - points[1].y).abs() < 0.01
                        && (stroke.width - 1.5).abs() < 0.1 =>
                {
                    Some((*points, stroke.color))
                }
                _ => None,
            })
            .collect();
        (vertical, horizontal)
    };

    // 1. Default (`caret_underline == false`) emits no horizontal bar on `x+\dfrac{1}{2x}`.
    let expr_math = eqntide::latex::parse_latex_to_mathml(r"x+\dfrac{1}{2x}").unwrap();
    let mut app = crate::app::tests::helpers::app();
    assert!(!app.persisted.caret_underline);
    assert!(app.load_math(&expr_math.to_xml(), None, None));
    let x_id = app.document.editor.root().children[0].id;
    app.document.editor.set_caret(
        Caret {
            node: x_id,
            offset: 1,
        },
        false,
    );
    let (vertical_off, horizontal_off) = draw_and_collect(&mut app, true, 0.0);
    assert_eq!(vertical_off.len(), 1);
    assert!(horizontal_off.is_empty());

    // 2. Enabling `caret_underline` paints the horizontal bar joined to `cursor.bottom()` across `x+\dfrac{1}{2x}`.
    app.persisted.caret_underline = true;
    app.canvas_input.caret_blink = None;
    let (vertical_on, horizontal_on) = draw_and_collect(&mut app, true, 0.0);
    assert_eq!(vertical_on.len(), 1);
    assert_eq!(horizontal_on.len(), 1);
    let caret_bottom_y = vertical_on[0].0[0].y.max(vertical_on[0].0[1].y);
    let bar_points = horizontal_on[0].0;
    assert!((bar_points[0].y - caret_bottom_y).abs() < 0.01);
    assert_eq!(horizontal_on[0].1, vertical_on[0].1);
    let caret_x = vertical_on[0].0[0].x;
    assert!(bar_points[0].x.min(bar_points[1].x) <= caret_x + 0.01);
    assert!(bar_points[0].x.max(bar_points[1].x) >= caret_x - 0.01);
    let root_region = app.hit_region(app.document.editor.root().id).unwrap();
    let scale = app.persisted.zoom * 96.0 / 72.0;
    let bar_width = (bar_points[1].x - bar_points[0].x).abs();
    assert!((bar_width - root_region.width * scale).abs() < 2.0);

    // 3. Unfocused window suspends both caret and underline (preserving idle CPU suspension).
    let (vertical_unfocused, horizontal_unfocused) = draw_and_collect(&mut app, false, 0.1);
    assert!(vertical_unfocused.is_empty());
    assert!(horizontal_unfocused.is_empty());
    assert!(app.canvas_input.caret_blink.is_none());

    // 4. Active selection omits the horizontal bar.
    app.document.editor.set_caret(
        Caret {
            node: app.document.editor.root().id,
            offset: 0,
        },
        false,
    );
    app.document.editor.set_caret(
        Caret {
            node: app.document.editor.root().id,
            offset: 1,
        },
        true,
    );
    let (vertical_sel, horizontal_sel) = draw_and_collect(&mut app, true, 0.2);
    assert_eq!(vertical_sel.len(), 1);
    assert!(horizontal_sel.is_empty());

    // 5. Inside `\dfrac{1}{2}` denominator `2`, underline spans only `2`'s width.
    let dfrac_math = eqntide::latex::parse_latex_to_mathml(r"\dfrac{1}{2}").unwrap();
    assert!(app.load_math(&dfrac_math.to_xml(), None, None));
    let den_id = app.document.editor.root().children[0].children[1].id;
    app.document.editor.set_caret(
        Caret {
            node: den_id,
            offset: 1,
        },
        false,
    );
    app.canvas_input.caret_blink = None;
    let (_, den_horizontal) = draw_and_collect(&mut app, true, 0.0);
    assert_eq!(den_horizontal.len(), 1);
    let den_region = app.hit_region(den_id).unwrap();
    let den_bar_w = (den_horizontal[0].0[1].x - den_horizontal[0].0[0].x).abs();
    assert!((den_bar_w - den_region.width * scale).abs() < 2.0);

    // 6. Inside `<mtext>` on a row with `\dfrac{1}{2}`, underline uses `text_caret` color and full row width.
    assert!(app.load_math(
        r#"<math><mtext>abc</mtext><mo>+</mo><mfrac displaystyle="true"><mn>1</mn><mn>2</mn></mfrac></math>"#,
        None,
        None,
    ));
    let text_id = app.document.editor.root().children[0].id;
    app.document.editor.set_caret(
        Caret {
            node: text_id,
            offset: 2,
        },
        false,
    );
    app.canvas_input.caret_blink = None;
    let (text_vert, text_horiz) = draw_and_collect(&mut app, true, 0.0);
    assert_eq!(text_vert.len(), 1);
    assert_eq!(text_horiz.len(), 1);
    assert_eq!(text_horiz[0].1, text_vert[0].1);
    assert_eq!(text_horiz[0].1, app.active_canvas_palette(true).text_caret);
    let text_root_region = app.hit_region(app.document.editor.root().id).unwrap();
    let text_bar_w = (text_horiz[0].0[1].x - text_horiz[0].0[0].x).abs();
    assert!((text_bar_w - text_root_region.width * scale).abs() < 2.0);

    // 7. Inside `\sqrt{1x}`, underline spans only `1x` (strictly narrower than `<msqrt>` including `√`).
    let sqrt_math = eqntide::latex::parse_latex_to_mathml(r"\sqrt{1x}").unwrap();
    assert!(app.load_math(&sqrt_math.to_xml(), None, None));
    let sqrt_first_id = app.document.editor.root().children[0].children[0].id;
    app.document.editor.set_caret(
        Caret {
            node: sqrt_first_id,
            offset: 1,
        },
        false,
    );
    app.canvas_input.caret_blink = None;
    let (_, sqrt_horiz) = draw_and_collect(&mut app, true, 0.0);
    assert_eq!(sqrt_horiz.len(), 1);
    let sqrt_region = app
        .hit_region(app.document.editor.root().children[0].id)
        .unwrap();
    let sqrt_bar_w = (sqrt_horiz[0].0[1].x - sqrt_horiz[0].0[0].x).abs();
    assert!(sqrt_bar_w < sqrt_region.width * scale - 4.0);

    // 8. Empty placeholder omits horizontal bar.
    assert!(app.load_math("<math/>", None, None));
    app.canvas_input.caret_blink = None;
    let (empty_vert, empty_horiz) = draw_and_collect(&mut app, true, 0.0);
    assert_eq!(empty_vert.len(), 1);
    assert!(empty_horiz.is_empty());

    // 9. Typing inside a big-operator template body (`\dfrac{12x}{2}x+2x+\bigcup\limits_{i}f(x)+2`)
    // inherits the enclosing baseline row height and full row underline width.
    let mut bigop_app = crate::app::tests::helpers::app();
    bigop_app.persisted.caret_underline = true;
    bigop_app.insert_template(r"\dfrac{#?}{#?}");
    bigop_app.handle_canvas_text("12x");
    bigop_app
        .document
        .editor
        .move_caret(Move::NextPlaceholder, false);
    bigop_app.handle_canvas_text("2");
    bigop_app.document.editor.move_caret(Move::End, false);
    bigop_app.handle_canvas_text("x+2x+");
    bigop_app.insert_template(r"\bigcup\limits_{#?} #?");
    bigop_app.handle_canvas_text("i");
    bigop_app
        .document
        .editor
        .move_caret(Move::NextPlaceholder, false);
    bigop_app.handle_canvas_text("f(x)+2");
    bigop_app.mark_canvas_changed();
    let bigop_ctx = egui::Context::default();
    bigop_app.sync_render(&bigop_ctx);
    let bigop_scale = bigop_app.persisted.zoom * 96.0 / 72.0;
    let bigop_root_region = bigop_app
        .hit_region(bigop_app.document.editor.root().id)
        .unwrap();
    let (bigop_vert, bigop_horiz) = draw_and_collect(&mut bigop_app, true, 0.0);
    assert_eq!(bigop_vert.len(), 1);
    assert_eq!(bigop_horiz.len(), 1);
    let bigop_caret_h = (bigop_vert[0].0[1].y - bigop_vert[0].0[0].y).abs();
    let bigop_bar_w = (bigop_horiz[0].0[1].x - bigop_horiz[0].0[0].x).abs();
    assert!(
        (bigop_caret_h - bigop_root_region.height * bigop_scale).abs() < 2.0,
        "bigop trailing caret height ({bigop_caret_h}) must match full root height ({})",
        bigop_root_region.height * bigop_scale
    );
    assert!(
        (bigop_bar_w - bigop_root_region.width * bigop_scale).abs() < 2.0,
        "bigop trailing underline width ({bigop_bar_w}) must span full root width ({})",
        bigop_root_region.width * bigop_scale
    );
}
