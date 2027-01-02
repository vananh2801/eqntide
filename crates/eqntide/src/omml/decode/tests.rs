use super::*;
use crate::mtef::encode::mathml_to_mtef_bytes;
use crate::mtef::{
    TM_BAR, TM_BOX, TM_DIRAC, TM_FRACT, TM_INTEG, TM_INTERVAL, TM_STRIKE, TM_SUBSUP,
};
use crate::xml;

mod text_style;

#[test]
fn word_saved_derivative_runs_split_marks_from_following_operators() {
    let xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}">
            <m:r><m:t>f</m:t></m:r><m:r><m:t>'+</m:t></m:r>
            <m:r><m:t>g</m:t></m:r><m:r><m:t>''+</m:t></m:r>
            <m:r><m:t>h</m:t></m:r><m:r><m:t>'''=</m:t></m:r>
            <m:r><m:t>0</m:t></m:r>
        </m:oMath>"#
    );
    let math = omml_to_mathml(&xml::parse(xml.as_bytes()).unwrap()).unwrap();
    let operators = math.find_all("mo");
    assert_eq!(
        operators
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>(),
        ["′", "+", "″", "+", "‴", "="]
    );
    assert_eq!(math.to_latex(), "f'+g''+h'''=0");

    let xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
            <m:d><m:e><m:r>
                <w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/></w:rPr>
                <m:t>fg</m:t>
            </m:r></m:e></m:d>
            <m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>'+</m:t></m:r>
            <m:r><m:t>x</m:t></m:r>
        </m:oMath>"#
    );
    let math = omml_to_mathml(&xml::parse(xml.as_bytes()).unwrap()).unwrap();
    assert_eq!(math.to_latex(), "(fg)'+x");
}

#[test]
fn word_saved_quantity_keeps_internal_and_trailing_unit_gaps() {
    let xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}">
            <m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=9.81&#x2009;m&#x2009;</m:t></m:r>
            <m:sSup>
              <m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>s</m:t></m:r></m:e>
              <m:sup><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>-2</m:t></m:r></m:sup>
            </m:sSup>
        </m:oMath>"#
    );
    let math = omml_to_mathml(&xml::parse(xml.as_bytes()).unwrap()).unwrap();
    let gaps: Vec<_> = math
        .iter()
        .into_iter()
        .filter(|node| node.tag == "mspace")
        .map(|node| node.attr("width"))
        .collect();
    assert_eq!(gaps, [Some("0.166667em"); 2]);
    assert_eq!(math.to_latex().matches(r"\,").count(), 2);
}

#[test]
fn decode_text_and_unit_spaces_without_reclassifying_math_runs() {
    for (props, text, tag, expected) in [
        (r"<m:nor/>", "cm", "mtext", "cm"),
        (
            r#"<m:nor/><m:scr m:val="script"/>"#,
            "với ",
            "mtext",
            "với ",
        ),
        (r"<m:nor/>", "\u{2009}", "mtext", "\u{2009}"),
        (r#"<m:sty m:val="p"/>"#, " cm", "mtext", " cm"),
        (r#"<m:sty m:val="p"/>"#, "m ", "mtext", "m "),
        (r#"<m:sty m:val="p"/>"#, "khi x", "mtext", "khi x"),
        (r#"<m:sty m:val="p"/>"#, "m\u{00A0}", "mtext", "m\u{00A0}"),
        ("", " ", "mtext", " "),
        ("", " \u{00A0}", "mtext", " \u{00A0}"),
        (r#"<m:sty m:val="p"/>"#, "sin", "mi", "sin"),
        ("", "x", "mi", "x"),
        ("", "ab", "mi", "ab"),
        ("", " + ", "mo", "+"),
        ("", " 5 ", "mn", "5"),
    ] {
        let xml = format!(
            r#"<m:oMath xmlns:m="{NS_M}"><m:r><m:rPr>{props}</m:rPr><m:t xml:space="preserve">{text}</m:t></m:r></m:oMath>"#
        );
        let math = omml_to_mathml(&xml::parse(xml.as_bytes()).unwrap()).unwrap();
        let runs = &math.children[0].children;
        assert_eq!(runs.len(), 1, "{xml}");
        assert_eq!(runs[0].tag, tag, "{xml}");
        assert_eq!(runs[0].text, expected, "{xml}");
    }
}

fn parse_and_encode(omml_body: &str) -> Vec<u8> {
    let xml_str = format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{}</m:oMath>",
        omml_body
    );
    let el = xml::parse(xml_str.as_bytes()).expect("valid OMML XML");
    let mathml = omml_to_mathml(&el).expect("OMML -> MathML succeeds");
    mathml_to_mtef_bytes(&mathml).expect("MathML -> MTEF succeeds")
}

#[test]
fn test_spre_prescripts_encode() {
    let bytes = parse_and_encode(
        "<m:sPre><m:sub><m:r><m:t>92</m:t></m:r></m:sub><m:sup><m:r><m:t>235</m:t></m:r></m:sup><m:e><m:r><m:t>U</m:t></m:r></m:e></m:sPre>",
    );
    // Should contain a TMPL record with selector TM_SUBSUP (30) and TV_SU_PRECEDES (0x01)
    assert!(bytes
        .windows(4)
        .any(|window| window[0] == 0x03 && window[2] == TM_SUBSUP && (window[3] & 0x01) != 0));
}

#[test]
fn test_border_box_and_strikethrough_encode() {
    let box_bytes =
        parse_and_encode("<m:borderBox><m:e><m:r><m:t>x</m:t></m:r></m:e></m:borderBox>");
    assert!(box_bytes
        .windows(3)
        .any(|window| window[0] == 0x03 && window[2] == TM_BOX));

    let strike_bytes = parse_and_encode(
        "<m:borderBox><m:borderBoxPr><m:strikeBLTR/></m:borderBoxPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:borderBox>",
    );
    assert!(strike_bytes
        .windows(3)
        .any(|window| window[0] == 0x03 && window[2] == TM_STRIKE));
}

#[test]
fn test_skewed_fraction_and_nary_subhide() {
    let skw_bytes = parse_and_encode(
        "<m:f><m:fPr><m:type m:val=\"skw\"/></m:fPr><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>",
    );
    assert!(skw_bytes
        .windows(4)
        .any(|window| window[0] == 0x03 && window[2] == TM_FRACT && window[3] == 0x02));

    let nary_bytes = parse_and_encode(
        "<m:nary><m:naryPr><m:chr m:val=\"∫\"/><m:subHide m:val=\"1\"/><m:supHide m:val=\"1\"/></m:naryPr><m:sub><m:r><m:t>a</m:t></m:r></m:sub><m:sup><m:r><m:t>b</m:t></m:r></m:sup><m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>",
    );
    assert!(nary_bytes
        .windows(3)
        .any(|window| window[0] == 0x03 && window[2] == TM_INTEG));
}

#[test]
fn test_delimiters_dirac_interval_and_abs() {
    // Dirac <ψ|φ>
    let dirac_bytes = parse_and_encode(
        "<m:d><m:dPr><m:begChr m:val=\"⟨\"/><m:sepChr m:val=\"|\"/><m:endChr m:val=\"⟩\"/></m:dPr><m:e><m:r><m:t>ψ</m:t></m:r></m:e><m:e><m:r><m:t>φ</m:t></m:r></m:e></m:d>",
    );
    assert!(dirac_bytes
        .windows(3)
        .any(|window| window[0] == 0x03 && window[2] == TM_DIRAC));

    // Half-open interval [a, b)
    let interval_bytes = parse_and_encode(
        "<m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\")\"/></m:dPr><m:e><m:r><m:t>a,b</m:t></m:r></m:e></m:d>",
    );
    assert!(interval_bytes
        .windows(3)
        .any(|window| window[0] == 0x03 && window[2] == TM_INTERVAL));

    // Absolute value |x|
    let abs_bytes = parse_and_encode(
        "<m:d><m:dPr><m:begChr m:val=\"|\"/><m:endChr m:val=\"|\"/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>",
    );
    assert!(abs_bytes
        .windows(3)
        .any(|window| window[0] == 0x03 && window[2] == TM_BAR));
}

#[test]
fn test_omml_set_minus_and_catalog_operators_decode_as_mo() {
    let xml_str = "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:r><m:t>ℝ</m:t></m:r><m:r><m:t>∖</m:t></m:r><m:r><m:t>∅</m:t></m:r><m:r><m:t>⇒</m:t></m:r><m:r><m:t>°</m:t></m:r></m:oMath>";
    let el = xml::parse(xml_str.as_bytes()).expect("valid OMML XML");
    let mathml = omml_to_mathml(&el).expect("OMML -> MathML succeeds");
    let row = &mathml.children[0];
    assert_eq!(row.children[1], MathNode::leaf("mo", "∖"));
    assert_eq!(row.children[2], MathNode::leaf("mo", "∅"));
    assert_eq!(row.children[3], MathNode::leaf("mo", "⇒"));
    assert_eq!(row.children[4], MathNode::leaf("mo", "°"));
}

#[test]
fn mixed_math_runs_tokenize_while_preserving_decimals_functions_and_mtext() {
    // Plain-styled "=3" inside "\frac{1}{2}x=3" flattens into parent <mrow> without \mathrm{=3}.
    let frac_xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}"><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f><m:r><m:t>x</m:t></m:r><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=3</m:t></m:r></m:oMath>"#
    );
    let frac_math = omml_to_mathml(&xml::parse(frac_xml.as_bytes()).unwrap()).unwrap();
    let frac_row = &frac_math.children[0].children;
    assert_eq!(frac_row.len(), 4);
    assert_eq!(frac_row[0].tag, "mfrac");
    assert_eq!(frac_row[1], MathNode::leaf("mi", "x"));
    assert_eq!(frac_row[2].tag, "mo");
    assert_eq!(frac_row[2].text, "=");
    assert_eq!(frac_row[2].attr("mathvariant"), Some("normal"));
    assert_eq!(frac_row[3].tag, "mn");
    assert_eq!(frac_row[3].text, "3");
    assert_eq!(frac_row[3].attr("mathvariant"), Some("normal"));
    assert_eq!(frac_math.to_latex(), r"\frac{1}{2}x=3");

    // Mixed runs split cleanly; decimals, single-kind runs, and trailing comma behave accurately.
    for (props, text, expected_tokens) in [
        ("", "+2x", vec![("mo", "+"), ("mn", "2"), ("mi", "x")]),
        (
            "",
            "1+2=3",
            vec![
                ("mn", "1"),
                ("mo", "+"),
                ("mn", "2"),
                ("mo", "="),
                ("mn", "3"),
            ],
        ),
        (
            "",
            "(-1)",
            vec![("mo", "("), ("mo", "-"), ("mn", "1"), ("mo", ")")],
        ),
        ("", "3,", vec![("mn", "3"), ("mo", ",")]),
        (
            r#"<m:sty m:val="p"/>"#,
            "=.5",
            vec![("mo", "="), ("mn", ".5")],
        ),
        ("", "3.14", vec![("mn", "3.14")]),
        ("", "3,14", vec![("mn", "3,14")]),
        (r#"<m:sty m:val="p"/>"#, "sin", vec![("mi", "sin")]),
        (
            "",
            "1 + 2 = 3",
            vec![
                ("mn", "1"),
                ("mo", "+"),
                ("mn", "2"),
                ("mo", "="),
                ("mn", "3"),
            ],
        ),
        (r#"<m:nor/>"#, "1+2=3", vec![("mtext", "1+2=3")]),
        (
            r#"<m:sty m:val="p"/>"#,
            "khi x=3",
            vec![("mtext", "khi x=3")],
        ),
        ("", "\u{2009}", vec![("mspace", "")]),
    ] {
        let run_xml = format!(
            r#"<m:oMath xmlns:m="{NS_M}"><m:r><m:rPr>{props}</m:rPr><m:t xml:space="preserve">{text}</m:t></m:r></m:oMath>"#
        );
        let math = omml_to_mathml(&xml::parse(run_xml.as_bytes()).unwrap()).unwrap();
        let actual: Vec<(&str, &str)> = math.children[0]
            .children
            .iter()
            .map(|node| (node.tag.as_str(), node.text.as_str()))
            .collect();
        assert_eq!(actual, expected_tokens, "run={run_xml}");
    }

    // Bold mixed run propagates mathvariant to every tokenized node.
    let bold_xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}"><m:r><m:rPr><m:sty m:val="b"/></m:rPr><m:t>2x+1</m:t></m:r></m:oMath>"#
    );
    let bold_math = omml_to_mathml(&xml::parse(bold_xml.as_bytes()).unwrap()).unwrap();
    for node in &bold_math.children[0].children {
        assert_eq!(node.attr("mathvariant"), Some("bold"));
    }
    assert_eq!(bold_math.to_latex(), r"\mathbf{2x+1}");

    // Plain-styled leading decimal mixed run "=.5" serializes without \mathrm.
    let leading_dec_xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}"><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=.5</m:t></m:r></m:oMath>"#
    );
    let leading_dec_math =
        omml_to_mathml(&xml::parse(leading_dec_xml.as_bytes()).unwrap()).unwrap();
    assert_eq!(leading_dec_math.to_latex(), "=.5");
}

#[test]
fn ordinary_operators_roundtrip_through_omml_box() {
    for op in [",", ";", ":", "+", "−", "=", "×"] {
        let math = MathNode::with_children(
            "math",
            vec![
                MathNode::leaf("mi", "a"),
                MathNode::ordinary_mo(op),
                MathNode::leaf("mi", "b"),
            ],
        );
        let omml = crate::omml::mathml_to_omml(&math).unwrap();
        let decoded = omml_to_mathml(&omml).unwrap();
        let ordinary_nodes: Vec<&MathNode> = decoded
            .find_all("mo")
            .into_iter()
            .filter(|node| node.is_ordinary_mo())
            .collect();
        assert_eq!(ordinary_nodes.len(), 1, "op={op}, xml={}", decoded.to_xml());
        assert_eq!(ordinary_nodes[0].text, op);
        assert_eq!(ordinary_nodes[0].attr("lspace"), Some("0em"));
        assert_eq!(ordinary_nodes[0].attr("rspace"), Some("0em"));
    }
}

#[test]
fn omml_box_op_emu_multi_token_and_ordinary_atoms_keep_existing_behavior() {
    let op_emu_xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}"><m:box><m:boxPr><m:opEmu m:val="1"/></m:boxPr><m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>+</m:t></m:r></m:e></m:box></m:oMath>"#
    );
    let op_emu_math = omml_to_mathml(&xml::parse(op_emu_xml.as_bytes()).unwrap()).unwrap();
    assert!(
        op_emu_math
            .find_all("mo")
            .into_iter()
            .all(|node| !node.is_ordinary_mo()),
        "xml={}",
        op_emu_math.to_xml()
    );

    let multi_token_xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}"><m:box><m:e><m:r><m:t>a</m:t></m:r><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>+</m:t></m:r><m:r><m:t>b</m:t></m:r></m:e></m:box></m:oMath>"#
    );
    let multi_math = omml_to_mathml(&xml::parse(multi_token_xml.as_bytes()).unwrap()).unwrap();
    assert!(
        multi_math
            .find_all("mo")
            .into_iter()
            .all(|node| !node.is_ordinary_mo()),
        "xml={}",
        multi_math.to_xml()
    );

    let ord_xml = format!(
        r#"<m:oMath xmlns:m="{NS_M}"><m:box><m:e><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>1</m:t></m:r></m:e></m:box></m:oMath>"#
    );
    let ord_math = omml_to_mathml(&xml::parse(ord_xml.as_bytes()).unwrap()).unwrap();
    let num = &ord_math.find_all("mn")[0];
    assert_eq!(num.text, "1");
    assert!(num.attr("lspace").is_none());
    assert!(num.attr("rspace").is_none());
}

#[test]
fn omml_combining_accents_decode_to_standalone_marks() {
    for (combining, standalone, latex) in [
        ("\u{20D7}", "→", r"\overrightarrow{x}"),
        ("\u{20D6}", "←", r"\overleftarrow{x}"),
        ("\u{20E1}", "↔", r"\overleftrightarrow{x}"),
        ("\u{20D0}", "↼", r"\overleftharpoon{x}"),
        ("\u{20D1}", "⇀", r"\overrightharpoon{x}"),
        ("\u{0307}", "˙", r"\dot{x}"),
        ("\u{0308}", "¨", r"\ddot{x}"),
        ("\u{0302}", "^", r"\widehat{x}"),
        ("\u{0303}", "~", r"\widetilde{x}"),
        ("\u{030C}", "ˇ", r"\check{x}"),
        ("\u{0306}", "˘", r"\breve{x}"),
        ("\u{0301}", "´", r"\acute{x}"),
        ("\u{0300}", "`", r"\grave{x}"),
        ("\u{030A}", "°", r"\mathring{x}"),
    ] {
        let acc_xml = format!(
            r#"<m:oMath xmlns:m="{NS_M}"><m:acc><m:accPr><m:chr m:val="{combining}"/></m:accPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc></m:oMath>"#
        );
        let decoded = omml_to_mathml(&xml::parse(acc_xml.as_bytes()).unwrap()).unwrap();
        let over = &decoded.children[0].children[0];
        assert_eq!(over.tag, "mover");
        assert_eq!(over.children[1].text, standalone);
        assert_eq!(decoded.to_latex(), latex);
    }
}
