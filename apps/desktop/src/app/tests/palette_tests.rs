use super::{super::*, helpers::click_events};
use crate::palette;
use crate::theme;

fn frame(
    ctx: &egui::Context,
    app: &mut App,
    width: f32,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 560.0),
            )),
            events,
            ..Default::default()
        },
        |ui| app.draw_palette(ui),
    );
    output.textures_delta.clear();
    output
}

fn tile(output: &egui::FullOutput, app: &App, source: &str) -> (Rect, Rect) {
    let atlas = app.palette.palette_atlas.as_ref().expect("palette atlas");
    let uv = atlas.entries[source].uv;
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.brush.as_ref().is_some_and(|brush| {
                    brush.fill_texture_id == atlas.texture.id() && brush.uv == uv
                }) =>
            {
                Some((shape.rect, clipped.clip_rect))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing palette tile {source}"))
}

fn button_rect_at(output: &egui::FullOutput, pos: egui::Pos2) -> Rect {
    output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.brush.is_none()
                    && shape.rect.contains(pos)
                    && shape.rect.height() <= 45.0 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing button rect at {pos:?}"))
}

fn text_button_rect(output: &egui::FullOutput, label: &str) -> Rect {
    let pos = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) if text_shape.galley.text() == label => {
                Some(text_shape.pos + text_shape.galley.size() * 0.5)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing button label {label}"));
    button_rect_at(output, pos)
}

fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn directional_integral_tiles_insert_the_operator_and_limit_their_icon_depicts() {
    let width = MIN_WINDOW_SIZE[0];
    for (command, glyph) in [(r"\varointclockwise", "∲"), (r"\ointctrclockwise", "∳")] {
        for (suffix, limit_tag) in [
            ("", None),
            (r"\nolimits_{#?} #?", Some("msub")),
            (r"\limits_{#?} #?", Some("munder")),
        ] {
            let source = format!("{command}{suffix}");
            let ctx = egui::Context::default();
            let mut app = crate::app::tests::helpers::app();
            app.persisted.category = "Integrals".into();
            let output = frame(&ctx, &mut app, width, vec![]);
            let (icon, clip) = tile(&output, &app, &source);
            assert!(clip.contains(icon.center()));
            let _ = frame(&ctx, &mut app, width, click_events(icon.center()));

            let math = app.document.editor.math();
            let entry = &math.children[0];
            let operator = if let Some(tag) = limit_tag {
                let script = if entry.tag == "mrow" {
                    &entry.children[0]
                } else {
                    entry
                };
                assert_eq!(script.tag, tag, "{source}");
                &script.children[0]
            } else {
                entry
            };
            assert_eq!(
                (operator.tag.as_str(), operator.text.as_str()),
                ("mo", glyph)
            );
        }
    }
}

#[test]
fn palette_fills_columns_in_catalog_order() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
    let items = palette::items_for_ui_group(&app.persisted.category);

    let check_first_four = |out: &egui::FullOutput, app: &App, sources: [&str; 4]| {
        let [first, second, third, fourth] =
            sources.map(|source| tile(out, app, source).0.center());
        let row_stride = PALETTE_BUTTON_SIZE.y + PALETTE_GAP;
        let column_stride = PALETTE_BUTTON_SIZE.x + PALETTE_GAP;
        assert_eq!(second - first, Vec2::new(0.0, row_stride));
        assert_eq!(third - first, Vec2::new(0.0, 2.0 * row_stride));
        assert_eq!(fourth - first, Vec2::new(column_stride, 0.0));
    };

    for width in [240.0, MIN_WINDOW_SIZE[0]] {
        let out = frame(&ctx, &mut app, width, vec![]);
        check_first_four(&out, &app, std::array::from_fn(|index| items[index].2));
    }
    let out = frame(&ctx, &mut app, 1400.0, vec![]);
    let origin = button_rect_at(&out, tile(&out, &app, items[0].2).0.center());
    let last_tile = button_rect_at(
        &out,
        tile(&out, &app, items.last().expect("matrix items").2)
            .0
            .center(),
    );
    let row1_tile = button_rect_at(&out, tile(&out, &app, items[1].2).0.center());
    let row2_tile = button_rect_at(&out, tile(&out, &app, items[2].2).0.center());
    assert!(app.ui_icon_texture_id("dots").is_none());
    let custom_matrix = text_button_rect(&out, "Custom");
    assert_eq!(custom_matrix.top(), origin.top());
    assert_eq!(custom_matrix.bottom(), origin.bottom());
    assert_eq!(custom_matrix.left() - last_tile.right(), theme::SPACE_LG);
    assert_eq!(custom_matrix.height(), PALETTE_BUTTON_SIZE.y);

    let plus_row = text_button_rect(&out, "+ row");
    let minus_row = text_button_rect(&out, "− row");
    let plus_col = text_button_rect(&out, "+ col");
    let minus_col = text_button_rect(&out, "− col");
    assert_eq!(plus_row.left(), custom_matrix.left());
    assert_eq!(plus_row.top() - custom_matrix.bottom(), PALETTE_GAP);
    assert_eq!(plus_row.top(), row1_tile.top());
    assert_eq!(plus_row.bottom(), row1_tile.bottom());
    assert_eq!(plus_row.height(), PALETTE_BUTTON_SIZE.y);
    assert_eq!(minus_row.top(), plus_row.top());
    assert_eq!(minus_row.height(), PALETTE_BUTTON_SIZE.y);
    assert_eq!(minus_row.right(), custom_matrix.right());
    assert_eq!(plus_col.left(), custom_matrix.left());
    assert_eq!(plus_col.top() - plus_row.bottom(), PALETTE_GAP);
    assert_eq!(plus_col.top(), row2_tile.top());
    assert_eq!(plus_col.bottom(), row2_tile.bottom());
    assert_eq!(plus_col.height(), PALETTE_BUTTON_SIZE.y);
    assert_eq!(minus_col.top(), plus_col.top());
    assert_eq!(minus_col.height(), PALETTE_BUTTON_SIZE.y);
    assert_eq!(minus_col.right(), custom_matrix.right());
}

#[test]
fn matrix_tool_block_edits_active_matrix_from_trailing_palette_column() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
    let width = 1400.0;
    let out = frame(&ctx, &mut app, width, vec![]);
    let two_by_two = tile(
        &out,
        &app,
        r"\begin{matrix} #? & #? \\ #? & #? \end{matrix}",
    )
    .0
    .center();
    let _ = frame(&ctx, &mut app, width, click_events(two_by_two));
    assert_eq!(app.document.editor.math().children[0].children.len(), 2);

    let plus_row = text_button_rect(&out, "+ row").center();
    let _ = frame(&ctx, &mut app, width, click_events(plus_row));
    assert_eq!(app.document.editor.math().children[0].children.len(), 3);

    let minus_col = text_button_rect(&out, "− col").center();
    let _ = frame(&ctx, &mut app, width, click_events(minus_col));
    assert_eq!(
        app.document.editor.math().children[0].children[0]
            .children
            .len(),
        1
    );
}

#[test]
fn subgroup_column_breaks_align_five_item_families_and_two_item_pairs() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    let row_stride = PALETTE_BUTTON_SIZE.y + PALETTE_GAP;
    let column_stride = PALETTE_BUTTON_SIZE.x + PALETTE_GAP;
    let subgroup_stride = PALETTE_BUTTON_SIZE.x + theme::SPACE_LG;

    app.persisted.category = "Fractions".into();
    let frac_out = frame(&ctx, &mut app, MIN_WINDOW_SIZE[0], vec![]);
    let frac = tile(&frac_out, &app, r"\frac{#?}{#?}").0.center();
    let linear = tile(&frac_out, &app, r"{#?}/{#?}").0.center();
    let sqrt = tile(&frac_out, &app, r"\sqrt{#?}").0.center();
    let root = tile(&frac_out, &app, r"\sqrt[#?]{#?}").0.center();
    let long_div = tile(&frac_out, &app, r"\enclose{longdiv}{#?}").0.center();
    let binom = tile(&frac_out, &app, r"\binom{#?}{#?}").0.center();
    assert_eq!(linear - frac, Vec2::new(column_stride, 0.0));
    assert_eq!(sqrt.y, frac.y);
    assert_eq!(sqrt.x - linear.x, subgroup_stride);
    assert_eq!(root - sqrt, Vec2::new(0.0, row_stride));
    assert_eq!(long_div.y, frac.y);
    assert_eq!(long_div.x - sqrt.x, subgroup_stride);
    assert_eq!(binom - long_div, Vec2::new(0.0, row_stride));

    app.persisted.category = "Scripts".into();
    let scripts_out = frame(&ctx, &mut app, MIN_WINDOW_SIZE[0], vec![]);
    let sup = tile(&scripts_out, &app, "^{#?}").0.center();
    let pre_sup = tile(&scripts_out, &app, r"\prescript{#?}{}{#?}").0.center();
    let pre_sup_post_sup = tile(&scripts_out, &app, r"\prescript{#?}{}{#?}^{#?}")
        .0
        .center();
    let pre_sub_post_sub = tile(&scripts_out, &app, r"\prescript{}{#?}{#?}_{#?}")
        .0
        .center();
    let pre_sup_post_sub = tile(&scripts_out, &app, r"\prescript{#?}{}{#?}_{#?}")
        .0
        .center();
    let pre_both_post_both = tile(&scripts_out, &app, r"\prescript{#?}{#?}{#?}_{#?}^{#?}")
        .0
        .center();
    let pre_sup_post_both = tile(&scripts_out, &app, r"\prescript{#?}{}{#?}_{#?}^{#?}")
        .0
        .center();
    let overset = tile(&scripts_out, &app, r"\overset{#?}{#?}").0.center();
    assert_eq!(pre_sup - sup, Vec2::new(column_stride, 0.0));
    assert_eq!(pre_sup_post_sup.y, sup.y);
    assert_eq!(pre_sup_post_sup.x - pre_sup.x, subgroup_stride);
    assert_eq!(
        pre_sub_post_sub - pre_sup_post_sup,
        Vec2::new(column_stride, 0.0)
    );
    assert_eq!(
        pre_sup_post_sub - pre_sub_post_sub,
        Vec2::new(0.0, row_stride)
    );
    assert_eq!(
        pre_both_post_both - pre_sub_post_sub,
        Vec2::new(column_stride, 0.0)
    );
    assert_eq!(
        pre_sup_post_both - pre_both_post_both,
        Vec2::new(0.0, 2.0 * row_stride)
    );
    assert_eq!(overset.y, sup.y);
    assert_eq!(overset.x - pre_both_post_both.x, subgroup_stride);

    app.persisted.category = "SumsAndBigOps".into();
    let width = 1600.0;
    let sums_out = frame(&ctx, &mut app, width, vec![]);
    let sum = tile(&sums_out, &app, r"\sum").0.center();
    let sum_side_lower = tile(&sums_out, &app, r"\sum\nolimits_{#?} #?").0.center();
    let sum_side_both = tile(&sums_out, &app, r"\sum\nolimits_{#?}^{#?} #?")
        .0
        .center();
    let sum_stack_lower = tile(&sums_out, &app, r"\sum\limits_{#?} #?").0.center();
    let sum_stack_both = tile(&sums_out, &app, r"\sum\limits_{#?}^{#?} #?")
        .0
        .center();
    let prod = tile(&sums_out, &app, r"\prod").0.center();
    let coprod = tile(&sums_out, &app, r"\coprod").0.center();

    assert_eq!(sum_side_lower - sum, Vec2::new(0.0, row_stride));
    assert_eq!(sum_side_both - sum, Vec2::new(0.0, 2.0 * row_stride));
    assert_eq!(sum_stack_lower - sum, Vec2::new(column_stride, 0.0));
    assert_eq!(sum_stack_both - sum, Vec2::new(column_stride, row_stride));
    assert_eq!(prod.y, sum.y);
    assert_eq!(prod.x - sum_stack_lower.x, subgroup_stride);
    assert_eq!(coprod.y, sum.y);
    assert_eq!(coprod.x - prod.x, column_stride + subgroup_stride);

    let scrolled_end = scroll_to_palette_end(&ctx, &mut app, 240.0);
    let (last_bigodot, clip) = tile(&scrolled_end, &app, r"\bigodot\limits_{#?}^{#?} #?");
    assert!(clip.contains_rect(last_bigodot));
    assert!(clip.right() - last_bigodot.right() <= 6.0);

    app.persisted.category = "MatricesAndBoxes".into();
    let boxes_out = frame(&ctx, &mut app, 1400.0, vec![]);
    let full_box = tile(&boxes_out, &app, r"\enclose{box}{#?}").0.center();
    let rounded_box = tile(&boxes_out, &app, r"\enclose{roundedbox}{#?}")
        .0
        .center();
    let top_left = tile(&boxes_out, &app, r"\enclose{top left}{#?}").0.center();
    let top_right = tile(&boxes_out, &app, r"\enclose{top right}{#?}")
        .0
        .center();
    let bottom_left = tile(&boxes_out, &app, r"\enclose{bottom left}{#?}")
        .0
        .center();
    let bottom_right = tile(&boxes_out, &app, r"\enclose{bottom right}{#?}")
        .0
        .center();
    let open_right = tile(&boxes_out, &app, r"\enclose{top bottom left}{#?}")
        .0
        .center();
    let open_left = tile(&boxes_out, &app, r"\enclose{top bottom right}{#?}")
        .0
        .center();
    let open_bottom = tile(&boxes_out, &app, r"\enclose{top left right}{#?}")
        .0
        .center();
    let open_top = tile(&boxes_out, &app, r"\enclose{bottom left right}{#?}")
        .0
        .center();
    assert_eq!(rounded_box - full_box, Vec2::new(0.0, row_stride));
    assert_eq!(top_left - full_box, Vec2::new(subgroup_stride, 0.0));
    assert_eq!(top_right - top_left, Vec2::new(0.0, row_stride));
    assert_eq!(bottom_left - top_left, Vec2::new(column_stride, 0.0));
    assert_eq!(bottom_right - bottom_left, Vec2::new(0.0, row_stride));
    assert_eq!(open_right - bottom_left, Vec2::new(subgroup_stride, 0.0));
    assert_eq!(open_left - open_right, Vec2::new(0.0, row_stride));
    assert_eq!(open_bottom - open_right, Vec2::new(column_stride, 0.0));
    assert_eq!(open_top - open_bottom, Vec2::new(0.0, row_stride));

    app.persisted.category = "AccentsAndBars".into();
    let bars_out = frame(&ctx, &mut app, 2400.0, vec![]);
    let undertilde_tile = tile(&bars_out, &app, r"\undertilde{#?}").0.center();
    let check_tile = tile(&bars_out, &app, r"\check{#?}").0.center();
    let mathring_tile = tile(&bars_out, &app, r"\mathring{#?}").0.center();
    let over_left_harpoon = tile(&bars_out, &app, r"\overleftharpoon{#?}").0.center();
    let under_left_harpoon = tile(&bars_out, &app, r"\underleftharpoon{#?}").0.center();
    let over_right_harpoon = tile(&bars_out, &app, r"\overrightharpoon{#?}").0.center();
    let under_right_harpoon = tile(&bars_out, &app, r"\underrightharpoon{#?}").0.center();
    let prime = tile(&bars_out, &app, "{#?}'").0.center();
    assert_eq!(check_tile - undertilde_tile, Vec2::new(0.0, row_stride));
    assert_eq!(
        mathring_tile - undertilde_tile,
        Vec2::new(column_stride, 0.0)
    );
    assert_eq!(
        over_left_harpoon - mathring_tile,
        Vec2::new(subgroup_stride, 0.0)
    );
    assert_eq!(
        under_left_harpoon - over_left_harpoon,
        Vec2::new(0.0, row_stride)
    );
    assert_eq!(
        over_right_harpoon - over_left_harpoon,
        Vec2::new(column_stride, 0.0)
    );
    assert_eq!(
        under_right_harpoon - over_right_harpoon,
        Vec2::new(0.0, row_stride)
    );
    assert_eq!(prime - over_right_harpoon, Vec2::new(subgroup_stride, 0.0));

    let overline = tile(&bars_out, &app, r"\overline{#?}").0.center();
    let overline_label = tile(&bars_out, &app, r"\overset{#?}{\overline{#?}}")
        .0
        .center();
    let underline = tile(&bars_out, &app, r"\underline{#?}").0.center();
    assert_eq!(overline_label - overline, Vec2::new(0.0, row_stride));
    assert_eq!(underline.y, overline.y);
    assert_eq!(underline.x - overline.x, subgroup_stride);
}

#[test]
fn overflowing_palette_has_the_same_height_as_a_fitting_category() {
    for dpi in [1.0, 1.25, 2.0] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(dpi);
        let mut app = crate::app::tests::helpers::app();
        app.persisted.category = "Fractions".into();
        let _ = super::helpers::run_ui_pass_frame(&ctx, &mut app, vec![]);
        let canvas_id = egui::Id::unique("equation-canvas");
        let top = ctx.read_response(canvas_id).expect("canvas").rect.top();

        app.persisted.category = "LogicSetsSymbols".into();
        let overflow = super::helpers::run_ui_pass_frame(&ctx, &mut app, vec![]);
        let items = palette::items_for_ui_group(&app.persisted.category);
        let (_, first_clip) = tile(&overflow, &app, items[0].2);
        let (third, _) = tile(&overflow, &app, items[2].2);
        assert!(first_clip.contains_rect(third));
        assert!(app.ui_icon_texture_id("chevron-left").is_none());
        assert_eq!(
            ctx.read_response(canvas_id).expect("canvas").rect.top(),
            top
        );
    }
}

#[test]
fn palette_uses_the_full_width_and_resets_scroll_when_resized_to_fit() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
    let items = palette::items_for_ui_group(&app.persisted.category);
    let width = 240.0;
    let initial = frame(&ctx, &mut app, width, vec![]);
    let (first, clip) = tile(&initial, &app, items[0].2);
    assert_eq!(clip.left(), 0.0);
    assert_eq!(clip.right(), width);
    assert!((first.left() - clip.left()).abs() <= 3.0);

    let at_end = scroll_to_palette_end(&ctx, &mut app, width);
    let (_, clip) = tile(&at_end, &app, items.last().expect("matrix items").2);
    assert!(clip.contains_rect(text_button_rect(&at_end, "Custom")));

    let _ = frame(&ctx, &mut app, MIN_WINDOW_SIZE[0], vec![]);
    let narrowed = frame(&ctx, &mut app, width, vec![]);
    assert_eq!(tile(&narrowed, &app, items[0].2).0, first);
}

#[test]
fn palette_drag_from_a_tile_cancels_its_click_and_shares_the_scroll_offset() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
    let items = palette::items_for_ui_group(&app.persisted.category);
    let width = 240.0;
    let initial = frame(&ctx, &mut app, width, vec![]);
    let source = items[6].2;
    let start = tile(&initial, &app, source).0.center();
    let moved = start - Vec2::new(28.0, 0.0);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(start), press(start, true)],
    );
    let dragged = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(moved)],
    );
    assert_eq!(tile(&dragged, &app, source).0.center().x, moved.x);
    let _ = frame(&ctx, &mut app, width, vec![press(moved, false)]);
    assert!(app.document.editor.math().children.is_empty());

    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -20.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(moved), wheel],
    );
    let wheeled = frame(&ctx, &mut app, width, vec![]);
    let after_wheel = tile(&wheeled, &app, source).0.center();
    assert!(after_wheel.x < moved.x);

    let click = after_wheel + Vec2::new(1.0, 0.0);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(after_wheel),
            press(after_wheel, true),
        ],
    );
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(click), press(click, false)],
    );
    assert!(!app.document.editor.math().children.is_empty());
}

#[test]
fn palette_custom_matrix_drag_does_not_open_the_dialog() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
    let width = 240.0;
    let _ = frame(&ctx, &mut app, width, vec![]);
    let out = scroll_to_palette_end(&ctx, &mut app, width);
    let start = text_button_rect(&out, "Custom").center();
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(start), press(start, true)],
    );
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(start + Vec2::new(24.0, 0.0))],
    );
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(start)],
    );
    let _ = frame(&ctx, &mut app, width, vec![press(start, false)]);
    assert!(app.matrix_dialog.is_none());

    let _ = frame(&ctx, &mut app, width, click_events(start));
    assert!(app.matrix_dialog.is_some());
}

#[test]
fn palette_drag_from_a_gap_finishes_on_release_and_disabled_palette_stays_still() {
    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "MatricesAndBoxes".into();
    let items = palette::items_for_ui_group(&app.persisted.category);
    let width = 240.0;
    let initial = frame(&ctx, &mut app, width, vec![]);
    let source = items[6].2;
    let start = tile(&initial, &app, source).0.center();
    let gap = start + Vec2::new(0.0, (PALETTE_BUTTON_SIZE.y + PALETTE_GAP) / 2.0);
    let end = gap - Vec2::new(22.0, 0.0);

    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(gap), press(gap, true)],
    );
    let released = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(end), press(end, false)],
    );
    let scrolled_tile = tile(&released, &app, source).0.center();
    assert_eq!(scrolled_tile.x, start.x - 22.0);
    assert!(app.document.editor.math().children.is_empty());

    app.source.draft_dirty = true;
    let _ = frame(&ctx, &mut app, width, vec![]);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(scrolled_tile),
            press(scrolled_tile, true),
        ],
    );
    let moved = scrolled_tile - Vec2::new(28.0, 0.0);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(moved), press(moved, false)],
    );

    let scroll_down = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(scrolled_tile), scroll_down],
    );
    let after = frame(&ctx, &mut app, width, vec![]);
    assert_eq!(tile(&after, &app, source).0.center(), scrolled_tile);
}

fn scroll_to_palette_end(ctx: &egui::Context, app: &mut App, width: f32) -> egui::FullOutput {
    let _ = frame(
        ctx,
        app,
        width,
        vec![
            egui::Event::PointerMoved(egui::Pos2::new(width / 2.0, 48.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -10_000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    // Let the remaining smoothed wheel input reach the far edge.
    for _ in 0..4 {
        let _ = frame(ctx, app, width, vec![]);
    }
    frame(ctx, app, width, vec![])
}

#[test]
fn hover_tooltips_match_canonical_latex_exported_on_click() {
    fn strip_ws(value: &str) -> String {
        value.chars().filter(|ch| !ch.is_whitespace()).collect()
    }

    fn has_rendered_text(output: &egui::FullOutput, needle: &str) -> bool {
        output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(text_shape) => text_shape.galley.text().contains(needle),
            _ => false,
        })
    }

    let cases = [
        (
            "MatricesAndBoxes",
            r"\begin{pmatrix} #? & #? \\ #? & #? \end{pmatrix}",
            r"\left( \begin{matrix} #? & #? \\ #? & #? \end{matrix} \right)",
        ),
        (
            "MatricesAndBoxes",
            r"\begin{Vmatrix} #? & #? \\ #? & #? \end{Vmatrix}",
            r"\left\Vert \begin{matrix} #? & #? \\ #? & #? \end{matrix} \right\Vert",
        ),
        (
            "Fences",
            r"\begin{cases} #? & #? \\ #? & #? \end{cases}",
            r"\left\{ \begin{aligned} #? & #? \\ #? & #? \end{aligned}\right.",
        ),
        (
            "Fences",
            r"\left\{ \begin{array}{l} #? \\ #? \end{array} \right.",
            r"\left\{ \begin{aligned} #? \\ #? \end{aligned}\right.",
        ),
        (
            "Fences",
            r"\left[ \begin{array}{l} #? \\ #? \end{array} \right.",
            r"\left[ \begin{aligned} #? \\ #? \end{aligned}\right.",
        ),
        (
            "Fences",
            r"\left\langle #? \middle| #? \right\rangle",
            r"\left\langle #? | #? \right\rangle",
        ),
        ("AccentsAndBars", r"\widehat{#?}", r"\widehat{#?}"),
        (
            "AccentsAndBars",
            r"\overrightarrow{#?}",
            r"\overrightarrow{#?}",
        ),
        (
            "AccentsAndBars",
            r"\overbrace{#?}^{#?}",
            r"\overset{#?}{\overbrace{#?}}",
        ),
        ("LogicSetsSymbols", r"\degree", r"^\circ"),
        ("LogicSetsSymbols", r"\prime", "'"),
        (
            "Functions",
            r"\lim_{#? \to #?}",
            r"\lim_{#? \rightarrow #?}",
        ),
        (
            "SumsAndBigOps",
            r"\sum\limits_{#?}^{#?} #?",
            r"\sum_{#?}^{#?} #?",
        ),
    ];

    for (category, source, expected_tooltip) in cases {
        let ctx = egui::Context::default();
        theme::ThemeTokens::apply_style(&ctx);
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut app = crate::app::tests::helpers::app();
        app.persisted.category = category.into();
        let width = 4200.0;
        let out = frame(&ctx, &mut app, width, vec![]);
        let pos = tile(&out, &app, source).0.center();
        let _ = frame(&ctx, &mut app, width, vec![egui::Event::PointerMoved(pos)]);
        let hover_out = frame(&ctx, &mut app, width, vec![egui::Event::PointerMoved(pos)]);
        assert!(
            has_rendered_text(&hover_out, expected_tooltip),
            "hover tooltip for {source} did not show `{expected_tooltip}`"
        );

        let _ = frame(&ctx, &mut app, width, click_events(pos));
        assert_eq!(
            strip_ws(&app.source.latex),
            strip_ws(&expected_tooltip.replace("#?", "")),
            "clicked {source} exported `{}` vs tooltip `{expected_tooltip}`",
            app.source.latex
        );
    }

    // Logic contradiction tile explicitly retains `\bot` as its tooltip.
    let ctx = egui::Context::default();
    theme::ThemeTokens::apply_style(&ctx);
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "LogicSetsSymbols".into();
    let width = 4200.0;
    let out = frame(&ctx, &mut app, width, vec![]);
    let bot_pos = tile(&out, &app, r"\bot").0.center();
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(bot_pos)],
    );
    let hover_out = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(bot_pos)],
    );
    assert!(has_rendered_text(&hover_out, r"\bot"));
}

#[test]
fn palette_overflow_fades_appear_only_on_clipped_edges() {
    fn palette_fade_meshes(
        output: &egui::FullOutput,
    ) -> Vec<(f32, f32, egui::Color32, egui::Color32)> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh)
                    if mesh.texture_id == egui::TextureId::default()
                        && mesh.vertices.len() == 4
                        && (mesh.vertices[0].color == egui::Color32::TRANSPARENT
                            || mesh.vertices[1].color == egui::Color32::TRANSPARENT)
                        && mesh.vertices[0].color != mesh.vertices[1].color =>
                {
                    Some((
                        mesh.vertices[0].pos.x,
                        mesh.vertices[1].pos.x,
                        mesh.vertices[0].color,
                        mesh.vertices[1].color,
                    ))
                }
                _ => None,
            })
            .collect()
    }

    fn palette_fade_chevrons(output: &egui::FullOutput) -> Vec<(f32, f32, egui::Color32)> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Path(path)
                    if path.points.len() == 3
                        && !path.closed
                        && (path.stroke.width - 1.5).abs() <= 0.05 =>
                {
                    match path.stroke.color {
                        egui::epaint::ColorMode::Solid(color) => {
                            Some((path.points[0].x, path.points[1].x, color))
                        }
                        _ => None,
                    }
                }
                _ => None,
            })
            .collect()
    }

    let ctx = egui::Context::default();
    let mut app = crate::app::tests::helpers::app();

    // Fitting category renders no edge fades or overflow chevrons.
    app.persisted.category = "Fractions".into();
    let fitting = frame(&ctx, &mut app, 1400.0, vec![]);
    assert!(palette_fade_meshes(&fitting).is_empty());
    assert!(palette_fade_chevrons(&fitting).is_empty());

    fn solid_edge_strips(output: &egui::FullOutput, fill: egui::Color32) -> Vec<(f32, f32)> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect_shape)
                    if rect_shape.brush.is_none()
                        && rect_shape.fill == fill
                        && rect_shape.stroke == egui::Stroke::NONE
                        && (rect_shape.rect.width() - 12.0).abs() <= 0.5
                        && rect_shape.rect.height() >= 80.0 =>
                {
                    Some((rect_shape.rect.left(), rect_shape.rect.right()))
                }
                _ => None,
            })
            .collect()
    }

    // Overflowing category at offset 0 renders only the right fade + solid backing strip + right chevron.
    app.persisted.category = "MatricesAndBoxes".into();
    let width = 240.0;
    let at_start = frame(&ctx, &mut app, width, vec![]);
    let start_fades = palette_fade_meshes(&at_start);
    assert_eq!(start_fades.len(), 1);
    assert_eq!(start_fades[0].0, width - 26.0);
    assert_eq!(start_fades[0].1, width - 12.0);
    assert_eq!(start_fades[0].2, egui::Color32::TRANSPARENT);
    assert_ne!(start_fades[0].3, egui::Color32::TRANSPARENT);
    let fade_color = start_fades[0].3;
    assert_eq!(
        solid_edge_strips(&at_start, fade_color),
        vec![(width - 12.0, width)]
    );
    let start_chevrons = palette_fade_chevrons(&at_start);
    assert_eq!(start_chevrons.len(), 1);
    assert!(start_chevrons[0].1 > start_chevrons[0].0);
    assert!(start_chevrons[0].0 >= width - 12.0 && start_chevrons[0].1 <= width);
    assert!(start_chevrons[0].2.a() < 255);

    // Mid-scroll renders both left and right solid strips, fades, and directional chevrons inside viewport.
    let items = palette::items_for_ui_group(&app.persisted.category);
    let start_pos = tile(&at_start, &app, items[6].2).0.center();
    let moved_pos = start_pos - Vec2::new(28.0, 0.0);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(start_pos), press(start_pos, true)],
    );
    let mid = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(moved_pos),
            press(moved_pos, false),
        ],
    );
    assert_eq!(
        solid_edge_strips(&mid, fade_color),
        vec![(0.0, 12.0), (width - 12.0, width)]
    );
    let mid_fades = palette_fade_meshes(&mid);
    assert_eq!(mid_fades.len(), 2);
    assert_eq!((mid_fades[0].0, mid_fades[0].1), (12.0, 26.0));
    assert_ne!(mid_fades[0].2, egui::Color32::TRANSPARENT);
    assert_eq!(mid_fades[0].3, egui::Color32::TRANSPARENT);
    assert_eq!(
        (mid_fades[1].0, mid_fades[1].1),
        (width - 26.0, width - 12.0)
    );
    assert_eq!(mid_fades[1].2, egui::Color32::TRANSPARENT);
    assert_ne!(mid_fades[1].3, egui::Color32::TRANSPARENT);
    let mid_chevrons = palette_fade_chevrons(&mid);
    assert_eq!(mid_chevrons.len(), 2);
    assert!(mid_chevrons[0].1 < mid_chevrons[0].0);
    assert!(mid_chevrons[0].1 >= 0.0 && mid_chevrons[0].0 <= 12.0);
    assert!(mid_chevrons[1].1 > mid_chevrons[1].0);
    assert!(mid_chevrons[1].0 >= width - 12.0 && mid_chevrons[1].1 <= width);

    // At the end of scroll, only the left solid strip, fade, and left-pointing chevron remain.
    let at_end = scroll_to_palette_end(&ctx, &mut app, width);
    assert_eq!(solid_edge_strips(&at_end, fade_color), vec![(0.0, 12.0)]);
    let end_fades = palette_fade_meshes(&at_end);
    assert_eq!(end_fades.len(), 1);
    assert_eq!((end_fades[0].0, end_fades[0].1), (12.0, 26.0));
    assert_ne!(end_fades[0].2, egui::Color32::TRANSPARENT);
    assert_eq!(end_fades[0].3, egui::Color32::TRANSPARENT);
    let end_chevrons = palette_fade_chevrons(&at_end);
    assert_eq!(end_chevrons.len(), 1);
    assert!(end_chevrons[0].1 < end_chevrons[0].0);
    assert!(end_chevrons[0].1 >= 0.0 && end_chevrons[0].0 <= 12.0);

    // Inside the real app shell, both the solid arrow strip and fade stay strictly inside the tile viewport (not in outer padding).
    let shell_ctx = egui::Context::default();
    theme::ThemeTokens::apply_style(&shell_ctx);
    let mut shell_app = super::helpers::app();
    shell_app.persisted.category = "MatricesAndBoxes".into();
    let mut shell_out = shell_ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(620.0, 560.0),
            )),
            ..Default::default()
        },
        |ui| shell_app.draw_shell(ui),
    );
    shell_out.textures_delta.clear();
    let viewport_right = 620.0 - theme::SPACE_LG;
    let shell_fades: Vec<_> = shell_out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh)
                if mesh.texture_id == egui::TextureId::default()
                    && mesh.vertices.len() == 4
                    && mesh.vertices[0].pos.y < PALETTE_HEIGHT
                    && (mesh.vertices[0].color == egui::Color32::TRANSPARENT
                        || mesh.vertices[1].color == egui::Color32::TRANSPARENT)
                    && mesh.vertices[0].color != mesh.vertices[1].color =>
            {
                Some((mesh.vertices[0].pos.x, mesh.vertices[1].pos.x))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        shell_fades,
        vec![(viewport_right - 26.0, viewport_right - 12.0)]
    );
    let shell_chevrons: Vec<_> = shell_out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path)
                if path.points.len() == 3
                    && !path.closed
                    && path.points[0].y < PALETTE_HEIGHT
                    && (path.stroke.width - 1.5).abs() <= 0.05 =>
            {
                Some((path.points[0].x, path.points[1].x))
            }
            _ => None,
        })
        .collect();
    assert_eq!(shell_chevrons.len(), 1);
    assert!(
        shell_chevrons[0].0 >= viewport_right - 12.0 && shell_chevrons[0].1 <= viewport_right,
        "chevron should stay inside tile viewport right strip ({}..{viewport_right}), got {:?}",
        viewport_right - 12.0,
        shell_chevrons[0]
    );
}

#[test]
fn palette_solid_overflow_strips_block_hover_tooltips_and_clicks_underneath() {
    let ctx = egui::Context::default();
    theme::ThemeTokens::apply_style(&ctx);
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut app = crate::app::tests::helpers::app();
    app.persisted.category = "LogicSetsSymbols".into();
    let width = 240.0;

    // Scroll mid-way so both the left and right 12px solid strips sit directly over underlying tiles.
    let at_start = frame(&ctx, &mut app, width, vec![]);
    let items = palette::items_for_ui_group(&app.persisted.category);
    let probe_pos = tile(&at_start, &app, items[6].2).0.center();
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(probe_pos), press(probe_pos, true)],
    );
    let mid = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(probe_pos - Vec2::new(28.0, 0.0)),
            press(probe_pos - Vec2::new(28.0, 0.0), false),
        ],
    );
    let first_col_y = tile(&mid, &app, items[0].2).0.center().y;

    // Hovering and clicking inside the right 12px solid strip must not show a tile tooltip, pointing hand, or click.
    let right_strip_pt = egui::Pos2::new(width - 6.0, first_col_y);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(right_strip_pt)],
    );
    let hover_right = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(right_strip_pt)],
    );
    assert_ne!(
        hover_right.platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    let _ = frame(&ctx, &mut app, width, click_events(right_strip_pt));
    assert!(app.source.latex.is_empty());

    // Hovering and clicking inside the left 12px solid strip blocks the clipped first column underneath (`items[0]`).
    let left_strip_pt = egui::Pos2::new(6.0, first_col_y);
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(left_strip_pt)],
    );
    let hover_left = frame(
        &ctx,
        &mut app,
        width,
        vec![egui::Event::PointerMoved(left_strip_pt)],
    );
    assert_ne!(
        hover_left.platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    assert!(!super::helpers::has_rendered_text(&hover_left, items[0].1));
    assert!(!super::helpers::has_rendered_text(&hover_left, items[0].2));
    let _ = frame(&ctx, &mut app, width, click_events(left_strip_pt));
    assert!(app.source.latex.is_empty());

    // Mouse-wheel scrolling while hovered inside the 12px strip still scrolls the palette.
    let before_wheel = tile(&hover_left, &app, items[6].2).0.left();
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(left_strip_pt),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, -1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    );
    let after_wheel_settled = frame(&ctx, &mut app, width, vec![]);
    let after_wheel_x = tile(&after_wheel_settled, &app, items[6].2).0.left();
    assert!(after_wheel_x < before_wheel);

    // Drag-scrolling initiated inside the 12px strip still scrolls the palette.
    let _ = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(left_strip_pt),
            press(left_strip_pt, true),
        ],
    );
    let after_drag = frame(
        &ctx,
        &mut app,
        width,
        vec![
            egui::Event::PointerMoved(left_strip_pt + Vec2::new(20.0, 0.0)),
            press(left_strip_pt + Vec2::new(20.0, 0.0), false),
        ],
    );
    assert!(tile(&after_drag, &app, items[6].2).0.left() > after_wheel_x);
}
