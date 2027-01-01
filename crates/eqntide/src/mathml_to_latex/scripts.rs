//! Scripts conversion stages.

use super::*;

impl Serializer<'_> {
    /// Internal conversion stage helper.
    pub(super) fn format_superscript(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let base = node.children.first();
        let superscript = node.children.get(1);
        if is_large_operator(base) {
            self.format_large_operator_base(node, 0, active_variant, out);
            out.push_str("\\nolimits");
        } else {
            self.format_optional_wrapped_node(node, 0, active_variant, out);
        }

        if let Some(prime) = prime_shortcut(superscript) {
            out.push_str(prime);
            return;
        }

        self.format_script(node, 1, "^{", active_variant, out);
    }

    /// Internal conversion stage helper.
    pub(super) fn format_subscript(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let base = node.children.first();
        if is_large_operator(base) {
            self.format_large_operator_base(node, 0, active_variant, out);
            out.push_str("\\nolimits");
        } else {
            self.format_optional_wrapped_node(node, 0, active_variant, out);
        }
        self.format_script(node, 1, "_{", active_variant, out);
    }

    /// Internal conversion stage helper.
    pub(super) fn format_subsuperscript(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let base = node.children.first();
        if is_large_operator(base) {
            self.format_large_operator_base(node, 0, active_variant, out);
            out.push_str("\\nolimits");
        } else {
            self.format_optional_wrapped_node(node, 0, active_variant, out);
        }
        self.format_script(node, 1, "_{", active_variant, out);
        self.format_script(node, 2, "^{", active_variant, out);
    }

    /// Internal conversion stage helper.
    pub(super) fn format_multiscripts(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        if node.children.is_empty() || node.children[0].tag == "mprescripts" {
            return;
        }
        let split = node
            .children
            .iter()
            .position(|child| child.tag == "mprescripts")
            .unwrap_or(node.children.len());
        let mut body = String::new();
        if split < node.children.len() {
            self.format_optional_node(node, 0, active_variant, &mut body);
            let mut pre_idx = split + 1;
            while pre_idx < node.children.len() {
                let mut wrapped = String::from("\\prescript");
                self.format_prescript_slot(node, pre_idx + 1, active_variant, &mut wrapped);
                self.format_prescript_slot(node, pre_idx, active_variant, &mut wrapped);
                wrapped.push('{');
                wrapped.push_str(&body);
                wrapped.push('}');
                body = wrapped;
                pre_idx += 2;
            }
        } else {
            self.format_optional_wrapped_node(node, 0, active_variant, &mut body);
        }
        out.push_str(&body);
        for (pair_index, pair) in node.children[1..split].chunks(2).enumerate() {
            let index = 1 + pair_index * 2;
            let sup = pair.get(1).map(|slot| match slot.children.as_slice() {
                [mark] if slot.tag == "mrow" && slot.attrs.is_empty() => mark,
                _ => slot,
            });
            if pair[0].tag != "none" {
                self.format_script(node, index, "_{", active_variant, out);
            } else if let Some(prime) = prime_shortcut(sup) {
                out.push_str(prime);
                continue;
            }
            if sup.is_some_and(|slot| slot.tag != "none") {
                out.push('^');
                self.format_prescript_slot(node, index + 1, active_variant, out);
            }
        }
    }

    /// Internal conversion stage helper.
    pub(super) fn format_underscript(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let base = node.children.first();
        let underscript = node.children.get(1);
        if let Some(command) = underscript
            .filter(|child| child.tag == "mo" && !is_large_operator(base))
            .and_then(|child| map_under_accent(&child.text))
        {
            out.push_str(command);
            self.format_braced_child(node, 0, active_variant, out);
        } else if node.attr("accentunder") == Some("true") {
            self.format_over_or_under_set("\\underaccent", node, 1, 0, active_variant, out);
        } else if is_large_operator(base) {
            self.format_large_operator_base(node, 0, active_variant, out);
            if node.attr("data-limloc") == Some("subSup") {
                out.push_str("\\nolimits");
            }
            self.format_script(node, 1, "_{", active_variant, out);
        } else {
            self.format_over_or_under_set("\\underset", node, 1, 0, active_variant, out);
        }
    }

    /// Internal conversion stage helper.
    pub(super) fn format_overscript(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let base = node.children.first();
        let overscript = node.children.get(1);
        if let Some(accent) = overscript
            .filter(|child| child.tag == "mo" && !is_large_operator(base))
            .and_then(|child| map_accent(&child.text))
        {
            out.push_str(accent);
            self.format_braced_child(node, 0, active_variant, out);
        } else if node.attr("accent") == Some("true") {
            self.format_over_or_under_set("\\overaccent", node, 1, 0, active_variant, out);
        } else if is_large_operator(base) {
            self.format_large_operator_base(node, 0, active_variant, out);
            if node.attr("data-limloc") == Some("subSup") {
                out.push_str("\\nolimits");
            }
            self.format_script(node, 1, "^{", active_variant, out);
        } else {
            self.format_over_or_under_set("\\overset", node, 1, 0, active_variant, out);
        }
    }

    /// Internal conversion stage helper.
    pub(super) fn format_underoverscript(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        if !is_large_operator(node.children.first()) {
            out.push_str("\\overset");
            self.format_braced_child(node, 2, active_variant, out);
            out.push_str("{\\underset");
            self.format_braced_child(node, 1, active_variant, out);
            self.format_braced_child(node, 0, active_variant, out);
            out.push('}');
            return;
        }
        self.format_large_operator_base(node, 0, active_variant, out);
        if node.attr("data-limloc") == Some("subSup") {
            out.push_str("\\nolimits");
        }
        self.format_script(node, 1, "_{", active_variant, out);
        self.format_script(node, 2, "^{", active_variant, out);
    }

    /// Unwrap transparent single-child style/row wrappers (such as MTEF `tmSUMOP`/`tmINTOP`
    /// `140%` wrappers) so large operators serialize cleanly with `\limits`/`\nolimits`.
    fn format_large_operator_base(
        &mut self,
        parent: &MathNode,
        child_idx: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let Some(mut current) = parent.children.get(child_idx) else {
            return;
        };
        self.at_child(child_idx, |ser| {
            let mut depth = 0usize;
            while matches!(current.tag.as_str(), "mstyle" | "mrow")
                && current.children.len() == 1
                && ser.overrides.node_at(&ser.path).is_none()
            {
                ser.path.push(0);
                depth += 1;
                current = &current.children[0];
            }
            ser.format_node(current, active_variant, out);
            for _ in 0..depth {
                ser.path.pop();
            }
        });
    }

    /// Internal conversion stage helper.
    fn format_over_or_under_set(
        &mut self,
        command: &str,
        parent: &MathNode,
        annotation_idx: usize,
        base_idx: usize,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        out.push_str(command);
        self.format_braced_child(parent, annotation_idx, active_variant, out);
        self.format_braced_child(parent, base_idx, active_variant, out);
    }
}
