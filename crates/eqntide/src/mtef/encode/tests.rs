use super::*;
use crate::mtef::{
    char_record, TF_BACKSIM, TF_DOUBLESTRUCK, TF_MTEXTRA, TF_NUMBER, TF_PARALLEL, TF_SYMBOL,
    TF_TEXT, TF_VARIABLE,
};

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
fn thin_space_matches_native_mathtype_quantity_record() {
    // MathType 7.12.2 wrote this CHAR between 8.2 and kΩ in Word.
    let native = [0x02, 0x00, 0x98, 0x02, 0xEF];
    let math = MathNode::parse(r#"<math><mspace width="0.166667em"/></math>"#).unwrap();
    assert_eq!(mathml_to_mtef_bytes(&math).unwrap(), native);
    let (face, code) = crate::mtef::map_char_with_variant('\u{2009}', None, TF_TEXT);
    assert_eq!(char_record(face, code), native);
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
fn canonical_sim_stays_standard_and_parallel_uses_notation_font() {
    // `\sim` stays standard TF_SYMBOL with zero custom font definitions in both notations.
    let sim_code = '∼' as u32;
    assert_eq!(
        crate::mtef::charmap::map_char_with_variant('∼', None, TF_SYMBOL),
        (TF_SYMBOL, sim_code)
    );
    let sim_math = MathNode::with_children("math", vec![MathNode::leaf("mo", "∼")]);
    let sim_records = mathml_to_mtef_bytes(&sim_math).unwrap();
    assert_eq!(sim_records, char_record(TF_SYMBOL, sim_code));
    for notation in [crate::SymbolNotation::Textbook, crate::SymbolNotation::Ams] {
        let stream = crate::mtef::build_mtef_with_notation(&sim_records, notation);
        assert!(!stream.windows(9).any(|win| win == b"Yu Gothic"));
        assert!(!stream.windows(9).any(|win| win == b"MS Gothic"));
        assert!(!stream.windows(13).any(|win| win == b"Malgun Gothic"));
        assert!(!stream.windows(15).any(|win| win == b"WinAllCodePages"));
        assert!(!stream.windows(6).any(|window| window == b"Euclid"));
        let mut expected_stream = b"\x05\x00\x00\x05\x00DSMT5\x00\x00\x0a\x01\x00".to_vec();
        expected_stream.extend_from_slice(&sim_records);
        expected_stream.push(0x00);
        assert_eq!(stream, expected_stream);
    }
    assert_eq!(decoded(&sim_math).to_latex(), r"\sim");

    // `\parallel` uses MS Gothic (Plain) under Textbook and built-in MT Extra under Ams.
    assert_eq!(
        crate::mtef::charmap::map_char_with_variant('∥', None, TF_SYMBOL),
        (TF_PARALLEL, 0x2225)
    );
    let par_math = MathNode::with_children("math", vec![MathNode::leaf("mo", "∥")]);
    let par_records = mathml_to_mtef_bytes(&par_math).unwrap();
    assert_eq!(par_records, [0x02, 0x00, 0x79, 0x25, 0x22]);

    let par_tb =
        crate::mtef::build_mtef_with_notation(&par_records, crate::SymbolNotation::Textbook);
    assert_eq!(
        &par_tb[12..12 + super::super::EUCLID_AND_MS_GOTHIC_FONT_DEFS.len()],
        super::super::EUCLID_AND_MS_GOTHIC_FONT_DEFS
    );
    assert!(par_tb.windows(9).any(|win| win == b"MS Gothic"));
    assert!(!par_tb.windows(9).any(|win| win == b"Yu Gothic"));
    assert!(!par_tb.windows(13).any(|win| win == b"Malgun Gothic"));
    assert_eq!(
        crate::mtef::mtef_to_mathml(&par_tb).unwrap().to_latex(),
        r"\parallel"
    );

    let par_ams = crate::mtef::build_mtef_with_notation(&par_records, crate::SymbolNotation::Ams);
    assert!(!par_ams.windows(9).any(|win| win == b"MS Gothic"));
    assert!(!par_ams.windows(9).any(|win| win == b"Yu Gothic"));
    assert!(!par_ams.windows(15).any(|win| win == b"WinAllCodePages"));
    assert!(!par_ams.windows(6).any(|win| win == b"Euclid"));
    let mut expected_ams = b"\x05\x00\x00\x05\x00DSMT5\x00\x00\x0a\x01\x00".to_vec();
    expected_ams.extend_from_slice(&char_record(TF_MTEXTRA, 0x2225));
    expected_ams.push(0x00);
    assert_eq!(par_ams, expected_ams);
    assert_eq!(
        crate::mtef::mtef_to_mathml(&par_ams).unwrap().to_latex(),
        r"\parallel"
    );

    // Explicit double-bar fence `<mo fence="true">∥</mo>` always stays TF_MTEXTRA (never MS Gothic).
    let explicit_fence = MathNode::parse(r#"<math><mo fence="true">∥</mo></math>"#).unwrap();
    let fence_records = mathml_to_mtef_bytes(&explicit_fence).unwrap();
    assert_eq!(fence_records, char_record(TF_MTEXTRA, 0x2225));
    let fence_tb =
        crate::mtef::build_mtef_with_notation(&fence_records, crate::SymbolNotation::Textbook);
    assert!(!fence_tb.windows(9).any(|win| win == b"MS Gothic"));
    assert!(!fence_tb.windows(15).any(|win| win == b"WinAllCodePages"));

    for latex in [
        r"\triangle ABC \sim \triangle DEF",
        r"AB \parallel CD",
        r"\mathbb{R} \sim \mathbb{Q}",
        r"\mathbb{R} \parallel \mathbb{Q}",
    ] {
        let math = crate::latex::parse_latex_to_mathml(latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        let is_parallel = latex.contains("parallel");
        for notation in [crate::SymbolNotation::Textbook, crate::SymbolNotation::Ams] {
            let stream = crate::mtef::build_mtef_with_notation(&records, notation);
            let expect_ms_gothic = is_parallel && notation == crate::SymbolNotation::Textbook;
            assert!(!stream.windows(9).any(|win| win == b"Yu Gothic"));
            assert!(!stream.windows(12).any(|win| win == b"Cambria Math"));
            assert_eq!(
                stream.windows(9).any(|win| win == b"MS Gothic"),
                expect_ms_gothic,
                "{latex} / {notation:?}"
            );
            assert_eq!(
                stream.windows(15).any(|win| win == b"WinAllCodePages"),
                expect_ms_gothic,
                "{latex} / {notation:?}"
            );
            if !latex.contains("mathbb") && !expect_ms_gothic {
                assert!(!stream.windows(6).any(|window| window == b"Euclid"));
            }
            let recovered = crate::mtef::mtef_to_mathml(&stream).unwrap();
            assert_eq!(recovered.to_latex(), math.to_latex());
            let expected = if is_parallel { "∥" } else { "∼" };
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
}

#[test]
fn omml_slanted_parallel_encodes_with_notation_font_and_canonical_mtcode() {
    let xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>AB⫽CD</m:t></m:r></m:oMath>"#;
    let omml = crate::xml::parse(xml.as_bytes()).unwrap();
    let math = crate::omml_to_mathml(&omml).unwrap();
    assert!(math.find_all("mo").iter().any(|node| node.text == "⫽"));

    let records = mathml_to_mtef_bytes(&math).unwrap();
    let expected_records = [
        char_record(TF_VARIABLE, 'A' as u32),
        char_record(TF_VARIABLE, 'B' as u32),
        char_record(TF_PARALLEL, 0x2225),
        char_record(TF_VARIABLE, 'C' as u32),
        char_record(TF_VARIABLE, 'D' as u32),
    ]
    .concat();
    assert_eq!(records, expected_records);

    // Textbook wraps with MS Gothic Plain (`0x2225`).
    let tb_stream =
        crate::mtef::build_mtef_with_notation(&records, crate::SymbolNotation::Textbook);
    assert!(tb_stream.windows(9).any(|win| win == b"MS Gothic"));
    assert!(tb_stream.windows(15).any(|win| win == b"WinAllCodePages"));
    let recovered_tb = crate::mtef::mtef_to_mathml(&tb_stream).unwrap();
    assert_eq!(recovered_tb.to_latex(), r"AB \parallel CD");
    assert!(recovered_tb
        .find_all("mo")
        .iter()
        .any(|node| node.text == "∥"));

    // AMS rewrites to built-in MT Extra (`0x2225`) with zero custom font defs.
    let ams_stream = crate::mtef::build_mtef_with_notation(&records, crate::SymbolNotation::Ams);
    let expected_ams_records = [
        char_record(TF_VARIABLE, 'A' as u32),
        char_record(TF_VARIABLE, 'B' as u32),
        char_record(TF_MTEXTRA, 0x2225),
        char_record(TF_VARIABLE, 'C' as u32),
        char_record(TF_VARIABLE, 'D' as u32),
    ]
    .concat();
    let mut expected_ams_stream = b"\x05\x00\x00\x05\x00DSMT5\x00\x00\x0a\x01\x00".to_vec();
    expected_ams_stream.extend_from_slice(&expected_ams_records);
    expected_ams_stream.push(0x00);
    assert_eq!(ams_stream, expected_ams_stream);
    let recovered_ams = crate::mtef::mtef_to_mathml(&ams_stream).unwrap();
    assert_eq!(recovered_ams.to_latex(), r"AB \parallel CD");
    assert!(recovered_ams
        .find_all("mo")
        .iter()
        .any(|node| node.text == "∥"));
}

#[test]
fn backsim_uses_notation_font_with_native_five_byte_char_record() {
    assert_eq!(
        crate::mtef::charmap::map_char_with_variant('∽', None, TF_SYMBOL),
        (TF_BACKSIM, 0x223D)
    );
    let backsim_record = char_record(TF_BACKSIM, 0x223D);
    assert_eq!(backsim_record, [0x02, 0x00, 0x7A, 0x3D, 0x22]);

    for xml in [
        "<math><mo>∽</mo></math>",
        "<math><mo>△</mo><mi>A</mi><mo>∽</mo><mi>B</mi></math>",
        "<math><mi mathvariant=\"double-struck\">R</mi><mo>∽</mo><mi mathvariant=\"double-struck\">Q</mi></math>",
    ] {
        let math = MathNode::parse(xml).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        assert!(records
            .windows(backsim_record.len())
            .any(|window| window == backsim_record));
        if math.children.len() == 1 {
            assert_eq!(records, backsim_record);
        }
        assert_eq!(
            crate::mtef::build_mtef(&records),
            crate::mtef::build_mtef_with_notation(&records, crate::SymbolNotation::default())
        );
        assert_eq!(
            crate::mtef::make_equation_native(&records),
            crate::mtef::make_equation_native_with_notation(
                &records,
                crate::SymbolNotation::default()
            )
        );
        for notation in [crate::SymbolNotation::Textbook, crate::SymbolNotation::Ams] {
            let stream = crate::mtef::build_mtef_with_notation(&records, notation);
            let (definitions, font, style, absent_font) = match notation {
                crate::SymbolNotation::Textbook => (
                    super::super::EUCLID_AND_YU_GOTHIC_FONT_DEFS,
                    b"\x11\x08Yu Gothic\x00".as_slice(),
                    b"\x08\x04\x01".as_slice(),
                    b"Malgun Gothic".as_slice(),
                ),
                crate::SymbolNotation::Ams => (
                    super::super::EUCLID_AND_MALGUN_GOTHIC_FONT_DEFS,
                    b"\x11\x08Malgun Gothic\x00".as_slice(),
                    b"\x08\x04\x00".as_slice(),
                    b"Yu Gothic".as_slice(),
                ),
            };
            assert!(!stream
                .windows(absent_font.len())
                .any(|window| window == absent_font));
            let native = crate::mtef::make_equation_native_with_notation(&records, notation);
            assert_eq!(&native[28..], stream);
            let object_size = u32::from_le_bytes(native[8..12].try_into().unwrap());
            assert_eq!(object_size as usize, stream.len());
            assert_eq!(&stream[12..12 + definitions.len()], definitions);
            for definition in [b"\x13WinAllCodePages\x00".as_slice(), font, style] {
                assert_eq!(
                    stream
                        .windows(definition.len())
                        .filter(|window| *window == definition)
                        .count(),
                    1
                );
            }
            let recovered = crate::mtef::mtef_to_mathml(&stream).unwrap();
            assert!(recovered.to_xml().contains("<mo>∽</mo>"));
            assert_eq!(recovered.to_latex(), math.to_latex());
            if xml.contains('△') {
                assert!(recovered.to_xml().contains("<mo>△</mo>"));
                for variable in ["A", "B"] {
                    assert!(recovered
                        .iter()
                        .iter()
                        .any(|node| node.tag == "mi" && node.text == variable));
                }
            }
            if xml.contains("double-struck") {
                assert!(records
                    .windows(6)
                    .any(|window| window == char_record(TF_DOUBLESTRUCK, 0x211D)));
                for variable in ["R", "Q"] {
                    assert!(recovered.iter().iter().any(|node| node.tag == "mi"
                        && node.text == variable
                        && node.attr("mathvariant") == Some("double-struck")));
                }
            }
        }
    }
}

#[test]
fn latex_backsim_round_trips_losslessly_with_conditional_font_definitions() {
    for latex in [
        r"\triangle ABC \backsim \triangle DEF",
        r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD",
        r"\mathbb{R} \backsim \mathbb{Q}",
        r"a \sim b",
        r"AB \parallel CD",
    ] {
        let math = crate::latex::parse_latex_to_mathml(latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        let textbook =
            crate::mtef::build_mtef_with_notation(&records, crate::SymbolNotation::Textbook);
        let ams = crate::mtef::build_mtef_with_notation(&records, crate::SymbolNotation::Ams);
        let has_backsim = latex.contains(r"\backsim");
        let has_parallel = latex.contains(r"\parallel");
        assert_eq!(textbook == ams, !(has_backsim || has_parallel), "{latex}");
        assert_eq!(
            textbook.windows(9).any(|window| window == b"Yu Gothic"),
            has_backsim,
            "{latex}"
        );
        assert_eq!(
            textbook.windows(9).any(|window| window == b"MS Gothic"),
            has_parallel,
            "{latex}"
        );
        assert!(!textbook
            .windows(13)
            .any(|window| window == b"Malgun Gothic"));
        assert_eq!(
            textbook
                .windows(15)
                .any(|window| window == b"WinAllCodePages"),
            has_backsim || has_parallel,
            "{latex}"
        );
        if has_backsim && has_parallel {
            assert_eq!(
                &textbook[12..12 + super::super::EUCLID_AND_TEXTBOOK_FONT_DEFS.len()],
                super::super::EUCLID_AND_TEXTBOOK_FONT_DEFS
            );
        }

        assert!(!ams.windows(9).any(|window| window == b"Yu Gothic"));
        assert!(!ams.windows(9).any(|window| window == b"MS Gothic"));
        assert_eq!(
            ams.windows(13).any(|window| window == b"Malgun Gothic"),
            has_backsim,
            "{latex}"
        );
        assert_eq!(
            ams.windows(15).any(|window| window == b"WinAllCodePages"),
            has_backsim,
            "{latex}"
        );

        for stream in [&textbook, &ams] {
            let recovered = crate::mtef::mtef_to_mathml(stream).unwrap();
            assert_eq!(recovered.to_xml().contains("<mo>∽</mo>"), has_backsim);
            assert_eq!(recovered.to_xml().contains("<mo>∥</mo>"), has_parallel);
            assert_eq!(recovered.to_latex(), math.to_latex(), "{latex}");
        }
    }
}

#[test]
fn mathtype_7_inline_malgun_gothic_plain_backsim_decodes_canonically() {
    // Native inline records from Doc1.docx's oleObject5.bin, inside the main LINE.
    let stream = b"\x05\x00\x00\x07\x00DSMT7\x00\x00\x0a\x01\x00\x13WinAllCodePages\x00\x11\x06Malgun Gothic\x00\x08\x05\x00\x02\x00\x7f\x3d\x22\x00";
    let math = crate::mtef::mtef_to_mathml(stream).unwrap();
    let relations = math.find_all("mo");
    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].to_xml(), "<mo>∽</mo>");
    assert_eq!(math.to_latex(), r"\backsim");

    let textbook = crate::apply_symbol_notation(&math, crate::SymbolNotation::Textbook);
    assert_eq!(
        textbook.find_all("mo")[0].attr(crate::notation::TEXTBOOK_BACKSIM_ATTR),
        Some("true")
    );
    assert_eq!(textbook.to_latex(), r"\backsim");
    let ams = crate::apply_symbol_notation(&math, crate::SymbolNotation::Ams);
    assert!(matches!(ams, std::borrow::Cow::Borrowed(_)));
    assert!(ams.find_all("mo")[0]
        .attr(crate::notation::TEXTBOOK_BACKSIM_ATTR)
        .is_none());
    assert_eq!(ams.as_ref(), &math);
}

#[test]
fn ordinary_punctuation_encodes_as_tf_text_while_plain_and_other_ordinary_ops_keep_math_tf() {
    use crate::mtef::{char_record, TF_NUMBER, TF_SYMBOL, TF_TEXT};

    for ch in [',', ';', ':', '.'] {
        let mut text = String::new();
        text.push(ch);

        let ordinary = MathNode::with_children("math", vec![MathNode::ordinary_mo(&text)]);
        assert_eq!(
            mathml_to_mtef_bytes(&ordinary).unwrap(),
            char_record(TF_TEXT, ch as u32),
            "ordinary {ch}"
        );

        let plain = MathNode::with_children("math", vec![MathNode::leaf("mo", &text)]);
        assert_eq!(
            mathml_to_mtef_bytes(&plain).unwrap(),
            char_record(TF_SYMBOL, ch as u32),
            "plain {ch}"
        );
    }

    for ch in ['+', '='] {
        let mut text = String::new();
        text.push(ch);
        let ordinary = MathNode::with_children("math", vec![MathNode::ordinary_mo(&text)]);
        assert_eq!(
            mathml_to_mtef_bytes(&ordinary).unwrap(),
            char_record(TF_SYMBOL, ch as u32),
            "ordinary {ch}"
        );
    }

    let decimal = MathNode::with_children(
        "math",
        vec![
            MathNode::leaf("mn", "3"),
            MathNode::ordinary_mo(","),
            MathNode::leaf("mn", "14"),
        ],
    );
    let mut expected = char_record(TF_NUMBER, '3' as u32);
    expected.extend(char_record(TF_TEXT, ',' as u32));
    expected.extend(char_record(TF_NUMBER, '1' as u32));
    expected.extend(char_record(TF_NUMBER, '4' as u32));
    assert_eq!(mathml_to_mtef_bytes(&decimal).unwrap(), expected);

    // Decimal comma inside a single `<mn>` run (from Word OMML `3,14`) also encodes under `TF_TEXT`.
    let omml_decimal = MathNode::with_children("math", vec![MathNode::leaf("mn", "3,14")]);
    assert_eq!(mathml_to_mtef_bytes(&omml_decimal).unwrap(), expected);
}
