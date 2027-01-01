//! OMML text runs, normal-text formatting, and math token classification.

use crate::mathml::MathNode;
use crate::symbols::misc::unicode_space_em;
use crate::symbols::operators::{
    is_big_op, is_integral, OMML_OPERATOR_ALIASES as OP_ALIASES, OMML_OPERATOR_CHARS as OPS,
};
use crate::xml::Element;

use super::{get_text, m_bool, m_val, NS_M};

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Port of Python's `float(s)` success test, minus the `inf`/`nan` words (an
/// OMML run reading `inf` is the infimum *function*, not a number).
pub fn is_number(text: &str) -> bool {
    let normalized = text.replace(',', ".");
    let trimmed = normalized.trim();
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    match unsigned.chars().next() {
        None => false,
        Some(character) if character.is_ascii_digit() || character == '.' => {
            trimmed.parse::<f64>().is_ok()
        }
        Some(_) => false,
    }
}

/// `true` when every character is a known operator symbol.
pub fn is_operator(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_operator_char)
}

/// Classify a run of text as `<mn>`, `<mo>` or `<mi>`; `None` when blank.
pub fn text_node(text: &str) -> Option<MathNode> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(if is_number(trimmed) {
        MathNode::leaf("mn", trimmed)
    } else if is_operator(trimmed) {
        MathNode::leaf("mo", trimmed)
    } else {
        MathNode::leaf("mi", trimmed)
    })
}

/// Decode a normal-text or math-mode run without changing its token semantics.
pub(super) fn decode_run(node: &Element) -> Vec<MathNode> {
    let text = get_text(node);
    if text.is_empty() {
        return Vec::new();
    }
    let r_pr = node.find(NS_M, "rPr");
    let is_nor = m_bool(r_pr, "nor");
    let sty = m_val(r_pr, "sty", None);
    let scr = m_val(r_pr, "scr", None);
    let is_text_space = |ch| matches!(ch, ' ' | '\u{00A0}');

    // Preserve explicit normal text, standalone spaces, and plain-style
    // text with spaces or non-ASCII Latin/Vietnamese letters.
    // Upright math identifiers (`sin`, `cos`, `log`, `lim`, differential `d`, `Φ`)
    // in Word have `<m:sty m:val="p"/>` without `<m:nor/>` and should stay `<mi>`.
    if is_nor
        || text.chars().all(is_text_space)
        || (sty.as_deref() == Some("p")
            && scr.is_none()
            && (text.contains(is_text_space) || crate::symbols::has_foreign_letters(&text)))
    {
        let mut text_el = MathNode::leaf("mtext", &text);
        if let Some(variant) = normal_text_variant(node.find(NS_W, "rPr"), sty.as_deref()) {
            text_el.set_attr("mathvariant", variant);
        }
        return vec![text_el];
    }

    let variant = match (scr.as_deref(), sty.as_deref()) {
        (Some("double-struck"), _) => Some("double-struck"),
        (Some("fraktur"), Some("b") | Some("bi")) => Some("bold-fraktur"),
        (Some("fraktur"), _) => Some("fraktur"),
        (Some("script"), Some("b") | Some("bi")) => Some("bold-script"),
        (Some("script"), _) => Some("script"),
        (Some("sans-serif"), Some("b") | Some("bi")) => Some("bold"),
        (Some("sans-serif"), _) => Some("sans-serif"),
        (Some("monospace"), _) => Some("monospace"),
        (_, Some("b")) => Some("bold"),
        (_, Some("bi")) => Some("bold-italic"),
        (_, Some("p")) => Some("normal"),
        _ => None,
    };

    // Word merges adjacent italic variables such as the f and g in (fg)' on save.
    if variant.is_none()
        && text.len() > 1
        && text.bytes().all(|byte| byte.is_ascii_alphabetic())
        && !crate::symbols::is_function(&text)
        && node
            .find(NS_W, "rPr")
            .and_then(|properties| properties.find(NS_W, "rFonts"))
            .is_some()
    {
        return text
            .chars()
            .map(|ch| MathNode::leaf("mi", &ch.to_string()))
            .collect();
    }

    // Word merges adjacent runs of the same style on save, including unit gaps.
    let mut tokens = Vec::new();
    let mut start = 0;
    let mut gap = 0.0;
    for (offset, character) in text.char_indices() {
        if let Some(width) = unicode_space_em(character) {
            tokens.extend(tokenize_math_run(&text[start..offset]));
            gap += width;
            start = offset + character.len_utf8();
        } else if gap > 0.0 {
            tokens.push(math_space(gap));
            gap = 0.0;
        }
    }
    if gap > 0.0 {
        tokens.push(math_space(gap));
    }
    tokens.extend(tokenize_math_run(&text[start..]));
    if tokens.is_empty() {
        tokens.push(MathNode::leaf("mi", &text));
    }
    if let Some(variant_name) = variant {
        for token in &mut tokens {
            if token.tag != "mspace" {
                token.set_attr("mathvariant", variant_name);
            }
        }
    }
    tokens
}

fn math_space(width: f32) -> MathNode {
    let mut space = MathNode::new("mspace");
    space.set_attr("width", &format!("{width:.6}em"));
    space
}

fn normal_text_variant(
    properties: Option<&Element>,
    legacy_style: Option<&str>,
) -> Option<&'static str> {
    let bold = word_on_off(properties, "b").or_else(|| word_on_off(properties, "bCs"));
    let italic = word_on_off(properties, "i").or_else(|| word_on_off(properties, "iCs"));
    // Legacy normal-text decoding only inferred bold from math styling.
    let legacy_bold = matches!(legacy_style, Some("b" | "bi"));
    if bold.is_none() && italic.is_none() {
        return legacy_bold.then_some("bold");
    }
    Some(
        match (bold.unwrap_or(legacy_bold), italic.unwrap_or(false)) {
            (false, false) => "normal",
            (true, false) => "bold",
            (false, true) => "italic",
            (true, true) => "bold-italic",
        },
    )
}

fn word_on_off(properties: Option<&Element>, local: &str) -> Option<bool> {
    let property = properties?.find(NS_W, local)?;
    Some(match property.attr(Some(NS_W), "val") {
        None => true,
        Some(value) => matches!(value, "1" | "on" | "true"),
    })
}

fn is_operator_char(ch: char) -> bool {
    OPS.contains(ch)
        || OP_ALIASES.contains(&ch)
        || is_big_op(ch)
        || is_integral(ch)
        || crate::symbols::fences::is_open(ch)
        || crate::symbols::fences::is_close(ch)
        || crate::symbols::fences::is_bar(ch)
        || crate::symbols::sets::is_relation(ch)
        || crate::symbols::sets::is_operator(ch)
        || crate::symbols::logic::contains(ch)
        || crate::symbols::relations::contains(ch)
        || crate::symbols::arrows::contains(ch)
        || crate::catalog::SYMBOLS.iter().any(|sym| {
            sym.tag == "mo" && sym.glyph.chars().count() == 1 && sym.glyph.starts_with(ch)
        })
}

/// Tokenize a non-normal-text math run into `<mn>`, `<mo>`, and `<mi>` nodes.
///
/// Single-kind runs (`3.14`, `+`, `sin`, `x`) take a fast path and emit one node;
/// mixed runs (`=3`, `+2x`, `1+2=3`, `(-1)`) split into distinct tokens.
fn tokenize_math_run(text: &str) -> Vec<MathNode> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if is_number(trimmed) && !trimmed.ends_with(['.', ',']) {
        return vec![MathNode::leaf("mn", trimmed)];
    }
    if let Some(mark) = crate::mathml::prime_glyph(trimmed) {
        return vec![MathNode::leaf("mo", mark)];
    }
    // Word can join a run of apostrophes with adjacent operators on save.
    if is_operator(trimmed) && !trimmed.contains(crate::symbols::is_prime_char) {
        return vec![MathNode::leaf("mo", trimmed)];
    }
    if !trimmed
        .chars()
        .any(|ch| ch.is_ascii_digit() || is_operator_char(ch) || ch.is_whitespace())
    {
        return vec![MathNode::leaf("mi", trimmed)];
    }

    let chars: Vec<char> = trimmed.chars().collect();
    let mut tokens = Vec::new();
    let mut idx = 0;

    while idx < chars.len() {
        let ch = chars[idx];
        if ch.is_whitespace() {
            idx += 1;
            continue;
        }
        if ch.is_ascii_digit()
            || (ch == '.' && chars.get(idx + 1).is_some_and(char::is_ascii_digit))
        {
            let start = idx;
            let mut seen_decimal = ch == '.';
            idx += 1;
            while idx < chars.len() {
                let next = chars[idx];
                if next.is_ascii_digit() {
                    idx += 1;
                } else if !seen_decimal
                    && (next == '.' || next == ',')
                    && chars.get(idx + 1).is_some_and(char::is_ascii_digit)
                {
                    seen_decimal = true;
                    idx += 1;
                } else {
                    break;
                }
            }
            let number: String = chars[start..idx].iter().collect();
            tokens.push(MathNode::leaf("mn", &number));
        } else if ch == '\'' {
            let start = idx;
            while idx < chars.len() && chars[idx] == '\'' && idx - start < 3 {
                idx += 1;
            }
            let glyph = crate::mathml::prime_glyph_for_count((idx - start) as u8);
            tokens.push(MathNode::leaf("mo", glyph));
        } else if is_operator_char(ch) {
            let mut operator = String::new();
            operator.push(ch);
            tokens.push(MathNode::leaf("mo", &operator));
            idx += 1;
        } else {
            let start = idx;
            idx += 1;
            while idx < chars.len() {
                let next = chars[idx];
                if next.is_ascii_digit()
                    || is_operator_char(next)
                    || next.is_whitespace()
                    || (next == '.' && chars.get(idx + 1).is_some_and(char::is_ascii_digit))
                {
                    break;
                }
                idx += 1;
            }
            let ident: String = chars[start..idx].iter().collect();
            tokens.push(MathNode::leaf("mi", &ident));
        }
    }

    tokens
}
