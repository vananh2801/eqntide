//! OMML (Office Open XML Math) → MathML converter.
//!
//! Handles the common OMML elements from ECMA-376 Part 1 §22.1. Returns a
//! [`MathNode`] tree rooted at `<math>`. Unknown elements are dropped, exactly
//! like the Python original.

mod accents;
mod runs;
mod structures;
mod tables;

use crate::error::{Error, Result};
use crate::mathml::MathNode;
use crate::xml::Element;

pub use runs::{is_number, is_operator, text_node};

/// OMML namespace.
pub const NS_M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// Safety net against pathological nesting (the XML parser already caps depth
/// at 256, so this only matters for hand-built trees).
const MAX_DEPTH: usize = 256;

/// Convert an `m:oMath` element to a MathML `<math>` tree.
pub fn omml_to_mathml(omml_element: &Element) -> Result<MathNode> {
    OmmlConverter { depth: 0 }.convert(omml_element)
}

// ── Converter ─────────────────────────────────────────────────────────────────

struct OmmlConverter {
    depth: usize,
}

impl OmmlConverter {
    fn convert(&mut self, omml_root: &Element) -> Result<MathNode> {
        let mut row = mrow();
        for child in omml_root.elements() {
            self.dispatch_into(child, &mut row.children)?;
        }
        Ok(mel("math", vec![row]))
    }

    fn dispatch_into(&mut self, node: &Element, out: &mut Vec<MathNode>) -> Result<()> {
        if self.depth >= MAX_DEPTH {
            return Err(Error::TooDeep);
        }
        self.depth += 1;
        let result = if node.local == "r" {
            let tokens = runs::decode_run(node);
            // Word stores angular minutes and seconds as a separate prime run.
            let order = out
                .last()
                .filter(|base| base.tag == "mn")
                .filter(|_| tokens.iter().all(|part| part.tag != "mtext"))
                .and_then(|_| crate::symbols::prime_order(&get_text(node)));
            if let Some(order @ 1..=3) = order {
                let mark = ["′", "″", "‴"][usize::from(order) - 1];
                let base = out.pop().expect("numeric base checked above");
                out.push(mel("msup", vec![base, MathNode::leaf("mo", mark)]));
            } else {
                out.extend(tokens);
            }
            Ok(())
        } else {
            self.dispatch_inner(node).map(|maybe_node| {
                if let Some(child_node) = maybe_node {
                    out.push(child_node);
                }
            })
        };
        self.depth -= 1;
        result
    }

    fn dispatch_inner(&mut self, node: &Element) -> Result<Option<MathNode>> {
        // Like the Python original, dispatch on the local name only.
        match node.local.as_str() {
            "oMath" | "oMathPara" => Ok(Some(self.children_to_mrow(node)?)),
            "t" => Ok(text_node(&node.text())),
            "f" => self.handle_f(node).map(Some),
            "rad" => self.handle_rad(node).map(Some),
            "sSub" | "sSup" | "sSubSup" => self.handle_scripts(node).map(Some),
            "sPre" => self.handle_s_pre(node).map(Some),
            "limLow" => self.handle_lim(node, "munder").map(Some),
            "limUpp" => self.handle_lim(node, "mover").map(Some),
            "d" => self.handle_d(node).map(Some),
            "func" => self.handle_func(node).map(Some),
            "nary" => self.handle_nary(node).map(Some),
            "acc" => self.handle_acc(node).map(Some),
            "bar" => self.handle_bar(node).map(Some),
            "groupChr" => self.handle_group_chr(node).map(Some),
            "m" => self.handle_matrix(node).map(Some),
            "eqArr" => self.handle_eq_arr(node).map(Some),
            "phant" => self.handle_phant(node),
            "borderBox" => self.handle_border_box(node),
            "box" => self.handle_box(node),
            _ => Ok(None),
        }
    }

    /// Convert every child of `node` and wrap the results in an `<mrow>`.
    fn children_to_mrow(&mut self, node: &Element) -> Result<MathNode> {
        let mut row = mrow();
        for child in node.elements() {
            self.dispatch_into(child, &mut row.children)?;
        }
        Ok(row)
    }

    /// `children_to_mrow` of the optional child `m:<tag>`, or an empty `<mrow>`.
    fn child_mrow(&mut self, node: &Element, tag: &str) -> Result<MathNode> {
        match node.find(NS_M, tag) {
            Some(child) => self.children_to_mrow(child),
            None => Ok(mrow()),
        }
    }

    fn get_e(&mut self, node: &Element) -> Result<MathNode> {
        self.get_child(node, "e")
    }

    /// `_get_e` / `_get_sub` / `_get_sup`: converted child, unwrapped.
    fn get_child(&mut self, node: &Element, tag: &str) -> Result<MathNode> {
        match node.find(NS_M, tag) {
            None => Ok(mrow()),
            Some(child) => Ok(unwrap_mrow(self.children_to_mrow(child)?)),
        }
    }
}

/// Read `m:val` of the child `m:<child_tag>` of `node`.
///
/// Mirrors the Python `_m_val`: a missing node or child yields `default`; a
/// child without `m:val` also yields `default`.
fn m_val(node: Option<&Element>, child_tag: &str, default: Option<&str>) -> Option<String> {
    let child = node.and_then(|element| element.find(NS_M, child_tag));
    match child {
        None => default.map(str::to_owned),
        Some(property) => property
            .attr(Some(NS_M), "val")
            .or(default)
            .map(str::to_owned),
    }
}

/// Read an OOXML boolean (`CT_OnOff`) child `m:<child_tag>` of `node`.
///
/// Per ECMA-376, a missing element is `false`, an empty element `<m:tag/>`
/// without `m:val` is `true`, and `m:val="1" | "on" | "true"` is `true`.
fn m_bool(node: Option<&Element>, child_tag: &str) -> bool {
    let Some(property) = node.and_then(|element| element.find(NS_M, child_tag)) else {
        return false;
    };
    match property.attr(Some(NS_M), "val") {
        None => true,
        Some(value) => matches!(value, "1" | "on" | "true"),
    }
}

/// All `m:t` text below `node`, concatenated (`node.iter(m:t)`).
fn get_text(node: &Element) -> String {
    let mut out = String::new();
    for element in node.iter() {
        if element.is(NS_M, "t") {
            out.push_str(&element.text());
        }
    }
    out
}

/// If `el` has exactly one child return that child, else return `el`.
fn unwrap_mrow(mut el: MathNode) -> MathNode {
    if el.children.len() == 1 {
        el.children.remove(0)
    } else {
        el
    }
}

fn mrow() -> MathNode {
    MathNode::new("mrow")
}

fn mel(tag: &str, children: Vec<MathNode>) -> MathNode {
    MathNode::with_children(tag, children)
}

#[cfg(test)]
mod tests;
