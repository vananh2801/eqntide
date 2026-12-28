//! Tokens conversion stages.

use super::*;

// ── Element & Structure Formatters ───────────────────────────────────────────

/// Internal conversion stage helper.
pub(super) fn format_identifier(node: &MathNode, active_variant: Option<&str>, out: &mut String) {
    let text = node.text.trim();
    if let Some(greek) = map_greek_or_symbol(text) {
        out.push_str(greek);
    } else if let Some(symbol) = crate::catalog::SYMBOLS
        .iter()
        .find(|sym| sym.tag == "mi" && sym.glyph == text)
    {
        out.push('\\');
        out.push_str(symbol.name);
    } else if let Some(fn_latex) = format_named_function(text) {
        out.push_str(fn_latex);
    } else if is_operatorname_function(text) {
        out.push_str("\\operatorname{");
        out.push_str(text);
        out.push_str("} ");
    } else if text.len() > 1
        && text.chars().all(char::is_alphabetic)
        && active_variant != Some("normal")
    {
        out.push_str("\\mathrm{");
        out.push_str(text);
        out.push('}');
    } else {
        out.push_str(text);
    }
}

/// Internal conversion stage helper.
pub(super) fn format_operator(node: &MathNode, out: &mut String) {
    let text = node.text.trim();
    if node.attr("stretchy") == Some("true")
        && matches!(node.attr("form"), Some("prefix" | "postfix"))
    {
        out.push_str(&map_fence_delimiter(
            text,
            node.attr("form") == Some("prefix"),
        ));
        return;
    }
    if is_invisible_operator(text) {
        // Invisible times/comma/plus/apply are structural MathML markers.
        return;
    }
    if node.is_ordinary_mo() {
        let mut buf = String::new();
        if text == "−" {
            buf.push('-');
        } else {
            format_mapped_operator(text, &mut buf);
        }
        out.push('{');
        out.push_str(buf.trim());
        out.push('}');
        return;
    }
    format_mapped_operator(text, out);
}

fn format_mapped_operator(text: &str, out: &mut String) {
    if let Some(operator) = map_operator(text) {
        out.push_str(operator);
    } else if let Some(command) = crate::symbols::operators::large_operator_command(text) {
        out.push('\\');
        out.push_str(command);
        out.push(' ');
    } else if let Some(symbol) = crate::catalog::SYMBOLS
        .iter()
        .find(|sym| sym.tag == "mo" && sym.glyph == text)
    {
        let padded = matches!(
            symbol.group,
            "Relations" | "Operators" | "Arrows" | "Logic" | "Sets"
        ) && !matches!(
            symbol.name,
            "emptyset"
                | "neg"
                | "forall"
                | "exists"
                | "nexists"
                | "dagger"
                | "ddagger"
                | "langle"
                | "rangle"
                | "llbracket"
                | "rrbracket"
                | "Vert"
                | "smallcirc"
        );
        if padded {
            out.push(' ');
        }
        out.push('\\');
        out.push_str(symbol.name);
        out.push(' ');
    } else {
        out.push_str(text);
    }
}

/// Internal conversion stage helper.
pub(super) fn format_text(text: &str, out: &mut String) {
    if text.is_empty() {
        return;
    }
    out.push_str("\\text{");
    out.push_str(&escape_latex_text(text));
    out.push('}');
}
