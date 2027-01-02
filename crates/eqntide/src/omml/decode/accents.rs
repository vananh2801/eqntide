//! Decode OMML accents, bars, and group characters.

use crate::error::Result;
use crate::mathml::MathNode;
use crate::xml::Element;

use super::{m_val, mel, unwrap_mrow, OmmlConverter, NS_M};

impl OmmlConverter {
    /// Decode a character accent above its base.
    pub(super) fn handle_acc(&mut self, node: &Element) -> Result<MathNode> {
        let acc_char = m_val(node.find(NS_M, "accPr"), "chr", Some("^")).unwrap_or_default();
        // Word uses combining marks where the math tree uses standalone accents.
        let mark = match acc_char.as_str() {
            "\u{20D7}" => "→",
            "\u{20D6}" => "←",
            "\u{20E1}" => "↔",
            "\u{20D0}" => "↼",
            "\u{20D1}" => "⇀",
            "\u{0307}" => "˙",
            "\u{0308}" => "¨",
            "\u{0302}" => "^",
            "\u{0303}" => "~",
            "\u{030C}" => "ˇ",
            "\u{0306}" => "˘",
            "\u{0301}" => "´",
            "\u{0300}" => "`",
            "\u{030A}" => "°",
            other => other,
        };
        let base = self.child_mrow(node, "e")?;
        let mut accent = mel("mover", vec![unwrap_mrow(base), MathNode::leaf("mo", mark)]);
        accent.set_attr("accent", "true");
        Ok(accent)
    }

    /// Decode an overline or underline.
    pub(super) fn handle_bar(&mut self, node: &Element) -> Result<MathNode> {
        // Per ECMA-376 §22.1.2.13, default pos is "bot" (underline)
        let pos = m_val(node.find(NS_M, "barPr"), "pos", Some("bot")).unwrap_or_default();
        let base = self.child_mrow(node, "e")?;
        let is_top = pos == "top";
        let bar = MathNode::leaf("mo", if is_top { "\u{00AF}" } else { "_" });
        let tag = if is_top { "mover" } else { "munder" };
        Ok(mel(tag, vec![unwrap_mrow(base), bar]))
    }

    /// Decode a group character or an extensible arrow with a label.
    pub(super) fn handle_group_chr(&mut self, node: &Element) -> Result<MathNode> {
        let g_pr = node.find(NS_M, "groupChrPr");
        let chr_text = m_val(g_pr, "chr", Some("\u{23DF}")).unwrap_or_default();
        let pos = m_val(g_pr, "pos", Some("bot")).unwrap_or_default();
        let vert_jc = m_val(g_pr, "vertJc", Some("bot")).unwrap_or_default();
        let base = self.child_mrow(node, "e")?;
        let ch = if chr_text.is_empty() {
            "\u{23DF}"
        } else {
            chr_text.as_str()
        };
        let gch = MathNode::leaf("mo", ch);
        // Distinguish extensible arrow under/over accents from labeled arrow operators via `vertJc`:
        // - `pos="bot"` & `vertJc="top"`: base `<m:e>` sits on baseline, arrow is an under-accent
        // - `pos="top"` & `vertJc="bot"`: base `<m:e>` sits on baseline, arrow is an over-accent
        // - `pos="bot"` & `vertJc="bot"`: arrow sits on baseline, `<m:e>` is the label above
        // - `pos="top"` & `vertJc="top"`: arrow sits on baseline, `<m:e>` is the label below
        if crate::symbols::arrows::extensible_arrow_text(ch).is_some() {
            if pos == "bot" && vert_jc == "top" {
                let mut accent = mel("munder", vec![unwrap_mrow(base), gch]);
                accent.set_attr("accentunder", "true");
                return Ok(accent);
            }
            if pos == "top" && vert_jc == "bot" {
                let mut accent = mel("mover", vec![unwrap_mrow(base), gch]);
                accent.set_attr("accent", "true");
                return Ok(accent);
            }
            let tag = if pos == "top" { "munder" } else { "mover" };
            return Ok(mel(tag, vec![gch, unwrap_mrow(base)]));
        }
        let tag = if pos == "top" { "mover" } else { "munder" };
        let mut accent = mel(tag, vec![unwrap_mrow(base), gch]);
        accent.set_attr(
            if pos == "top" {
                "accent"
            } else {
                "accentunder"
            },
            "true",
        );
        Ok(accent)
    }
}
