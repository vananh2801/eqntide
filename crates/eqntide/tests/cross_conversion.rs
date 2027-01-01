use eqntide::latex::parse_latex_to_mathml;
use eqntide::mtef::decode::mtef_to_mathml;
use eqntide::mtef::encode::mathml_to_mtef_bytes;
use eqntide::mtef::{build_mtef, make_equation_native};
use eqntide::omml::{mathml_to_omml_xml, omml_to_mathml, NS_M};
use eqntide::render::render_preview;
use eqntide::xml;
use eqntide::{
    extract_mtef_from_emf, make_ole, mathml_to_latex, ole_to_mathml, render_emf, MathNode,
};

fn count_omml(root: &xml::Element, local: &str) -> usize {
    root.iter()
        .into_iter()
        .filter(|e| e.is(NS_M, local))
        .count()
}

fn collect_text(node: &MathNode) -> String {
    let mut s = node.text.clone();
    for c in &node.children {
        s.push_str(&collect_text(c));
    }
    s
}

fn decode_omml_str(omml_xml: &str) -> MathNode {
    let root = xml::parse(omml_xml.as_bytes()).expect("valid OMML XML");
    omml_to_mathml(&root).expect("decode OMML")
}

fn roundtrip_text_through_mathtype(math: &MathNode, expected: &str) -> MathNode {
    let records = mathml_to_mtef_bytes(math).unwrap();
    let mtef = build_mtef(&records);
    let ole = make_ole(&make_equation_native(&records)).unwrap();
    let decoded = ole_to_mathml(&ole).unwrap();
    assert_eq!(mtef_to_mathml(&mtef).unwrap(), decoded);
    assert_eq!(collect_text(&decoded).replace('\u{00A0}', " "), expected);
    let spaces: usize = decoded
        .find_all("mtext")
        .into_iter()
        .map(|node| node.text.matches('\u{00A0}').count())
        .sum();
    assert_eq!(spaces, expected.matches(' ').count());

    let emf = render_emf(math, 12.0).unwrap();
    let expected_emf_mtef = eqntide::mtef::build_mtef_with_source(
        &records,
        eqntide::SymbolNotation::default(),
        eqntide::mtef::select_tex_source(None, math).as_deref(),
    );
    assert_eq!(extract_mtef_from_emf(&emf.emf).unwrap(), expected_emf_mtef);
    assert!(!render_preview(math, 12.0).unwrap().png.is_empty());
    decoded
}

#[test]
fn omml_text_and_unit_spaces_survive_mathtype() {
    for (runs, expected) in [
        (
            r#"<m:r><m:t>5</m:t></m:r><m:r><m:t xml:space="preserve"> </m:t></m:r><m:r><m:rPr><m:nor/></m:rPr><m:t>cm</m:t></m:r>"#,
            "5 cm",
        ),
        (
            r#"<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space="preserve">với </m:t></m:r>"#,
            "với ",
        ),
        (
            r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t xml:space="preserve">m </m:t></m:r>"#,
            "m ",
        ),
    ] {
        let math = decode_omml_str(&format!(r#"<m:oMath xmlns:m="{NS_M}">{runs}</m:oMath>"#));
        assert_eq!(collect_text(&math), expected);
        roundtrip_text_through_mathtype(&math, expected);
    }
}

#[test]
fn mathtype_text_characters_recombine_into_one_latex_text_span() {
    let source = r"\text{ khi}x\text{ với }";
    let math = parse_latex_to_mathml(source).unwrap();
    let roundtrip = roundtrip_text_through_mathtype(&math, " khix với ");
    assert_eq!(mathml_to_latex(&roundtrip), source);
}

#[test]
fn latex_text_and_spaces_survive_mathtype_and_latex_serialization() {
    for (source, expected) in [
        (r"\text{hello world}", "hello world"),
        (r"\text{5 cm}", "5 cm"),
        (r"\text{m/s}", "m/s"),
        (r"\text{ với  }", " với  "),
        (r"\text{m }", "m "),
        (r"\text{ }", " "),
    ] {
        let math = parse_latex_to_mathml(source).unwrap();
        let roundtrip = roundtrip_text_through_mathtype(&math, expected);
        let latex = mathml_to_latex(&roundtrip);
        let reparsed = parse_latex_to_mathml(&latex).unwrap();
        assert_eq!(collect_text(&reparsed), expected, "{source} -> {latex}");
        assert_eq!(
            reparsed
                .find_all("mtext")
                .iter()
                .map(|span| span.text.matches(' ').count())
                .sum::<usize>(),
            expected.matches(' ').count(),
            "{source} -> {latex}",
        );
    }
}

fn roundtrip_omml_mtef_omml(latex: &str) -> (String, MathNode, String, MathNode) {
    let orig = parse_latex_to_mathml(latex).expect("parse latex");
    let omml1 = mathml_to_omml_xml(&orig).expect("orig -> OMML");
    let from_omml = decode_omml_str(&omml1);
    let mtef_records = mathml_to_mtef_bytes(&from_omml).expect("OMML MathML -> MTEF");
    let mtef = build_mtef(&mtef_records);
    let from_mtef = mtef_to_mathml(&mtef).expect("MTEF -> MathML");
    let omml2 = mathml_to_omml_xml(&from_mtef).expect("MTEF MathML -> OMML");
    let final_mathml = decode_omml_str(&omml2);
    (omml1, from_mtef, omml2, final_mathml)
}

fn roundtrip_mtef_omml_mtef(latex: &str) -> (MathNode, String, MathNode) {
    let orig = parse_latex_to_mathml(latex).expect("parse latex");
    let mtef1 = build_mtef(&mathml_to_mtef_bytes(&orig).expect("orig -> MTEF"));
    let from_mtef1 = mtef_to_mathml(&mtef1).expect("MTEF1 -> MathML");
    let omml = mathml_to_omml_xml(&from_mtef1).expect("MTEF MathML -> OMML");
    let from_omml = decode_omml_str(&omml);
    let mtef2 = build_mtef(&mathml_to_mtef_bytes(&from_omml).expect("OMML MathML -> MTEF"));
    let from_mtef2 = mtef_to_mathml(&mtef2).expect("MTEF2 -> MathML");
    (from_mtef1, omml, from_mtef2)
}

#[test]
fn bug1_under_arrows_and_labeled_arrows_preserve_roles_across_omml_and_mtef() {
    for (latex, arrow_char) in [
        (r"\underleftarrow{AB}", "←"),
        (r"\underrightarrow{AB}", "→"),
        (r"\underleftrightarrow{AB}", "↔"),
        (r"\underleftharpoon{AB}", "↼"),
        (r"\underrightharpoon{AB}", "⇀"),
    ] {
        let (omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        let omml1_el = xml::parse(omml1.as_bytes()).unwrap();
        assert_eq!(
            count_omml(&omml1_el, "groupChr"),
            1,
            "{latex} omml1: {omml1}"
        );

        let omml2_el = xml::parse(omml2.as_bytes()).unwrap();
        assert_eq!(
            count_omml(&omml2_el, "groupChr"),
            1,
            "{latex} omml2: {omml2}"
        );

        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "munder" && n.attr("accentunder") == Some("true")),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        let under = final_mathml
            .iter()
            .into_iter()
            .find(|n| n.tag == "munder")
            .unwrap_or_else(|| panic!("{latex} missing munder: {}", final_mathml.to_xml()));
        assert_eq!(under.children[1].tag, "mo");
        assert_eq!(under.children[1].text, arrow_char);
        assert!(!final_mathml.iter().iter().any(|n| n.tag == "mover"));
    }

    // Labeled arrows must stay labeled arrows, not under-accents
    for (latex, expect_tag) in [
        (r"\overset{f}{\rightarrow}", "mover"),
        (r"\underset{f}{\rightarrow}", "munder"),
    ] {
        let (_omml1, from_mtef, _omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        for tree in [&from_mtef, &final_mathml] {
            let node = tree
                .iter()
                .into_iter()
                .find(|n| n.tag == expect_tag)
                .unwrap_or_else(|| panic!("{latex}: {}", tree.to_xml()));
            assert_eq!(
                collect_text(&node.children[0]),
                "→",
                "{latex}: {}",
                tree.to_xml()
            );
            assert_eq!(
                collect_text(&node.children[1]),
                "f",
                "{latex}: {}",
                tree.to_xml()
            );
        }
    }
}

#[test]
fn bug2_over_and_under_harpoon_directions_survive_both_directions() {
    for (latex, expected) in [
        (r"\overleftharpoon{a}", "↼"),
        (r"\overrightharpoon{a}", "⇀"),
        (r"\underleftharpoon{a}", "↼"),
        (r"\underrightharpoon{a}", "⇀"),
    ] {
        let (_omml1, from_mtef, _omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == expected),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            final_mathml
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text.contains(expected)
                    || n.text == "\u{20D0}"
                    || n.text == "\u{20D1}"),
            "{latex} final_mathml: {}",
            final_mathml.to_xml()
        );

        let (m1, _omml, m2) = roundtrip_mtef_omml_mtef(latex);
        assert!(
            m1.iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == expected),
            "{latex} m1: {}",
            m1.to_xml()
        );
        assert!(
            m2.iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == expected),
            "{latex} m2: {}",
            m2.to_xml()
        );
    }
}

#[test]
fn bug3_prescripts_with_postscripts_survive_both_directions() {
    for (latex, slots) in [
        (r"\prescript{a}{}{b}^{c}", ["b", "", "c", "", "", "a"]),
        (r"\prescript{}{b}{a}_{c}", ["a", "c", "", "", "b", ""]),
        (
            r"\prescript{a}{b}{c}_{d}^{e}",
            ["c", "d", "e", "", "b", "a"],
        ),
        (
            r"\prescript{235}{92}{\mathrm{U}}_{2}^{+}",
            ["U", "2", "+", "", "92", "235"],
        ),
    ] {
        let original = parse_latex_to_mathml(latex).unwrap();
        let metrics = eqntide::render::measure(&original, 12.).unwrap();
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        let (first, omml, last) = roundtrip_mtef_omml_mtef(latex);
        for xml_source in [&omml, &omml2] {
            assert_eq!(
                count_omml(&xml::parse(xml_source.as_bytes()).unwrap(), "sPre"),
                1,
                "{latex}: {xml_source}"
            );
        }
        for math in [&original, &from_mtef, &final_mathml, &first, &last] {
            let scripts = math.find_all("mmultiscripts");
            assert_eq!(scripts.len(), 1, "{latex}: {}", math.to_xml());
            let children = &scripts[0].children;
            assert_eq!(
                children.iter().map(collect_text).collect::<Vec<_>>(),
                slots,
                "{latex}: {}",
                math.to_xml()
            );
            assert_eq!(children[3].tag, "mprescripts");
            for index in [1, 2, 4, 5] {
                assert_eq!(children[index].tag == "none", slots[index].is_empty());
            }
            assert_eq!(
                eqntide::render::measure(math, 12.).unwrap(),
                metrics,
                "{latex}: {}",
                math.to_xml()
            );
        }
    }
}

#[test]
fn latex_prime_spellings_share_native_records_and_export_as_apostrophes() {
    for order in 1..=3 {
        let canonical = format!("f{}", "'".repeat(order));
        let primes = r"\prime".repeat(order);
        let typed = parse_latex_to_mathml(&canonical).unwrap();
        let expected = mathml_to_mtef_bytes(&typed).unwrap();
        for source in [format!("f{primes}"), format!("f^{{{primes}}}")] {
            let parsed = parse_latex_to_mathml(&source).unwrap();
            assert_eq!(parsed.to_latex(), canonical);
            let records = mathml_to_mtef_bytes(&parsed).unwrap();
            assert_eq!(records, expected, "{source}");
            let decoded = mtef_to_mathml(&build_mtef(&records)).unwrap();
            assert_eq!(decoded.to_latex(), canonical);
        }
    }
}

#[test]
fn mathtype_typed_primes_match_native_primes_on_first_save() {
    use eqntide::mtef::{EMB_1PRIME, EMB_2PRIME, EMB_3PRIME};

    for (order, embellishment) in [(1, EMB_1PRIME), (2, EMB_2PRIME), (3, EMB_3PRIME)] {
        // MathType emits a TF_FUNCTION CHAR for each keyboard apostrophe.
        let mut keyboard = vec![2, 0, 0x83, b'f', 0];
        for _ in 0..order {
            keyboard.extend([2, 0, 0x82, b'\'', 0]);
        }
        let mut native = vec![2, 1, 0x83, b'f', 0, 6, 0, embellishment, 0];
        for records in [&mut keyboard, &mut native] {
            records.extend([
                2, 0, 0x82, b'(', 0, 2, 0, 0x83, b'x', 0, 2, 0, 0x82, b')', 0,
            ]);
        }
        let imported = ole_to_mathml(&make_ole(&make_equation_native(&keyboard)).unwrap()).unwrap();
        let palette = mtef_to_mathml(&build_mtef(&native)).unwrap();
        let typed = parse_latex_to_mathml(&format!("f{}(x)", "'".repeat(order))).unwrap();
        assert_eq!(imported, palette);
        let first_save = render_emf(&imported, 13.).unwrap();
        let reopened = mtef_to_mathml(&extract_mtef_from_emf(&first_save.emf).unwrap()).unwrap();
        assert_eq!(reopened, imported);
        for expected in [&typed, &reopened] {
            assert!(first_save.emf == render_emf(expected, 13.).unwrap().emf);
        }
    }
}

#[test]
fn derivatives_keep_marks_out_of_power_slots() {
    use eqntide::latex::is_verified_latex;
    use eqntide::mtef::{EMB_1PRIME, EMB_2PRIME, EMB_3PRIME, TM_SUBSUP, TM_SUP};

    for (source, glyph, code) in [
        ("f'", "′", EMB_1PRIME),
        ("f''", "″", EMB_2PRIME),
        ("f'''", "‴", EMB_3PRIME),
        ("f_i'", "′", EMB_1PRIME),
        ("f''_i", "″", EMB_2PRIME),
        (r"f^{\prime\prime\prime}", "‴", EMB_3PRIME),
        (r"\prescript{a}{b}{f}''", "″", EMB_2PRIME),
        (r"\prescript{a}{b}{f}_{i}^{\prime}", "′", EMB_1PRIME),
        ("(fg)'", "′", EMB_1PRIME),
        (r"\frac{f}{g}'", "′", 0),
    ] {
        let math = parse_latex_to_mathml(source).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        if code != 0 {
            assert!(
                records.windows(3).any(|bytes| bytes == [6, 0, code]),
                "{source}"
            );
        }
        assert!(
            !records.windows(4).any(|bytes| bytes[0..2] == [3, 0]
                && matches!(bytes[2], TM_SUP | TM_SUBSUP)
                && bytes[3] == 0),
            "{source}"
        );
        let xml = mathml_to_omml_xml(&math).unwrap();
        let root = eqntide::xml::parse(xml.as_bytes()).unwrap();
        assert_eq!(
            count_omml(&root, "sSup") + count_omml(&root, "sSubSup"),
            0,
            "{source}"
        );
        if source == "(fg)'" {
            assert_eq!(count_omml(&root, "d"), 1);
        }
        let word = decode_omml_str(&xml);
        let mathtype = mtef_to_mathml(&build_mtef(&records)).unwrap();
        let emf = render_emf(&math, 12.).unwrap();
        let preview = mtef_to_mathml(&extract_mtef_from_emf(&emf.emf).unwrap()).unwrap();
        for decoded in [&math, &word, &mathtype, &preview] {
            assert!(
                decoded.find_all("msup").is_empty() && decoded.find_all("msubsup").is_empty(),
                "{source}: {}",
                decoded.to_xml()
            );
            assert!(decoded.find_all("mo").iter().any(|mark| mark.text == glyph));
            assert!(
                is_verified_latex(source, decoded),
                "{source}: {}",
                decoded.to_xml()
            );
            assert!(
                is_verified_latex(&decoded.to_latex(), decoded),
                "{source}: {}",
                decoded.to_latex()
            );
        }
    }
}

#[test]
fn bug4_bigops_nolimits_and_tm_union_inter_roundtrip() {
    let (_omml1, from_mtef, omml2, final_mathml) =
        roundtrip_omml_mtef_omml(r"\bigwedge\nolimits_{a} b");
    assert!(
        from_mtef.iter().iter().any(|n| n.tag == "msub"),
        "expected msub for TM_INTOP, got {}",
        from_mtef.to_xml()
    );
    assert!(
        omml2.contains(r#"m:val="subSup""#),
        "expected subSup in omml2: {omml2}"
    );
    assert!(
        final_mathml
            .iter()
            .iter()
            .any(|n| n.attr("data-limloc") == Some("subSup")),
        "expected data-limloc=\"subSup\" in {}",
        final_mathml.to_xml()
    );

    let (m1, _omml, m2) = roundtrip_mtef_omml_mtef(r"\bigvee\nolimits_{a}^{b} c");
    assert!(m1.iter().iter().any(|n| n.tag == "msubsup"));
    assert!(m2.iter().iter().any(|n| n.tag == "msubsup"));

    for (latex, glyph) in [
        (r"\bigcup\limits_{a}^{b} c", "⋃"),
        (r"\bigcap\limits_{a}^{b} c", "⋂"),
    ] {
        let (_omml1, from_mtef, _omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == glyph),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            final_mathml
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == glyph),
            "{latex} final_mathml: {}",
            final_mathml.to_xml()
        );
    }
}

#[test]
fn bug5_combined_over_under_limits_and_leftrightharpoons_roundtrip() {
    for (latex, base_glyph, is_arrow) in [
        (r"\overset{a}{\underset{b}{c}}", "c", false),
        (r"\overset{a}{\underset{b}{\Rightarrow}}", "⇒", true),
        (r"\overset{a}{\underset{b}{\leftrightharpoons}}", "⇋", true),
        (
            r"A \overset{f}{\underset{g}{\leftrightharpoons}} B",
            "⇋",
            true,
        ),
    ] {
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        let omml2_el = xml::parse(omml2.as_bytes()).unwrap();
        assert!(
            count_omml(&omml2_el, "sSubSup") == 0,
            "{latex} downgraded to sSubSup: {omml2}"
        );
        if is_arrow {
            assert!(
                count_omml(&omml2_el, "groupChr") >= 1
                    && (count_omml(&omml2_el, "limLow") >= 1
                        || count_omml(&omml2_el, "limUpp") >= 1),
                "{latex} expected stretchy groupChr + limit in {omml2}"
            );
        } else {
            assert!(
                count_omml(&omml2_el, "limLow") >= 1 && count_omml(&omml2_el, "limUpp") >= 1,
                "{latex} expected limLow+limUpp in {omml2}"
            );
        }
        assert!(
            from_mtef.iter().iter().any(|n| n.tag == "munderover"),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            final_mathml
                .iter()
                .iter()
                .any(|n| n.tag == "munderover" && n.children[0].text == base_glyph),
            "{latex} final_mathml: {}",
            final_mathml.to_xml()
        );
    }

    // Single-sided leftrightharpoons must remain `<mo>⇋</mo>` (not `<mtext>`)
    let (_omml1, from_mtef, _omml2, final_mathml) =
        roundtrip_omml_mtef_omml(r"\overset{a}{\leftrightharpoons}");
    assert!(
        from_mtef
            .iter()
            .iter()
            .any(|n| n.tag == "mo" && n.text == "⇋"),
        "{}",
        from_mtef.to_xml()
    );
    assert!(
        !from_mtef.iter().iter().any(|n| n.tag == "mtext"),
        "{}",
        from_mtef.to_xml()
    );
    let latex_out = mathml_to_latex(&final_mathml);
    assert!(!latex_out.contains(r"\text{"), "{latex_out}");
}

#[test]
fn bug6_single_column_matrices_preserve_center_default() {
    for latex in [
        r"\begin{matrix} a \\ b \end{matrix}",
        r"\begin{gathered} a \\ b \end{gathered}",
    ] {
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        let tbl_mtef = from_mtef
            .iter()
            .into_iter()
            .find(|n| n.tag == "mtable")
            .unwrap();
        assert_ne!(
            tbl_mtef.attr("columnalign"),
            Some("left"),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            !omml2.contains(r#"m:val="left""#),
            "{latex} omml2 forced left: {omml2}"
        );
        let tbl_final = final_mathml
            .iter()
            .into_iter()
            .find(|n| n.tag == "mtable")
            .unwrap();
        assert_ne!(tbl_final.attr("columnalign"), Some("left"));
    }
}

#[test]
fn bug7_diacritics_primes_backprime_underparen_and_doublestruck_roundtrip() {
    // \check{a} must not turn into \hat
    {
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(r"\check{a}");
        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == "ˇ"),
            "from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(omml2.contains("\u{030C}"), "omml2: {omml2}");
        assert_eq!(mathml_to_latex(&final_mathml), r"\check{a}");
    }

    // \mathring{a} must remain an <m:acc> ring accent
    {
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(r"\mathring{a}");
        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "mover" && n.attr("accent") == Some("true")),
            "from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            count_omml(&xml::parse(omml2.as_bytes()).unwrap(), "acc") == 1,
            "{omml2}"
        );
        assert_eq!(mathml_to_latex(&final_mathml), r"\mathring{a}");
    }

    // \underparen{AB} must preserve groupChr instead of limLow + mtext
    {
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(r"\underparen{AB}");
        assert!(
            !from_mtef.iter().iter().any(|n| n.tag == "mtext"),
            "from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            count_omml(&xml::parse(omml2.as_bytes()).unwrap(), "groupChr") == 1,
            "{omml2}"
        );
        assert_eq!(mathml_to_latex(&final_mathml), r"\underparen{AB}");
    }

    // {a}'' and {a}''' must not split trailing primes into <mtext>'</mtext>
    for (latex, expected_prime) in [(r"{a}''", "″"), (r"{a}'''", "‴")] {
        let (_omml1, from_mtef, _omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        assert!(
            !from_mtef.iter().iter().any(|n| n.tag == "mtext"),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == expected_prime),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(
            final_mathml
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == expected_prime),
            "{latex} final_mathml: {}",
            final_mathml.to_xml()
        );
    }

    // {a}^{\backprime} must keep ‵ (U+2035) as post-superscript
    {
        let (_omml1, from_mtef, omml2, final_mathml) =
            roundtrip_omml_mtef_omml(r"{a}^{\backprime}");
        assert!(
            !from_mtef.iter().iter().any(|n| n.tag == "mmultiscripts"),
            "backprime jumped to prescript: {}",
            from_mtef.to_xml()
        );
        assert!(
            from_mtef
                .iter()
                .iter()
                .any(|n| n.tag == "mo" && n.text == "‵"),
            "from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(omml2.contains("‵"), "omml2: {omml2}");
        assert!(
            final_mathml
                .iter()
                .iter()
                .any(|n| n.tag == "msup" && n.children[1].text == "‵"),
            "final_mathml: {}",
            final_mathml.to_xml()
        );
    }

    // Double-struck number sets keep double-struck variant across both directions
    for (latex, letter) in [
        (r"\mathbb{R}", "R"),
        (r"\mathbb{Z}", "Z"),
        (r"\mathbb{C}", "C"),
        (r"\mathbb{Q}", "Q"),
        (r"\mathbb{N}", "N"),
    ] {
        let (_omml1, from_mtef, omml2, final_mathml) = roundtrip_omml_mtef_omml(latex);
        assert!(
            from_mtef.iter().iter().any(|n| n.tag == "mi"
                && n.text == letter
                && n.attr("mathvariant") == Some("double-struck")),
            "{latex} from_mtef: {}",
            from_mtef.to_xml()
        );
        assert!(omml2.contains(r#"double-struck"#), "{latex} omml2: {omml2}");
        assert_eq!(mathml_to_latex(&final_mathml), latex);
    }
}

#[test]
fn fixed_expressions_render_png_without_error() {
    for latex in [
        r"\underrightarrow{AB} + \underleftharpoon{a} + \overleftharpoon{a}",
        r"\prescript{a}{b}{c}_{d}^{e} + \bigwedge\nolimits_{a} b + \bigcup\limits_{a}^{b} c",
        r"\overset{a}{\underset{b}{c}} + \overset{a}{\underset{b}{\Rightarrow}} + \check{a} + \underparen{AB} + {a}'' + {a}^{\backprime} + \mathbb{R}",
    ] {
        let math = parse_latex_to_mathml(latex).unwrap();
        let omml = mathml_to_omml_xml(&math).unwrap();
        let from_omml = decode_omml_str(&omml);
        let mtef = build_mtef(&mathml_to_mtef_bytes(&from_omml).unwrap());
        let from_mtef = mtef_to_mathml(&mtef).unwrap();
        let png = render_preview(&from_mtef, 48.0).expect("render png");
        assert!(png.png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}

#[test]
fn bug8_sumop_intop_bold_digits_and_single_mi_bigop_bodies_roundtrip() {
    // 1. Custom big operators (TM_SUMOP / TM_INTOP) decoded from MTEF must serialize cleanly
    //    without wrapping the operator in `{\displaystyle ...}` that breaks `\limits` on re-parse.
    for (latex, expect_stacked) in [
        (r"\bigwedge\limits_{a}^{b} P", true),
        (r"\bigwedge\nolimits_{a}^{b} P", false),
        (r"\bigoplus\limits_{i=1}^{n} A_{i}", true),
    ] {
        let orig = parse_latex_to_mathml(latex).unwrap();
        let mtef = build_mtef(&mathml_to_mtef_bytes(&orig).unwrap());
        let from_mtef = mtef_to_mathml(&mtef).unwrap();
        let exported = mathml_to_latex(&from_mtef);
        assert!(
            !exported.contains(r"{\displaystyle"),
            "{latex} -> {exported}"
        );
        let reparsed = parse_latex_to_mathml(&exported).unwrap();
        assert_eq!(
            reparsed.iter().iter().any(|node| node.tag == "munderover"),
            expect_stacked,
            "{latex} -> {exported} -> {}",
            reparsed.to_xml()
        );
    }

    // 2. Bold digits (`\mathbf{x^{2}+2}`) survive MTEF and OMML without losing bold weight.
    {
        let orig = parse_latex_to_mathml(r"\mathbf{x^{2}+2}").unwrap();
        let mtef = build_mtef(&mathml_to_mtef_bytes(&orig).unwrap());
        let from_mtef = mtef_to_mathml(&mtef).unwrap();
        assert!(
            from_mtef
                .find_all("mn")
                .into_iter()
                .all(|digit| digit.attr("mathvariant") == Some("bold")),
            "from_mtef: {}",
            from_mtef.to_xml()
        );
        assert_eq!(mathml_to_latex(&from_mtef), r"\mathbf{{x}^{2}}+\mathbf{2}");
        let omml = mathml_to_omml_xml(&from_mtef).unwrap();
        let from_omml = decode_omml_str(&omml);
        assert!(
            from_omml
                .find_all("mn")
                .into_iter()
                .all(|digit| digit.attr("mathvariant") == Some("bold")),
            "from_omml: {}",
            from_omml.to_xml()
        );
        assert_eq!(mathml_to_latex(&from_omml), r"\mathbf{x^{2}}+\mathbf{2}");
    }

    // 3. Desktop-style single-char `<mi>` variable runs inside big-operator `<mrow>` bodies
    //    preserve italic variables across MTEF, OLE, OMML, and LaTeX without `\mathrm`.
    let desktop_sum = MathNode::parse(
        r#"<math>
            <mn>2</mn>
            <mrow>
                <munderover><mo>∑</mo><mrow><mi>a</mi></mrow><mrow><mi>a</mi></mrow></munderover>
                <mrow><mi>a</mi><mi>h</mi><mi>a</mi><mi>s</mi><mi>d</mi><mi>a</mi><mi>s</mi><mi>d</mi></mrow>
            </mrow>
            <mo>+</mo>
            <mfrac><mn>1</mn><mn>2</mn></mfrac>
            <mo>+</mo>
            <mi>a</mi><mi>a</mi><mi>s</mi><mi>d</mi><mi>a</mi><mi>s</mi><mi>d</mi>
        </math>"#,
    )
    .unwrap();
    let omml = mathml_to_omml_xml(&desktop_sum).unwrap();
    let from_omml = decode_omml_str(&omml);
    assert!(!mathml_to_latex(&from_omml).contains(r"\mathrm"));

    let mtef_bytes = mathml_to_mtef_bytes(&desktop_sum).unwrap();
    let ole = make_ole(&make_equation_native(&mtef_bytes)).unwrap();
    let from_ole = ole_to_mathml(&ole).unwrap();
    let ole_latex = mathml_to_latex(&from_ole);
    assert!(!ole_latex.contains(r"\mathrm"), "{ole_latex}");
    assert!(ole_latex.contains("ahasdasd"), "{ole_latex}");
    assert!(ole_latex.contains("aasdasd"), "{ole_latex}");
}

#[test]
fn braced_ordinary_operators_roundtrip_across_all_formats() {
    use eqntide::mtef::{build_mtef_with_source, select_tex_source};
    use eqntide::render::measure;
    use eqntide::{try_mtef_to_decoded, SymbolNotation};

    // 1. LaTeX -> MathML -> OMML (<m:box>) -> MathML -> LaTeX + layout/PNG checks.
    for (latex, expected_latex, expected_box_count) in [
        ("3{,}14", "3{,}14", 1),
        ("1{.}000", "1{.}000", 1),
        ("a{;}b", "a{;}b", 1),
        ("2{:}3", "2{:}3", 1),
        ("a{+}b", "a{+}b", 1),
        ("a{-}b", "a{-}b", 1),
        ("a{=}b", "a{=}b", 1),
        (r"a{\times}b", r"a{\times}b", 1),
        ("{]}-1; 1{[}", "{]}-1;1{[}", 2),
        (r"\mathord{,}", "{,}", 1),
        (r"\mathord{.}", "{.}", 1),
    ] {
        let math = parse_latex_to_mathml(latex).expect("parse braced ordinary latex");
        let omml_xml = mathml_to_omml_xml(&math).expect("encode to OMML");
        let omml_el = xml::parse(omml_xml.as_bytes()).expect("valid OMML XML");
        assert_eq!(
            count_omml(&omml_el, "box"),
            expected_box_count,
            "{latex} -> {omml_xml}"
        );
        assert!(
            !omml_xml.contains("<m:nor/>"),
            "{latex} should use math styling inside <m:box>: {omml_xml}"
        );
        let decoded = decode_omml_str(&omml_xml);
        assert_eq!(
            mathml_to_latex(&decoded),
            expected_latex,
            "{latex} -> {omml_xml}"
        );

        let png = render_preview(&math, 12.0).expect("render PNG");
        assert!(png.png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.width_pt > 0.0 && png.height_pt > 0.0);
    }

    // Verify zero horizontal gap in layout around `{,}`, `{:}`, and `{+}` vs unbraced spacing.
    for (braced, unbraced, left, op, right) in [
        ("3{,}14", "3,14", "3", "{,}", "14"),
        ("2{:}3", "2:3", "2", "{:}", "3"),
        ("a{+}b", "a+b", "a", "{+}", "b"),
    ] {
        let braced_math = parse_latex_to_mathml(braced).unwrap();
        let unbraced_math = parse_latex_to_mathml(unbraced).unwrap();
        let left_w = measure(&parse_latex_to_mathml(left).unwrap(), 12.0)
            .unwrap()
            .0;
        let op_w = measure(&parse_latex_to_mathml(op).unwrap(), 12.0)
            .unwrap()
            .0;
        let right_w = measure(&parse_latex_to_mathml(right).unwrap(), 12.0)
            .unwrap()
            .0;
        let braced_w = measure(&braced_math, 12.0).unwrap().0;
        let unbraced_w = measure(&unbraced_math, 12.0).unwrap().0;
        assert!(
            (braced_w - (left_w + op_w + right_w)).abs() < 1e-3,
            "{braced}: braced_w={braced_w}, sum={}",
            left_w + op_w + right_w
        );
        assert!(
            braced_w < unbraced_w,
            "{braced} ({braced_w}) should be narrower than {unbraced} ({unbraced_w})"
        );
    }

    // 2. Body-only MTEF (no `TeX Input Language` comment) roundtrips for isolated TF_TEXT punctuation.
    for latex in [
        "3{,}14",
        "1{.}000",
        "a{;}b",
        "2{:}3",
        r"\text{giá trị }3{,}14",
    ] {
        let math = parse_latex_to_mathml(latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        let body_only_mtef = build_mtef(&records);
        let decoded = mtef_to_mathml(&body_only_mtef).unwrap();
        assert!(
            decoded
                .find_all("mo")
                .iter()
                .any(|node| node.is_ordinary_mo()),
            "{latex} decoded without ordinary <mo>: {}",
            decoded.to_xml()
        );
        assert_eq!(mathml_to_latex(&decoded), latex);

        let omml_xml = mathml_to_omml_xml(&decoded).unwrap();
        let omml_el = xml::parse(omml_xml.as_bytes()).unwrap();
        assert_eq!(
            count_omml(&omml_el, "box"),
            1,
            "{latex} OMML after MTEF decode: {omml_xml}"
        );
        let back_from_omml = decode_omml_str(&omml_xml);
        assert_eq!(mathml_to_latex(&back_from_omml), latex);
    }

    // Text-run punctuation stays `\text{...}` without turning commas into `{,}`.
    for text_latex in [r"\text{a, b!}", r"\text{, }", r"\text{(c.g.c)}"] {
        let math = parse_latex_to_mathml(text_latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        let decoded = mtef_to_mathml(&build_mtef(&records)).unwrap();
        assert!(
            decoded
                .find_all("mo")
                .into_iter()
                .all(|node| !node.is_ordinary_mo()),
            "{text_latex} leaked ordinary <mo>: {}",
            decoded.to_xml()
        );
        assert_eq!(mathml_to_latex(&decoded), text_latex);
    }

    // 3. Full MTEF with `TeX Input Language` comment preserves `{+}`, `{=}`, and `{\times}`.
    for latex in ["a{+}b", "a{=}b", r"a{\times}b"] {
        let math = parse_latex_to_mathml(latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        let source = select_tex_source(Some(latex), &math);
        assert_eq!(source.as_deref(), Some(latex));
        let full_mtef =
            build_mtef_with_source(&records, SymbolNotation::default(), source.as_deref());
        let decoded = try_mtef_to_decoded(&full_mtef)
            .expect("decode full MTEF")
            .expect("valid MTEF payload");
        assert_eq!(decoded.verified_source.as_deref(), Some(latex));
    }
}
