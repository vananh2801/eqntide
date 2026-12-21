use super::*;
use crate::latex::parse_latex_to_mathml;
use crate::{apply_symbol_notation, SymbolNotation};

#[test]
fn ams_backsim_uses_native_stix_reversed_tilde() {
    let font_set = fonts();
    assert!(font_set.has_glyph('∽'));
    let native_id = Charmap::new(&font_set.math).map('∽').unwrap();
    let upem = Fonts::units_per_em(&font_set.math);
    let native_segments =
        outline_to_segments(&font_set.math, native_id, upem, 1000.0, 50.0, 800.0).unwrap();
    let (min_x, min_y, max_x, max_y) = segments_bounds(&native_segments).unwrap();
    let mut expected_canvas = Canvas::new(1100, 1100);
    rasterize_segments(
        &native_segments,
        min_x,
        min_y,
        max_x,
        max_y,
        &mut expected_canvas,
    );
    let mut actual_canvas = Canvas::new(1100, 1100);
    font_set.draw(
        MathStyle::Symbol,
        '∽',
        1000.0,
        50.0,
        800.0,
        &mut actual_canvas,
    );
    assert!(actual_canvas.cov.iter().any(|coverage| *coverage > 0.9));
    assert_eq!(actual_canvas.cov, expected_canvas.cov);

    for level in 0..=2 {
        let glyph_id = GlyphId::from(font_set.ssty_glyph(native_id.to_u32() as u16, level));
        let expected =
            outline_to_segments(&font_set.math, glyph_id, upem, 1000.0, 0.0, 0.0).unwrap();
        let native = font_set
            .glyph_segments_styled(MathStyle::Symbol, '∽', 1000.0, 0.0, 0.0, level)
            .unwrap();
        assert_eq!(native, expected);
        assert_ne!(
            native,
            font_set
                .glyph_segments_styled(
                    MathStyle::Symbol,
                    TEXTBOOK_BACKSIM_GLYPH,
                    1000.0,
                    0.0,
                    0.0,
                    level
                )
                .unwrap()
        );
        let metrics = GlyphMetrics::new(&font_set.math, Size::unscaled(), LocationRef::default());
        assert_eq!(
            font_set.advance_styled(MathStyle::Symbol, '∽', upem, level),
            metrics.advance_width(glyph_id).unwrap()
        );
        let (min_x, min_y, max_x, max_y) =
            Fonts::glyph_px_bounds(&font_set.math, glyph_id, upem, 0.0, 0.0).unwrap();
        assert_eq!(
            font_set.ink_styled(MathStyle::Symbol, '∽', upem, level),
            ((-min_y).max(0.0), max_y.max(0.0))
        );
        assert_eq!(
            font_set.ink_x_styled(MathStyle::Symbol, '∽', upem, level),
            (min_x, max_x)
        );
    }
}

#[test]
fn textbook_backsim_metrics_and_outlines_use_the_reflected_inverted_lazy_s() {
    let font_set = fonts();
    assert!(font_set.has_glyph(TEXTBOOK_BACKSIM_GLYPH));
    for style in [
        MathStyle::Text,
        MathStyle::Symbol,
        MathStyle::Variable,
        MathStyle::VectorMatrix,
    ] {
        for level in 0..=2 {
            let source_level = if style == MathStyle::VectorMatrix {
                0
            } else {
                level
            };
            assert_eq!(
                font_set.advance_styled(style, TEXTBOOK_BACKSIM_GLYPH, 1000.0, level),
                font_set.advance_styled(MathStyle::Symbol, '∾', 1000.0, source_level)
            );
            assert_eq!(
                font_set.ink_styled(style, TEXTBOOK_BACKSIM_GLYPH, 1000.0, level),
                font_set.ink_styled(MathStyle::Symbol, '∾', 1000.0, source_level)
            );
            assert_eq!(
                font_set.ink_x_styled(style, TEXTBOOK_BACKSIM_GLYPH, 1000.0, level),
                font_set.ink_x_styled(MathStyle::Symbol, '∾', 1000.0, source_level)
            );
        }
    }
    let glyph = font_set.glyph_id_for_math(MathStyle::Symbol, '∾').unwrap();
    let (_, y_min, _, y_max) = font_set.math_glyph_bbox(glyph).unwrap();
    let source = font_set
        .glyph_segments(MathStyle::Symbol, '∾', 1000.0, 0.0, 0.0)
        .unwrap();
    let reflected = font_set
        .glyph_segments(MathStyle::Symbol, TEXTBOOK_BACKSIM_GLYPH, 1000.0, 0.0, 0.0)
        .unwrap();
    let center_sum = -f32::from(y_min) - f32::from(y_max);
    // Reflection plus reversed traversal must be an exact involution, including controls.
    assert_eq!(
        geometry::flip_and_reverse_contours(&reflected, center_sum),
        source
    );
    let signed_area = |polygon: &[(f32, f32)]| -> f32 {
        polygon
            .iter()
            .zip(polygon.iter().cycle().skip(1))
            .map(|(start, end)| start.0 * end.1 - end.0 * start.1)
            .sum()
    };
    let source_polys = font_set.glyph_polys(MathStyle::Symbol, '∾', 1000.0, 1000.0, 0.0, 0.0);
    let reflected_polys = font_set.glyph_polys(
        MathStyle::Symbol,
        TEXTBOOK_BACKSIM_GLYPH,
        1000.0,
        1000.0,
        0.0,
        0.0,
    );
    assert_eq!(source_polys.len(), reflected_polys.len());
    for (orig_poly, flipped_poly) in source_polys.iter().zip(reflected_polys.iter()) {
        assert!(
            signed_area(orig_poly) * signed_area(flipped_poly) > 0.0,
            "vertical flip plus contour reversal must preserve contour winding sign"
        );
    }
    let mut source_canvas = Canvas::new(1100, 1100);
    let mut target_canvas = Canvas::new(1100, 1100);
    font_set.draw(
        MathStyle::Symbol,
        '∾',
        1000.0,
        50.0,
        800.0,
        &mut source_canvas,
    );
    font_set.draw(
        MathStyle::Symbol,
        TEXTBOOK_BACKSIM_GLYPH,
        1000.0,
        50.0,
        800.0,
        &mut target_canvas,
    );
    assert!(target_canvas.cov.iter().any(|coverage| *coverage > 0.9));
    for y in 0..1100 {
        let source_y = (1600 - i32::from(y_min) - i32::from(y_max)) - 1 - y as i32;
        if !(0..1100).contains(&source_y) {
            continue;
        }
        for x in 0..1100 {
            assert!(
                (target_canvas.cov[y * 1100 + x] - source_canvas.cov[source_y as usize * 1100 + x])
                    .abs()
                    < 0.002
            );
        }
    }
}

#[test]
fn reversing_reflected_contours_preserves_quadratic_and_cubic_controls() {
    let outline = vec![
        Seg::Move(0.0, 0.0),
        Seg::Line(1.0, 2.0),
        Seg::Quad(3.0, 4.0, 5.0, 6.0),
        Seg::Cubic(7.0, 8.0, 9.0, 10.0, 11.0, 12.0),
        Seg::Close,
    ];
    assert_eq!(
        geometry::flip_and_reverse_contours(&outline, 20.0),
        vec![
            Seg::Move(11.0, 8.0),
            Seg::Cubic(9.0, 10.0, 7.0, 12.0, 5.0, 14.0),
            Seg::Quad(3.0, 16.0, 1.0, 18.0),
            Seg::Line(0.0, 20.0),
            Seg::Close
        ]
    );
}

#[test]
fn cap_height_triangle_has_opposite_winding_and_a_clear_interior() {
    let font_set = fonts();
    assert!(font_set.has_glyph('△'));
    for style in [MathStyle::Text, MathStyle::Variable, MathStyle::Symbol] {
        assert_eq!(font_set.advance_styled(style, '△', 1000.0, 0), 844.0);
        assert_eq!(font_set.ink_styled(style, '△', 1000.0, 0), (662.0, 0.0));
        assert_eq!(font_set.ink_x_styled(style, '△', 1000.0, 0), (40.0, 804.0));
        assert!((font_set.ink(style, 'A', 1000.0).0 - 662.0).abs() <= 2.0);
    }
    let mut canvas = Canvas::new(900, 750);
    font_set.draw(MathStyle::Symbol, '△', 1000.0, 0.0, 700.0, &mut canvas);
    assert_eq!(
        (canvas.cov[479 * 900 + 422] * 255.0).round() as u8,
        0,
        "triangle centroid must be empty"
    );
    for (x, y) in [(422, 670), (245, 369), (598, 369)] {
        assert!(canvas.cov[y * 900 + x] > 0.99, "solid stroke at {x},{y}");
    }
    let polygons = font_set.glyph_polys(MathStyle::Symbol, '△', 1000.0, 1000.0, 0.0, 0.0);
    let area = |polygon: &Vec<(f32, f32)>| -> f32 {
        polygon
            .iter()
            .zip(polygon.iter().cycle().skip(1))
            .map(|(start, end)| start.0 * end.1 - end.0 * start.1)
            .sum()
    };
    assert_eq!(polygons.len(), 2);
    assert!(area(&polygons[0]) * area(&polygons[1]) < 0.0);
}

#[test]
fn geometry_renders_across_vector_raster_and_interactive_outputs() {
    for latex in [
        r"\triangle ABC",
        r"\triangle ABC \backsim \triangle DEF",
        r"AB \parallel CD",
    ] {
        let canonical = parse_latex_to_mathml(latex).unwrap();
        for notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
            let projected = apply_symbol_notation(&canonical, notation);
            let emf = crate::render_emf(&projected, 18.0).unwrap();
            let png = crate::render_preview(&projected, 18.0).unwrap();
            let svg = crate::render_svg(&projected, 18.0).unwrap();
            let (alpha, interactive) =
                crate::render::render_interactive_alpha_scaled(&projected, 18.0, 1.0).unwrap();
            assert!(!emf.emf.is_empty());
            assert!(png.png.starts_with(b"\x89PNG"));
            assert!(svg.svg.contains("<path"));
            assert!(alpha.alpha.iter().any(|coverage| *coverage != 0));
            assert!(!interactive.regions.is_empty());
            for region in interactive.regions {
                let mut original = &canonical;
                let mut displayed = projected.as_ref();
                for index in region.path {
                    original = &original.children[index];
                    displayed = &displayed.children[index];
                }
                assert_eq!(original.tag, displayed.tag);
            }
            assert!((emf.width_pt - svg.width_pt).abs() < 0.01);
            assert!((emf.height_pt - svg.height_pt).abs() < 0.01);
            assert!((png.width_pt - emf.width_pt).abs() < 0.3);
            assert!((png.height_pt - emf.height_pt).abs() < 0.3);
        }
    }

    let sim = parse_latex_to_mathml(r"a \sim b").unwrap();
    let projected_sim = apply_symbol_notation(&sim, SymbolNotation::Textbook);
    assert_eq!(
        crate::render_svg(&sim, 18.0).unwrap().svg,
        crate::render_svg(&projected_sim, 18.0).unwrap().svg
    );
    assert_eq!(
        crate::render_emf(&sim, 18.0).unwrap().emf,
        crate::render_emf(&projected_sim, 18.0).unwrap().emf
    );

    // Textbook projection changes backsim and parallel outlines only.
    for latex in [r"a \backsim b", r"AB \parallel CD"] {
        let canonical = parse_latex_to_mathml(latex).unwrap();
        let ams_svg = crate::render_svg(&canonical, 18.0).unwrap().svg;
        let textbook_math = apply_symbol_notation(&canonical, SymbolNotation::Textbook);
        let textbook_svg = crate::render_svg(&textbook_math, 18.0).unwrap().svg;
        assert_ne!(ams_svg, textbook_svg, "SVG must differ for {latex}");
        assert_ne!(
            crate::render_emf(&canonical, 18.0).unwrap().emf,
            crate::render_emf(&textbook_math, 18.0).unwrap().emf,
            "EMF must differ for {latex}"
        );
    }
}

#[test]
fn triangle_layout_matches_cap_height_and_preserves_office_codepoint() {
    let triangle_only = parse_latex_to_mathml(r"\triangle").unwrap();
    let capital_a = parse_latex_to_mathml("A").unwrap();
    let triangle_abc = parse_latex_to_mathml(r"\triangle ABC").unwrap();

    let (tri_box, _) = crate::render::layout::layout_math(&triangle_only, 18.0).unwrap();
    let (cap_box, _) = crate::render::layout::layout_math(&capital_a, 18.0).unwrap();
    assert_eq!(
        tri_box.desc, 0.0,
        "triangle must sit cleanly on the baseline"
    );
    assert!(
        (tri_box.asc - cap_box.asc).abs() <= 1.0,
        "triangle ascent ({}) must match capital A ({})",
        tri_box.asc,
        cap_box.asc
    );

    // Triangle rendering is identical across both notations while OMML/MTEF keep U+25B3.
    let ams_svg = crate::render_svg(&triangle_abc, 18.0).unwrap().svg;
    let textbook_math = apply_symbol_notation(&triangle_abc, SymbolNotation::Textbook);
    let textbook_svg = crate::render_svg(&textbook_math, 18.0).unwrap().svg;
    assert_eq!(ams_svg, textbook_svg);

    for notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
        let projected = apply_symbol_notation(&triangle_abc, notation);
        let omml = crate::mathml_to_omml_xml(&projected).unwrap();
        assert!(omml.contains('△'));
        let mtef = crate::mathml_to_mtef_bytes(&projected).unwrap();
        let recovered = crate::mtef_to_mathml(&crate::mtef::build_mtef(&mtef)).unwrap();
        assert!(recovered.to_xml().contains('△'));
    }
}
