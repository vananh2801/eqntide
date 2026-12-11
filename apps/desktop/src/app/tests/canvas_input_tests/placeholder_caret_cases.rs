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
                app.zoom = zoom;
                app.sync_render(&ctx);
                let before = app.editor.math();
                let slots = app.rendered.as_ref().unwrap().placeholders.clone();
                assert!(!slots.is_empty(), "{xml}");
                for slot in slots {
                    let mut path = slot.path.clone();
                    let node_id = loop {
                        if let Some(node_id) = app.editor.id_at_path(&path) {
                            break node_id;
                        }
                        path.pop().unwrap();
                    };
                    app.editor.set_caret(
                        Caret {
                            node: node_id,
                            offset: 0,
                        },
                        false,
                    );
                    assert_eq!(app.editor.caret().node, node_id, "{xml}");
                    let rect = assert_contained(&app);
                    let scale = zoom * 96.0 / 72.0;
                    let clicked = app
                        .hit_test_caret(rect.center(), Pos2::ZERO, scale)
                        .unwrap();
                    assert_eq!(clicked.node, node_id, "{xml}, {zoom}, {dpi}");
                    app.editor.set_caret(clicked, false);
                    app.editor.insert_text("q");
                    assert!(
                        app.editor.node(node_id).is_some_and(|node| {
                            node.text == "q" || node.children.iter().any(|child| child.text == "q")
                        }),
                        "typing must stay in slot: {xml}"
                    );
                    app.editor.undo();
                    assert_eq!(app.editor.math(), before);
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
    app.editor.insert_text("x");
    app.editor.delete(true);
    app.mark_canvas_changed();
    app.sync_render(&ctx);
    assert_eq!(assert_contained(&app), initial);
    app.editor.undo();
    assert_eq!(app.editor.math().to_latex(), "x");
    app.editor.redo();
    app.mark_canvas_changed();
    app.sync_render(&ctx);
    assert_eq!(assert_contained(&app), initial);

    type_canvas(&mut app, "a+b");
    app.editor.select_all();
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
    assert!(app.editor.math().children.is_empty());
    assert!(!app.editor.math().to_xml().contains(PLACEHOLDER_ATTR));
}

#[test]
fn literal_square_is_content_and_missing_root_hit_region_still_uses_its_slot() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.sync_render(&ctx);
    let before = assert_contained(&app);
    app.rendered
        .as_mut()
        .unwrap()
        .preview
        .regions
        .retain(|region| !region.path.is_empty());
    assert_eq!(assert_contained(&app), before);
    assert!(app.load_math("<math><mi>□</mi></math>", None, None));
    app.sync_render(&ctx);
    assert!(app.rendered.as_ref().unwrap().placeholders.is_empty());
    assert_eq!(app.editor.math().to_latex(), "□");
}

#[test]
fn standalone_carets_match_rendered_placeholder_endpoints_beside_tall_structures() {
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
            app.zoom = zoom;
            app.sync_render(&ctx);
            let baseline = app.hit_region(app.editor.root().id).unwrap().baseline;
            let scale = zoom * 96.0 / 72.0;
            let (ascent, descent) = reference_placeholder_band(CANVAS_FONT_PT);
            for direction in [Move::Home, Move::End] {
                app.editor.move_caret(direction, false);
                let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
                assert!(
                    (caret.top() / scale - baseline + ascent).abs() < 0.01,
                    "{source}: {caret:?}"
                );
                assert!(
                    (caret.bottom() / scale - baseline - descent).abs() < 0.01,
                    "{source}: {caret:?}"
                );
            }
        }
    }
}

#[test]
fn nested_caret_metrics_match_a_placeholder_in_the_same_math_style() {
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
            .editor
            .canonical_stops()
            .into_iter()
            .find(|stop| app.editor.node(stop.node).unwrap().text == "q")
            .unwrap();
        app.editor.set_caret(stop, false);
        let path = app.editor.path(stop.node).unwrap();
        let reference = MathNode::parse(&xml.replace('q', "□")).unwrap();
        let preview = eqntide::render::render_interactive(&reference, CANVAS_FONT_PT).unwrap();
        let slot = preview
            .regions
            .iter()
            .find(|region| region.path == path)
            .unwrap();
        let baseline = app.hit_region(stop.node).unwrap().baseline;
        let scale = app.zoom * 96.0 / 72.0;
        let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
        assert!(
            (caret.top() / scale - baseline - (slot.y - slot.baseline)).abs() < 0.01,
            "{xml}: caret={caret:?}, slot={slot:?}, baseline={baseline}, font={}",
            app.caret_font_pt(stop.node)
        );
        assert!(
            (caret.bottom() / scale - baseline - (slot.y + slot.height - slot.baseline)).abs()
                < 0.01,
            "{xml}: caret={caret:?}, slot={slot:?}, baseline={baseline}, font={}",
            app.caret_font_pt(stop.node)
        );
    }
}

#[track_caller]
fn assert_contained(app: &App) -> Rect {
    let scale = app.zoom * 96.0 / 72.0;
    let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
    let path = app.editor.path(app.editor.caret().node).unwrap();
    let slot = app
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
    assert!(caret.left() > bounds.left() && caret.left() - bounds.left() <= 3.51);
    assert!((caret.center().y - bounds.center().y).abs() < 0.001);
    assert!((caret.height() / bounds.height() - 0.76).abs() < 0.001);
    assert!(caret.height() > 0.0);
    caret
}
