use super::*;

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

#[test]
fn normal_text_decodes_word_on_off_styles_and_preserves_text() {
    for (properties, expected) in [
        (r#"<w:b w:val="0"/><w:i w:val="0"/>"#, "normal"),
        (r#"<w:b/><w:i w:val="false"/>"#, "bold"),
        (r#"<w:b w:val="off"/><w:i/>"#, "italic"),
        (r#"<w:b w:val="on"/><w:i w:val="true"/>"#, "bold-italic"),
        (r#"<w:b w:val="true"/><w:i w:val="1"/>"#, "bold-italic"),
        (r#"<w:bCs/><w:iCs/>"#, "bold-italic"),
        (r#"<w:bCs w:val="false"/><w:iCs w:val="off"/>"#, "normal"),
        (
            r#"<w:b w:val="false"/><w:bCs/><w:i w:val="0"/><w:iCs/>"#,
            "normal",
        ),
        ("<w:b/>", "bold"),
        ("<w:i/>", "italic"),
    ] {
        for text in [" với x ", " \u{00A0}"] {
            let math = decode_run("<m:nor/>", properties, text);
            let mut expected_node = MathNode::leaf("mtext", text);
            expected_node.set_attr("mathvariant", expected);
            assert_eq!(math.children[0].children, [expected_node], "{properties}");
        }
    }
}

#[test]
fn word_style_axes_override_only_their_legacy_fallback() {
    for (style, properties, expected) in [
        ("b", "", Some("bold")),
        ("bi", "", Some("bold")),
        ("i", "", None),
        ("p", "", None),
        ("b", "<w:i/>", Some("bold-italic")),
        ("b", r#"<w:i w:val="false"/>"#, Some("bold")),
        ("bi", r#"<w:b w:val="0"/>"#, Some("normal")),
        ("b", r#"<w:bCs w:val="off"/><w:i/>"#, Some("italic")),
        ("p", "<w:i/>", Some("italic")),
    ] {
        let math = decode_run(
            &format!(r#"<m:nor/><m:sty m:val="{style}"/>"#),
            properties,
            "với x",
        );
        let text = &math.children[0].children[0];
        assert_eq!(text.tag, "mtext");
        assert_eq!(text.attr("mathvariant"), expected, "{style} {properties}");
    }
    assert_eq!(
        decode_run("<m:nor/>", "", "cm").children[0].children[0].attr("mathvariant"),
        None
    );
}

#[test]
fn word_text_styles_do_not_change_math_mode_token_decoding() {
    for (properties, expected_variant) in [("", None), (r#"<m:sty m:val="b"/>"#, Some("bold"))] {
        let math = decode_run(properties, r#"<w:b w:val="0"/><w:i/>"#, "2x+1");
        let tokens = &math.children[0].children;
        assert_eq!(
            tokens
                .iter()
                .map(|token| (token.tag.as_str(), token.text.as_str()))
                .collect::<Vec<_>>(),
            [("mn", "2"), ("mi", "x"), ("mo", "+"), ("mn", "1")]
        );
        assert!(tokens
            .iter()
            .all(|token| token.attr("mathvariant") == expected_variant));
    }
}

fn decode_run(math_properties: &str, word_properties: &str, text: &str) -> MathNode {
    let source = format!(
        r#"<m:oMath xmlns:m="{NS_M}" xmlns:w="{NS_W}"><m:r><m:rPr>{math_properties}</m:rPr><w:rPr>{word_properties}</w:rPr><m:t xml:space="preserve">{text}</m:t></m:r></m:oMath>"#
    );
    omml_to_mathml(&xml::parse(source.as_bytes()).unwrap()).unwrap()
}
