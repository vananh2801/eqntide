//! WordprocessingML font and size properties across OMML runs and controls.

use crate::omml::decode::NS_M;
use crate::xml::{Element, Node};

use super::m_el;

pub(super) const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

const CTRL_PR_PARENTS: &[&str] = &[
    "fPr",
    "dPr",
    "sSupPr",
    "sSubPr",
    "sSubSupPr",
    "sPrePr",
    "radPr",
    "accPr",
    "barPr",
    "naryPr",
    "funcPr",
    "limLowPr",
    "limUppPr",
    "mPr",
    "eqArrPr",
    "borderBoxPr",
    "boxPr",
    "groupChrPr",
    "phantPr",
];

const FONT_SIZE_PRECEDING_PROPERTIES: &[&str] = &[
    "rStyle",
    "rFonts",
    "b",
    "bCs",
    "i",
    "iCs",
    "caps",
    "smallCaps",
    "strike",
    "dstrike",
    "outline",
    "shadow",
    "emboss",
    "imprint",
    "noProof",
    "snapToGrid",
    "vanish",
    "webHidden",
    "color",
    "spacing",
    "w",
    "kern",
    "position",
];

/// Inject `<w:rPr><w:rFonts w:ascii="font" w:hAnsi="font" w:cs="font"/></w:rPr>`
/// into every `<m:r>` element and `<m:ctrlPr><w:rPr><w:rFonts .../></w:rPr></m:ctrlPr>`
/// into every structural `*Pr` element inside `omml`.
pub fn apply_math_font(omml: &mut Element, font: &str) {
    fn walk(element: &mut Element, font: &str) {
        if element.is(NS_M, "r") {
            if let Some(w_rpr) = element
                .children
                .iter_mut()
                .filter_map(|node| match node {
                    Node::Element(child) if child.is(NS_W, "rPr") => Some(child),
                    _ => None,
                })
                .next()
            {
                if !w_rpr.elements().any(|child| child.is(NS_W, "rFonts")) {
                    let index = property_insert_index(w_rpr, &["rStyle"]);
                    w_rpr
                        .children
                        .insert(index, Node::Element(make_w_rfonts(font)));
                }
            } else {
                let insert_pos = element
                    .children
                    .iter()
                    .position(|node| matches!(node, Node::Element(child) if child.is(NS_M, "t")))
                    .unwrap_or(element.children.len());
                element
                    .children
                    .insert(insert_pos, Node::Element(make_w_rpr(font)));
            }
        } else if element.ns.as_deref() == Some(NS_M)
            && CTRL_PR_PARENTS.contains(&element.local.as_str())
        {
            if let Some(ctrl_pr) = element
                .children
                .iter_mut()
                .filter_map(|node| match node {
                    Node::Element(child) if child.is(NS_M, "ctrlPr") => Some(child),
                    _ => None,
                })
                .next()
            {
                if !ctrl_pr.elements().any(|child| child.is(NS_W, "rPr")) {
                    ctrl_pr.push(make_w_rpr(font));
                }
            } else {
                let mut ctrl_pr = m_el("ctrlPr");
                ctrl_pr.push(make_w_rpr(font));
                element.push(ctrl_pr);
            }
        }
        for child in &mut element.children {
            if let Node::Element(child_el) = child {
                walk(child_el, font);
            }
        }
    }
    walk(omml, font);
}

/// Apply a finite point size to all math runs and structural control properties.
pub fn apply_math_font_size(omml: &mut Element, font_pt: f32) {
    if !font_pt.is_finite() {
        return;
    }
    let half_pt = (font_pt.clamp(4.0, 72.0) * 2.0).round() as u32;
    walk_font_size(omml, &half_pt.to_string());
}

fn walk_font_size(element: &mut Element, half_pt: &str) {
    if element.ns.as_deref() == Some(NS_M)
        && CTRL_PR_PARENTS.contains(&element.local.as_str())
        && !element.elements().any(|child| child.is(NS_M, "ctrlPr"))
    {
        element.push(m_el("ctrlPr"));
    }
    if element.is(NS_M, "r") || element.is(NS_M, "ctrlPr") {
        let properties_index = element
            .children
            .iter()
            .position(|node| matches!(node, Node::Element(child) if child.is(NS_W, "rPr")))
            .unwrap_or_else(|| {
                let index = element
                    .children
                    .iter()
                    .position(|node| matches!(node, Node::Element(child) if child.is(NS_M, "t")))
                    .unwrap_or(element.children.len());
                element.children.insert(
                    index,
                    Node::Element(Element::new(Some(NS_W), Some("w"), "rPr")),
                );
                index
            });
        if let Node::Element(properties) = &mut element.children[properties_index] {
            properties.children.retain(|node| {
                !matches!(node,
                Node::Element(child) if child.is(NS_W, "sz") || child.is(NS_W, "szCs"))
            });
            let index = property_insert_index(properties, FONT_SIZE_PRECEDING_PROPERTIES);
            for (offset, local) in ["sz", "szCs"].into_iter().enumerate() {
                let mut size = Element::new(Some(NS_W), Some("w"), local);
                size.set_attr(Some(NS_W), Some("w"), "val", half_pt);
                properties
                    .children
                    .insert(index + offset, Node::Element(size));
            }
        }
    }
    for child in &mut element.children {
        if let Node::Element(child) = child {
            walk_font_size(child, half_pt);
        }
    }
}

fn property_insert_index(properties: &Element, preceding: &[&str]) -> usize {
    properties
        .children
        .iter()
        .rposition(|node| {
            matches!(node, Node::Element(child) if child.ns.as_deref() == Some(NS_W)
            && preceding.contains(&child.local.as_str()))
        })
        .map_or(0, |index| index + 1)
}

fn make_w_rfonts(font: &str) -> Element {
    let mut r_fonts = Element::new(Some(NS_W), Some("w"), "rFonts");
    r_fonts.set_attr(Some(NS_W), Some("w"), "ascii", font);
    r_fonts.set_attr(Some(NS_W), Some("w"), "hAnsi", font);
    r_fonts.set_attr(Some(NS_W), Some("w"), "cs", font);
    r_fonts
}

fn make_w_rpr(font: &str) -> Element {
    let mut w_rpr = Element::new(Some(NS_W), Some("w"), "rPr");
    w_rpr.push(make_w_rfonts(font));
    w_rpr
}
