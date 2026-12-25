//! Structures conversion stages.

use super::*;

impl Serializer<'_> {
    /// Internal conversion stage helper.
    pub(super) fn format_binom(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let command = match node.attr("displaystyle") {
            Some("true") => "\\dbinom",
            Some("false") => "\\tbinom",
            _ => "\\binom",
        };
        out.push_str(command);
        self.format_braced_child(node, 0, active_variant, out);
        self.format_braced_child(node, 1, active_variant, out);
    }

    /// Internal conversion stage helper.
    pub(super) fn format_fraction(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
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
            self.format_optional_node(node, 0, active_variant, out);
            out.push_str(" \\atop ");
            self.format_optional_node(node, 1, active_variant, out);
            out.push('}');
            return;
        } else {
            "\\frac"
        };
        out.push_str(command);
        self.format_braced_child(node, 0, active_variant, out);
        self.format_braced_child(node, 1, active_variant, out);
    }

    /// Internal conversion stage helper.
    pub(super) fn format_square_root(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        out.push_str("\\sqrt{");
        self.format_children(node, active_variant, out);
        out.push('}');
    }

    /// Internal conversion stage helper.
    pub(super) fn format_indexed_root(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        out.push_str("\\sqrt[");
        self.format_optional_node(node, 1, active_variant, out);
        out.push_str("]{");
        self.format_optional_node(node, 0, active_variant, out);
        out.push('}');
    }
}
