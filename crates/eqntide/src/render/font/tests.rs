use super::*;

#[test]
fn test_math_constants_and_glyph_info() {
    let font_set = fonts();
    let constants = font_set.constants();
    assert_eq!((constants.axis_height * 1000.0).round() as i32, 258);
    assert_eq!(
        (constants.fraction_rule_thickness * 1000.0).round() as i32,
        68
    );
    assert_eq!(
        (constants.script_percent_scale_down * 100.0).round() as i32,
        70
    );

    // Extended OpenType MATH layout constants match STIXTwoMath-Regular.ttf and Default
    let defaults = MathConstants::default();
    assert_eq!((constants.accent_base_height * 1000.0).round() as i32, 480);
    assert_eq!(
        (constants.display_operator_min_height * 1000.0).round() as i32,
        1800
    );
    assert_eq!(
        (constants.skewed_fraction_horizontal_gap * 1000.0).round() as i32,
        350
    );
    assert_eq!(
        (constants.skewed_fraction_vertical_gap * 1000.0).round() as i32,
        68
    );
    assert_eq!(
        (constants.superscript_bottom_min * 1000.0).round() as i32,
        120
    );
    assert_eq!(
        (constants.superscript_baseline_drop_max * 1000.0).round() as i32,
        230
    );
    assert_eq!(
        (constants.superscript_bottom_max_with_subscript * 1000.0).round() as i32,
        380
    );
    assert_eq!((constants.subscript_top_max * 1000.0).round() as i32, 368);
    assert_eq!(
        (constants.subscript_baseline_drop_min * 1000.0).round() as i32,
        160
    );
    assert_eq!((constants.space_after_script * 1000.0).round() as i32, 40);
    assert_eq!((constants.upper_limit_gap_min * 1000.0).round() as i32, 135);
    assert_eq!(
        (constants.upper_limit_baseline_rise_min * 1000.0).round() as i32,
        300
    );
    assert_eq!((constants.lower_limit_gap_min * 1000.0).round() as i32, 135);
    assert_eq!(
        (constants.lower_limit_baseline_drop_min * 1000.0).round() as i32,
        670
    );
    assert_eq!(
        (constants.overbar_vertical_gap * 1000.0).round() as i32,
        175
    );
    assert_eq!(
        (constants.overbar_rule_thickness * 1000.0).round() as i32,
        68
    );
    assert_eq!(
        (constants.overbar_extra_ascender * 1000.0).round() as i32,
        68
    );
    assert_eq!(
        (constants.underbar_vertical_gap * 1000.0).round() as i32,
        175
    );
    assert_eq!(
        (constants.underbar_rule_thickness * 1000.0).round() as i32,
        68
    );
    assert_eq!(
        (constants.underbar_extra_descender * 1000.0).round() as i32,
        68
    );
    assert!((constants.accent_base_height - defaults.accent_base_height).abs() < 1e-6);
    assert!(
        (constants.lower_limit_baseline_drop_min - defaults.lower_limit_baseline_drop_min).abs()
            < 1e-6
    );

    // Radical constants
    assert_eq!(
        (constants.radical_degree_bottom_raise_percent * 100.0).round() as i32,
        55
    );
    assert_eq!(
        (constants.radical_kern_before_degree * 1000.0).round() as i32,
        65
    );
    assert_eq!(
        (constants.radical_kern_after_degree * 1000.0).round() as i32,
        -335
    );

    // Radical variants and assembly
    let r_info = font_set.radical_info();
    assert_eq!(r_info.variants.len(), 4);
    assert!(r_info.assembly.is_some());
    let ass = r_info.assembly.as_ref().unwrap();
    assert_eq!(ass.parts.len(), 3);
    assert_eq!(ass.min_connector_overlap, 100);

    // Verify italic correction on math italic f
    let ic_f = font_set.italic_correction(MathStyle::Variable, 'f', 100.0);
    assert!(ic_f > 0.0);

    // Verify top accent attachment on V
    let ta_v = font_set.top_accent_attachment(MathStyle::Variable, 'V', 100.0);
    assert!(ta_v.is_some());

    // Verify math kerning on P with subscript
    let mk_p = font_set.math_kern(
        MathStyle::Variable,
        'P',
        MathStyle::Variable,
        'i',
        true,
        5.0,
        100.0,
    );
    assert!(
        mk_p < 0.0,
        "Subscript under P should be kerned negatively, got {}",
        mk_p
    );

    // Verify GSUB ssty feature (Phase 6)
    assert_eq!(
        font_set.ssty_map().len(),
        529,
        "Expected 529 ssty alternate mappings in STIXTwoMath"
    );

    // Verify optical size substitution for math italic x
    let x_gid = font_set
        .glyph_id_for_math(MathStyle::Variable, 'x')
        .expect("math italic x must exist");
    let x_ssty1 = font_set.ssty_glyph(x_gid, 1);
    let x_ssty2 = font_set.ssty_glyph(x_gid, 2);
    assert_ne!(
        x_ssty1, x_gid,
        "ssty level 1 alternate should differ from base"
    );
    assert_ne!(
        x_ssty2, x_gid,
        "ssty level 2 alternate should differ from base"
    );
    assert_ne!(x_ssty1, x_ssty2, "ssty level 1 and 2 should differ");

    // Verify optical advance: ssty glyph is designed wider with heavier stems
    let adv_norm = font_set.advance(MathStyle::Variable, 'x', 100.0);
    let adv_ssty1 = font_set.advance_styled(MathStyle::Variable, 'x', 100.0, 1);
    let adv_ssty2 = font_set.advance_styled(MathStyle::Variable, 'x', 100.0, 2);
    assert!(
        adv_ssty1 > adv_norm,
        "ssty level 1 advance ({}) must be wider than base ({})",
        adv_ssty1,
        adv_norm
    );
    assert!(
        adv_ssty2 > adv_ssty1,
        "ssty level 2 advance ({}) must be wider than level 1 ({})",
        adv_ssty2,
        adv_ssty1
    );

    // Verify outline segments are successfully produced for ssty glyph
    let segs = font_set.glyph_segments_styled(MathStyle::Variable, 'x', 100.0, 0.0, 0.0, 1);
    assert!(
        segs.is_some() && !segs.unwrap().is_empty(),
        "ssty glyph must produce valid outline segments"
    );
}

#[test]
fn test_glyph_bounds_outlines_polygons_and_raster() {
    let font_set = fonts();

    // math_glyph_bbox: visible math glyph vs space
    let sum_gid = font_set
        .glyph_id_for_math(MathStyle::ExtraMath, '∑')
        .expect("summation glyph must exist");
    let (xmin, ymin, xmax, ymax) = font_set
        .math_glyph_bbox(sum_gid)
        .expect("summation must have non-empty bbox");
    assert!(xmin < xmax && ymin < ymax);
    let space_gid = font_set
        .glyph_id_for_math(MathStyle::Text, ' ')
        .expect("space glyph must exist");
    assert_eq!(font_set.math_glyph_bbox(space_gid), None);

    // ink and ink_x: non-zero for 'g' (has both ascender and descender), zero for space
    let (asc, desc) = font_set.ink(MathStyle::Variable, 'g', 100.0);
    assert!(
        asc > 20.0 && desc > 10.0,
        "expected g ink asc/desc, got ({asc}, {desc})"
    );
    let (lx, rx) = font_set.ink_x(MathStyle::Variable, 'g', 100.0);
    assert!(rx > lx);
    assert_eq!(font_set.ink(MathStyle::Text, ' ', 100.0), (0.0, 0.0));
    assert_eq!(font_set.ink_x(MathStyle::Text, ' ', 100.0), (0.0, 0.0));

    // glyph_segments_styled: orientation (+y down: top of 'A' is negative relative to baseline y=0)
    assert!(font_set
        .glyph_segments(MathStyle::Text, ' ', 100.0, 0.0, 0.0)
        .is_none());
    let a_segs = font_set
        .glyph_segments(MathStyle::Text, 'A', 100.0, 10.0, 100.0)
        .expect("A must have outline segments");
    assert!(matches!(a_segs.first(), Some(Seg::Move(_, _))));
    assert!(matches!(a_segs.last(), Some(Seg::Close)));
    assert!(a_segs
        .iter()
        .any(|segment| matches!(segment, Seg::Line(_, y) | Seg::Move(_, y) if *y < 100.0)));

    // glyph_polys and math_glyph_polys with anisotropic scale
    let polys_1x = font_set.glyph_polys(MathStyle::ExtraMath, '∑', 100.0, 100.0, 50.0, 100.0);
    let polys_2x = font_set.glyph_polys(MathStyle::ExtraMath, '∑', 200.0, 100.0, 50.0, 100.0);
    assert!(!polys_1x.is_empty());
    let span = |ps: &[Vec<(f32, f32)>]| -> f32 {
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        for p in ps.iter().flatten() {
            mn = mn.min(p.0);
            mx = mx.max(p.0);
        }
        mx - mn
    };
    assert!((span(&polys_2x) - 2.0 * span(&polys_1x)).abs() < 0.5);
    assert!(!font_set
        .math_glyph_polys(sum_gid, 100.0, 100.0, 50.0, 100.0)
        .is_empty());

    // draw_styled produces non-zero coverage for 'x' and zero for space
    let mut canvas = Canvas::new(120, 120);
    font_set.draw_styled(MathStyle::Variable, 'x', 60.0, 20.0, 80.0, &mut canvas, 0);
    let filled: f32 = canvas.cov.iter().sum();
    assert!(
        filled > 50.0,
        "expected visible raster coverage for 'x', got {filled}"
    );

    let mut blank = Canvas::new(40, 40);
    font_set.draw_styled(MathStyle::Text, ' ', 40.0, 10.0, 20.0, &mut blank, 0);
    assert_eq!(blank.cov.iter().sum::<f32>(), 0.0);
}
