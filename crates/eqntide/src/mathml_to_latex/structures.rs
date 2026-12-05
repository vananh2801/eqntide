//! Structures conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn format_binom(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let command = match node.attr("displaystyle") {
        Some("true") => "\\dbinom",
        Some("false") => "\\tbinom",
        _ => "\\binom",
    };
    out.push_str(command);
    format_braced_child(node.children.first(), active_variant, out);
    format_braced_child(node.children.get(1), active_variant, out);
}

/// Internal conversion stage helper.
pub(super) fn format_fraction(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let command = if node.attr("bevelled") == Some("true") {
        if node.attr("displaystyle") == Some("false") {
            "\\tsfrac"
        } else {
            "\\sfrac"
        }
    } else if node.attr("displaystyle") == Some("false") {
        "\\tfrac"
    } else if node.attr("displaystyle") == Some("true") {
        "\\dfrac"
    } else if is_binomial(node) {
        out.push('{');
        format_optional_node(node.children.first(), active_variant, out);
        out.push_str(" \\atop ");
        format_optional_node(node.children.get(1), active_variant, out);
        out.push('}');
        return;
    } else {
        "\\frac"
    };
    out.push_str(command);
    format_braced_child(node.children.first(), active_variant, out);
    format_braced_child(node.children.get(1), active_variant, out);
}

/// Internal conversion stage helper.
pub(super) fn format_square_root(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    out.push_str("\\sqrt{");
    format_children(node, active_variant, out);
    out.push('}');
}

/// Internal conversion stage helper.
pub(super) fn format_indexed_root(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    out.push_str("\\sqrt[");
    format_optional_node(node.children.get(1), active_variant, out);
    out.push_str("]{");
    format_optional_node(node.children.first(), active_variant, out);
    out.push('}');
}
