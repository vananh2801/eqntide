use super::*;

#[test]
fn styled_text_survives_repeated_font_and_size_augmentation_in_either_order() {
    for variant in ["normal", "bold", "italic", "bold-italic"] {
        for text in ["với x", " với x ", " \u{00A0}"] {
            for font_first in [true, false] {
                let mut math = MathNode::leaf("mtext", text);
                math.set_attr("mathvariant", variant);
                let mut omml = mathml_to_omml(&math).unwrap();
                for _ in 0..2 {
                    if font_first {
                        apply_math_font(&mut omml, "Cambria Math");
                        apply_math_font_size(&mut omml, 14.0);
                    } else {
                        apply_math_font_size(&mut omml, 14.0);
                        apply_math_font(&mut omml, "Cambria Math");
                    }
                }
                let xml = crate::xml::to_string(&omml);
                let parsed = crate::xml::parse(xml.as_bytes()).unwrap();
                let run = parsed.find(NS_M, "r").unwrap();
                assert_eq!(run.find_all(NS_W, "rPr").len(), 1);
                let children: Vec<_> = run.elements().collect();
                assert!(children[0].is(NS_M, "rPr"));
                assert!(children[1].is(NS_W, "rPr"));
                assert!(children[2].is(NS_M, "t"));
                let properties = children[1];
                let names: Vec<_> = properties
                    .elements()
                    .map(|element| element.local.as_str())
                    .collect();
                assert_eq!(
                    names,
                    ["rFonts", "b", "bCs", "i", "iCs", "sz", "szCs"],
                    "{xml}"
                );
                let fonts = properties.find(NS_W, "rFonts").unwrap();
                for attribute in ["ascii", "hAnsi", "cs"] {
                    assert_eq!(fonts.attr(Some(NS_W), attribute), Some("Cambria Math"));
                }
                for local in ["sz", "szCs"] {
                    assert_eq!(
                        properties
                            .find(NS_W, local)
                            .unwrap()
                            .attr(Some(NS_W), "val"),
                        Some("28")
                    );
                }
                assert_eq!(children[2].text(), text);
                assert_eq!(
                    children[2].attr(Some(XML_NS), "space"),
                    if text.starts_with(' ') {
                        Some("preserve")
                    } else {
                        None
                    }
                );
                assert_eq!(
                    omml_to_mathml(&parsed).unwrap().children[0].children,
                    [math]
                );
            }
        }
    }
}

#[test]
fn explicit_text_styles_set_both_axes_in_one_word_property_element() {
    for (variant, bold, italic) in [
        ("normal", "0", "0"),
        ("bold", "1", "0"),
        ("italic", "0", "1"),
        ("bold-italic", "1", "1"),
    ] {
        for text in ["với x", " với x ", " \u{00A0}"] {
            let mut math = MathNode::leaf("mtext", text);
            math.set_attr("mathvariant", variant);
            let xml = mathml_to_omml_xml(&math).unwrap();
            let omml = crate::xml::parse(xml.as_bytes()).unwrap();
            let run = omml.find(NS_M, "r").unwrap();
            let children: Vec<_> = run.elements().collect();
            assert_eq!(children.len(), 3, "{xml}");
            assert!(children[0].is(NS_M, "rPr"));
            assert!(children[1].is(NS_W, "rPr"));
            assert!(children[2].is(NS_M, "t"));
            assert_eq!(children[0].elements().count(), 1);
            assert!(children[0].find(NS_M, "nor").is_some());
            assert_eq!(children[1].elements().count(), 4);
            for (property, value) in [("b", bold), ("bCs", bold), ("i", italic), ("iCs", italic)] {
                assert_eq!(
                    children[1]
                        .find(NS_W, property)
                        .unwrap()
                        .attr(Some(NS_W), "val"),
                    Some(value),
                    "{xml}"
                );
            }
            assert_eq!(children[2].text(), text);
            assert_eq!(
                children[2].attr(Some(XML_NS), "space"),
                if text.starts_with(' ') {
                    Some("preserve")
                } else {
                    None
                }
            );
            let decoded = omml_to_mathml(&omml).unwrap();
            assert_eq!(decoded.children[0].children, [math]);
        }
    }
}
