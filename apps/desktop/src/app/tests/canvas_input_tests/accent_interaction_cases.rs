use super::*;
use crate::theme::ThemeTokens;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

fn load_accent_formula(app: &mut App, latex: &str, zoom: f32) {
    app.office.bridge_ready = true;
    let math = eqntide::latex::parse_latex_to_mathml(latex).expect("formula parses");
    assert!(app.load_math(&math.to_xml(), Some(latex), None));
    app.persisted.zoom = zoom;
    app.persisted.caret_underline = true;
    app.gpu_profile = GpuProfile::Software;
    app.canvas_render.render_key += 1;
}

fn find_canvas_origin_and_scale(app: &App, output: &egui::FullOutput) -> (Pos2, f32) {
    let scale = app.persisted.zoom * 96.0 / 72.0;
    let texture_id = app
        .canvas_render
        .texture
        .as_ref()
        .expect("equation texture")
        .id();
    let origin = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape
                    .brush
                    .as_ref()
                    .is_some_and(|brush| brush.fill_texture_id == texture_id) =>
            {
                Some(shape.rect.min)
            }
            egui::Shape::Mesh(mesh) if mesh.texture_id == texture_id => {
                Some(mesh.calc_bounds().min)
            }
            _ => None,
        })
        .expect("painted equation texture shape");
    (origin, scale)
}

fn focus_canvas_and_render(
    ctx: &egui::Context,
    app: &mut App,
    ppp: f32,
    events: Vec<egui::Event>,
    use_draw_ui: bool,
) -> egui::FullOutput {
    ctx.set_pixels_per_point(ppp);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::from(MIN_WINDOW_SIZE))),
        focused: true,
        events,
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        ui.memory_mut(|mem| mem.request_focus(App::editor_focus_id(StartupFocus::Canvas)));
        if use_draw_ui {
            app.draw_ui(ui);
        } else {
            app.draw_canvas(ui);
        }
    })
}

fn extract_caret_and_underline(
    output: &egui::FullOutput,
    caret_color: Color32,
) -> (Option<[Pos2; 2]>, Option<[Pos2; 2]>) {
    let mut vertical = None;
    let mut horizontal = None;
    for clipped in &output.shapes {
        if let egui::Shape::LineSegment { points, stroke } = &clipped.shape {
            if stroke.color == caret_color && (stroke.width - 1.5).abs() < 0.01 {
                if (points[0].x - points[1].x).abs() < 0.01
                    && (points[0].y - points[1].y).abs() > 2.0
                {
                    vertical = Some(*points);
                } else if (points[0].y - points[1].y).abs() < 0.01
                    && (points[0].x - points[1].x).abs() > 1.0
                {
                    horizontal = Some(*points);
                }
            }
        }
    }
    (vertical, horizontal)
}

fn extract_selection_rects(output: &egui::FullOutput, selection_bg: Color32) -> Vec<Rect> {
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == selection_bg => Some(shape.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn accented_expressions_align_caret_underline_selection_and_hit_testing_across_zooms_and_dpi() {
    let expressions = [
        r"\frac{\hat{x}}{\widehat{AB}}",
        r"\vec{F}_{12}",
        r"\hat{x}^2",
        r"\widehat{ABC}",
        r"\overrightarrow{AB}",
        r"\dot{\vec{r}}",
    ];
    let zooms = [1.0_f32, 1.5, 2.0, 3.0];
    let scales = [1.0_f32, 1.25, 1.5, 2.0];

    for latex in expressions {
        for zoom in zooms {
            // UI footer slider clamps zoom to ZOOM_RANGE (1.5..=4.0), so test 1.0 directly via draw_canvas.
            let use_draw_ui = zoom >= *crate::settings::ZOOM_RANGE.start();
            for ppp in scales {
                let ctx = egui::Context::default();
                ThemeTokens::apply_style(&ctx);
                ctx.set_theme(egui::Theme::Light);
                let mut app = crate::app::tests::helpers::app();
                load_accent_formula(&mut app, latex, zoom);

                let pal = app.active_canvas_palette(false);
                // Warm up two frames so canvas focus and texture upload settle.
                let mut first_out =
                    focus_canvas_and_render(&ctx, &mut app, ppp, vec![], use_draw_ui);
                first_out.textures_delta.clear();
                let (origin, scale) = find_canvas_origin_and_scale(&app, &first_out);

                let first_region = app
                    .canvas_render
                    .rendered
                    .as_ref()
                    .unwrap()
                    .preview
                    .regions
                    .iter()
                    .find(|region| !region.path.is_empty())
                    .expect("at least one non-root region")
                    .clone();
                let click_center = origin
                    + Vec2::new(
                        (first_region.x + first_region.width * 0.5) * scale,
                        (first_region.y + first_region.height * 0.5) * scale,
                    );
                let mut settled = focus_canvas_and_render(
                    &ctx,
                    &mut app,
                    ppp,
                    click_events(click_center),
                    use_draw_ui,
                );
                settled.textures_delta.clear();

                // Verify texture density matches target physical display pixels (clamped by min raster scale 0.25).
                let tex = app.canvas_render.texture.as_ref().unwrap();
                let rendered = app.canvas_render.rendered.as_ref().unwrap();
                let eff_raster_scale = (scale * ppp / eqntide::render::PX_PER_PT).clamp(0.25, 4.0);
                let expected_w = rendered.preview.preview.width_pt
                    * eqntide::render::PX_PER_PT
                    * eff_raster_scale;
                let expected_h = rendered.preview.preview.height_pt
                    * eqntide::render::PX_PER_PT
                    * eff_raster_scale;
                assert!(
                    (tex.size()[0] as f32 - expected_w).abs() <= 2.0
                        && (tex.size()[1] as f32 - expected_h).abs() <= 2.0,
                    "{latex} zoom={zoom} ppp={ppp}: texture {:?} != expected ({expected_w}, {expected_h}), width_pt={} height_pt={} scale={scale} rendered_raster_scale={:?} ctx_ppp={}",
                    tex.size(),
                    rendered.preview.preview.width_pt,
                    rendered.preview.preview.height_pt,
                    app.canvas_render.rendered_raster_scale,
                    ctx.pixels_per_point()
                );

                // Navigate to the first leaf slot inside the formula and check caret + underline.
                app.document.editor.move_caret(Move::Home, false);
                app.document.editor.move_caret(Move::Right, false);
                let mut caret_out =
                    focus_canvas_and_render(&ctx, &mut app, ppp, vec![], use_draw_ui);
                caret_out.textures_delta.clear();
                let (origin, scale) = find_canvas_origin_and_scale(&app, &caret_out);
                let expected_caret = app.caret_rect(origin, scale).expect("caret rect");
                let expected_underline = app
                    .caret_underline_span(origin, scale, expected_caret.left())
                    .expect("underline span");
                let (painted_caret, painted_underline) =
                    extract_caret_and_underline(&caret_out, pal.caret);
                let painted_caret = painted_caret.expect("painted vertical caret");
                let painted_underline = painted_underline.expect("painted active-region underline");
                let tol = 1.0 / ppp + 0.05;
                assert!(
                    (painted_caret[0].x - expected_caret.left()).abs() <= tol
                        && (painted_caret[0].y - expected_caret.top()).abs() <= tol
                        && (painted_caret[1].y - expected_caret.bottom()).abs() <= tol,
                    "{latex} zoom={zoom} ppp={ppp}: painted caret {painted_caret:?} drifted from {expected_caret:?}"
                );
                assert!(
                    (painted_underline[0].x - expected_underline.0).abs() <= tol
                        && (painted_underline[1].x - expected_underline.1).abs() <= tol
                        && (painted_underline[0].y - painted_caret[1].y).abs() <= tol,
                    "{latex} zoom={zoom} ppp={ppp}: painted underline {painted_underline:?} drifted from {expected_underline:?}"
                );

                // Partial selection inside the active slot (Shift+Right) paints selection rect
                // and suppresses active-region underline.
                let mut sel_key_out = focus_canvas_and_render(
                    &ctx,
                    &mut app,
                    ppp,
                    vec![egui::Event::Key {
                        key: egui::Key::ArrowRight,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::SHIFT,
                    }],
                    use_draw_ui,
                );
                sel_key_out.textures_delta.clear();
                let mut sel_out = focus_canvas_and_render(&ctx, &mut app, ppp, vec![], use_draw_ui);
                sel_out.textures_delta.clear();
                let expected_sel = app.selection_rect(origin, scale).expect("selection rect");
                let sel_rects = extract_selection_rects(&sel_out, pal.selection_bg);
                assert!(
                    sel_rects.iter().any(|rect| {
                        (rect.left() - expected_sel.left()).abs() < 0.05
                            && (rect.right() - expected_sel.right()).abs() < 0.05
                            && (rect.top() - expected_sel.top()).abs() < 0.05
                            && (rect.bottom() - expected_sel.bottom()).abs() < 0.05
                    }),
                    "{latex} zoom={zoom} ppp={ppp}: missing painted selection rect matching {expected_sel:?} in {sel_rects:?}"
                );
                let (_, sel_underline) = extract_caret_and_underline(&sel_out, pal.caret);
                assert!(
                    sel_underline.is_none(),
                    "{latex}: underline must hide while selection is active"
                );
                let _ = settled;
            }
        }
    }
}

#[test]
fn partial_and_full_selection_plus_slot_navigation_and_click_hit_testing_for_accented_forms() {
    let ctx = egui::Context::default();
    ctx.set_theme(egui::Theme::Light);

    // 1. Accented fraction: \frac{\hat{x}}{\widehat{AB}}
    {
        let mut app = crate::app::tests::helpers::app();
        load_accent_formula(&mut app, r"\frac{\hat{x}}{\widehat{AB}}", 1.5);
        let mut out = focus_canvas_and_render(&ctx, &mut app, 1.25, vec![], true);
        out.textures_delta.clear();
        let (origin, scale) = find_canvas_origin_and_scale(&app, &out);

        let (frac_id, num_mover_id, x_id, den_mover_id, ab_row_id, a_id, b_id) = {
            let frac = &app.document.editor.root().children[0];
            let num_mover = &frac.children[0];
            let x_node = &num_mover.children[0];
            let den_mover = &frac.children[1];
            let ab_row = &den_mover.children[0];
            (
                frac.id,
                num_mover.id,
                x_node.id,
                den_mover.id,
                ab_row.id,
                ab_row.children[0].id,
                ab_row.children[1].id,
            )
        };

        // Caret inside \hat{x} stays within x's band (below hat) and underlines only x.
        app.document.editor.set_caret(
            Caret {
                node: x_id,
                offset: 0,
            },
            false,
        );
        let x_caret = app.caret_rect(origin, scale).unwrap();
        let num_region = app.hit_region(num_mover_id).unwrap();
        assert!(
            x_caret.top() > origin.y + num_region.y * scale + 0.5,
            "caret top {} inside \\hat{{x}} must clear hat top {}",
            x_caret.top(),
            origin.y + num_region.y * scale
        );
        let x_under = app
            .caret_underline_span(origin, scale, x_caret.left())
            .unwrap();
        let x_region = app.hit_region(x_id).unwrap();
        assert!((x_under.0 - (origin.x + x_region.x * scale)).abs() < 0.05);
        assert!((x_under.1 - (origin.x + (x_region.x + x_region.width) * scale)).abs() < 0.05);

        // Down arrow moves from \hat{x} into \widehat{AB}; Up returns to \hat{x}.
        app.move_caret_vertically(true, false);
        let after_down = app.document.editor.caret().node;
        assert!(
            after_down == a_id || after_down == b_id,
            "ArrowDown from \\hat{{x}} should enter AB base, got {after_down}"
        );
        let ab_caret = app.caret_rect(origin, scale).unwrap();
        let ab_under = app
            .caret_underline_span(origin, scale, ab_caret.left())
            .unwrap();
        let ab_region = app.hit_region(ab_row_id).unwrap();
        assert!((ab_under.0 - (origin.x + ab_region.x * scale)).abs() < 0.05);
        assert!((ab_under.1 - (origin.x + (ab_region.x + ab_region.width) * scale)).abs() < 0.05);

        app.move_caret_vertically(false, false);
        assert_eq!(app.document.editor.caret().node, x_id);

        // Partial selection of A inside \widehat{AB} covers only A, not B or hat.
        app.document.editor.set_caret(
            Caret {
                node: a_id,
                offset: 0,
            },
            false,
        );
        app.document.editor.move_caret(Move::Right, true);
        let partial_a = app.selection_rect(origin, scale).unwrap();
        let a_region = app.hit_region(a_id).unwrap();
        let den_region = app.hit_region(den_mover_id).unwrap();
        assert!(
            (partial_a.right() - (origin.x + (a_region.x + a_region.width) * scale)).abs() < 0.05
        );
        assert!(partial_a.top() > origin.y + den_region.y * scale + 0.5);

        // Full selection of fraction covers numerator hat through denominator base.
        app.document.editor.select_node(frac_id);
        let full_frac = app.selection_rect(origin, scale).unwrap();
        let frac_region = app.hit_region(frac_id).unwrap();
        assert!(full_frac.top() <= origin.y + num_region.y * scale + 0.05);
        assert!(full_frac.height() >= frac_region.height * scale - 0.5);

        // Click hit-testing on x, A (left/right), and B (right).
        let click_x = origin
            + Vec2::new(
                (x_region.x + x_region.width * 0.25) * scale,
                (x_region.y + x_region.height * 0.5) * scale,
            );
        assert_eq!(
            app.hit_test_caret(click_x, origin, scale),
            Some(Caret {
                node: x_id,
                offset: 0
            })
        );
        let b_region = app.hit_region(b_id).unwrap();
        let click_b_right = origin
            + Vec2::new(
                (b_region.x + b_region.width * 0.85) * scale,
                (b_region.y + b_region.height * 0.5) * scale,
            );
        assert_eq!(
            app.hit_test_caret(click_b_right, origin, scale),
            Some(Caret {
                node: b_id,
                offset: 1
            })
        );
    }

    // 2. Scripted accents: \vec{F}_{12} and \hat{x}^2
    {
        let mut app = crate::app::tests::helpers::app();
        load_accent_formula(&mut app, r"\vec{F}_{12}", 2.0);
        let mut out = focus_canvas_and_render(&ctx, &mut app, 1.5, vec![], true);
        out.textures_delta.clear();
        let (origin, scale) = find_canvas_origin_and_scale(&app, &out);

        let (root_id, msub_id, vec_mover_id, f_id, sub_id) = {
            let root = app.document.editor.root();
            let msub = &root.children[0];
            let vec_mover = &msub.children[0];
            (
                root.id,
                msub.id,
                vec_mover.id,
                vec_mover.children[0].id,
                msub.children[1].id,
            )
        };

        // Child-to-parent slot navigation: Home -> inside F -> inside 12 -> End.
        app.document.editor.move_caret(Move::Home, false);
        assert_eq!(app.document.editor.caret().node, root_id);
        app.document.editor.move_caret(Move::Right, false);
        assert_eq!(app.document.editor.caret().node, f_id);
        app.document.editor.move_caret(Move::Right, false);
        app.document.editor.move_caret(Move::Right, false);
        assert_eq!(app.document.editor.caret().node, sub_id);

        // Partial selection of '1' in '12' covers only the first digit at Script scale.
        app.document.editor.set_caret(
            Caret {
                node: sub_id,
                offset: 0,
            },
            false,
        );
        app.document.editor.move_caret(Move::Right, true);
        let partial_1 = app.selection_rect(origin, scale).unwrap();
        let sub_region = app.hit_region(sub_id).unwrap();
        assert!(partial_1.width() < sub_region.width * scale * 0.75);
        assert!((partial_1.left() - (origin.x + sub_region.x * scale)).abs() < 0.05);

        // Full selection of \vec{F}_{12} spans arrow + F + 12.
        app.document.editor.select_node(msub_id);
        let full_msub = app.selection_rect(origin, scale).unwrap();
        let f_region = app.hit_region(f_id).unwrap();
        let vec_region = app.hit_region(vec_mover_id).unwrap();
        assert!(full_msub.top() <= origin.y + vec_region.y * scale + 0.05);
        assert!(full_msub.right() >= origin.x + (sub_region.x + sub_region.width) * scale - 0.5);
        assert!(full_msub.height() > f_region.height * scale);

        // Click on F vs '12' middle.
        let click_f = origin
            + Vec2::new(
                (f_region.x + f_region.width * 0.8) * scale,
                (f_region.y + f_region.height * 0.5) * scale,
            );
        assert_eq!(
            app.hit_test_caret(click_f, origin, scale),
            Some(Caret {
                node: f_id,
                offset: 1
            })
        );
        let click_12_mid = origin
            + Vec2::new(
                sub_region.carets[1] * scale,
                (sub_region.y + sub_region.height * 0.5) * scale,
            );
        assert_eq!(
            app.hit_test_caret(click_12_mid, origin, scale),
            Some(Caret {
                node: sub_id,
                offset: 1
            })
        );
    }

    // 3. Scripted hat: \hat{x}^2
    {
        let mut app = crate::app::tests::helpers::app();
        load_accent_formula(&mut app, r"\hat{x}^2", 1.5);
        let mut out = focus_canvas_and_render(&ctx, &mut app, 1.25, vec![], true);
        out.textures_delta.clear();
        let (origin, scale) = find_canvas_origin_and_scale(&app, &out);

        let (x_id, sup_id) = {
            let msup = &app.document.editor.root().children[0];
            (msup.children[0].children[0].id, msup.children[1].id)
        };

        app.document.editor.set_caret(
            Caret {
                node: x_id,
                offset: 1,
            },
            false,
        );
        let x_caret = app.caret_rect(origin, scale).unwrap();
        app.move_caret_vertically(false, false);
        assert_eq!(app.document.editor.caret().node, sup_id);
        let sup_caret = app.caret_rect(origin, scale).unwrap();
        assert!(
            sup_caret.height() < x_caret.height(),
            "superscript caret height {} should be smaller than base caret {}",
            sup_caret.height(),
            x_caret.height()
        );
        app.move_caret_vertically(true, false);
        assert_eq!(app.document.editor.caret().node, x_id);
    }

    // 4. Nested accent: \dot{\vec{r}}
    {
        let mut app = crate::app::tests::helpers::app();
        load_accent_formula(&mut app, r"\dot{\vec{r}}", 2.0);
        let mut out = focus_canvas_and_render(&ctx, &mut app, 1.5, vec![], true);
        out.textures_delta.clear();
        let (origin, scale) = find_canvas_origin_and_scale(&app, &out);

        let (root_id, outer_mover_id, inner_mover_id, r_id) = {
            let root = app.document.editor.root();
            let outer_mover = &root.children[0];
            let inner_mover = &outer_mover.children[0];
            (
                root.id,
                outer_mover.id,
                inner_mover.id,
                inner_mover.children[0].id,
            )
        };
        let outer_region = app.hit_region(outer_mover_id).unwrap();
        let inner_region = app.hit_region(inner_mover_id).unwrap();
        let r_region = app.hit_region(r_id).unwrap();

        // Caret inside r stays strictly within r's content band (below both dot and arrow).
        app.document.editor.move_caret(Move::Home, false);
        app.document.editor.move_caret(Move::Right, false);
        assert_eq!(app.document.editor.caret().node, r_id);
        let r_caret = app.caret_rect(origin, scale).unwrap();
        assert!(r_caret.top() > origin.y + inner_region.y * scale + 0.5);
        assert!(r_caret.top() > origin.y + outer_region.y * scale + 1.0);
        let r_under = app
            .caret_underline_span(origin, scale, r_caret.left())
            .unwrap();
        assert!((r_under.0 - (origin.x + r_region.x * scale)).abs() < 0.05);
        assert!((r_under.1 - (origin.x + (r_region.x + r_region.width) * scale)).abs() < 0.05);

        // Partial selection of r excludes both inner arrow and outer dot.
        app.document.editor.move_caret(Move::Right, true);
        let partial_r = app.selection_rect(origin, scale).unwrap();
        assert!(partial_r.top() > origin.y + inner_region.y * scale + 0.5);

        // Full selection of \dot{\vec{r}} encompasses both outer dot and r.
        app.document.editor.select_node(outer_mover_id);
        let full_nested = app.selection_rect(origin, scale).unwrap();
        assert!(full_nested.top() <= origin.y + outer_region.y * scale + 0.05);

        // Clicking on stacked dot/arrow above r still resolves inside r (nearest canonical stop).
        let click_above = origin
            + Vec2::new(
                (outer_region.x + outer_region.width * 0.5) * scale,
                (outer_region.y + 1.0) * scale,
            );
        let hit_above = app.hit_test_caret(click_above, origin, scale).unwrap();
        assert_eq!(hit_above.node, r_id);

        // Child-to-parent exit via ArrowRight reaches root end.
        app.document.editor.set_caret(
            Caret {
                node: r_id,
                offset: 1,
            },
            false,
        );
        app.document.editor.move_caret(Move::Right, false);
        assert_eq!(app.document.editor.caret().node, root_id);
    }

    // 5. Wide accents: \widehat{ABC} and \overrightarrow{AB}
    for (latex, expected_len) in [(r"\widehat{ABC}", 3usize), (r"\overrightarrow{AB}", 2usize)] {
        let mut app = crate::app::tests::helpers::app();
        load_accent_formula(&mut app, latex, 2.0);
        let mut out = focus_canvas_and_render(&ctx, &mut app, 1.25, vec![], true);
        out.textures_delta.clear();
        let (origin, scale) = find_canvas_origin_and_scale(&app, &out);

        let (root_id, mover_id, row_id, first_id, last_id) = {
            let root = app.document.editor.root();
            let mover = &root.children[0];
            let base_row = &mover.children[0];
            assert_eq!(base_row.children.len(), expected_len);
            (
                root.id,
                mover.id,
                base_row.id,
                base_row.children[0].id,
                base_row.children[expected_len - 1].id,
            )
        };
        let mover_region = app.hit_region(mover_id).unwrap();
        let row_region = app.hit_region(row_id).unwrap();
        let first_region = app.hit_region(first_id).unwrap();
        let last_region = app.hit_region(last_id).unwrap();

        // Caret inside base spans 100% of base content band and underlines entire base row.
        app.document.editor.set_caret(
            Caret {
                node: first_id,
                offset: 0,
            },
            false,
        );
        let caret = app.caret_rect(origin, scale).unwrap();
        let underline = app
            .caret_underline_span(origin, scale, caret.left())
            .unwrap();
        assert!(caret.top() > origin.y + mover_region.y * scale + 0.5);
        assert!((underline.0 - (origin.x + row_region.x * scale)).abs() < 0.05);
        assert!(
            (underline.1 - (origin.x + (row_region.x + row_region.width) * scale)).abs() < 0.05
        );

        // Partial selection of first character excludes decoration and trailing characters.
        app.document.editor.move_caret(Move::Right, true);
        let partial = app.selection_rect(origin, scale).unwrap();
        assert!(partial.top() > origin.y + mover_region.y * scale + 0.5);
        assert!(
            (partial.right() - (origin.x + (first_region.x + first_region.width) * scale)).abs()
                < 0.05
        );

        // Full selection encompasses the wide over-accent and all characters.
        app.document.editor.select_node(mover_id);
        let full = app.selection_rect(origin, scale).unwrap();
        assert!(full.top() <= origin.y + mover_region.y * scale + 0.05);

        // Click hit-testing on last character right half and child-to-parent exit.
        let click_last = origin
            + Vec2::new(
                (last_region.x + last_region.width * 0.8) * scale,
                (last_region.y + last_region.height * 0.5) * scale,
            );
        assert_eq!(
            app.hit_test_caret(click_last, origin, scale),
            Some(Caret {
                node: last_id,
                offset: 1
            })
        );
        app.document.editor.set_caret(
            Caret {
                node: last_id,
                offset: 1,
            },
            false,
        );
        app.document.editor.move_caret(Move::Right, false);
        assert_eq!(app.document.editor.caret().node, root_id);
    }

    // Also render real software-backend pixels across zoom=200% and dpi=1.25x to verify no panics,
    // and optionally export visual screenshots when EQNTIDE_ACCENT_CAPTURE_DIR is set.
    let capture_dir = std::env::var("EQNTIDE_ACCENT_CAPTURE_DIR").ok();
    let shots: [(&str, &str, &str, f32, f32, usize, bool); 4] = [
        (
            "p10_canvas_150_dpi100_caret_underline.png",
            "FractionsAndRadicals",
            r"\frac{\hat{x}}{\widehat{AB}}+\vec{F}_{12}+\hat{x}^2+\dot{\vec{r}}",
            1.5,
            1.0,
            2,
            false,
        ),
        (
            "p10_canvas_200_dpi125_partial_selection.png",
            "FractionsAndRadicals",
            r"\widehat{ABC}+\overrightarrow{AB}+\vec{F}_{12}",
            2.0,
            1.25,
            1,
            true,
        ),
        (
            "p10_canvas_300_dpi150_nested_accent.png",
            "FractionsAndRadicals",
            r"\dot{\vec{r}}+\widetilde{ABC}+\overleftrightarrow{AB}",
            3.0,
            1.5,
            1,
            false,
        ),
        (
            "p10_palette_accents_vs_canvas.png",
            "AccentsAndBars",
            r"\hat{x}+\tilde{x}+\vec{x}+\bar{x}+\dot{\vec{r}}+\widehat{ABC}+\widetilde{ABC}",
            2.0,
            1.0,
            1,
            false,
        ),
    ];
    for (filename, category, latex, zoom, ppp, steps_right, select_one) in shots {
        let shot_ctx = egui::Context::default();
        ThemeTokens::apply_style(&shot_ctx);
        shot_ctx.set_theme(egui::Theme::Light);
        let mut app = crate::app::tests::helpers::app();
        load_accent_formula(&mut app, latex, zoom);
        app.persisted.category = category.into();
        let width = (MIN_WINDOW_SIZE[0] * ppp).round() as usize;
        let height = (MIN_WINDOW_SIZE[1] * ppp).round() as usize;
        let mut pixels = vec![[0_u8; 4]; width * height];
        let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
        // Warm up UI and palette textures into the software renderer.
        for _ in 0..2 {
            let mut warmup = focus_canvas_and_render(&shot_ctx, &mut app, ppp, vec![], true);
            let warmup_prims = shot_ctx.tessellate(warmup.shapes, warmup.pixels_per_point);
            renderer.render(
                &mut BufferMutRef::new(&mut pixels, width, height),
                &warmup_prims,
                &warmup.textures_delta,
                warmup.pixels_per_point,
            );
            warmup.textures_delta.clear();
        }
        app.document.editor.move_caret(Move::Home, false);
        for _ in 0..steps_right {
            app.document.editor.move_caret(Move::Right, false);
        }
        if select_one {
            app.document.editor.move_caret(Move::Right, true);
        }
        let mut output = focus_canvas_and_render(&shot_ctx, &mut app, ppp, vec![], true);
        let primitives = shot_ctx.tessellate(output.shapes, output.pixels_per_point);
        renderer.render(
            &mut BufferMutRef::new(&mut pixels, width, height),
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
        );
        output.textures_delta.clear();
        assert!(pixels.iter().any(|px| *px != [0, 0, 0, 0]));
        if let Some(dir) = &capture_dir {
            let out_dir = std::path::Path::new(dir);
            std::fs::create_dir_all(out_dir).unwrap();
            let raw: Vec<u8> = pixels.into_iter().flatten().collect();
            let img = image::RgbaImage::from_raw(width as u32, height as u32, raw).unwrap();
            img.save(out_dir.join(filename)).unwrap();
        }
    }
}
