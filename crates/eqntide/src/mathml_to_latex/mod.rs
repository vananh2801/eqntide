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
use crate::symbols::functions::{
    format_named_function, is_named_function, is_operatorname_function, is_stacked_limit_function,
};
use crate::symbols::operators::is_big_op_glyph;
use cleanup::*;
use styles::*;
pub(crate) use symbols::symbol_export_override;
use symbols::*;
use tokens::*;

use crate::mathml::MathNode;

// ── Public Entry Point ───────────────────────────────────────────────────────

/// Preserved LaTeX source overrides keyed by `(parent_path, start_child, end_child)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LatexOverrides {
    /// Preserved source strings covering `parent.children[start_child..end_child]`.
    pub slices: Vec<(Vec<usize>, usize, usize, String)>,
}

impl LatexOverrides {
    /// Returns the longest preserved slice starting at `start_idx` under `parent_path`.
    fn slice_at(&self, parent_path: &[usize], start_idx: usize) -> Option<(usize, &str)> {
        self.slices
            .iter()
            .filter(|(path, start, _, _)| path.as_slice() == parent_path && *start == start_idx)
            .max_by_key(|(_, _, end, _)| *end)
            .map(|(_, _, end, source)| (*end, source.as_str()))
    }

    /// Returns a single-node override for `node_path`, if present.
    fn node_at(&self, node_path: &[usize]) -> Option<&str> {
        let (&child_idx, parent_path) = node_path.split_last()?;
        self.slices
            .iter()
            .find(|(path, start, end, _)| {
                path.as_slice() == parent_path && *start == child_idx && *end == child_idx + 1
            })
            .map(|(_, _, _, source)| source.as_str())
    }

    /// Returns `true` if any override exists strictly inside `node_path`.
    fn has_inside(&self, node_path: &[usize]) -> bool {
        self.slices
            .iter()
            .any(|(path, _, _, _)| path.starts_with(node_path))
    }

    /// Returns `true` if any override covers or lies inside `parent_path[child_idx]`.
    fn has_boundary_at(&self, parent_path: &[usize], child_idx: usize) -> bool {
        self.slices.iter().any(|(path, start, end, _)| {
            (path.as_slice() == parent_path && *start <= child_idx && child_idx < *end)
                || (path.len() > parent_path.len()
                    && path.starts_with(parent_path)
                    && path[parent_path.len()] == child_idx)
        })
    }
}

/// Convert a [`MathNode`] tree into a LaTeX mathematical expression string.
pub fn mathml_to_latex(node: &MathNode) -> String {
    mathml_to_latex_with_overrides(node, &LatexOverrides::default())
}

/// Convert a [`MathNode`] tree into LaTeX while reusing preserved source strings
/// for unchanged subtrees and contiguous sibling slices in `overrides`.
pub fn mathml_to_latex_with_overrides(node: &MathNode, overrides: &LatexOverrides) -> String {
    let mut out = String::new();
    let mut serializer = Serializer {
        overrides,
        path: Vec::new(),
    };
    serializer.format_node(node, None, &mut out);
    clean_latex_output(&out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeStyle<'a> {
    Neutral,
    Uniform { variant: &'a str, triggers: bool },
    Mixed,
}

struct Serializer<'a> {
    overrides: &'a LatexOverrides,
    path: Vec<usize>,
}

// ── Core Recursive Formatting ────────────────────────────────────────────────

impl Serializer<'_> {
    fn at_child<T>(&mut self, child_idx: usize, action: impl FnOnce(&mut Self) -> T) -> T {
        self.path.push(child_idx);
        let result = action(self);
        self.path.pop();
        result
    }

    pub(super) fn format_node(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        if let Some(preserved) = self.overrides.node_at(&self.path) {
            out.push_str(preserved);
            return;
        }
        if active_variant.is_none()
            && !matches!(node.tag.as_str(), "math" | "mrow" | "mtr" | "mtd")
            && !self.overrides.has_inside(&self.path)
        {
            if let NodeStyle::Uniform {
                variant,
                triggers: true,
            } = node_style(node)
            {
                let command = style_command_for_nodes(variant, &[node]);
                out.push_str(command);
                out.push('{');
                self.format_node(node, Some(variant), out);
                out.push('}');
                return;
            }
        }
        if matches!(node.tag.as_str(), "mi" | "mn" | "mo")
            && node.attr("mathvariant") != active_variant
        {
            if let NodeStyle::Uniform {
                variant,
                triggers: true,
            } = node_style(node)
            {
                let command = style_command_for_nodes(variant, &[node]);
                out.push_str(command);
                out.push('{');
                self.format_node(node, Some(variant), out);
                out.push('}');
                return;
            }
        }
        match node.tag.as_str() {
            "mrow"
                if matches!(node.children.as_slice(), [base, mark]
                if base.tag == "mrow" && base.children.len() > 1 && prime_shortcut(Some(mark)).is_some()) =>
            {
                self.format_braced_child(node, 0, active_variant, out);
                self.format_optional_node(node, 1, active_variant, out);
            }
            "math" | "mrow" => self.format_children(node, active_variant, out),
            "mstyle" => {
                if let Some(value) = node.attr("displaystyle") {
                    out.push_str(if value == "false" {
                        "{\\textstyle "
                    } else {
                        "{\\displaystyle "
                    });
                    self.format_children(node, active_variant, out);
                    out.push('}');
                } else {
                    self.format_children(node, active_variant, out);
                }
            }
            "mi" => format_identifier(node, active_variant, out),
            "mn" => {
                let text = node.text.trim();
                if text.contains(',') {
                    for ch in text.chars() {
                        if ch == ',' {
                            out.push_str("{,}");
                        } else {
                            out.push(ch);
                        }
                    }
                } else {
                    out.push_str(text);
                }
            }
            "mo" => format_operator(node, out),
            "mtext" => format_text(&node.text, out),
            "mfrac" => self.format_fraction(node, active_variant, out),
            "msqrt" => self.format_square_root(node, active_variant, out),
            "mroot" => self.format_indexed_root(node, active_variant, out),
            "msup" => self.format_superscript(node, active_variant, out),
            "msub" => self.format_subscript(node, active_variant, out),
            "msubsup" => self.format_subsuperscript(node, active_variant, out),
            "mmultiscripts" => self.format_multiscripts(node, active_variant, out),
            "munder" => self.format_underscript(node, active_variant, out),
            "mover" => self.format_overscript(node, active_variant, out),
            "munderover" => self.format_underoverscript(node, active_variant, out),
            "mfenced" => self.format_fenced(node, active_variant, out),
            "mtable" => self.format_matrix(node, active_variant, out),
            "mtr" | "mtd" => self.format_children(node, active_variant, out),
            "menclose" => self.format_enclosure(node, active_variant, out),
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
                for (child_idx, child) in node.children.iter().enumerate() {
                    self.at_child(child_idx, |ser| ser.format_node(child, active_variant, out));
                }
            }
        }
    }

    pub(super) fn format_children(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        self.format_child_slice(&node.children, 0, active_variant, out);
    }

    fn format_child_slice(
        &mut self,
        children: &[MathNode],
        base_index: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let mut offset = 0;
        while offset < children.len() {
            let child_idx = base_index + offset;
            let needs_space = ends_with_control_word(out);
            let mut piece = String::new();
            if let Some((end_idx, preserved)) = self.overrides.slice_at(&self.path, child_idx) {
                if end_idx > child_idx && end_idx - base_index <= children.len() {
                    push_with_control_word_space(out, needs_space, preserved);
                    offset = end_idx - base_index;
                    continue;
                }
            }
            if active_variant.is_none() && !self.overrides.has_boundary_at(&self.path, child_idx) {
                if let NodeStyle::Uniform {
                    variant,
                    triggers: initial_trigger,
                } = node_style(&children[offset])
                {
                    let mut end = offset + 1;
                    let mut triggers = initial_trigger;
                    let mut last_non_neutral = end;
                    while end < children.len() {
                        if children[end].tag == "mtext"
                            || self.overrides.has_boundary_at(&self.path, base_index + end)
                        {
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
                        let refs: Vec<&MathNode> = children[offset..end].iter().collect();
                        let command = style_command_for_nodes(variant, &refs);
                        piece.push_str(command);
                        piece.push('{');
                        self.format_child_slice(
                            &children[offset..end],
                            base_index + offset,
                            Some(variant),
                            &mut piece,
                        );
                        piece.push('}');
                        offset = end;
                        out.push_str(&piece);
                        continue;
                    }
                }
            }
            if children[offset].tag == "mtext" {
                // MathType decodes text as individual character nodes.
                let mut text = String::new();
                while let Some(child) = children
                    .get(offset)
                    .filter(|child| child.tag == "mtext")
                    .filter(|_| {
                        text.is_empty()
                            || !self
                                .overrides
                                .has_boundary_at(&self.path, base_index + offset)
                    })
                {
                    text.push_str(&child.text);
                    offset += 1;
                }
                format_text(&text, &mut piece);
            } else if offset + 2 < children.len()
                && !self.overrides.has_boundary_at(&self.path, child_idx)
                && !self.overrides.has_boundary_at(&self.path, child_idx + 1)
                && !self.overrides.has_boundary_at(&self.path, child_idx + 2)
                && is_binom_triple(
                    &children[offset],
                    &children[offset + 1],
                    &children[offset + 2],
                )
            {
                self.at_child(child_idx + 1, |ser| {
                    ser.format_binom(&children[offset + 1], active_variant, &mut piece);
                });
                offset += 3;
            } else {
                self.at_child(child_idx, |ser| {
                    ser.format_node(&children[offset], active_variant, &mut piece);
                });
                offset += 1;
            }
            push_with_control_word_space(out, needs_space, &piece);
        }
    }

    pub(super) fn format_braced_child(
        &mut self,
        node: &MathNode,
        child_idx: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        out.push('{');
        self.format_optional_node(node, child_idx, active_variant, out);
        out.push('}');
    }

    pub(super) fn format_prescript_slot(
        &mut self,
        node: &MathNode,
        child_idx: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        out.push('{');
        if let Some(child) = node.children.get(child_idx) {
            self.at_child(child_idx, |ser| {
                ser.format_prescript_node(child, active_variant, out);
            });
        }
        out.push('}');
    }

    fn format_prescript_node(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        if is_prescript_prime_leaf(node) {
            out.push_str("\\prime");
        } else if node.tag == "mrow" && node.children.iter().any(is_prescript_prime_leaf) {
            for (child_idx, child) in node.children.iter().enumerate() {
                let needs_space = ends_with_control_word(out);
                let mut piece = String::new();
                self.at_child(child_idx, |ser| {
                    ser.format_prescript_node(child, active_variant, &mut piece);
                });
                push_with_control_word_space(out, needs_space, &piece);
            }
        } else {
            self.format_node(node, active_variant, out);
        }
    }

    pub(super) fn format_optional_node(
        &mut self,
        parent: &MathNode,
        child_idx: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        if let Some(child) = parent.children.get(child_idx) {
            self.at_child(child_idx, |ser| {
                ser.format_node(child, active_variant, out);
            });
        }
    }

    pub(super) fn format_optional_wrapped_node(
        &mut self,
        parent: &MathNode,
        child_idx: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        if let Some(child) = parent.children.get(child_idx) {
            self.at_child(child_idx, |ser| {
                ser.format_wrapped(child, active_variant, out);
            });
        }
    }

    fn format_wrapped(&mut self, node: &MathNode, active_variant: Option<&str>, out: &mut String) {
        if node.children.len() > 1 || node.tag == "mrow" {
            out.push('{');
            self.format_node(node, active_variant, out);
            out.push('}');
        } else {
            self.format_node(node, active_variant, out);
        }
    }

    pub(super) fn format_script(
        &mut self,
        parent: &MathNode,
        child_idx: usize,
        prefix: &str,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        trim_trailing_whitespace(out);
        out.push_str(prefix);
        self.format_optional_node(parent, child_idx, active_variant, out);
        out.push('}');
    }
}

fn is_prescript_prime_leaf(node: &MathNode) -> bool {
    node.tag == "mo" && node.children.is_empty() && node.text.trim() == "′"
}

fn push_with_control_word_space(out: &mut String, needs_space: bool, piece: &str) {
    if needs_space
        && piece
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
    {
        out.push(' ');
    }
    out.push_str(piece);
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
    let command = text.strip_prefix('\\');
    is_big_op_glyph(text)
        || (current.tag == "mi" && is_stacked_limit_function(text))
        || matches!(text, "lim" | "sum")
        || command.is_some_and(|name| {
            crate::symbols::operators::large_operator_glyph(
                crate::symbols::commands::canonical_command(name),
            )
            .is_some()
                || is_stacked_limit_function(name)
        })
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
