//! Validation of a committed LaTeX source against the decoded equation body.
//!
//! Both sides are reduced to the same normalized token stream (structure, characters and
//! effective letter styles). Documented encoding differences are erased on purpose:
//! upright letters stored as `TF_TEXT` equal `\mathrm` letters, default variables equal
//! italic ones, and ASCII hyphens equal minus signs. Everything else must match exactly.

use crate::mathml::MathNode;
use crate::symbols::is_function;

use super::source::{read_tex_source, TexSource};
#[cfg(test)]
use super::try_mtef_to_mathml;

/// Largest source text considered for parsing.
const MAX_SOURCE_BYTES: usize = u16::MAX as usize;

/// Largest normalized token stream compared on either side.
const MAX_TOKENS: usize = 50_000;

/// Normalized token range `[start, end)` covered by each node in a [`MathNode`] tree.
pub(crate) struct NodeTokenSpan {
    pub(crate) range: (usize, usize),
    pub(crate) children: Vec<NodeTokenSpan>,
}

/// Effective style of one character after normalization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Style {
    Plain,
    Italic,
    Upright,
    Bold,
    Other(String),
}

/// One element of the comparable stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    Open(String),
    Close,
    Char(char, Style),
}

/// Return the committed source of an MTEF stream when it agrees with `body`.
pub(crate) fn verified_source_for_body(data: &[u8], body: &MathNode) -> Option<String> {
    let TexSource::Present(source) = read_tex_source(data) else {
        return None;
    };
    crate::latex::verified_export_source(&source, body)
}

/// Return the committed source of an MTEF stream when it agrees with the stream's body.
#[cfg(test)]
pub(crate) fn verified_tex_source(data: &[u8]) -> Option<String> {
    let body = try_mtef_to_mathml(data).ok()??;
    verified_source_for_body(data, &body)
}

/// Return whether `source` parses within limits and describes the same equation as `body`.
pub(crate) fn source_matches_body(source: &str, body: &MathNode) -> bool {
    if source.len() > MAX_SOURCE_BYTES {
        return false;
    }
    let Ok(parsed) = crate::latex::parse_latex_to_mathml(source) else {
        return false;
    };
    if !trees_match(&parsed, body) {
        return false;
    }
    // A removed or moved measurement gap must invalidate a stale package command.
    let has_units = source.split('\\').skip(1).any(|tail| {
        let name = tail
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .next()
            .unwrap_or_default();
        matches!(
            name,
            "qty" | "SI" | "qtylist" | "qtyrange" | "SIlist" | "SIrange" | "unit" | "si"
        )
    });
    !has_units || measurement_gaps(&parsed) == measurement_gaps(body)
}

/// Return whether two [`MathNode`] trees reduce to identical non-empty normalized token streams.
pub(crate) fn trees_match(left: &MathNode, right: &MathNode) -> bool {
    match (normalize(left), normalize(right)) {
        (Some(from_left), Some(from_right)) => !from_right.is_empty() && from_left == from_right,
        _ => false,
    }
}

/// Flatten `root` into comparable normalized tokens alongside per-node token ranges.
pub(crate) fn collect_tokens_and_spans(root: &MathNode) -> Option<(Vec<Token>, NodeTokenSpan)> {
    let mut tokens = Vec::new();
    let span = flatten_with_spans(root, None, &mut tokens)?;
    Some((tokens, span))
}

/// Compare measurement spacing across different run and group boundaries.
fn measurement_gaps(math: &MathNode) -> Vec<(usize, Option<&str>)> {
    let mut positions = Vec::new();
    let mut offset = 0;
    for node in math.iter() {
        if node.tag == "mspace" {
            positions.push((offset, node.attr("width")));
        } else {
            offset += node.text.chars().filter(|ch| !ch.is_whitespace()).count();
        }
    }
    positions
}

fn normalize(root: &MathNode) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    flatten_with_spans(root, None, &mut tokens).map(|_| tokens)
}

fn flatten_with_spans(
    node: &MathNode,
    inherited: Option<&str>,
    out: &mut Vec<Token>,
) -> Option<NodeTokenSpan> {
    if out.len() > MAX_TOKENS {
        return None;
    }
    let start = out.len();
    let variant = node.attr("mathvariant").or(inherited);
    let mut child_spans = Vec::with_capacity(node.children.len());
    match node.tag.as_str() {
        "mi" | "mn" | "mo" | "mtext" | "ms" => {
            push_leaf(node, variant, out);
        }
        "mspace" => {}
        "math" | "mrow" | "mstyle" | "mpadded" | "semantics" => {
            for child in &node.children {
                child_spans.push(flatten_with_spans(child, variant, out)?);
            }
        }
        tag => {
            out.push(Token::Open(tag.to_owned()));
            for child in &node.children {
                child_spans.push(flatten_with_spans(child, variant, out)?);
            }
            out.push(Token::Close);
        }
    }
    (out.len() <= MAX_TOKENS).then_some(NodeTokenSpan {
        range: (start, out.len()),
        children: child_spans,
    })
}

fn push_leaf(node: &MathNode, variant: Option<&str>, out: &mut Vec<Token>) {
    let is_text = node.tag == "mtext";
    // Only fence templates use these alternate glyphs. Keep parallel relations distinct.
    let fence = node.tag == "mo"
        && node.attr("stretchy") == Some("true")
        && matches!(node.attr("form"), Some("prefix" | "postfix"));
    let is_function_name =
        node.tag == "mi" && node.text.chars().count() > 1 && is_function(&node.text);
    for ch in node.text.chars() {
        let ch = match ch {
            '〈' if fence => '⟨',
            '〉' if fence => '⟩',
            '∥' if fence => '‖',
            '\u{00A0}' => ' ',
            '-' => '\u{2212}',
            other => other,
        };
        if ch.is_whitespace() && !(is_text && ch == ' ') {
            continue;
        }
        let style = char_style(ch, variant, is_text || is_function_name);
        out.push(Token::Char(ch, style));
    }
}

fn char_style(ch: char, variant: Option<&str>, upright_by_default: bool) -> Style {
    let bold = matches!(variant, Some("bold" | "bold-italic"));
    if ch.is_ascii_digit() {
        return if bold { Style::Bold } else { Style::Plain };
    }
    if matches!(ch, '⋅' | '×') && variant == Some("bold-italic") {
        return Style::Bold;
    }
    if !ch.is_alphabetic() {
        return Style::Plain;
    }
    if variant == Some("bold-italic")
        && (ch.is_ascii_alphabetic()
            || crate::symbols::is_greek_lower(ch)
            || crate::symbols::is_greek_upper(ch))
    {
        return Style::Other("bold-italic".into());
    }
    if bold {
        return Style::Bold;
    }
    let ascii = ch.is_ascii();
    match variant {
        Some("normal") => upright_or_plain(ascii),
        Some("italic") | None if upright_by_default => upright_or_plain(ascii),
        Some("italic") | None => italic_or_plain(ascii),
        Some(other) => Style::Other(other.to_owned()),
    }
}

fn upright_or_plain(ascii: bool) -> Style {
    if ascii {
        Style::Upright
    } else {
        Style::Plain
    }
}

fn italic_or_plain(ascii: bool) -> Style {
    if ascii {
        Style::Italic
    } else {
        Style::Plain
    }
}
