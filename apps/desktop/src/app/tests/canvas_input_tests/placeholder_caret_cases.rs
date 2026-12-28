use super::*;

#[test]
fn empty_placeholder_carets_are_contained_and_clicks_keep_the_insertion_slot() {
    for xml in [
        "<math/>",
        "<math><mrow/></math>",
        "<math><mfrac><mrow/><mrow/></mfrac></math>",
        "<math><msqrt/></math>",
        "<math><mover accent=\"true\"><mrow/><mo>^</mo></mover></math>",
        "<math><mroot><mrow/><mrow/></mroot></math>",
        "<math><msubsup><mi>x</mi><mrow/><mrow/></msubsup></math>",
        "<math><mfenced><mrow/></mfenced></math>",
        "<math><mtable><mtr><mtd/><mtd/></mtr></mtable></math>",
    ] {
        for zoom in [1.5, 2.0, 4.0] {
            for dpi in [1.0, 1.25, 2.0] {
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(dpi);
                let mut app = crate::app::tests::helpers::app();
                assert!(app.load_math(xml, None, None));
                app.persisted.zoom = zoom;
                app.sync_render(&ctx);
                let before = app.document.editor.math();
                let slots = app
                    .canvas_render
                    .rendered
                    .as_ref()
                    .unwrap()
                    .placeholders
                    .clone();
                assert!(!slots.is_empty(), "{xml}");
                for slot in slots {
                    let mut path = slot.path.clone();
                    let node_id = loop {
                        if let Some(node_id) = app.document.editor.id_at_path(&path) {
                            break node_id;
                        }
                        path.pop().unwrap();
                    };
                    app.document.editor.set_caret(
                        Caret {
                            node: node_id,
                            offset: 0,
                        },
                        false,
                    );
                    assert_eq!(app.document.editor.caret().node, node_id, "{xml}");
                    let rect = assert_contained(&app);
                    let scale = zoom * 96.0 / 72.0;
                    let clicked = app
                        .hit_test_caret(rect.center(), Pos2::ZERO, scale)
                        .unwrap();
                    assert_eq!(clicked.node, node_id, "{xml}, {zoom}, {dpi}");
                    app.document.editor.set_caret(clicked, false);
                    app.document.editor.insert_text("q");
                    assert!(
                        app.document.editor.node(node_id).is_some_and(|node| {
                            node.text == "q" || node.children.iter().any(|child| child.text == "q")
                        }),
                        "typing must stay in slot: {xml}"
                    );
                    app.document.editor.undo();
                    assert_eq!(app.document.editor.math(), before);
                }
            }
        }
    }
}

#[test]
fn startup_delete_cut_source_clear_and_history_share_empty_caret_geometry() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.sync_render(&ctx);
    let initial = assert_contained(&app);
    app.document.editor.insert_text("x");
    app.document.editor.delete(true);
    app.mark_canvas_changed();
    app.sync_render(&ctx);
    assert_eq!(assert_contained(&app), initial);
    app.document.editor.undo();
    assert_eq!(app.document.editor.math().to_latex(), "x");
    app.document.editor.redo();
    app.mark_canvas_changed();
    app.sync_render(&ctx);
    assert_eq!(assert_contained(&app), initial);

    type_canvas(&mut app, "a+b");
    app.document.editor.select_all();
    ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Cut],
            ..Default::default()
        },
        |ui| app.handle_canvas_keyboard(ui),
    )
    .textures_delta
    .clear();
    app.sync_render(&ctx);
    assert_eq!(assert_contained(&app), initial);

    type_canvas(&mut app, "z");
    let (generation, _) = source_request(&mut app, "", Instant::now());
    parsed(&mut app, generation, Ok(MathNode::new("math")));
    app.sync_render(&ctx);
    assert_eq!(assert_contained(&app), initial);
    assert!(app.document.editor.math().children.is_empty());
    assert!(!app
        .document
        .editor
        .math()
        .to_xml()
        .contains(PLACEHOLDER_ATTR));
}

#[test]
fn literal_square_is_content_and_missing_root_hit_region_still_uses_its_slot() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.sync_render(&ctx);
    let before = assert_contained(&app);
    app.canvas_render
        .rendered
        .as_mut()
        .unwrap()
        .preview
        .regions
        .retain(|region| !region.path.is_empty());
    assert_eq!(assert_contained(&app), before);
    assert!(app.load_math("<math><mi>□</mi></math>", None, None));
    app.sync_render(&ctx);
    assert!(app
        .canvas_render
        .rendered
        .as_ref()
        .unwrap()
        .placeholders
        .is_empty());
    assert_eq!(app.document.editor.math().to_latex(), "□");
}

#[test]
fn exterior_carets_match_enclosing_row_selection_bounds_beside_tall_structures() {
    for source in [
        "ABC",
        r"\frac{1}{2}",
        r"\dfrac{1}{2}",
        r"\sqrt{x}",
        "x^{2}",
        r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
        r"\left(\frac{1}{2}\right)",
        r"\hat{x}",
        r"\widehat{ABC}",
        r"\overline{AB}",
        r"\underline{x}",
        r"\underbrace{AB}_{n}",
    ] {
        let math = eqntide::latex::parse_latex_to_mathml(source).unwrap();
        for zoom in [1.5, 2.0, 4.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(1.25);
            let mut app = crate::app::tests::helpers::app();
            assert!(app.load_math(&math.to_xml(), None, None));
            app.persisted.zoom = zoom;
            app.sync_render(&ctx);
            let root_id = app.document.editor.root().id;
            let root_region = app.hit_region(root_id).unwrap();
            let (expected_top, expected_bottom) = app.region_vertical_band(root_id, &root_region);
            let scale = zoom * 96.0 / 72.0;
            for direction in [Move::Home, Move::End] {
                app.document.editor.move_caret(direction, false);
                let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
                assert!(
                    (caret.top() / scale - expected_top).abs() < 0.01,
                    "{source}: {caret:?} vs expected_top={expected_top}"
                );
                assert!(
                    (caret.bottom() / scale - expected_bottom).abs() < 0.01,
                    "{source}: {caret:?} vs expected_bottom={expected_bottom}"
                );
            }
        }
    }
}

#[test]
fn nested_caret_vertical_bounds_match_active_slot_selection_band() {
    for xml in [
        "<math><mi>q</mi></math>",
        "<math><mi mathvariant=\"bold\">q</mi></math>",
        "<math><mfrac><mi>q</mi><mn>2</mn></mfrac></math>",
        "<math><mfrac displaystyle=\"false\"><mi>q</mi><mn>2</mn></mfrac></math>",
        "<math><msubsup><mi>x</mi><mi>q</mi><mn>2</mn></msubsup></math>",
        "<math><msup><mi>x</mi><msup><mi>y</mi><mi>q</mi></msup></msup></math>",
        "<math><mroot><mi>x</mi><mi>q</mi></mroot></math>",
        "<math><mstyle scriptlevel=\"2\"><mi>q</mi></mstyle></math>",
        "<math><mmultiscripts><mi>x</mi><mi>q</mi><none/></mmultiscripts></math>",
        "<math><mtable><mtr><mtd><mi>q</mi></mtd></mtr></mtable></math>",
    ] {
        let ctx = egui::Context::default();
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math(xml, None, None));
        app.sync_render(&ctx);
        let stop = app
            .document
            .editor
            .canonical_stops()
            .into_iter()
            .find(|stop| app.document.editor.node(stop.node).unwrap().text == "q")
            .unwrap();
        let scale = app.persisted.zoom * 96.0 / 72.0;
        app.document.editor.set_caret(
            Caret {
                node: stop.node,
                offset: 0,
            },
            false,
        );
        app.document.editor.set_caret(
            Caret {
                node: stop.node,
                offset: 1,
            },
            true,
        );
        let selection = app.selection_rect(Pos2::ZERO, scale).unwrap();
        app.document.editor.set_caret(stop, false);
        let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
        assert!(
            (caret.top() - selection.top()).abs() < 0.01
                && (caret.bottom() - selection.bottom()).abs() < 0.01,
            "{xml}: caret={caret:?}, selection={selection:?}"
        );
    }
}

#[test]
fn placeholder_slots_are_cap_height_baseline_squares_across_zoom_and_accents() {
    let expected_height = 0.66 * CANVAS_FONT_PT;
    let expected_width = 0.74 * CANVAS_FONT_PT;
    for zoom in [1.5, 2.0, 4.0] {
        for dpi in [1.0, 1.25, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(dpi);
            let mut app = crate::app::tests::helpers::app();
            type_canvas(&mut app, "ABC+");
            app.insert_template(r"\widehat{#?}");
            app.persisted.zoom = zoom;
            app.sync_render(&ctx);

            let rendered = app.canvas_render.rendered.as_ref().unwrap();
            assert_eq!(rendered.placeholders.len(), 1);
            let slot = &rendered.placeholders[0];
            assert!((slot.width - expected_width).abs() < 0.01);
            assert!((slot.height - expected_height).abs() < 0.01);

            let letter_a = rendered
                .preview
                .regions
                .iter()
                .find(|region| region.path == [0])
                .unwrap();
            assert!(
                (slot.y + slot.height - letter_a.baseline).abs() < 0.01,
                "placeholder bottom {} must align with ABC baseline {}",
                slot.y + slot.height,
                letter_a.baseline
            );
            assert_contained(&app);
        }
    }

    // Verify dashed stroke width and corner-symmetric segments scale across zoom and ScriptScript levels.
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    assert!(app.load_math(
        "<math><msup><mi>x</mi><msup><mi>y</mi><mrow/></msup></msup></math>",
        None,
        None,
    ));
    app.sync_render(&ctx);
    let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
    let collect_stroke_widths = |target_app: &mut App| -> Vec<f32> {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 180.0))),
                ..Default::default()
            },
            |ui| {
                target_app.draw_canvas(ui);
            },
        );
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { stroke, .. }
                    if stroke.color == pal.placeholder_stroke =>
                {
                    Some(stroke.width)
                }
                _ => None,
            })
            .collect()
    };
    app.persisted.zoom = 1.5;
    let widths_small = collect_stroke_widths(&mut app);
    app.persisted.zoom = 4.0;
    let widths_large = collect_stroke_widths(&mut app);
    assert!(widths_small.len() >= 8 && widths_large.len() >= 8);
    assert!(widths_large[0] > widths_small[0]);
}

#[test]
fn placeholder_matches_uppercase_cap_height_and_square_footprint_across_script_levels() {
    struct LevelCase {
        label: &'static str,
        xml: &'static str,
        upper_path: &'static [usize],
        slot_path: &'static [usize],
        expected_h: f32,
        expected_w: f32,
    }
    let constants = eqntide::render::font::fonts().constants();
    let levels = [
        LevelCase {
            label: "display",
            xml: "<math><mi>H</mi><mo>+</mo><mrow/></math>",
            upper_path: &[0],
            slot_path: &[2],
            expected_h: 0.66 * CANVAS_FONT_PT,
            expected_w: 0.74 * CANVAS_FONT_PT,
        },
        LevelCase {
            label: "script",
            xml: "<math><msup><mi>H</mi><mi>A</mi></msup><mo>+</mo><msup><mi>H</mi><mrow/></msup></math>",
            upper_path: &[0, 1],
            slot_path: &[2, 1],
            expected_h: 0.71 * CANVAS_FONT_PT * constants.script_percent_scale_down,
            expected_w: 0.79 * CANVAS_FONT_PT * constants.script_percent_scale_down,
        },
        LevelCase {
            label: "scriptscript",
            xml: "<math><msup><mi>H</mi><msup><mi>A</mi><mi>B</mi></msup></msup><mo>+</mo><msup><mi>H</mi><msup><mi>A</mi><mrow/></msup></msup></math>",
            upper_path: &[0, 1, 1],
            slot_path: &[2, 1, 1],
            expected_h: 0.74 * CANVAS_FONT_PT * constants.script_script_percent_scale_down,
            expected_w: 0.82 * CANVAS_FONT_PT * constants.script_script_percent_scale_down,
        },
    ];

    for zoom in [1.0, 1.5, 2.0, 4.0] {
        for case in &levels {
            let ctx = egui::Context::default();
            let mut app = crate::app::tests::helpers::app();
            assert!(app.load_math(case.xml, None, None), "{}", case.label);
            app.persisted.zoom = zoom;
            app.sync_render(&ctx);

            let rendered = app.canvas_render.rendered.as_ref().unwrap();
            let slot = rendered
                .placeholders
                .iter()
                .find(|region| region.path.as_slice() == case.slot_path)
                .expect(case.label);
            let upper = rendered
                .preview
                .regions
                .iter()
                .find(|region| region.path.as_slice() == case.upper_path)
                .expect(case.label);

            assert!(
                (slot.height - case.expected_h).abs() < 0.01,
                "{} zoom={zoom}",
                case.label
            );
            assert!(
                (slot.width - case.expected_w).abs() < 0.01,
                "{} zoom={zoom}",
                case.label
            );
            assert!(
                (slot.height - upper.height).abs() < 0.1,
                "{} zoom={zoom}: slot.height={} vs upper.height={}",
                case.label,
                slot.height,
                upper.height
            );
            assert!(
                (slot.y + slot.height - upper.baseline).abs() < 0.01,
                "{} zoom={zoom}: slot bottom must rest on uppercase baseline",
                case.label
            );

            let pal = app.active_canvas_palette(ctx.theme() == egui::Theme::Dark);
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    ..Default::default()
                },
                |ui| {
                    app.draw_canvas(ui);
                },
            );
            out.textures_delta.clear();
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            let mut stroke_w = 0.0_f32;
            for clipped in &out.shapes {
                if let egui::Shape::LineSegment { points, stroke } = &clipped.shape {
                    if stroke.color == pal.placeholder_stroke {
                        stroke_w = stroke.width;
                        min_x = min_x.min(points[0].x).min(points[1].x);
                        max_x = max_x.max(points[0].x).max(points[1].x);
                        min_y = min_y.min(points[0].y).min(points[1].y);
                        max_y = max_y.max(points[0].y).max(points[1].y);
                    }
                }
            }
            assert!(stroke_w > 0.0, "{} zoom={zoom}", case.label);
            let outer_w = (max_x - min_x) + stroke_w;
            let outer_h = (max_y - min_y) + stroke_w;
            assert!(
                (outer_w - outer_h).abs() < 1e-3,
                "{} zoom={zoom}: painted outer box must be 1:1 square ({outer_w} x {outer_h})",
                case.label
            );
        }
    }
}

#[track_caller]
fn assert_contained(app: &App) -> Rect {
    let scale = app.persisted.zoom * 96.0 / 72.0;
    let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
    let path = app
        .document
        .editor
        .path(app.document.editor.caret().node)
        .unwrap();
    let slot = app
        .canvas_render
        .rendered
        .as_ref()
        .unwrap()
        .placeholders
        .iter()
        .find(|slot| {
            slot.path == path || (slot.path.starts_with(&path) && slot.path.len() == path.len() + 1)
        })
        .unwrap();
    let bounds = Rect::from_min_size(
        Pos2::new(slot.x * scale, slot.y * scale),
        Vec2::new(slot.width * scale, slot.height * scale),
    );
    assert!(
        bounds.contains_rect(caret),
        "{caret:?} must fit in {bounds:?}"
    );
    assert!(caret.top() > bounds.top() && caret.bottom() < bounds.bottom());
    let square_left = bounds.left() + (bounds.width() - bounds.height()).max(0.0) * 0.5;
    assert!(caret.left() > square_left && caret.left() - square_left <= bounds.height() * 0.35);
    assert!((caret.center().y - bounds.center().y).abs() < 0.001);
    assert!((caret.height() / bounds.height() - 0.76).abs() < 0.001);
    assert!(caret.height() > 0.0);
    caret
}
