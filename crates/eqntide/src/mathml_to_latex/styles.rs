//! Styles conversion stages.

use super::*;

// ── Style Analysis & Predicates ──────────────────────────────────────────────

/// Internal conversion stage helper.
pub(super) fn node_style(node: &MathNode) -> NodeStyle<'_> {
    match node.tag.as_str() {
        "mi" | "mn" | "mo" => {
            if node.tag == "mo" && is_invisible_operator(node.text.trim()) {
                return NodeStyle::Neutral;
            }
            if let Some(variant) = node.attr("mathvariant") {
                if style_command(variant).is_some() {
                    if variant == "normal" && node.tag == "mi" && is_named_function(&node.text) {
                        return NodeStyle::Uniform {
                            variant: "normal",
                            triggers: false,
                        };
                    }
                    let triggers = match variant {
                        "normal" => node.tag == "mi",
                        "italic" => node.tag != "mi",
                        _ => true,
                    };
                    return NodeStyle::Uniform { variant, triggers };
                }
            }
            NodeStyle::Mixed
        }
        "mprescripts" | "none" => NodeStyle::Neutral,
        "mrow" | "mfrac" | "msqrt" | "mroot" | "msup" | "msub" | "msubsup" | "mmultiscripts"
        | "munder" | "mover" | "munderover" | "mfenced" | "mtable" | "mtr" | "mtd" => {
            let mut acc = NodeStyle::Neutral;
            for child in &node.children {
                acc = combine_styles(acc, node_style(child));
                if acc == NodeStyle::Mixed {
                    return NodeStyle::Mixed;
                }
            }
            acc
        }
        _ => NodeStyle::Mixed,
    }
}

/// Internal conversion stage helper.
pub(super) fn combine_styles<'a>(left: NodeStyle<'a>, right: NodeStyle<'a>) -> NodeStyle<'a> {
    match (left, right) {
        (NodeStyle::Neutral, other) | (other, NodeStyle::Neutral) => other,
        (
            NodeStyle::Uniform {
                variant: variant_left,
                triggers: triggers_left,
            },
            NodeStyle::Uniform {
                variant: variant_right,
                triggers: triggers_right,
            },
        ) if variant_left == variant_right => NodeStyle::Uniform {
            variant: variant_left,
            triggers: triggers_left || triggers_right,
        },
        _ => NodeStyle::Mixed,
    }
}

/// Internal conversion stage helper.
fn style_command(variant: &str) -> Option<&'static str> {
    match variant {
        "double-struck" => Some("\\mathbb"),
        "fraktur" => Some("\\mathfrak"),
        "script" => Some("\\mathcal"),
        "bold" => Some("\\mathbf"),
        "bold-italic" => Some("\\boldsymbol"),
        "normal" => Some("\\mathrm"),
        "italic" => Some("\\mathit"),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn style_command_for_nodes(variant: &str, nodes: &[&MathNode]) -> &'static str {
    if variant == "script" && contains_non_l_lowercase_script(nodes) {
        "\\mathscr"
    } else {
        style_command(variant).unwrap_or("\\mathrm")
    }
}

/// Internal conversion stage helper.
fn contains_non_l_lowercase_script(nodes: &[&MathNode]) -> bool {
    fn visit(node: &MathNode, saw_non_l_lower: &mut bool, saw_unsupported: &mut bool) {
        if matches!(node.tag.as_str(), "mi" | "mn" | "mo")
            && !is_invisible_operator(node.text.trim())
        {
            for ch in node.text.trim().chars() {
                if ch.is_ascii_lowercase() && ch != 'l' {
                    *saw_non_l_lower = true;
                } else if !ch.is_ascii_alphabetic() {
                    *saw_unsupported = true;
                }
            }
        }
        for child in &node.children {
            visit(child, saw_non_l_lower, saw_unsupported);
        }
    }
    let mut saw_non_l_lower = false;
    let mut saw_unsupported = false;
    for node in nodes {
        visit(node, &mut saw_non_l_lower, &mut saw_unsupported);
    }
    saw_non_l_lower && !saw_unsupported
}
