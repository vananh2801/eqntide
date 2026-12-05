//! Marker substitution, escaping, and bounded token helpers.

use super::*;

/// Extension marker and token helper.
pub(super) fn parse_fragment(fragment: &str, marker: &str, nodes: &[MathNode]) -> Result<MathNode> {
    let mut math = crate::latex::parse_standard(fragment)?;
    replace_markers(&mut math, marker, nodes);
    flatten_prime_superscripts(&mut math);
    Ok(if math.children.len() == 1 {
        math.children.remove(0)
    } else {
        math.tag = "mrow".into();
        math.attrs.clear();
        math
    })
}

/// Extension marker and token helper.
pub(super) fn replace_markers(node: &mut MathNode, marker: &str, nodes: &[MathNode]) {
    if node.tag == "mtext" {
        if let Some(index) = node.text.strip_prefix(marker).and_then(decode_marker_index) {
            if let Some(native) = nodes.get(index) {
                *node = native.clone();
                return;
            }
        }
    }
    for child in &mut node.children {
        replace_markers(child, marker, nodes);
    }
}

/// Extension marker and token helper.
pub(super) fn encode_marker_index(index: usize) -> String {
    format!("{index:x}")
        .bytes()
        .map(|byte| match byte {
            b'0'..=b'9' => (b'A' + (byte - b'0')) as char,
            _ => (b'A' + (byte - b'a' + 10)) as char,
        })
        .collect()
}

/// Extension marker and token helper.
fn decode_marker_index(encoded: &str) -> Option<usize> {
    if encoded.is_empty() {
        return None;
    }
    let mut val = 0usize;
    for byte in encoded.bytes() {
        if !(b'A'..=b'P').contains(&byte) {
            return None;
        }
        val = val.checked_mul(16)?.checked_add((byte - b'A') as usize)?;
    }
    Some(val)
}

// ── TeX & Catalog Helpers ───────────────────────────────────────────────────

/// Extension marker and token helper.
pub(super) fn unescape_text(mut source: &str) -> String {
    let mut text = String::with_capacity(source.len());
    while let Some(ch) = source.chars().next() {
        source = &source[ch.len_utf8()..];
        if ch == '\\' {
            let command = [
                ("textbackslash", '\\'),
                ("textasciitilde", '~'),
                ("textasciicircum", '^'),
            ]
            .into_iter()
            .find(|(name, _)| source.starts_with(name) && command_end(source, name.len()));
            if let Some((name, value)) = command {
                let rest = &source[name.len()..];
                source = rest.strip_prefix("{}").unwrap_or(rest);
                text.push(value);
                continue;
            }
            if let Some(escaped @ ('{' | '}' | '_' | '&' | '%' | '$' | '#' | '\\' | ' ')) =
                source.chars().next()
            {
                source = &source[escaped.len_utf8()..];
                text.push(escaped);
                continue;
            }
        }
        text.push(if ch == '~' { '\u{00A0}' } else { ch });
    }
    text
}

/// Extension marker and token helper.
pub(super) fn command_end(source: &str, pos: usize) -> bool {
    !source[pos..]
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic())
}

/// Extension marker and token helper.
pub(super) fn split_top_level_atop(src: &str) -> Option<(&str, &str)> {
    let bytes = src.as_bytes();
    let mut idx = 0usize;
    let mut level = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'\\' {
            if level == 0 && src[idx..].starts_with("\\atop") && command_end(src, idx + 5) {
                return Some((&src[..idx], &src[idx + 5..]));
            }
            idx += 1;
            if idx < bytes.len() && bytes[idx].is_ascii_alphabetic() {
                while idx < bytes.len() && bytes[idx].is_ascii_alphabetic() {
                    idx += 1;
                }
            } else if idx < bytes.len() {
                let ch = src[idx..].chars().next()?;
                idx += ch.len_utf8();
            }
            continue;
        }
        match bytes[idx] {
            b'{' => level += 1,
            b'}' => level = level.saturating_sub(1),
            _ => {}
        }
        idx += 1;
    }
    None
}

/// Extension marker and token helper.
pub(super) fn symbol_or_alias(name: &str) -> Option<MathNode> {
    let (tag, glyph) = match name {
        "le" | "leq" => ("mo", "≤"),
        "ge" | "geq" => ("mo", "≥"),
        "ne" | "neq" => ("mo", "≠"),
        "to" | "rightarrow" => ("mo", "→"),
        "gets" | "leftarrow" => ("mo", "←"),
        "implies" | "Rightarrow" => ("mo", "⇒"),
        "iff" | "Leftrightarrow" => ("mo", "⇔"),
        "land" | "wedge" => ("mo", "∧"),
        "lor" | "vee" => ("mo", "∨"),
        "lnot" | "neg" => ("mo", "¬"),
        "dots" | "ldots" => ("mo", "…"),
        "smallsetminus" | "backslash" | "setminus" => ("mo", "∖"),
        "varnothing" | "emptyset" => ("mo", "∅"),
        "vert" | "lvert" | "rvert" => ("mo", "|"),
        "Vert" | "lVert" | "rVert" => ("mo", "‖"),
        "dprime" => ("mo", "″"),
        "trprime" => ("mo", "‴"),
        "lg" => ("mi", "lg"),
        "hom" => ("mi", "hom"),
        "deg" => ("mi", "deg"),
        "arg" => ("mi", "arg"),
        "gcd" => ("mi", "gcd"),
        "Pr" => ("mi", "Pr"),
        _ => return None,
    };
    Some(MathNode::leaf(tag, glyph))
}
