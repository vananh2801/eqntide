//! Fences MTEF template family.

use super::*;

/// Decode one template in this structure family.
pub(super) fn convert(
    selector: &str,
    variations: &[&str],
    slots: &[ParsedSlot],
) -> Option<MathNode> {
    let has_var = |name: &str| variations.contains(&name);
    match selector {
        "tmPAREN" | "tmBRACK" | "tmBRACE" | "tmANGLE" | "tmBAR" | "tmDBAR" | "tmFLOOR"
        | "tmCEILING" | "tmOBRACK" => {
            let (open_ch, close_ch) = match selector {
                "tmPAREN" => ("(", ")"),
                "tmBRACK" => ("[", "]"),
                "tmBRACE" => ("{", "}"),
                "tmANGLE" => ("\u{2329}", "\u{232A}"),
                "tmBAR" => ("|", "|"),
                "tmDBAR" => ("\u{2016}", "\u{2016}"),
                "tmFLOOR" => ("\u{230A}", "\u{230B}"),
                "tmCEILING" => ("\u{2308}", "\u{2309}"),
                "tmOBRACK" => ("\u{27E6}", "\u{27E7}"),
                _ => ("(", ")"),
            };
            let has_left = has_var("tvFENCE_L");
            let has_right = has_var("tvFENCE_R");
            let left_only = has_left && !has_right;
            let right_only = has_right && !has_left;

            let open_node = if right_only {
                stretchy_fence_mo("", Some("prefix"))
            } else {
                stretchy_fence_mo(open_ch, Some("prefix"))
            };
            let close_node = if left_only {
                stretchy_fence_mo("", Some("postfix"))
            } else {
                stretchy_fence_mo(close_ch, Some("postfix"))
            };
            Some(MathNode::with_children(
                "mrow",
                vec![open_node, slot_to_node(slots.first()), close_node],
            ))
        }

        "tmINTERVAL" => {
            let left_from_var = if has_var("tvINTV_LEFT_LP") {
                Some("(")
            } else if has_var("tvINTV_LEFT_RP") {
                Some(")")
            } else if has_var("tvINTV_LEFT_LB") {
                Some("[")
            } else if has_var("tvINTV_LEFT_RB") {
                Some("]")
            } else {
                None
            };
            let right_from_var = if has_var("tvINTV_RIGHT_LP") {
                Some("(")
            } else if has_var("tvINTV_RIGHT_RP") {
                Some(")")
            } else if has_var("tvINTV_RIGHT_LB") {
                Some("[")
            } else if has_var("tvINTV_RIGHT_RB") {
                Some("]")
            } else {
                None
            };
            let (mut open_node, mut close_node) =
                if let (Some(left), Some(right)) = (left_from_var, right_from_var) {
                    (MathNode::leaf("mo", left), MathNode::leaf("mo", right))
                } else {
                    let mut delim_nodes = Vec::new();
                    if let Some(delim_slot) = slots.get(1) {
                        delim_nodes.extend(convert_objs(&delim_slot.objects));
                    }
                    let left = delim_nodes
                        .first()
                        .cloned()
                        .unwrap_or_else(|| MathNode::leaf("mo", "("));
                    let right = delim_nodes
                        .get(1)
                        .cloned()
                        .unwrap_or_else(|| MathNode::leaf("mo", ")"));
                    (left, right)
                };
            open_node.set_attr("stretchy", "true");
            open_node.set_attr("form", "prefix");
            close_node.set_attr("stretchy", "true");
            close_node.set_attr("form", "postfix");
            let body = slot_to_node(slots.first());
            Some(MathNode::with_children(
                "mrow",
                vec![open_node, body, close_node],
            ))
        }

        "tmDIRAC" => {
            let has_left = has_var("tvDI_LEFT");
            let has_right = has_var("tvDI_RIGHT");
            if has_left && !has_right {
                Some(MathNode::with_children(
                    "mrow",
                    vec![
                        stretchy_fence_mo("\u{2329}", Some("prefix")),
                        slot_to_node(slots.first()),
                        stretchy_fence_mo("|", Some("postfix")),
                    ],
                ))
            } else if has_right && !has_left {
                let ket = if slots.len() >= 2 {
                    slot_to_node(slots.get(1))
                } else {
                    slot_to_node(slots.first())
                };
                Some(MathNode::with_children(
                    "mrow",
                    vec![
                        stretchy_fence_mo("|", Some("prefix")),
                        ket,
                        stretchy_fence_mo("\u{232A}", Some("postfix")),
                    ],
                ))
            } else {
                Some(MathNode::with_children(
                    "mrow",
                    vec![
                        stretchy_fence_mo("\u{2329}", Some("prefix")),
                        slot_to_node(slots.first()),
                        stretchy_fence_mo("|", None),
                        slot_to_node(slots.get(1)),
                        stretchy_fence_mo("\u{232A}", Some("postfix")),
                    ],
                ))
            }
        }

        _ => None,
    }
}
