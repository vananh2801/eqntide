//! Arrow symbols palette (→ ⇔ …).

/// Arrow characters.
pub const ARROWS: &str = "→←↔⇒⇐⇔⟶⟵";

/// Direction and glyph family of a stretchy horizontal arrow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExtensibleArrowKind {
    /// Single shaft pointing right.
    Right,
    /// Single shaft pointing left.
    Left,
    /// Single shaft with a head at each end.
    Both,
    /// Double shaft pointing right.
    DoubleRight,
    /// Double shaft pointing left.
    DoubleLeft,
    /// Double shaft with a head at each end.
    DoubleBoth,
    /// Rightward harpoon with the barb above the shaft.
    HarpoonRightUp,
    /// Leftward harpoon with the barb above the shaft.
    HarpoonLeftUp,
    /// Rightward harpoon with the barb below the shaft.
    HarpoonRightDown,
    /// Leftward harpoon with the barb below the shaft.
    HarpoonLeftDown,
    /// Rightward harpoon above a leftward harpoon.
    EquilibriumRightLeft,
    /// Leftward harpoon above a rightward harpoon.
    EquilibriumLeftRight,
    /// Rightward arrow with a vertical tail.
    MapsToRight,
    /// Leftward arrow with a vertical tail.
    MapsToLeft,
    /// Rightward arrow above a leftward arrow.
    OpposingRightLeft,
    /// Leftward arrow above a rightward arrow.
    OpposingLeftRight,
}

/// Classify a horizontal arrow glyph, including its long and combining forms.
pub fn extensible_arrow_kind(ch: char) -> Option<ExtensibleArrowKind> {
    match ch {
        '\u{2192}' | '\u{27F6}' | '\u{20D7}' => Some(ExtensibleArrowKind::Right),
        '\u{2190}' | '\u{27F5}' | '\u{20D6}' => Some(ExtensibleArrowKind::Left),
        '\u{2194}' | '\u{27F7}' | '\u{20E1}' => Some(ExtensibleArrowKind::Both),
        '⇒' | '⟹' => Some(ExtensibleArrowKind::DoubleRight),
        '⇐' | '⟸' => Some(ExtensibleArrowKind::DoubleLeft),
        '⇔' | '⟺' => Some(ExtensibleArrowKind::DoubleBoth),
        '⇀' | '\u{20D1}' => Some(ExtensibleArrowKind::HarpoonRightUp),
        '↼' | '\u{20D0}' => Some(ExtensibleArrowKind::HarpoonLeftUp),
        '⇁' => Some(ExtensibleArrowKind::HarpoonRightDown),
        '↽' => Some(ExtensibleArrowKind::HarpoonLeftDown),
        '⇌' => Some(ExtensibleArrowKind::EquilibriumRightLeft),
        '⇋' => Some(ExtensibleArrowKind::EquilibriumLeftRight),
        '↦' | '⟼' => Some(ExtensibleArrowKind::MapsToRight),
        '↤' | '⟻' => Some(ExtensibleArrowKind::MapsToLeft),
        '⇄' => Some(ExtensibleArrowKind::OpposingRightLeft),
        '⇆' => Some(ExtensibleArrowKind::OpposingLeftRight),
        _ => None,
    }
}

/// Classify text containing exactly one extensible arrow.
pub(crate) fn extensible_arrow_text(text: &str) -> Option<ExtensibleArrowKind> {
    super::single_glyph(text).and_then(extensible_arrow_kind)
}

/// `true` when `c` is an arrow from this palette.
pub fn contains(c: char) -> bool {
    ARROWS.contains(c) || matches!(c as u32, 0x2190..=0x21FF | 0x27F0..=0x27FF | 0x2900..=0x297F)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathml::{labeled_arrow_operator_index, MathNode};
    use crate::mtef::build_mtef;
    use crate::omml::{mathml_to_omml, omml_to_mathml, NS_M};
    use crate::render::render_preview;
    use crate::{mathml_to_mtef_bytes, mtef_to_mathml};

    #[test]
    fn classifies_all_renderer_arrow_glyphs() {
        let glyphs = "→⟶⃗←⟵⃖↔⟷⃡⇒⟹⇐⟸⇔⟺⇀⃑↼⃐⇁↽⇌⇋↦⟼↤⟻⇄⇆";
        assert_eq!(glyphs.chars().count(), 29);
        assert!(glyphs.chars().all(|ch| extensible_arrow_kind(ch).is_some()));
        assert!(extensible_arrow_kind('↑').is_none());
        assert!(extensible_arrow_text("→←").is_none());
    }

    #[test]
    fn labeled_maps_to_arrows_round_trip_through_omml_mtef_and_render() {
        for glyph in ["↤", "⟼", "⟻"] {
            for (tag, labels) in [
                ("mover", "<mi>x</mi>"),
                ("munder", "<mi>x</mi>"),
                ("munderover", "<mi>y</mi><mi>x</mi>"),
            ] {
                let math = MathNode::parse(&format!(
                    "<math><{tag}><mo>{glyph}</mo>{labels}</{tag}></math>"
                ))
                .unwrap();
                let omml = mathml_to_omml(&math).unwrap();
                assert!(omml.iter().iter().any(|node| node.is(NS_M, "groupChr")));
                let from_omml = omml_to_mathml(&omml).unwrap();
                let from_mtef =
                    mtef_to_mathml(&build_mtef(&mathml_to_mtef_bytes(&math).unwrap())).unwrap();
                let original = render_preview(&math, 12.0).unwrap();
                for decoded in [from_omml, from_mtef] {
                    let arrow = decoded
                        .iter()
                        .into_iter()
                        .find(|node| node.tag == tag)
                        .unwrap();
                    assert_eq!(labeled_arrow_operator_index(arrow), Some(0));
                    assert_eq!(arrow.children[0].text, glyph, "{}", decoded.to_xml());
                    let preview = render_preview(&decoded, 12.0).unwrap();
                    assert!(
                        preview.png == original.png,
                        "{glyph} {tag}: {}",
                        decoded.to_xml()
                    );
                }
            }
        }
    }
}
