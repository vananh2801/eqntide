use super::*;

#[allow(dead_code)]
fn layout() -> Layout {
    Layout {
        font_set: fonts(),
        depth: 0,
    }
}

#[test]
fn math_style_transitions() {
    assert_eq!(Face::auto_detect('x'), Face::Variable);
    assert_eq!(Face::auto_detect('2'), Face::Number);
    assert_eq!(Face::auto_detect('+'), Face::Symbol);
    assert_eq!(Face::auto_detect('α'), Face::LcGreek);
    assert_eq!(Face::auto_detect('Γ'), Face::UcGreek);
    assert_eq!(Face::auto_detect('∑'), Face::ExtraMath);
}

#[test]
fn test_script_optical_size_ssty_feature() {
    let mut layout = Layout {
        font_set: fonts(),
        depth: 0,
    };
    let em = 20.0;

    let node_x2 = MathNode::parse("<math><msup><mi>x</mi><mn>2</mn></msup></math>").unwrap();
    let box_x2 = layout
        .scripts(&node_x2.children[0], em, MathContext::DISPLAY)
        .unwrap();

    let ssty_base = box_x2
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: 'x', ssty, .. } => Some(*ssty),
            _ => None,
        })
        .unwrap();
    assert_eq!(ssty_base, 0, "Base 'x' should have ssty = 0");

    let ssty_sup = box_x2
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '2', ssty, .. } => Some(*ssty),
            _ => None,
        })
        .unwrap();
    assert_eq!(ssty_sup, 1, "Superscript '2' should have ssty = 1");

    let node_nested =
        MathNode::parse("<math><msup><mi>x</mi><msup><mi>y</mi><mi>z</mi></msup></msup></math>")
            .unwrap();
    let box_nested = layout
        .scripts(&node_nested.children[0], em, MathContext::DISPLAY)
        .unwrap();

    let ssty_z = box_nested
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: 'z', ssty, .. } => Some(*ssty),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        ssty_z, 2,
        "Nested superscript 'z' must have ssty = 2 (ScriptScript)"
    );
}

#[test]
fn test_italic_correction_and_math_kerning_attachment() {
    let mut layout = Layout {
        font_set: fonts(),
        depth: 0,
    };
    let em = 20.0;

    let ic_v = layout.font_set.italic_correction(Face::Variable, 'V', em);
    assert!(
        ic_v > 0.08 * em,
        "Italic correction for 'V' should exceed 0.08 * em, got {}",
        ic_v
    );

    let ic_1 = layout.font_set.italic_correction(Face::Number, '1', em);
    assert_eq!(ic_1, 0.0, "Italic correction for '1' must be 0.0");

    let node_v2 = MathNode::parse("<math><msup><mi>V</mi><mn>2</mn></msup></math>").unwrap();
    let box_v2 = layout
        .scripts(&node_v2.children[0], em, MathContext::DISPLAY)
        .unwrap();
    let base_v_w = box_v2
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: 'V', .. } => Some(layout.font_set.advance(Face::Variable, 'V', em)),
            _ => None,
        })
        .unwrap();
    let sup_v_x = box_v2
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '2', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!(
        sup_v_x > base_v_w + 0.08 * em,
        "Superscript on 'V' should be shifted right by italic correction, got {}",
        sup_v_x
    );

    let node_p1 = MathNode::parse("<math><msub><mi>P</mi><mn>1</mn></msub></math>").unwrap();
    let box_p1 = layout
        .scripts(&node_p1.children[0], em, MathContext::DISPLAY)
        .unwrap();
    let base_p_w = box_p1
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: 'P', .. } => Some(layout.font_set.advance(Face::Variable, 'P', em)),
            _ => None,
        })
        .unwrap();
    let sub_p_x = box_p1
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '1', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!(
        sub_p_x < base_p_w + 0.02 * em,
        "Subscript under 'P' should be kerned inward, got sub_p_x = {}, base_p_w = {}",
        sub_p_x,
        base_p_w
    );

    let node_y_prime = MathNode::parse("<math><msup><mi>y</mi><mo>′</mo></msup></math>").unwrap();
    let box_y_prime = layout
        .node(&node_y_prime.children[0], em, MathContext::DISPLAY)
        .unwrap();
    let base_y_w = box_y_prime
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: 'y', .. } => Some(layout.font_set.advance(Face::Variable, 'y', em)),
            _ => None,
        })
        .unwrap();
    let sup_prime_x = box_y_prime
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '′', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!(
        sup_prime_x >= base_y_w + 0.06 * em,
        "Prime on 'y' should have sufficient clearance, got sup_prime_x = {}, base_y_w = {}",
        sup_prime_x,
        base_y_w
    );

    let node_f_prime = MathNode::parse("<math><msup><mi>f</mi><mo>′</mo></msup></math>").unwrap();
    let box_f_prime = layout
        .node(&node_f_prime.children[0], em, MathContext::DISPLAY)
        .unwrap();
    let (_, f_xmax) = layout.font_set.ink_x(Face::Variable, 'f', em);
    let f_prime_x = box_f_prime
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '′', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    let (prime_xmin, _) = layout.font_set.ink_x(Face::Symbol, '′', em);
    assert!(
        f_prime_x + prime_xmin > f_xmax,
        "Prime mark must clear 'f' top hook ink: f_prime_x + prime_xmin = {}, f_xmax = {}",
        f_prime_x + prime_xmin,
        f_xmax
    );

    let node_row_f_prime =
        MathNode::parse("<math><mrow><mi>f</mi><mo>′</mo></mrow></math>").unwrap();
    let (box_row, _) = layout_math(&node_row_f_prime, 12.0).unwrap();
    let row_prime_x = box_row
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '′', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    let em12 = 12.0 * PX_PER_PT;
    let (_, f_xmax12) = layout.font_set.ink_x(Face::Variable, 'f', em12);
    let (prime_xmin12, _) = layout.font_set.ink_x(Face::Symbol, '′', em12);
    assert!(
        row_prime_x + prime_xmin12 > f_xmax12,
        "Row prime mark must clear 'f' top hook ink"
    );
}

#[test]
fn test_cramped_superscript_shift_down() {
    let mut layout = Layout {
        font_set: fonts(),
        depth: 0,
    };
    let em = 20.0;
    let node = MathNode::parse("<math><msup><mi>x</mi><mn>2</mn></msup></math>").unwrap();
    let box_normal = layout
        .scripts(&node.children[0], em, MathContext::DISPLAY)
        .unwrap();
    let box_cramped = layout
        .scripts(&node.children[0], em, MathContext::DISPLAY_CRAMPED)
        .unwrap();

    let sup_y_normal = box_normal
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '2', y, .. } => Some(*y),
            _ => None,
        })
        .unwrap();
    let sup_y_cramped = box_cramped
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '2', y, .. } => Some(*y),
            _ => None,
        })
        .unwrap();

    assert!(
        sup_y_cramped > sup_y_normal,
        "In cramped style, superscript y-coordinate must be lower (shifted down) than in un-cramped style"
    );
}

#[test]
fn test_evaluation_bar_with_fenced_base_scales_to_inner_height() {
    let math_short = crate::latex::parse_latex_to_mathml(r"\left. x \right|_{0}^{1}").unwrap();
    let math_tall =
        crate::latex::parse_latex_to_mathml(r"\left. \frac{1}{2} \right|_{0}^{1}").unwrap();
    let (box_short, _) = layout_math(&math_short, 14.0).unwrap();
    let (box_tall, _) = layout_math(&math_tall, 14.0).unwrap();

    let (min_y_short, max_y_short) = (
        -box_short.ink_bounds(fonts()).2,
        box_short.ink_bounds(fonts()).3,
    );
    let (min_y_tall, max_y_tall) = (
        -box_tall.ink_bounds(fonts()).2,
        box_tall.ink_bounds(fonts()).3,
    );
    assert!(
        min_y_tall + max_y_tall > min_y_short + max_y_short + 20.0,
        "Evaluation bar for \\frac{{1}}{{2}} ({:.1}) must stretch taller than for x ({:.1})",
        min_y_tall + max_y_tall,
        min_y_short + max_y_short
    );
    let x_pos = box_short
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: 'x', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    let lim_x = box_short
        .items
        .iter()
        .find_map(|item| match item {
            Item::Glyph { ch: '0', x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!(lim_x > x_pos + 10.0);
}

#[test]
fn derivative_marks_use_the_base_size_and_baseline() {
    for source in [
        "f'",
        "f''",
        "f'''",
        "f_i'",
        r"\prescript{a}{b}{f}''",
        r"f^{\prime}",
    ] {
        let math = crate::latex::parse_latex_to_mathml(source).unwrap();
        let (layout, _) = layout_math(&math, 12.).unwrap();
        let position = |target: fn(char) -> bool| {
            layout
                .items
                .iter()
                .find_map(|item| match item {
                    Item::Glyph { ch, y, em, .. } if target(*ch) => Some((*y, *em)),
                    _ => None,
                })
                .unwrap()
        };
        assert_eq!(
            position(|ch| ch == 'f'),
            position(is_prime_char),
            "{source}"
        );
    }
}

#[test]
fn test_double_and_triple_prime_templates_render_level_without_staircase() {
    for source in [r"{#?}''", r"{#?}'''"] {
        let math = crate::catalog::preview_template(source).unwrap();
        let (lbox, _) = layout_math(&math, 14.0).unwrap();
        let primes: Vec<_> = lbox
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Glyph { ch, y, em, .. }
                    if matches!(*ch, '\'' | '\u{2032}' | '\u{2033}' | '\u{2034}') =>
                {
                    Some((*ch, *y, *em))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            primes.len(),
            1,
            "{source} should lay out as a single combined prime glyph without nested msup stairs: {primes:?}"
        );
    }
}

#[test]
fn nested_limits_and_arrows_clamp_at_scriptscript_without_underflow_or_nan() {
    // 12 nested <munder> layers previously shrank exponentially (0.70 * 0.55^11 -> ~0.001)
    // and deeper chains underflowed em to 0.0 causing NaN coordinates.
    let mut nested = MathNode::leaf("mi", "x");
    for _ in 0..24 {
        nested = MathNode::with_children("munder", vec![MathNode::leaf("mo", "∑"), nested]);
    }
    let math = MathNode::with_children("math", vec![nested]);
    let (layout_box, base_em) = layout_math(&math, 12.0).unwrap();
    assert!(layout_box.w.is_finite() && layout_box.w > 0.0);
    let min_glyph_em = layout_box
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Glyph { em, .. } => Some(*em),
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    assert!(
        min_glyph_em >= base_em * 0.50,
        "nested limit em ({min_glyph_em}) must stay clamped near ScriptScript scale (base {base_em})"
    );

    // Nested labeled arrows and integrals with stacked limits also clamp at ScriptScript.
    let arrow_math = MathNode::parse(
        "<math><mover><mo>→</mo><mover><mo>→</mo><mi>k</mi></mover></mover></math>",
    )
    .unwrap();
    let (arrow_box, arrow_em) = layout_math(&arrow_math, 12.0).unwrap();
    let min_arrow_em = arrow_box
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Glyph { ch: 'k', em, .. } => Some(*em),
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    assert!(
        min_arrow_em >= arrow_em * 0.50,
        "nested arrow label em ({min_arrow_em}) must clamp at ScriptScript"
    );
}

#[test]
fn bold_vector_matrix_glyphs_keep_bold_weight_in_scripts() {
    let font_set = fonts();
    let bold_base = font_set.advance_styled(Face::VectorMatrix, 'a', 16.0, 0);
    let regular_script = font_set.advance_styled(Face::Text, 'a', 16.0, 1);
    let bold_script = font_set.advance_styled(Face::VectorMatrix, 'a', 16.0, 1);
    // At ssty=1, VectorMatrix must stay on STIXTwoText-Bold (matching ssty=0 advance)
    // rather than falling back to STIXTwoMath-Regular's regular-weight ssty alternate.
    assert!(
        (bold_script - bold_base).abs() < 0.01,
        "bold ssty=1 advance ({bold_script}) should match bold ssty=0 ({bold_base}), not regular ssty=1 ({regular_script})"
    );
}

#[test]
fn direct_mtext_does_not_duplicate_hits_and_bounded_alpha_respects_max_side_px() {
    let mtext = MathNode::leaf("mtext", "e\u{0302}\u{0301}a");
    let math = MathNode::with_children("math", vec![mtext]);
    let (layout_box, _) = layout_math(&math, 14.0).unwrap();
    let text_key = &math.children[0] as *const _ as usize;
    let hit_count = layout_box
        .hits
        .iter()
        .filter(|hit| hit.key == text_key)
        .count();
    assert_eq!(hit_count, 1, "direct <mtext> must emit exactly one RawHit");

    let (_, preview) = crate::render::render_interactive_alpha_scaled(&math, 14.0, 1.0).unwrap();
    let region = preview
        .regions
        .iter()
        .find(|region| region.path == vec![0])
        .unwrap();
    assert_eq!(
        region.carets.len(),
        math.children[0].text.chars().count() + 1,
        "combining-mark caret stops must not be collapsed by duplicate RawHit"
    );

    // Very wide formula with small max_side_px where max_fit < 0.01 must stay <= max_side_px.
    let wide_children: Vec<MathNode> = (0..180).map(|_| MathNode::leaf("mi", "m")).collect();
    let wide = MathNode::with_children("math", wide_children);
    let (mask, _) = crate::render::render_interactive_alpha_bounded(&wide, 24.0, 1.0, 64).unwrap();
    assert!(
        mask.width <= 64 && mask.height <= 64,
        "bounded mask {}x{} exceeded max_side_px=64",
        mask.width,
        mask.height
    );
}

#[test]
fn scripted_accents_clear_base_and_accent_horizontally() {
    for (base_latex, full_latex, script_ch, is_sup) in [
        (r"\hat{x}", r"\hat{x}^2", '2', true),
        (r"\vec{F}", r"\vec{F}_{12}", '1', false),
    ] {
        let (base_box, em) = layout_math(
            &crate::latex::parse_latex_to_mathml(base_latex).unwrap(),
            14.0,
        )
        .unwrap();
        let (full_box, _) = layout_math(
            &crate::latex::parse_latex_to_mathml(full_latex).unwrap(),
            14.0,
        )
        .unwrap();
        let (_, base_ink_max_x, base_min_y, _) = base_box.ink_bounds(fonts());
        let (script_x, script_y) = full_box
            .items
            .iter()
            .find_map(|item| match item {
                Item::Glyph { ch, x, y, .. } if *ch == script_ch => Some((*x, *y)),
                _ => None,
            })
            .expect("script glyph");
        if is_sup {
            assert!(
                script_x >= base_box.w - 0.01 * em && script_x >= base_ink_max_x - 0.05 * em,
                "{full_latex}: superscript '{script_ch}' at {script_x} collides with base w={} / ink={base_ink_max_x}",
                base_box.w
            );
            assert!(
                script_y < 0.0,
                "{full_latex}: superscript should sit above baseline"
            );
        } else {
            // Subscript sits below baseline, well clear of the top accent and tucked past F's stem.
            assert!(
                script_x >= base_box.w - 0.05 * em && script_y > 0.0 && base_min_y < 0.0,
                "{full_latex}: subscript '{script_ch}' at ({script_x}, {script_y}) collides with base w={}",
                base_box.w
            );
        }
    }
}
