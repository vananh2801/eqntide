//! Structural classification shared by the renderer and editor.

use crate::symbols::arrows::{extensible_arrow_kind, ExtensibleArrowKind};
use crate::symbols::embellishments::{is_layout_underbar, is_underbrace_char};
use crate::symbols::{
    class_of, is_accent, is_big_op, is_function, is_integral, single_glyph, Class,
};

/// Borrowed access to the parts of a MathML-shaped tree needed for classification.
pub trait MathNodeView: Sized {
    /// Local element name.
    fn tag(&self) -> &str;

    /// Character data of the element.
    fn text(&self) -> &str;

    /// Attributes in source order.
    fn attrs(&self) -> &[(String, String)];

    /// Immediate child elements.
    fn children(&self) -> &[Self];
}

/// Procedurally drawn decoration on an under/over script.
pub(crate) enum ScriptDecoration {
    /// Accent glyph.
    Accent(char),
    /// Underbrace spanning the base.
    Brace,
    /// Horizontal bar spanning the base.
    Bar,
}

/// Whether an element is a single evaluation bar, optionally wrapped in one row.
pub fn is_eval_bar_base(node: &impl MathNodeView) -> bool {
    if let ("mrow", [child]) = (node.tag(), node.children()) {
        return is_eval_bar_token(child);
    }
    is_eval_bar_token(node)
}

/// Whether a row has an invisible opening fence and an evaluation bar at its end.
pub fn is_fenced_eval_bar_base(node: &impl MathNodeView) -> bool {
    matches!((node.tag(), node.children()), ("mrow", [first, .., last])
        if first.tag() == "mo" && first.text().trim().is_empty() && is_eval_bar_base(last))
}

/// Whether both horizontal operator spacing attributes are zero.
pub fn is_ordinary_operator_attrs(attrs: &[(String, String)]) -> bool {
    attr(attrs, "lspace").is_some_and(is_zero_length)
        && attr(attrs, "rspace").is_some_and(is_zero_length)
}

/// Whether a node is an eligible single operator for ordinary-atom grouping.
pub fn is_non_ordinary_single_mo(node: &impl MathNodeView) -> bool {
    node.tag() == "mo"
        && node.children().is_empty()
        && attr(node.attrs(), "stretchy") != Some("true")
        && !matches!(attr(node.attrs(), "form"), Some("prefix" | "postfix"))
        && single_glyph(node.text()).is_some_and(|ch| ch == '.' || class_of(ch) != Class::Ord)
}

/// Return the index of the operator in a procedurally drawn labeled arrow.
pub fn labeled_arrow_operator_index(node: &impl MathNodeView) -> Option<usize> {
    if ["accent", "accentunder"]
        .iter()
        .any(|name| attr(node.attrs(), name) == Some("true"))
    {
        return None;
    }
    let children = node.children();
    let base = children.first()?;
    if operator_glyph(base).is_some_and(is_integral) {
        return None;
    }
    let (under_idx, over_idx) = under_over_indices(node.tag());
    let under = under_idx.and_then(|idx| children.get(idx));
    let over = over_idx.and_then(|idx| children.get(idx));
    let under_arrow = under.and_then(arrow_kind);
    let over_arrow = over.and_then(arrow_kind);
    if arrow_kind(base).is_some()
        && (under.is_some() || over.is_some())
        && under_arrow.is_none()
        && over_arrow.is_none()
    {
        return Some(0);
    }
    if over_arrow.is_some_and(|kind| kind != ExtensibleArrowKind::Right) {
        return over_idx;
    }
    if under_arrow.is_some() && !base.text().contains("lim") {
        return under_idx;
    }
    None
}

/// Whether a child is drawn procedurally as an accent, bar, brace, or labeled arrow.
pub fn is_decorative_under_over_child(node: &impl MathNodeView, child_idx: usize) -> bool {
    if let Some(arrow_idx) = labeled_arrow_operator_index(node) {
        return child_idx == arrow_idx;
    }
    script_decoration(node, child_idx).is_some()
}

/// Return the indices for the optional lower and upper scripts.
pub(crate) fn under_over_indices(tag: &str) -> (Option<usize>, Option<usize>) {
    match tag {
        "munder" => (Some(1), None),
        "mover" => (None, Some(1)),
        "munderover" => (Some(1), Some(2)),
        _ => (None, None),
    }
}

/// Classify an accent, brace, or bar after arrow handling.
pub(crate) fn script_decoration(
    node: &impl MathNodeView,
    child_idx: usize,
) -> Option<ScriptDecoration> {
    let (under_idx, over_idx) = under_over_indices(node.tag());
    let base = node.children().first()?;
    let base_glyph = operator_glyph(base);
    if base_glyph.is_some_and(is_integral) {
        return None;
    }
    let child = node.children().get(child_idx)?;
    let glyph = operator_glyph(child)?;
    let is_big = base_glyph.is_some_and(is_big_op)
        || (base.tag() == "mi" && is_function(base.text().trim()));
    if over_idx == Some(child_idx) && !is_big && is_accent(glyph) {
        return Some(ScriptDecoration::Accent(glyph));
    }
    if under_idx == Some(child_idx) {
        if !is_big && attr(node.attrs(), "accentunder") == Some("true") && is_accent(glyph) {
            return Some(ScriptDecoration::Accent(glyph));
        }
        if is_underbrace_char(child.text().trim()) {
            return Some(ScriptDecoration::Brace);
        }
        if !is_big && is_layout_underbar(glyph) {
            return Some(ScriptDecoration::Bar);
        }
    }
    None
}

fn is_eval_bar_token(node: &impl MathNodeView) -> bool {
    matches!(node.tag(), "mo" | "mi") && matches!(node.text().trim(), "|" | "∣")
}

fn operator_glyph(node: &impl MathNodeView) -> Option<char> {
    if node.tag() == "mo" {
        single_glyph(node.text())
    } else {
        None
    }
}

fn arrow_kind(node: &impl MathNodeView) -> Option<ExtensibleArrowKind> {
    operator_glyph(node).and_then(extensible_arrow_kind)
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find_map(|(key, value)| (key == name).then_some(value.as_str()))
}

fn is_zero_length(value: &str) -> bool {
    let trimmed = value.trim();
    let numeric = ["em", "pt", "px", "mu"]
        .iter()
        .find_map(|unit| trimmed.strip_suffix(unit))
        .unwrap_or(trimmed)
        .trim();
    !numeric.is_empty() && numeric.parse::<f64>().is_ok_and(|num| num == 0.0)
}
