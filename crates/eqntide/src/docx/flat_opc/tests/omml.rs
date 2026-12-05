use super::*;
use crate::omml::NS_M;

#[test]
fn omml_package_keeps_limits_and_styled_text_with_one_font_property_element() {
    for variant in ["normal", "bold", "italic", "bold-italic"] {
        for text in [" với x ", " \u{00A0}"] {
            let mut text_node = MathNode::leaf("mtext", text);
            text_node.set_attr("mathvariant", variant);
            let math = MathNode::with_children(
                "math",
                vec![
                    MathNode::new("mover"),
                    MathNode::new("munder"),
                    text_node.clone(),
                ],
            );
            let package = mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, 14.0).unwrap();
            let root = xml::parse(package.as_bytes()).unwrap();
            let equation = root
                .iter()
                .into_iter()
                .find(|element| element.is(NS_M, "oMath"))
                .unwrap();
            for tag in ["limUpp", "limLow"] {
                let limit = equation.find(NS_M, tag).unwrap();
                let arguments: Vec<_> = limit.elements().collect();
                assert_eq!(arguments.len(), 2);
                assert!(arguments[0].is(NS_M, "e"));
                assert!(arguments[1].is(NS_M, "lim"));
            }
            let run = equation.find(NS_M, "r").unwrap();
            assert_eq!(run.find_all(NS_W, "rPr").len(), 1);
            let properties = run.find(NS_W, "rPr").unwrap();
            assert_eq!(
                properties
                    .elements()
                    .map(|element| element.local.as_str())
                    .collect::<Vec<_>>(),
                ["rFonts", "b", "bCs", "i", "iCs"]
            );
            assert_eq!(
                properties
                    .find(NS_W, "rFonts")
                    .unwrap()
                    .attr(Some(NS_W), "ascii"),
                Some("Cambria Math")
            );
            let math_properties = run.find(NS_M, "rPr").unwrap();
            assert_eq!(math_properties.elements().count(), 1);
            assert!(math_properties.find(NS_M, "nor").is_some());
            let recovered = flat_opc_to_mathml(&package).unwrap();
            assert_eq!(recovered.find_all("mtext"), [&text_node]);
        }
    }
}

#[test]
fn omml_package_rejects_oversized_matrices_without_returning_a_package() {
    for (rows, cells, dimension) in [(257, 1, "rows"), (1, 65, "columns")] {
        let row = format!("<mtr>{}</mtr>", "<mtd/>".repeat(cells));
        let math = MathNode::parse(&format!("<mtable>{}</mtable>", row.repeat(rows))).unwrap();
        let error = mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, 12.0).unwrap_err();
        assert!(error.to_string().contains(dimension));
    }
}
