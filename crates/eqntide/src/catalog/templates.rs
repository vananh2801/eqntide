//! Insertion tree construction and palette presentation.

use super::*;
use std::borrow::Cow;

/// Parse a catalog recipe, replacing only explicit insertion markers with empty slots.
pub fn template(source: &str) -> Result<MathNode, String> {
    // The editor fills an empty text token directly through its text caret.
    if source == r"\text{#?}" {
        return Ok(MathNode::new("mtext"));
    }
    let mut source = source.to_string();
    if source.starts_with('^') || source.starts_with('_') {
        source = format!("{{#?}}{source}");
    }
    // Retain the legacy shortcut recipe used by existing sessions and tests.
    if source == "{}^{#?}_{#?}#?" {
        source = r"\prescript{#?}{#?}{#?}".into();
    }
    let source = source.replace("#?", r"\text{EQNTIDEINSERTIONSLOT}");
    let mut node = crate::latex::parse_latex_to_mathml(&source).map_err(|err| err.to_string())?;
    replace_insertion_slots(&mut node);
    if node.children.len() == 1 {
        Ok(node.children.remove(0))
    } else {
        node.tag = "mrow".into();
        Ok(node)
    }
}

/// Render the real insertion tree, decorating empty slots for the toolbar only.
pub fn preview_template(source: &str) -> Result<MathNode, String> {
    let mut node = template(source)?;
    fill_preview_placeholders(&mut node);
    if node.tag == "mspace" {
        // A spacing preset needs a visible indication of its width, not an empty icon.
        node = MathNode::with_children(
            "mrow",
            vec![MathNode::leaf("mo", "|"), node, MathNode::leaf("mo", "|")],
        );
    }
    Ok(MathNode::with_children("math", vec![node]))
}

/// Return the canonical exported LaTeX representation for a catalog template or symbol.
///
/// Preserves `#?` insertion markers for tooltips and shortcut settings while keeping
/// `\bot` unchanged for the Logic contradiction tile.
pub fn tooltip_source(source: &str) -> Cow<'static, str> {
    let static_replacement = match source {
        r"\degree" => Some(r"^\circ"),
        r"\prime" => Some("'"),
        r"\dprime" => Some("''"),
        r"\trprime" => Some("'''"),
        r"\omicron" => Some("o"),
        r"\Alpha" => Some("A"),
        r"\Beta" => Some("B"),
        r"\Chi" => Some("X"),
        r"\Epsilon" => Some("E"),
        r"\Eta" => Some("H"),
        r"\Iota" => Some("I"),
        r"\Kappa" => Some("K"),
        r"\Mu" => Some("M"),
        r"\Nu" => Some("N"),
        r"\Omicron" => Some("O"),
        r"\Rho" => Some("P"),
        r"\Tau" => Some("T"),
        r"\Zeta" => Some("Z"),
        r"\enclose{box}{#?}" => Some(r"\boxed{#?}"),
        r"\lim_{#? \to #?}" => Some(r"\lim_{#? \rightarrow #?}"),
        r"\left\langle #? \middle| #? \right\rangle" => Some(r"\left\langle #? | #? \right\rangle"),
        r"\overbrace{#?}^{#?}" => Some(r"\overset{#?}{\overbrace{#?}}"),
        r"\underbrace{#?}_{#?}" => Some(r"\underset{#?}{\underbrace{#?}}"),
        r"\overbracket{#?}^{#?}" => Some(r"\overset{#?}{\overbracket{#?}}"),
        r"\underbracket{#?}_{#?}" => Some(r"\underset{#?}{\underbracket{#?}}"),
        _ => None,
    };
    if let Some(mapped) = static_replacement {
        return Cow::Borrowed(mapped);
    }
    if let Some(rewritten) = rewrite_environment_tooltip(source) {
        return Cow::Owned(rewritten);
    }
    if source.contains(r"\limits") {
        return Cow::Owned(source.replace(r"\limits", ""));
    }
    if let Some(entry) = ENTRIES.iter().find(|entry| entry.source == source) {
        return Cow::Borrowed(entry.source);
    }
    Cow::Owned(source.to_string())
}

/// Decorations and scripts attach to the preceding expression when nothing is selected.
pub fn attaches_to_previous(source: &str) -> bool {
    source.starts_with('^')
        || source.starts_with('_')
        || source.starts_with(r"\prescript")
        || ENTRIES.iter().any(|entry| {
            entry.source == source
                && matches!(entry.group, "Scripts" | "Embellishments" | "Bars" | "Boxes")
        })
        || [
            r"\bar{",
            r"\boxed{",
            r"\enclose{",
            r"\hat{",
            r"\overaccent{",
            r"\overgroup{",
            r"\overparen{",
            r"\tilde{",
            r"\underaccent{",
            r"\vec{",
        ]
        .iter()
        .any(|prefix| source.starts_with(prefix))
}

/// Construct an editable matrix. Inputs are bounded to the desktop dialog's limits.
/// `fence` is `none`, `parentheses`, `brackets`, `braces`, `bars`, `double-bars`,
/// `left-brace`, or `left-bracket`. Left-fenced systems (`left-brace` and `left-bracket`)
/// set `columnalign="left"` so they serialize as `\begin{aligned}`; all other fences omit
/// `columnalign` and serialize as `\begin{matrix}`.
pub fn matrix(rows: usize, columns: usize, fence: &str) -> MathNode {
    let rows = rows.clamp(1, 20);
    let columns = columns.clamp(1, 20);
    let mut table = MathNode::with_children(
        "mtable",
        (0..rows)
            .map(|_| {
                MathNode::with_children("mtr", (0..columns).map(|_| MathNode::new("mtd")).collect())
            })
            .collect(),
    );
    if matches!(fence, "left-brace" | "left-bracket") {
        table.set_attr("columnalign", "left");
    }
    let (open, close) = match fence {
        "parentheses" => ("(", ")"),
        "brackets" => ("[", "]"),
        "braces" => ("{", "}"),
        "bars" => ("|", "|"),
        "double-bars" => ("‖", "‖"),
        "left-brace" => ("{", ""),
        "left-bracket" => ("[", ""),
        _ => return table,
    };
    let mut left = MathNode::leaf("mo", open);
    left.set_attr("stretchy", "true");
    left.set_attr("form", "prefix");
    let mut right = MathNode::leaf("mo", close);
    right.set_attr("stretchy", "true");
    right.set_attr("form", "postfix");
    MathNode::with_children("mrow", vec![left, table, right])
}

fn rewrite_environment_tooltip(source: &str) -> Option<String> {
    for (env, open, close) in [
        ("pmatrix", "(", ")"),
        ("bmatrix", "[", "]"),
        ("vmatrix", "|", "|"),
        ("Vmatrix", r"\Vert", r"\Vert"),
        ("cases", r"\{", "."),
    ] {
        let prefix = format!(r"\begin{{{env}}}");
        let suffix = format!(r"\end{{{env}}}");
        if let Some(inner) = source
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix(&suffix))
        {
            return Some(if close == "." {
                format!(r"\left{open} \begin{{aligned}}{inner}\end{{aligned}}\right.")
            } else {
                format!(r"\left{open} \begin{{matrix}}{inner}\end{{matrix}} \right{close}")
            });
        }
    }
    for open in [r"\{", "["] {
        let prefix = format!(r"\left{open} \begin{{array}}{{");
        let suffix = r"\end{array} \right.";
        if let Some(rest) = source
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
        {
            if let Some((cols, inner)) = rest.split_once('}') {
                if !cols.is_empty() && cols.chars().all(|ch| ch == 'l') {
                    return Some(format!(
                        r"\left{open} \begin{{aligned}}{inner}\end{{aligned}}\right."
                    ));
                }
            }
        }
    }
    None
}

fn replace_insertion_slots(node: &mut MathNode) {
    if node.tag == "mtext" && node.text == "EQNTIDEINSERTIONSLOT" {
        *node = MathNode::new("mrow");
    }
    for child in &mut node.children {
        replace_insertion_slots(child);
    }
}

fn fill_preview_placeholders(node: &mut MathNode) {
    if node.children.is_empty()
        && node.text.is_empty()
        && matches!(node.tag.as_str(), "math" | "mrow" | "mtd")
    {
        node.children.push(MathNode::leaf("mi", "□"));
    } else {
        for child in &mut node.children {
            fill_preview_placeholders(child);
        }
    }
}
