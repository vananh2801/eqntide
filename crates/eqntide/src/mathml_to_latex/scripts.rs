//! Scripts conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn format_superscript(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let base = node.children.first();
    let superscript = node.children.get(1);
    if is_large_operator(base) {
        format_large_operator_base(base, active_variant, out);
        out.push_str("\\nolimits");
    } else {
        format_optional_wrapped_node(base, active_variant, out);
    }

    if let Some(prime) = prime_shortcut(superscript) {
        out.push_str(prime);
        return;
    }

    format_script(superscript, "^{", active_variant, out);
}

/// Internal conversion stage helper.
pub(super) fn format_subscript(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let base = node.children.first();
    if is_large_operator(base) {
        format_large_operator_base(base, active_variant, out);
        out.push_str("\\nolimits");
    } else {
        format_optional_wrapped_node(base, active_variant, out);
    }
    format_script(node.children.get(1), "_{", active_variant, out);
}

/// Internal conversion stage helper.
pub(super) fn format_subsuperscript(
    node: &MathNode,
    active_variant: Option<&str>,
    out: &mut String,
) {
    let base = node.children.first();
    if is_large_operator(base) {
        format_large_operator_base(base, active_variant, out);
        out.push_str("\\nolimits");
    } else {
        format_optional_wrapped_node(base, active_variant, out);
    }
    format_script(node.children.get(1), "_{", active_variant, out);
    format_script(node.children.get(2), "^{", active_variant, out);
}

/// Internal conversion stage helper.
pub(super) fn format_multiscripts(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    if node.children.is_empty() {
        return;
    }
    let split = node
        .children
        .iter()
        .position(|child| child.tag == "mprescripts")
        .unwrap_or(node.children.len());
    let mut body = String::new();
    format_optional_wrapped_node(node.children.first(), active_variant, &mut body);
    for pair in node.children[1..split].chunks(2) {
        format_script(pair.first(), "_{", active_variant, &mut body);
        format_script(pair.get(1), "^{", active_variant, &mut body);
    }
    if split < node.children.len() {
        for pair in node.children[split + 1..].chunks(2) {
            let mut wrapped = String::from("\\prescript");
            format_prescript_slot(pair.get(1), active_variant, &mut wrapped);
            format_prescript_slot(pair.first(), active_variant, &mut wrapped);
            wrapped.push('{');
            wrapped.push_str(&body);
            wrapped.push('}');
            body = wrapped;
        }
    }
    out.push_str(&body);
}

/// Internal conversion stage helper.
pub(super) fn format_underscript(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let base = node.children.first();
    let underscript = node.children.get(1);
    if let Some(command) = underscript
        .filter(|child| child.tag == "mo" && !is_large_operator(base))
        .and_then(|child| map_under_accent(&child.text))
    {
        out.push_str(command);
        format_braced_child(base, active_variant, out);
    } else if node.attr("accentunder") == Some("true") {
        format_over_or_under_set("\\underaccent", underscript, base, active_variant, out);
    } else if is_large_operator(base) {
        format_large_operator_base(base, active_variant, out);
        if node.attr("data-limloc") == Some("subSup") {
            out.push_str("\\nolimits");
        }
        format_script(underscript, "_{", active_variant, out);
    } else {
        format_over_or_under_set("\\underset", underscript, base, active_variant, out);
    }
}

/// Internal conversion stage helper.
pub(super) fn format_overscript(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let base = node.children.first();
    let overscript = node.children.get(1);
    if let Some(accent) = overscript
        .filter(|child| child.tag == "mo" && !is_large_operator(base))
        .and_then(|child| map_accent(&child.text))
    {
        out.push_str(accent);
        format_braced_child(base, active_variant, out);
    } else if node.attr("accent") == Some("true") {
        format_over_or_under_set("\\overaccent", overscript, base, active_variant, out);
    } else if is_large_operator(base) {
        format_large_operator_base(base, active_variant, out);
        if node.attr("data-limloc") == Some("subSup") {
            out.push_str("\\nolimits");
        }
        format_script(overscript, "^{", active_variant, out);
    } else {
        format_over_or_under_set("\\overset", overscript, base, active_variant, out);
    }
}

/// Internal conversion stage helper.
pub(super) fn format_underoverscript(
    node: &MathNode,
    active_variant: Option<&str>,
    out: &mut String,
) {
    if !is_large_operator(node.children.first()) {
        out.push_str("\\overset");
        format_braced_child(node.children.get(2), active_variant, out);
        out.push_str("{\\underset");
        format_braced_child(node.children.get(1), active_variant, out);
        format_braced_child(node.children.first(), active_variant, out);
        out.push('}');
        return;
    }
    format_large_operator_base(node.children.first(), active_variant, out);
    if node.attr("data-limloc") == Some("subSup") {
        out.push_str("\\nolimits");
    }
    format_script(node.children.get(1), "_{", active_variant, out);
    format_script(node.children.get(2), "^{", active_variant, out);
}

/// Unwrap transparent single-child style/row wrappers (such as MTEF `tmSUMOP`/`tmINTOP`
/// `140%` wrappers) so large operators serialize cleanly with `\limits`/`\nolimits`.
fn format_large_operator_base(
    node: Option<&MathNode>,
    active_variant: Option<&str>,
    out: &mut String,
) {
    let Some(mut current) = node else {
        return;
    };
    while matches!(current.tag.as_str(), "mstyle" | "mrow") && current.children.len() == 1 {
        current = &current.children[0];
    }
    format_node(current, active_variant, out);
}

/// Internal conversion stage helper.
fn format_over_or_under_set(
    command: &str,
    annotation: Option<&MathNode>,
    base: Option<&MathNode>,
    active_variant: Option<&str>,
    out: &mut String,
) {
    out.push_str(command);
    format_braced_child(annotation, active_variant, out);
    format_braced_child(base, active_variant, out);
}
