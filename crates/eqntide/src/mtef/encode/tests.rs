use super::*;
use crate::mtef::{char_record, TF_MTEXTRA, TF_NUMBER, TF_SYMBOL, TF_TEXT, TF_VARIABLE};

fn decoded(math: &MathNode) -> MathNode {
    crate::mtef::mtef_to_mathml(&crate::mtef::build_mtef(
        &mathml_to_mtef_bytes(math).unwrap(),
    ))
    .unwrap()
}

#[test]
fn emits_stable_leaf_character_records() {
    let math = MathNode::parse("<math><mi>x</mi><mo>+</mo><mn>2</mn></math>").unwrap();
    assert_eq!(
        mathml_to_mtef_bytes(&math).unwrap(),
        [
            char_record(TF_VARIABLE, 'x' as u32),
            char_record(TF_SYMBOL, '+' as u32),
            char_record(TF_NUMBER, '2' as u32),
        ]
        .concat()
    );
}

#[test]
fn space_only_text_emits_text_space_records() {
    for text in [" ", "\u{00A0}", " \u{00A0} "] {
        let count = text.chars().count();
        let math = MathNode::with_children("math", vec![MathNode::leaf("mtext", text)]);
        assert_eq!(
            mathml_to_mtef_bytes(&math).unwrap(),
            char_record(TF_TEXT, 0x20).repeat(count),
        );
        let decoded_math = decoded(&math);
        let runs = &decoded_math.children[0].children;
        assert_eq!(runs, &vec![MathNode::leaf("mtext", "\u{00A0}"); count]);
    }
}

#[test]
fn palette_spacing_fraction_and_matrix_variants_survive_mtef() {
    for width in ["0.166667em", "0.222222em", "0.277778em", "1em", "2em"] {
        let math = MathNode::parse(&format!(
            "<math><mi>x</mi><mspace width=\"{width}\"/><mi>y</mi></math>"
        ))
        .unwrap();
        let out = decoded(&math);
        let space = out
            .iter()
            .into_iter()
            .find(|node| node.tag == "mspace")
            .expect("explicit space must not disappear");
        assert!(
            (crate::symbols::misc::space_width_em(space.attr("width").unwrap())
                - crate::symbols::misc::space_width_em(width))
            .abs()
                < 0.00001
        );
    }

    let small = decoded(
        &MathNode::parse("<math><mfrac displaystyle=\"false\"><mi>x</mi><mi>y</mi></mfrac></math>")
            .unwrap(),
    );
    assert!(small
        .iter()
        .iter()
        .any(|node| node.tag == "mfrac" && node.attr("displaystyle") == Some("false")));

    let diag = decoded(
        &MathNode::parse("<math><mfrac bevelled=\"true\"><mi>x</mi><mi>y</mi></mfrac></math>")
            .unwrap(),
    );
    assert!(diag
        .iter()
        .iter()
        .any(|node| node.tag == "mfrac" && node.attr("bevelled") == Some("true")));

    let table = decoded(
        &MathNode::parse(
            "<math><mtable columnalign=\"right\"><mtr><mtd><mi>x</mi></mtd><mtd><mi>y</mi></mtd></mtr><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr></mtable></math>",
        )
        .unwrap(),
    );
    assert!(table
        .iter()
        .iter()
        .any(|node| node.tag == "mtable" && node.attr("columnalign") == Some("right")));
}

#[test]
fn labeled_arrow_directions_and_both_slots_survive_mtef() {
    for arrow in ["→", "←", "↔", "⇄", "⇌", "⇒", "⇐", "⇔", "⇀", "↼", "⇋", "↦"]
    {
        let math = MathNode::parse(&format!(
            "<math><munderover><mo>{arrow}</mo><mi>a</mi><mi>b</mi></munderover></math>"
        ))
        .unwrap();
        let out = decoded(&math);
        let nodes = out.iter();
        assert!(
            nodes.iter().any(|node| node.text == arrow),
            "arrow changed: {arrow}: {out:?}"
        );
        assert!(
            nodes.iter().any(|node| node.text == "a") && nodes.iter().any(|node| node.text == "b"),
            "lost label: {arrow}"
        );
    }
}

#[test]
fn consecutive_bigops_and_oversized_matrices_fail_cleanly() {
    let mut bigop_children: Vec<MathNode> = (0..400).map(|_| MathNode::leaf("mo", "∑")).collect();
    bigop_children.push(MathNode::leaf("mi", "x"));
    let flat_bigops = MathNode::with_children("math", bigop_children);
    assert!(matches!(
        mathml_to_mtef_bytes(&flat_bigops),
        Err(crate::error::Error::TooDeep)
    ));

    let mut rows = Vec::with_capacity(200);
    let mut wide_row = MathNode::new("mtr");
    for _ in 0..80 {
        wide_row.children.push(MathNode::with_children(
            "mtd",
            vec![MathNode::leaf("mn", "1")],
        ));
    }
    rows.push(wide_row);
    for _ in 0..199 {
        rows.push(MathNode::new("mtr"));
    }
    let jagged_matrix =
        MathNode::with_children("math", vec![MathNode::with_children("mtable", rows)]);
    assert!(matches!(
        mathml_to_mtef_bytes(&jagged_matrix),
        Err(crate::error::Error::InvalidMtef(_))
    ));
}

#[test]
fn matrix_boundaries_preserve_cell_values_and_reject_overflow() {
    for (height, width) in [(2, 64), (2, 65), (3, 100), (127, 127), (128, 2), (2, 128)] {
        let rows = (0..height)
            .map(|row| {
                let cells = (0..width)
                    .map(|col| {
                        let value = (row * width + col + 1).to_string();
                        MathNode::with_children("mtd", vec![MathNode::leaf("mn", &value)])
                    })
                    .collect();
                MathNode::with_children("mtr", cells)
            })
            .collect();
        let math = MathNode::with_children("math", vec![MathNode::with_children("mtable", rows)]);
        if width > 127 || height > 127 {
            assert!(matches!(
                mathml_to_mtef_bytes(&math),
                Err(crate::Error::InvalidMtef(_))
            ));
            continue;
        }
        let result = decoded(&math);
        let table = result
            .iter()
            .into_iter()
            .find(|node| node.tag == "mtable")
            .unwrap();
        assert_eq!(table.children.len(), height);
        for (row, line) in table.children.iter().enumerate() {
            assert_eq!(line.children.len(), width);
            for (col, cell) in line.children.iter().enumerate() {
                assert_eq!(cell.tag, "mtd");
                let digits: String = cell
                    .children
                    .iter()
                    .map(|number| number.text.as_str())
                    .collect();
                assert_eq!(digits, (row * width + col + 1).to_string());
            }
        }
    }
}

#[test]
fn canonical_geometry_symbols_stay_standard_without_custom_font_defs() {
    for (symbol, expected_tf, expected_latex) in
        [('∼', TF_SYMBOL, r"\sim"), ('∥', TF_MTEXTRA, r"\parallel")]
    {
        let code = symbol as u32;
        assert_eq!(
            crate::mtef::charmap::map_char_with_variant(symbol, None, TF_SYMBOL),
            (expected_tf, code)
        );
        let math = MathNode::with_children("math", vec![MathNode::leaf("mo", &symbol.to_string())]);
        let records = mathml_to_mtef_bytes(&math).unwrap();
        assert_eq!(records, char_record(expected_tf, code));
        let stream = crate::mtef::build_mtef(&records);
        assert!(!stream.windows(12).any(|win| win == b"Cambria Math"));
        assert!(!stream.windows(3).any(|win| win == b"\x08\x04\x00"));
        let recovered = decoded(&math);
        assert_eq!(recovered.to_latex(), expected_latex);
    }

    for latex in [
        r"\triangle ABC \sim \triangle DEF",
        r"AB \parallel CD",
        r"\mathbb{R} \sim \mathbb{Q}",
        r"\mathbb{R} \parallel \mathbb{Q}",
    ] {
        let math = crate::latex::parse_latex_to_mathml(latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        let stream = crate::mtef::build_mtef(&records);
        assert!(!stream.windows(12).any(|win| win == b"Cambria Math"));
        let recovered = decoded(&math);
        assert_eq!(recovered.to_latex(), math.to_latex());
        let expected = if latex.contains("parallel") {
            "∥"
        } else {
            "∼"
        };
        assert!(recovered
            .iter()
            .iter()
            .any(|node| node.tag == "mo" && node.text == expected));
        if latex.contains("triangle") {
            assert!(recovered.to_xml().contains('△'));
        }
        if latex.contains("mathbb") {
            assert!(recovered.iter().iter().any(|node| node.tag == "mi"
                && node.text == "R"
                && node.attr("mathvariant") == Some("double-struck")));
        }
    }
}
