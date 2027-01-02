//! Embellishments palette: accents drawn over or under a base, and prime marks.

/// Characters accepted as an accent over a base.
pub const ACCENTS: &str = "̀́̆̈̊̌⃖⃡⃐⃑ˊˋ´`¨⃛⃜ˇ˘˚°⏞⏟⎴⎵⏝⌣←↔⇒⇐⇔⇀↼⇌⇋_═̳̿\u{2312}\u{23DC}\u{2322}\u{20D7}\u{2192}\u{27F6}^\u{0302}\u{02C6}\u{00AF}\u{0304}\u{203E}\u{2015}\u{02C9}~\u{0303}\u{02DC}\u{0307}\u{02D9}\u{00B7}.";

/// Returns true if character is a prime mark or apostrophe.
pub const PRIME_CHARS: &[char] = &['\'', '\u{2032}', '\u{2033}', '\u{2034}', '\u{00B4}'];

/// Whether this glyph is a renderer-supported accent.
pub fn is_accent(ch: char) -> bool {
    ACCENTS.contains(ch)
}

/// Whether this glyph is a prime mark.
pub fn is_prime_char(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2032}' | '\u{2033}' | '\u{2034}' | '\u{00B4}')
}

/// Returns the order of a derivative prime mark (1 for ', 2 for '', 3 for ''', etc.), or None if not a prime.
pub fn prime_order(text: &str) -> Option<u8> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed {
        "'" | "\u{2032}" | "\u{00B4}" => Some(1),
        "''" | "\u{2033}" => Some(2),
        "'''" | "\u{2034}" => Some(3),
        _ => {
            let chars: Vec<char> = trimmed.chars().collect();
            if !chars.is_empty() && chars.iter().copied().all(is_prime_char) {
                let mut count = 0u8;
                for ch in chars {
                    match ch {
                        '\'' | '\u{2032}' | '\u{00B4}' => count = count.saturating_add(1),
                        '\u{2033}' => count = count.saturating_add(2),
                        '\u{2034}' => count = count.saturating_add(3),
                        _ => {}
                    }
                }
                match count {
                    1 => Some(1),
                    2 => Some(2),
                    3.. => Some(count.min(3)),
                    0 => None,
                }
            } else {
                None
            }
        }
    }
}

/// Recognize an overbrace glyph.
pub(crate) fn is_overbrace_char(text: &str) -> bool {
    matches!(text, "\u{23DE}" | "\u{FE37}")
}

/// Recognize an underbrace glyph.
pub(crate) fn is_underbrace_char(text: &str) -> bool {
    matches!(text, "\u{23DF}" | "\u{FE38}")
}

/// Recognize an MTEF overbracket glyph.
pub(crate) fn is_overbracket_char(text: &str) -> bool {
    matches!(text, "\u{23B4}" | "\u{FE47}")
}

/// Recognize an MTEF underbracket glyph.
pub(crate) fn is_underbracket_char(text: &str) -> bool {
    matches!(text, "\u{23B5}" | "\u{FE48}")
}

/// Recognize an overbar in the MTEF template vocabulary.
pub(crate) fn is_overbar(text: &str) -> bool {
    shared_bar(text) || matches!(text, "\u{0304}" | "\u{0305}")
}

/// Recognize an underbar in the MTEF template vocabulary.
pub(crate) fn is_underbar(text: &str) -> bool {
    shared_bar(text) || matches!(text, "\u{0332}" | "\u{0331}")
}

/// Recognize a bar in OMML, where one template handles both placements.
pub(crate) fn is_omml_bar(text: &str) -> bool {
    is_overbar(text) || matches!(text, "\u{0332}" | "−")
}

/// Recognize the renderer's procedural underbar glyphs.
pub(crate) fn is_layout_underbar(ch: char) -> bool {
    matches!(ch, '_' | '\u{0332}' | '¯' | '‾')
}

/// Normalize equivalent over-accent spellings to a combining glyph.
pub(crate) fn canonical_over_accent(text: &str) -> Option<&'static str> {
    match text {
        "^" | "\u{02C6}" | "\u{0302}" => Some("\u{0302}"),
        "~" | "\u{02DC}" | "\u{0303}" | "\u{223C}" => Some("\u{0303}"),
        "\u{02D9}" | "\u{0307}" | "." | "\u{00B7}" => Some("\u{0307}"),
        "\u{00A8}" | "\u{0308}" | ".." => Some("\u{0308}"),
        "\u{20DB}" | "..." | "\u{2026}" => Some("\u{20DB}"),
        "\u{20DC}" => Some("\u{20DC}"),
        "\u{00B4}" | "\u{0301}" => Some("\u{0301}"),
        "`" | "\u{0300}" => Some("\u{0300}"),
        "\u{02D8}" | "\u{0306}" => Some("\u{0306}"),
        "\u{02C7}" | "\u{030C}" => Some("\u{030C}"),
        "\u{00B0}" | "\u{02DA}" | "\u{030A}" => Some("\u{030A}"),
        "\u{2192}" | "\u{20D7}" | "\u{27F6}" => Some("\u{20D7}"),
        "\u{2190}" | "\u{20D6}" | "\u{27F5}" => Some("\u{20D6}"),
        "\u{2194}" | "\u{20E1}" | "\u{27F7}" => Some("\u{20E1}"),
        "\u{21C0}" | "\u{21C1}" | "\u{20D1}" => Some("\u{20D1}"),
        "\u{21BC}" | "\u{21BD}" | "\u{20D0}" => Some("\u{20D0}"),
        "\u{0311}" => Some("\u{0311}"),
        "\u{033F}" | "==" | "═" => Some("\u{033F}"),
        _ => None,
    }
}

fn shared_bar(text: &str) -> bool {
    matches!(text, "¯" | "‾" | "―" | "\u{02C9}" | "_" | "-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathml::{is_decorative_under_over_child, MathNode};
    use crate::mtef::build_mtef;
    use crate::omml::{mathml_to_omml, NS_M};
    use crate::{mathml_to_mtef_bytes, mtef_to_mathml};

    #[test]
    fn accents_bars_and_braces_use_structural_templates() {
        for (tag, glyph, omml_tag, exported) in [
            ("mover", "ˆ", "acc", r"\widehat{x}"),
            ("munder", "̲", "bar", r"\underline{x}"),
            ("munder", "⏟", "groupChr", r"\underbrace{x}"),
        ] {
            let math = MathNode::parse(&format!(
                "<math><{tag}><mi>x</mi><mo>{glyph}</mo></{tag}></math>"
            ))
            .unwrap();
            assert!(is_decorative_under_over_child(&math.children[0], 1));
            let omml = mathml_to_omml(&math).unwrap();
            assert!(omml.iter().iter().any(|node| node.is(NS_M, omml_tag)));
            let decoded =
                mtef_to_mathml(&build_mtef(&mathml_to_mtef_bytes(&math).unwrap())).unwrap();
            assert_eq!(decoded.to_latex(), exported, "{}", decoded.to_xml());
        }
        assert_eq!(canonical_over_accent("ˆ"), Some("\u{0302}"));
        assert!(is_underbrace_char("︸"));

        for (glyph, expected_latex) in [("´", r"\acute{x}"), ("`", r"\grave{x}")] {
            let math = MathNode::parse(&format!(
                "<math><mover accent=\"true\"><mi>x</mi><mo>{glyph}</mo></mover></math>"
            ))
            .unwrap();
            assert!(is_decorative_under_over_child(&math.children[0], 1));
            let omml = mathml_to_omml(&math).unwrap();
            assert!(omml.iter().iter().any(|node| node.is(NS_M, "acc")));
            let decoded_omml = crate::omml::omml_to_mathml(&omml).unwrap();
            assert_eq!(decoded_omml.to_latex(), expected_latex);
            assert!(is_decorative_under_over_child(
                &decoded_omml.children[0].children[0],
                1
            ));
        }
    }
}
