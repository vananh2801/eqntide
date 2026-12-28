use super::*;

#[test]
fn accent_base_caret_uses_shared_content_bounds_and_resizes_with_content() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    let mut heights = Vec::new();
    for content in [
        "<mi>a</mi><mi>b</mi>",
        "<mi>a</mi><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>b</mi>",
        "<mi>a</mi><mi>b</mi>",
    ] {
        let xml = format!("<math><mover accent=\"true\"><mrow>{content}</mrow><mo stretchy=\"true\">^</mo></mover></math>");
        assert!(app.load_math(&xml, None, None));
        app.sync_render(&ctx);
        let base = &app.document.editor.root().children[0].children[0];
        let base_id = base.id;
        let base_region = app.hit_region(base_id).unwrap();
        let leading = base.children.first().unwrap().id;
        let trailing = base.children.last().unwrap().id;
        let scale = app.persisted.zoom * 96.0 / 72.0;
        let mut rectangles = Vec::new();
        for node in [leading, trailing] {
            app.document
                .editor
                .set_caret(Caret { node, offset: 1 }, false);
            let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
            let (expected_top, expected_bottom) = app.region_vertical_band(base_id, &base_region);
            assert!((caret.top() - expected_top * scale).abs() < 0.01);
            assert!((caret.bottom() - expected_bottom * scale).abs() < 0.01);
            rectangles.push(caret);
        }
        assert_eq!(rectangles[0].top(), rectangles[1].top());
        assert_eq!(rectangles[0].bottom(), rectangles[1].bottom());
        heights.push(rectangles[0].height());
    }
    assert!(heights[1] > heights[0] * 1.5);
    assert_eq!(heights[0], heights[2]);
}

#[test]
fn multi_character_accent_base_has_one_caret_height_at_every_offset() {
    let ctx = egui::Context::default();
    for tag in ["mover", "munder"] {
        let xml = format!("<math><{tag}><mi>ab</mi><mo>^</mo></{tag}></math>");
        let mut app = crate::app::tests::helpers::app();
        assert!(app.load_math(&xml, None, None));
        app.sync_render(&ctx);
        let token = app.document.editor.root().children[0].children[0].id;
        let mut bands = Vec::new();
        for offset in 0..=2 {
            app.document.editor.set_caret(
                Caret {
                    node: token,
                    offset,
                },
                false,
            );
            let caret = app
                .caret_rect(Pos2::ZERO, app.persisted.zoom * 96.0 / 72.0)
                .unwrap();
            bands.push((caret.top(), caret.bottom()));
        }
        assert_eq!(bands[0], bands[1]);
        assert_eq!(bands[1], bands[2]);
    }
}

#[test]
fn fraction_slots_inside_a_hat_keep_their_local_caret_geometry() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    let xml = "<math><mover accent=\"true\"><mfrac><mi>a</mi><mi>b</mi></mfrac><mo stretchy=\"true\">^</mo></mover></math>";
    assert!(app.load_math(xml, None, None));
    app.sync_render(&ctx);
    let numerator = app.document.editor.root().children[0].children[0].children[0].id;
    let denominator = app.document.editor.root().children[0].children[0].children[1].id;
    let scale = app.persisted.zoom * 96.0 / 72.0;
    for node in [numerator, denominator] {
        app.document
            .editor
            .set_caret(Caret { node, offset: 1 }, false);
        let region = app.hit_region(node).unwrap();
        let caret = app.caret_rect(Pos2::ZERO, scale).unwrap();
        let (expected_top, expected_bottom) = app.region_vertical_band(node, &region);
        assert!((caret.top() - expected_top * scale).abs() < 0.01);
        assert!((caret.bottom() - expected_bottom * scale).abs() < 0.01);
    }
}
