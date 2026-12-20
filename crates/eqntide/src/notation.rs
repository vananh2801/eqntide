//! Pure render-only display projection that preserves canonical tree paths.

use std::borrow::Cow;

use crate::{MathNode, SymbolNotation};

/// Project geometry relations while preserving every tag, attribute, and child index.
/// International notation borrows the canonical tree without allocating.
pub fn apply_symbol_notation(math: &MathNode, notation: SymbolNotation) -> Cow<'_, MathNode> {
    if notation == SymbolNotation::International {
        return Cow::Borrowed(math);
    }
    let mut projected = math.clone();
    project(&mut projected, false, false);
    Cow::Owned(projected)
}

fn project(node: &mut MathNode, in_accent: bool, in_fence: bool) {
    if node.tag == "mo" {
        let replacement = match node.text.trim() {
            "∼" if !in_accent => Some("∽"),
            "∥" if !in_fence && !is_explicit_fence(node) => Some("⫽"),
            _ => None,
        };
        if let Some(replacement) = replacement {
            node.text = node.text.replace(node.text.trim(), replacement);
        }
    }
    let fence_row = node.tag == "mrow"
        && (node.attr("data-omml-d") == Some("true")
            || (node.children.len() >= 2
                && node.children.first().is_some_and(is_explicit_fence)
                && node.children.last().is_some_and(is_explicit_fence)));
    let last_index = node.children.len().saturating_sub(1);
    for (index, child) in node.children.iter_mut().enumerate() {
        let accent_slot = match node.tag.as_str() {
            "mover" | "munder" => index == 1,
            "munderover" => index == 1 || index == 2,
            _ => false,
        };
        let is_fence_delimiter =
            fence_row && (index == 0 || index == last_index) && child.tag == "mo";
        project(child, in_accent || accent_slot, is_fence_delimiter);
    }
}

fn is_explicit_fence(node: &MathNode) -> bool {
    node.tag == "mo"
        && (node.attr("fence") == Some("true") || node.attr("stretchy") == Some("true"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::parse_latex_to_mathml;

    fn vietnamese(math: &MathNode) -> Cow<'_, MathNode> {
        apply_symbol_notation(math, SymbolNotation::Vietnamese)
    }

    #[test]
    fn vietnamese_omml_runs_tokenize_relations_and_round_trip_to_standard_latex() {
        for (text, symbol, command) in [
            ("∽", "∽", r"\sim"),
            ("⫽", "⫽", r"\parallel"),
            ("A∽B", "∽", r"\sim"),
            ("AB⫽CD", "⫽", r"\parallel"),
        ] {
            let xml = format!(
                r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>{text}</m:t></m:r></m:oMath>"#
            );
            let recovered =
                crate::omml_to_mathml(&crate::xml::parse(xml.as_bytes()).unwrap()).unwrap();
            assert!(recovered
                .iter()
                .iter()
                .any(|node| node.tag == "mo" && node.text == symbol));
            assert!(recovered.to_latex().contains(command));
            assert_eq!(MathNode::leaf("mo", symbol).to_latex(), command);
        }
        for latex in [r"\triangle ABC \sim \triangle DEF", r"AB \parallel CD"] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let omml = crate::mathml_to_omml(&vietnamese(&math)).unwrap();
            let recovered = crate::omml_to_mathml(&omml).unwrap();
            assert_eq!(recovered.to_latex(), math.to_latex());
        }
    }

    #[test]
    fn international_borrows_and_projection_preserves_every_tree_path() {
        for latex in [r"\triangle ABC \sim \triangle A'B'C'", r"AB \parallel CD"] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let borrowed = apply_symbol_notation(&math, SymbolNotation::International);
            assert!(matches!(borrowed, Cow::Borrowed(_)));
            assert!(std::ptr::eq(borrowed.as_ref(), &math));
            let projected = vietnamese(&math);
            let original_nodes = math.iter();
            let projected_nodes = projected.iter();
            assert_eq!(original_nodes.len(), projected_nodes.len());
            for (original, projected) in original_nodes.into_iter().zip(projected_nodes) {
                assert_eq!(original.tag, projected.tag);
                assert_eq!(original.attrs, projected.attrs);
                assert_eq!(original.children.len(), projected.children.len());
                let expected = match (original.tag.as_str(), original.text.as_str()) {
                    ("mo", "∼") => "∽",
                    ("mo", "∥") => "⫽",
                    _ => &original.text,
                };
                assert_eq!(projected.text, expected);
            }
            assert!(math.to_latex().contains(if latex.contains("parallel") {
                r"\parallel"
            } else {
                r"\sim"
            }));
            assert_eq!(projected.to_latex(), math.to_latex());
        }
    }

    #[test]
    fn accents_and_nested_accent_slots_keep_tildes() {
        for latex in [
            r"\widetilde{AB} \sim \widetilde{CD}",
            r"\undertilde{x} \sim y",
            r"\tilde{x} \sim \tilde{y}",
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let projected = vietnamese(&math);
            assert_eq!(
                projected
                    .find_all("mo")
                    .iter()
                    .filter(|node| node.text == "∽")
                    .count(),
                1,
                "{latex}"
            );
        }
        for tag in ["mover", "munder", "munderover"] {
            let mut children = vec![
                MathNode::leaf("mo", "∼"),
                MathNode::with_children("mrow", vec![MathNode::leaf("mo", "∼")]),
            ];
            if tag == "munderover" {
                children.push(MathNode::leaf("mo", "∼"));
            }
            let math = MathNode::with_children(tag, children);
            let projected = vietnamese(&math);
            assert_eq!(projected.children[0].text, "∽");
            assert_eq!(projected.children[1..], math.children[1..]);
        }
    }

    #[test]
    fn one_sided_fences_project_relations_inside_their_bodies() {
        let cases =
            parse_latex_to_mathml(r"\begin{cases} AB \parallel CD \\ EF \sim GH \end{cases}")
                .unwrap();
        let omml = crate::mathml_to_omml(&cases).unwrap();
        let decoded = crate::omml_to_mathml(&omml).unwrap();
        let delimiter = decoded
            .iter()
            .into_iter()
            .find(|node| node.attr("data-omml-d") == Some("true"))
            .unwrap();
        assert_eq!(delimiter.children.len(), 2);
        assert_eq!(delimiter.children[0].text, "{");
        assert_eq!(delimiter.children[0].attr("stretchy"), Some("true"));
        assert_eq!(delimiter.children[1].tag, "mtable");
        let compound = r#"<mfrac><mrow><mi>AB</mi><mo>∥</mo><mi>CD</mi></mrow><mrow><mi>EF</mi><mo>∼</mo><mi>GH</mi></mrow></mfrac>"#;
        let left_sided = MathNode::parse(&format!(
            r#"<mrow data-omml-d="true"><mo>∥</mo>{compound}</mrow>"#
        ))
        .unwrap();
        let right_sided = MathNode::parse(&format!(
            r#"<mrow data-omml-d="true">{compound}<mo>∥</mo></mrow>"#
        ))
        .unwrap();
        for math in [&cases, &decoded, &left_sided, &right_sided] {
            let projected = vietnamese(math);
            assert!(projected
                .iter()
                .iter()
                .any(|node| node.tag == "mo" && node.text == "⫽"));
            assert!(projected
                .iter()
                .iter()
                .any(|node| node.tag == "mo" && node.text == "∽"));
            for (original, projected) in math.iter().into_iter().zip(projected.iter()) {
                assert_eq!(original.tag, projected.tag);
                assert_eq!(original.attrs, projected.attrs);
                assert_eq!(original.children.len(), projected.children.len());
                if original.attr("data-omml-d") == Some("true") {
                    for index in [0, original.children.len() - 1] {
                        if original.children[index].tag == "mo" {
                            assert_eq!(original.children[index], projected.children[index]);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn norm_fences_are_never_projected() {
        for latex in [
            r"\left\Vert x \right\Vert",
            r"\left\Vert x \right.",
            r"\left. x \right\Vert",
            r"\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}",
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            assert_eq!(vietnamese(&math).as_ref(), &math, "{latex}");
        }
        for xml in [
            r#"<mo fence="true">∥</mo>"#,
            r#"<mo stretchy="true">∥</mo>"#,
            r#"<mrow data-omml-d="true"><mo>∥</mo><mi>x</mi><mo>∥</mo></mrow>"#,
            r#"<mrow><mo fence="true">∥</mo><mi>x</mi><mo fence="true">∥</mo></mrow>"#,
        ] {
            let math = MathNode::parse(xml).unwrap();
            assert_eq!(vietnamese(&math).as_ref(), &math);
        }

        // A parallel relation inside explicit norm fences projects only the inner relation.
        let inner_rel = parse_latex_to_mathml(r"\left\Vert AB \parallel CD \right\Vert").unwrap();
        let projected = vietnamese(&inner_rel);
        assert_eq!(
            projected
                .find_all("mo")
                .iter()
                .filter(|node| node.text == "⫽")
                .count(),
            1
        );
        assert_eq!(
            projected
                .find_all("mo")
                .iter()
                .filter(|node| matches!(node.text.as_str(), "‖" | "∥"))
                .count(),
            2
        );
    }

    #[test]
    fn chained_parallel_relations_stay_operators_not_omml_delimiters() {
        let math = parse_latex_to_mathml(r"AB \parallel CD \parallel EF").unwrap();
        for (notation, expected_char) in [
            (SymbolNotation::International, "∥"),
            (SymbolNotation::Vietnamese, "⫽"),
        ] {
            let projected = apply_symbol_notation(&math, notation);
            let omml = crate::mathml_to_omml(&projected).unwrap();
            assert!(
                omml.find_all(crate::omml::decode::NS_M, "d").is_empty(),
                "chained \\parallel must not be grouped as an <m:d> fence under {notation:?}"
            );
            let decoded = crate::omml_to_mathml(&omml).unwrap();
            assert_eq!(
                decoded
                    .find_all("mo")
                    .iter()
                    .filter(|node| node.text == expected_char)
                    .count(),
                2
            );
            assert_eq!(decoded.to_latex(), math.to_latex());
        }
    }
}
