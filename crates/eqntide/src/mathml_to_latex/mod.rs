//! Serializer from [`MathNode`] (MathML AST) to standard LaTeX markup.
//!
//! ```text
//! &MathNode
//!   │
//!   ▼
//! mathml_to_latex
//!   ├── format_node / format_child_slice (groups uniform `mathvariant` spans & binomials)
//!   ├── node/construct formatters        (identifiers, operators, fractions, roots, scripts, matrices)
//!   └── clean_latex_output               (collapses math-mode whitespace, keeps `\text{...}` verbatim)
//! ```
//!
//! Used by the bridge server and desktop editor to populate the LaTeX source
//! editors when opening sessions or importing equations from OMML / MathType.

mod cleanup;
mod scripts;
mod structures;
mod styles;
mod symbols;
mod tables;
mod tokens;
use cleanup::*;
use scripts::*;
use structures::*;
use styles::*;
use symbols::*;
use tables::*;
use tokens::*;

use crate::mathml::MathNode;

// ── Public Entry Point ───────────────────────────────────────────────────────

/// Convert a [`MathNode`] tree into a LaTeX mathematical expression string.
pub fn mathml_to_latex(node: &MathNode) -> String {
    let mut out = String::new();
    format_node(node, None, &mut out);
    clean_latex_output(&out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeStyle<'a> {
    Neutral,
    Uniform { variant: &'a str, triggers: bool },
    Mixed,
}

// ── Core Recursive Formatting ────────────────────────────────────────────────

fn format_node(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    if active_variant.is_none() && !matches!(node.tag.as_str(), "math" | "mrow" | "mtr" | "mtd") {
        if let NodeStyle::Uniform {
            variant,
            triggers: true,
        } = node_style(node)
        {
            let command = style_command_for_nodes(variant, &[node]);
            out.push_str(command);
            out.push('{');
            format_node(node, Some(variant), out);
            out.push('}');
            return;
        }
    }
    if matches!(node.tag.as_str(), "mi" | "mn" | "mo") && node.attr("mathvariant") != active_variant
    {
        if let NodeStyle::Uniform {
            variant,
            triggers: true,
        } = node_style(node)
        {
            let command = style_command_for_nodes(variant, &[node]);
            out.push_str(command);
            out.push('{');
            format_node(node, Some(variant), out);
            out.push('}');
            return;
        }
    }
    match node.tag.as_str() {
        "math" | "mrow" => format_children(node, active_variant, out),
        "mstyle" => {
            if let Some(value) = node.attr("displaystyle") {
                out.push_str(if value == "false" {
                    "{\\textstyle "
                } else {
                    "{\\displaystyle "
                });
                format_children(node, active_variant, out);
                out.push('}');
            } else {
                format_children(node, active_variant, out);
            }
        }
        "mi" => format_identifier(node, active_variant, out),
        "mn" => out.push_str(node.text.trim()),
        "mo" => format_operator(node, out),
        "mtext" => format_text(&node.text, out),
        "mfrac" => format_fraction(node, active_variant, out),
        "msqrt" => format_square_root(node, active_variant, out),
        "mroot" => format_indexed_root(node, active_variant, out),
        "msup" => format_superscript(node, active_variant, out),
        "msub" => format_subscript(node, active_variant, out),
        "msubsup" => format_subsuperscript(node, active_variant, out),
        "mmultiscripts" => format_multiscripts(node, active_variant, out),
        "munder" => format_underscript(node, active_variant, out),
        "mover" => format_overscript(node, active_variant, out),
        "munderover" => format_underoverscript(node, active_variant, out),
        "mfenced" => format_fenced(node, active_variant, out),
        "mtable" => format_matrix(node, active_variant, out),
        "mtr" | "mtd" => format_children(node, active_variant, out),
        "menclose" => format_enclosure(node, active_variant, out),
        "mspace" => match node.attr("width").unwrap_or("0em").trim() {
            "-0.166667em" => out.push_str("\\!"),
            "0.166667em" => out.push_str("\\,"),
            "0.222222em" => out.push_str("\\:"),
            "0.277778em" => out.push_str("\\;"),
            "0.5em" | "0.500000em" => out.push_str("\\enspace "),
            "1em" | "1.000000em" => out.push_str("\\quad "),
            "2em" | "2.000000em" => out.push_str("\\qquad "),
            width => {
                out.push_str("\\hspace{");
                out.push_str(width);
                out.push('}');
            }
        },
        "mprescripts" | "none" => {}
        _ => {
            if !node.text.is_empty() {
                out.push_str(&node.text);
            }
            for child in &node.children {
                format_node(child, active_variant, out);
            }
        }
    }
}

fn format_children(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    format_child_slice(&node.children, active_variant, out);
}

fn format_child_slice(children: &[MathNode], active_variant: Option<&str>, out: &mut String) {
    let mut index = 0;
    while index < children.len() {
        let needs_space = ends_with_control_word(out);
        let mut piece = String::new();
        if active_variant.is_none() {
            if let NodeStyle::Uniform {
                variant,
                triggers: initial_trigger,
            } = node_style(&children[index])
            {
                let mut end = index + 1;
                let mut triggers = initial_trigger;
                let mut last_non_neutral = end;
                while end < children.len() {
                    if children[end].tag == "mtext" {
                        break;
                    }
                    match node_style(&children[end]) {
                        NodeStyle::Neutral => {
                            end += 1;
                        }
                        NodeStyle::Uniform {
                            variant: child_variant,
                            triggers: child_triggers,
                        } if child_variant == variant => {
                            triggers |= child_triggers;
                            end += 1;
                            last_non_neutral = end;
                        }
                        _ => break,
                    }
                }
                end = last_non_neutral;
                if triggers {
                    let refs: Vec<&MathNode> = children[index..end].iter().collect();
                    let command = style_command_for_nodes(variant, &refs);
                    piece.push_str(command);
                    piece.push('{');
                    format_child_slice(&children[index..end], Some(variant), &mut piece);
                    piece.push('}');
                    index = end;
                    out.push_str(&piece);
                    continue;
                }
            }
        }
        if children[index].tag == "mtext" {
            // MathType decodes text as individual character nodes.
            let mut text = String::new();
            while let Some(child) = children.get(index).filter(|child| child.tag == "mtext") {
                text.push_str(&child.text);
                index += 1;
            }
            format_text(&text, &mut piece);
        } else if index + 2 < children.len()
            && is_binom_triple(&children[index], &children[index + 1], &children[index + 2])
        {
            format_binom(&children[index + 1], active_variant, &mut piece);
            index += 3;
        } else {
            format_node(&children[index], active_variant, &mut piece);
            index += 1;
        }
        if needs_space
            && piece
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            out.push(' ');
        }
        out.push_str(&piece);
    }
}

fn format_braced_child(node: Option<&MathNode>, active_variant: Option<&str>, out: &mut String) {
    out.push('{');
    format_optional_node(node, active_variant, out);
    out.push('}');
}

fn format_prescript_slot(node: Option<&MathNode>, active_variant: Option<&str>, out: &mut String) {
    out.push('{');
    if let Some(child) = node {
        format_prescript_node(child, active_variant, out);
    }
    out.push('}');
}

fn format_prescript_node(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    if is_prescript_prime_leaf(node) {
        out.push_str("\\prime");
    } else if node.tag == "mrow" && node.children.iter().any(is_prescript_prime_leaf) {
        for child in &node.children {
            let needs_space = ends_with_control_word(out);
            let mut piece = String::new();
            format_prescript_node(child, active_variant, &mut piece);
            if needs_space
                && piece
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
            {
                out.push(' ');
            }
            out.push_str(&piece);
        }
    } else {
        format_node(node, active_variant, out);
    }
}

fn is_prescript_prime_leaf(node: &MathNode) -> bool {
    node.tag == "mo" && node.children.is_empty() && node.text.trim() == "′"
}

fn format_optional_node(node: Option<&MathNode>, active_variant: Option<&str>, out: &mut String) {
    if let Some(node) = node {
        format_node(node, active_variant, out);
    }
}

fn format_optional_wrapped_node(
    node: Option<&MathNode>,
    active_variant: Option<&str>,
    out: &mut String,
) {
    if let Some(node) = node {
        format_wrapped(node, active_variant, out);
    }
}

fn format_wrapped(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    if node.children.len() > 1 || node.tag == "mrow" {
        out.push('{');
        format_node(node, active_variant, out);
        out.push('}');
    } else {
        format_node(node, active_variant, out);
    }
}

fn format_script(
    node: Option<&MathNode>,
    prefix: &str,
    active_variant: Option<&str>,
    out: &mut String,
) {
    trim_trailing_whitespace(out);
    out.push_str(prefix);
    format_optional_node(node, active_variant, out);
    out.push('}');
}

fn is_binom_triple(open: &MathNode, middle: &MathNode, close: &MathNode) -> bool {
    open.tag == "mo"
        && open.text.trim() == "("
        && middle.tag == "mfrac"
        && is_binomial(middle)
        && middle.attr("bevelled") != Some("true")
        && close.tag == "mo"
        && close.text.trim() == ")"
}

fn is_binomial(node: &MathNode) -> bool {
    matches!(node.attr("linethickness"), Some("0" | "0pt" | "none"))
}

fn is_all_left_aligned(align: &str) -> bool {
    let mut parts = align.split_whitespace().peekable();
    parts.peek().is_some() && parts.all(|col| col == "left")
}

fn is_invisible_operator(text: &str) -> bool {
    matches!(text, "\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}")
}

fn is_large_operator(node: Option<&MathNode>) -> bool {
    let Some(mut current) = node else {
        return false;
    };
    while matches!(current.tag.as_str(), "mstyle" | "mrow") && current.children.len() == 1 {
        current = &current.children[0];
    }
    let text = current.text.trim();
    matches!(
        text,
        "\\sum"
            | "\\prod"
            | "\\coprod"
            | "\\int"
            | "\\iint"
            | "\\iiint"
            | "\\oint"
            | "\\lim"
            | "\\min"
            | "\\max"
            | "\\inf"
            | "\\sup"
            | "lim"
            | "sum"
            | "∑"
            | "∏"
            | "∫"
            | "∮"
    ) || (current.tag == "mo"
        && text
            .chars()
            .next()
            .is_some_and(|ch| crate::symbols::is_big_op(ch) || crate::symbols::is_integral(ch)))
        || (current.tag == "mi" && matches!(text, "lim" | "min" | "max" | "inf" | "sup"))
}

fn prime_shortcut(node: Option<&MathNode>) -> Option<&str> {
    let node = node?;
    let text = node.text.trim();
    if node.tag != "mo" {
        return None;
    }
    match text {
        "'" | "\u{2032}" => Some("'"),
        "''" | "\u{2033}" => Some("''"),
        "'''" | "\u{2034}" => Some("'''"),
        _ => None,
    }
}

fn ends_with_control_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = bytes.len();
    while index > 0 && bytes[index - 1].is_ascii_alphabetic() {
        index -= 1;
    }
    if index == bytes.len() || index == 0 || bytes[index - 1] != b'\\' {
        return false;
    }
    let mut slashes = 0usize;
    while index > 0 && bytes[index - 1] == b'\\' {
        slashes += 1;
        index -= 1;
    }
    slashes % 2 == 1
}

#[cfg(test)]
mod tests;
