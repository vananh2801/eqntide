//! Pure render-only display projection that preserves canonical tree paths.

use std::borrow::Cow;

use crate::{MathNode, SymbolNotation};

/// Render-only marker for the textbook backsim glyph.
pub(crate) const TEXTBOOK_BACKSIM_ATTR: &str = "data-eqntide-textbook-backsim";

/// Project geometry relations while preserving every tag and child index.
/// AMS notation borrows canonical trees without allocating while normalizing
/// legacy slanted-parallel `<mo>⫽</mo>` operators and stripping textbook markers.
pub fn apply_symbol_notation(math: &MathNode, notation: SymbolNotation) -> Cow<'_, MathNode> {
    match notation {
        SymbolNotation::Ams => {
            if !needs_ams_normalization(math, false) {
                return Cow::Borrowed(math);
            }
            let mut normalized = math.clone();
            normalize_ams(&mut normalized, false);
            Cow::Owned(normalized)
        }
        SymbolNotation::Textbook => {
            let mut projected = math.clone();
            project_textbook(&mut projected, false);
            Cow::Owned(projected)
        }
    }
}

fn project_textbook(node: &mut MathNode, in_fence: bool) {
    if node.tag == "mo" {
        if node.text.trim() == "∽" {
            node.set_attr(TEXTBOOK_BACKSIM_ATTR, "true");
        }
        let replacement = match node.text.trim() {
            "∥" if !in_fence && !is_explicit_fence(node) => Some("⫽"),
            _ => None,
        };
        if let Some(replacement) = replacement {
            node.text = node.text.replace(node.text.trim(), replacement);
        }
    }
    let fence_row = is_fence_row(node);
    let last_index = node.children.len().saturating_sub(1);
    for (index, child) in node.children.iter_mut().enumerate() {
        let is_fence_delimiter =
            fence_row && (index == 0 || index == last_index) && child.tag == "mo";
        project_textbook(child, is_fence_delimiter);
    }
}

fn needs_ams_normalization(node: &MathNode, in_fence: bool) -> bool {
    if node.attr(TEXTBOOK_BACKSIM_ATTR).is_some() {
        return true;
    }
    if node.tag == "mo" && !in_fence && !is_explicit_fence(node) && node.text.trim() == "⫽" {
        return true;
    }
    let fence_row = is_fence_row(node);
    let last_index = node.children.len().saturating_sub(1);
    node.children.iter().enumerate().any(|(index, child)| {
        let is_fence_delimiter =
            fence_row && (index == 0 || index == last_index) && child.tag == "mo";
        needs_ams_normalization(child, is_fence_delimiter)
    })
}

fn normalize_ams(node: &mut MathNode, in_fence: bool) {
    node.attrs.retain(|(key, _)| key != TEXTBOOK_BACKSIM_ATTR);
    if node.tag == "mo" && !in_fence && !is_explicit_fence(node) && node.text.trim() == "⫽" {
        let trimmed = node.text.trim().to_owned();
        node.text = node.text.replace(&trimmed, "∥");
    }
    let fence_row = is_fence_row(node);
    let last_index = node.children.len().saturating_sub(1);
    for (index, child) in node.children.iter_mut().enumerate() {
        let is_fence_delimiter =
            fence_row && (index == 0 || index == last_index) && child.tag == "mo";
        normalize_ams(child, is_fence_delimiter);
    }
}

fn is_fence_row(node: &MathNode) -> bool {
    node.tag == "mrow"
        && (node.attr("data-omml-d") == Some("true")
            || (node.children.len() >= 2
                && node.children.first().is_some_and(is_explicit_fence)
                && node.children.last().is_some_and(is_explicit_fence)))
}

fn is_explicit_fence(node: &MathNode) -> bool {
    node.tag == "mo"
        && (node.attr("fence") == Some("true") || node.attr("stretchy") == Some("true"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::parse_latex_to_mathml;

    fn textbook(math: &MathNode) -> Cow<'_, MathNode> {
        apply_symbol_notation(math, SymbolNotation::Textbook)
    }

    #[test]
    fn textbook_omml_runs_tokenize_relations_and_round_trip_to_standard_latex() {
        for (text, symbol, command) in [
            ("∽", "∽", r"\backsim"),
            ("∼", "∼", r"\sim"),
            ("A∼B", "∼", r"\sim"),
            ("⫽", "⫽", r"\parallel"),
            ("A∽B", "∽", r"\backsim"),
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
        for latex in [r"\triangle ABC \backsim \triangle DEF", r"AB \parallel CD"] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let omml = crate::mathml_to_omml(&textbook(&math)).unwrap();
            let recovered = crate::omml_to_mathml(&omml).unwrap();
            assert_eq!(recovered.to_latex(), math.to_latex());
        }
    }

    #[test]
    fn ams_borrows_and_projection_preserves_every_tree_path() {
        for latex in [
            r"\triangle ABC \backsim \triangle A'B'C'",
            r"AB \parallel CD",
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let borrowed = apply_symbol_notation(&math, SymbolNotation::Ams);
            assert!(matches!(borrowed, Cow::Borrowed(_)));
            assert!(std::ptr::eq(borrowed.as_ref(), &math));
            let projected = textbook(&math);
            let original_nodes = math.iter();
            let projected_nodes = projected.iter();
            assert_eq!(original_nodes.len(), projected_nodes.len());
            for (original, projected) in original_nodes.into_iter().zip(projected_nodes) {
                assert_eq!(original.tag, projected.tag);
                let mut expected_attrs = original.clone();
                if original.tag == "mo" && original.text == "∽" {
                    expected_attrs.set_attr(TEXTBOOK_BACKSIM_ATTR, "true");
                }
                assert_eq!(expected_attrs.attrs, projected.attrs);
                assert_eq!(original.children.len(), projected.children.len());
                let expected = match (original.tag.as_str(), original.text.as_str()) {
                    ("mo", "∥") => "⫽",
                    _ => &original.text,
                };
                assert_eq!(projected.text, expected);
            }
            assert!(math.to_latex().contains(if latex.contains("parallel") {
                r"\parallel"
            } else {
                r"\backsim"
            }));
            assert_eq!(projected.to_latex(), math.to_latex());
        }
    }

    #[test]
    fn backsim_marker_preserves_token_text_and_existing_attributes() {
        let math = MathNode::parse(r#"<mo id="relation"> ∽ </mo>"#).unwrap();
        let projected = textbook(&math);
        assert_eq!(projected.text, math.text);
        assert_eq!(projected.attr("id"), Some("relation"));
        assert_eq!(projected.attr(TEXTBOOK_BACKSIM_ATTR), Some("true"));
        assert_eq!(projected.to_latex(), math.to_latex());
        assert_eq!(textbook(&projected), projected);
    }

    #[test]
    fn sim_is_completely_unchanged() {
        for latex in [
            r"\triangle ABC \sim \triangle A'B'C'",
            r"\widetilde{AB} \sim \tilde{x}",
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            assert_eq!(textbook(&math).as_ref(), &math);
            assert!(math.find_all("mo").iter().any(|node| node.text == "∼"));
            assert!(textbook(&math)
                .iter()
                .iter()
                .all(|node| node.attr(TEXTBOOK_BACKSIM_ATTR).is_none()));
        }
    }

    #[test]
    fn tilde_accents_are_unchanged_while_backsim_is_marked() {
        for latex in [
            r"\widetilde{AB} \backsim \widetilde{CD}",
            r"\undertilde{x} \backsim y",
            r"\tilde{x} \backsim \tilde{y}",
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let projected = textbook(&math);
            assert_eq!(projected.to_latex(), math.to_latex());
            for (original, projected) in math.iter().into_iter().zip(projected.iter()) {
                if original.tag == "mo" && original.text == "∽" {
                    assert_eq!(projected.attr(TEXTBOOK_BACKSIM_ATTR), Some("true"));
                } else {
                    assert_eq!(original.attrs, projected.attrs, "{latex}");
                    assert_eq!(original.text, projected.text, "{latex}");
                    if matches!(original.tag.as_str(), "mover" | "munder") {
                        assert_eq!(original, projected, "{latex}");
                    }
                }
            }
            assert_eq!(
                projected
                    .iter()
                    .iter()
                    .filter(|node| node.attr(TEXTBOOK_BACKSIM_ATTR) == Some("true"))
                    .count(),
                1
            );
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
    }

    #[test]
    fn labels_and_limits_project_backsim_and_parallel_consistently() {
        for latex in [
            r"\underbrace{x}_{\triangle ABC \backsim \triangle DEF}",
            r"\xrightarrow{a \backsim b}",
            r"\overset{a \parallel b}{\implies}",
            r"\overset{a \parallel b,\; c \backsim d}{\implies}",
            r"\sum_{a \backsim b}",
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let projected = textbook(&math);
            assert_eq!(projected.to_latex(), math.to_latex(), "{latex}");
            assert!(math
                .find_all("mo")
                .iter()
                .any(|node| matches!(node.text.as_str(), "∽" | "∥")));
            for (original, projected) in math.iter().into_iter().zip(projected.iter()) {
                let mut expected = original.clone();
                expected.children = projected.children.clone();
                if original.tag == "mo" {
                    match original.text.as_str() {
                        "∽" => expected.set_attr(TEXTBOOK_BACKSIM_ATTR, "true"),
                        "∥" => expected.text = "⫽".into(),
                        _ => {}
                    }
                }
                assert_eq!(&expected, projected, "{latex}");
            }
        }
    }

    #[test]
    fn all_over_under_children_project_backsim_and_parallel() {
        for tag in ["mover", "munder", "munderover"] {
            for symbol in ["∽", "∥"] {
                let label = MathNode::with_children("mrow", vec![MathNode::leaf("mo", symbol)]);
                let mut children = vec![MathNode::leaf("mo", symbol), label];
                if tag == "munderover" {
                    children.push(MathNode::leaf("mo", symbol));
                }
                let math = MathNode::with_children(tag, children);
                let projected = textbook(&math);
                assert_eq!(projected.to_latex(), math.to_latex());
                let operators = projected.find_all("mo");
                assert_eq!(operators.len(), math.children.len());
                for operator in operators {
                    if symbol == "∽" {
                        assert_eq!(operator.text, "∽");
                        assert_eq!(operator.attr(TEXTBOOK_BACKSIM_ATTR), Some("true"));
                    } else {
                        assert_eq!(operator.text, "⫽");
                        assert_eq!(operator.attr(TEXTBOOK_BACKSIM_ATTR), None);
                    }
                }
            }
        }
    }

    #[test]
    fn one_sided_fences_project_relations_inside_their_bodies() {
        let cases =
            parse_latex_to_mathml(r"\begin{cases} AB \parallel CD \\ EF \backsim GH \end{cases}")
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
        let compound = r#"<mfrac><mrow><mi>AB</mi><mo>∥</mo><mi>CD</mi></mrow><mrow><mi>EF</mi><mo>∽</mo><mi>GH</mi></mrow></mfrac>"#;
        let left_sided = MathNode::parse(&format!(
            r#"<mrow data-omml-d="true"><mo>∥</mo>{compound}</mrow>"#
        ))
        .unwrap();
        let right_sided = MathNode::parse(&format!(
            r#"<mrow data-omml-d="true">{compound}<mo>∥</mo></mrow>"#
        ))
        .unwrap();
        for math in [&cases, &decoded, &left_sided, &right_sided] {
            let projected = textbook(math);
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
                let mut expected_attrs = original.clone();
                if original.tag == "mo" && original.text == "∽" {
                    expected_attrs.set_attr(TEXTBOOK_BACKSIM_ATTR, "true");
                }
                assert_eq!(expected_attrs.attrs, projected.attrs);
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
            assert_eq!(textbook(&math).as_ref(), &math, "{latex}");
        }
        for xml in [
            r#"<mo fence="true">∥</mo>"#,
            r#"<mo stretchy="true">∥</mo>"#,
            r#"<mrow data-omml-d="true"><mo>∥</mo><mi>x</mi><mo>∥</mo></mrow>"#,
            r#"<mrow><mo fence="true">∥</mo><mi>x</mi><mo fence="true">∥</mo></mrow>"#,
        ] {
            let math = MathNode::parse(xml).unwrap();
            assert_eq!(textbook(&math).as_ref(), &math);
        }

        // A parallel relation inside explicit norm fences projects only the inner relation.
        let inner_rel = parse_latex_to_mathml(r"\left\Vert AB \parallel CD \right\Vert").unwrap();
        let projected = textbook(&inner_rel);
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
    fn ams_normalizes_legacy_slanted_parallel_and_strips_textbook_markers() {
        let legacy_xml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>AB⫽CD</m:t></m:r></m:oMath>"#;
        let legacy_math =
            crate::omml_to_mathml(&crate::xml::parse(legacy_xml.as_bytes()).unwrap()).unwrap();
        let ams = apply_symbol_notation(&legacy_math, SymbolNotation::Ams);
        assert!(matches!(ams, Cow::Owned(_)));
        assert!(ams
            .find_all("mo")
            .iter()
            .any(|node| node.text.trim() == "∥"));
        assert!(ams
            .find_all("mo")
            .iter()
            .all(|node| node.text.trim() != "⫽"));
        assert_eq!(ams.to_latex(), legacy_math.to_latex());

        // Preserves surrounding whitespace inside `<mo> ⫽ </mo>`.
        let padded = MathNode::parse(r#"<mo id="par"> ⫽ </mo>"#).unwrap();
        let normalized_padded = apply_symbol_notation(&padded, SymbolNotation::Ams);
        assert_eq!(normalized_padded.text, " ∥ ");
        assert_eq!(normalized_padded.attr("id"), Some("par"));

        // Round-trip idempotency between Textbook and AMS on canonical equations.
        for latex in [
            r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD",
            r"\left\Vert AB \parallel CD \right\Vert",
        ] {
            let canonical = parse_latex_to_mathml(latex).unwrap();
            let projected = apply_symbol_notation(&canonical, SymbolNotation::Textbook);
            let restored = apply_symbol_notation(&projected, SymbolNotation::Ams);
            assert_eq!(restored.as_ref(), &canonical, "{latex}");
            assert!(restored
                .iter()
                .iter()
                .all(|node| node.attr(TEXTBOOK_BACKSIM_ATTR).is_none()));
            assert!(matches!(
                apply_symbol_notation(&restored, SymbolNotation::Ams),
                Cow::Borrowed(_)
            ));
            assert_eq!(
                apply_symbol_notation(&restored, SymbolNotation::Textbook),
                projected
            );
        }
    }

    #[test]
    fn chained_parallel_relations_stay_operators_not_omml_delimiters() {
        let math = parse_latex_to_mathml(r"AB \parallel CD \parallel EF").unwrap();
        for (notation, expected_char) in
            [(SymbolNotation::Ams, "∥"), (SymbolNotation::Textbook, "⫽")]
        {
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
