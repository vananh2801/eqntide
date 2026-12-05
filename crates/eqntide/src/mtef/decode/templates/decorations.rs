//! Decorations MTEF template family.

use super::*;

/// Decode one template in this structure family.
pub(super) fn convert(
    selector: &str,
    variations: &[&str],
    slots: &[ParsedSlot],
) -> Option<MathNode> {
    let has_var = |name: &str| variations.contains(&name);
    match selector {
        "tmHBRACE" | "tmHBRACK" => {
            let is_top = has_var("tvHB_TOP");
            let base = slot_to_node(slots.first());
            let glyph = match (selector, is_top) {
                ("tmHBRACE", true) => "\u{23DE}",
                ("tmHBRACE", false) => "\u{23DF}",
                (_, true) => "\u{23B4}",
                (_, false) => "\u{23B5}",
            };
            let mut brace_op = MathNode::leaf("mo", glyph);
            brace_op.set_attr("stretchy", "true");
            let tag = if is_top { "mover" } else { "munder" };
            let inner = MathNode::with_children(tag, vec![base, brace_op]);
            if let Some(label_slot) = slots.get(1) {
                if !label_slot.is_empty_option
                    && (!label_slot.objects.is_empty() || label_slot.is_pile)
                {
                    let label = slot_to_node(Some(label_slot));
                    return Some(MathNode::with_children(tag, vec![inner, label]));
                }
            }
            Some(inner)
        }

        "tmTILDE" => Some(mover_stretchy_accent(
            slot_to_node(slots.first()),
            "\u{02DC}",
        )),
        "tmARC" => Some(mover_stretchy_accent(
            slot_to_node(slots.first()),
            "\u{2322}",
        )),
        "tmHAT" => Some(mover_stretchy_accent(slot_to_node(slots.first()), "^")),
        "tmJSTATUS" => Some(mover_stretchy_accent(
            slot_to_node(slots.first()),
            "\u{FE39}",
        )),
        "tmOBAR" => {
            let base = slot_to_node(slots.first());
            let first = mover_stretchy_accent(base, "\u{00AF}");
            if has_var("tvBAR_DOUBLE") {
                Some(mover_stretchy_accent(first, "\u{00AF}"))
            } else {
                Some(first)
            }
        }
        "tmUBAR" => {
            let base = slot_to_node(slots.first());
            let first = munder_stretchy_accent(base, "_");
            if has_var("tvBAR_DOUBLE") {
                Some(munder_stretchy_accent(first, "_"))
            } else {
                Some(first)
            }
        }
        "tmVEC" => {
            let base = slot_to_node(slots.first());
            let is_under = has_var("tvVE_UNDER");
            let is_left = has_var("tvVE_LEFT");
            let is_right = has_var("tvVE_RIGHT");
            let is_harpoon = has_var("tvVE_HARPOON");
            let arrow = if is_harpoon {
                if is_left {
                    "\u{21BC}"
                } else {
                    "\u{21C0}"
                }
            } else if is_left && is_right {
                "\u{2194}"
            } else if is_left {
                "\u{2190}"
            } else {
                "\u{2192}"
            };
            if is_under {
                Some(munder_stretchy_accent(base, arrow))
            } else {
                Some(mover_stretchy_accent(base, arrow))
            }
        }
        "tmSTRIKE" => {
            let base = slot_to_node(slots.first());
            let horiz = has_var("tvST_HORIZ");
            let up = has_var("tvST_UP");
            let down = has_var("tvST_DOWN");
            let notation = if horiz && !up && !down {
                "horizontalstrike"
            } else if up && !horiz && !down {
                "updiagonalstrike"
            } else if down && !up && !horiz {
                "downdiagonalstrike"
            } else {
                "updiagonalstrike downdiagonalstrike"
            };
            Some(menclose(base, notation))
        }
        "tmBOX" => {
            let base = slot_to_node(slots.first());
            let round = has_var("tvBX_ROUND");
            let top = has_var("tvBX_TOP");
            let bot = has_var("tvBX_BOTTOM");
            let left = has_var("tvBX_LEFT");
            let right = has_var("tvBX_RIGHT");
            let notation = if round {
                "roundedbox".to_owned()
            } else if (top && bot && left && right) || (!top && !bot && !left && !right) {
                "box".to_owned()
            } else if top && right && !bot && !left {
                "actuarial".to_owned()
            } else {
                let mut sides = Vec::new();
                if top {
                    sides.push("top");
                }
                if bot {
                    sides.push("bottom");
                }
                if left {
                    sides.push("left");
                }
                if right {
                    sides.push("right");
                }
                sides.join(" ")
            };
            Some(menclose(base, &notation))
        }
        "tmLDIV" => {
            let divisor = slot_to_node(slots.first());
            let enclosed = menclose(divisor, "longdiv");
            if has_var("tvLD_UPPER") && slots.len() >= 2 {
                let quotient = slot_to_node(slots.get(1));
                let mut mtd_quotient = MathNode::with_children("mtd", vec![quotient]);
                mtd_quotient.set_attr("columnalign", "right");
                let mut mtd_divisor = MathNode::with_children("mtd", vec![enclosed]);
                mtd_divisor.set_attr("columnalign", "right");
                Some(MathNode::with_children(
                    "mtable",
                    vec![
                        MathNode::with_children("mtr", vec![mtd_quotient]),
                        MathNode::with_children("mtr", vec![mtd_divisor]),
                    ],
                ))
            } else {
                Some(enclosed)
            }
        }

        _ => None,
    }
}
