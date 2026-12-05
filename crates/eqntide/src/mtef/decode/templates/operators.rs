//! Operators MTEF template family.

use super::*;

/// Decode one template in this structure family.
pub(super) fn convert(
    selector: &str,
    variations: &[&str],
    slots: &[ParsedSlot],
) -> Option<MathNode> {
    let has_var = |name: &str| variations.contains(&name);
    match selector {
        "tmLIM" => {
            let mut base = unwrap_single_mrow_node(slot_to_node(slots.first()));
            if has_var("tvSUBAR") {
                base = munder_stretchy_accent(base, "\u{00AF}");
            } else if has_var("tvDUBAR") {
                base = munder_stretchy_accent(munder_stretchy_accent(base, "\u{00AF}"), "\u{00AF}");
            }
            let lower = has_var("tvBO_LOWER");
            let upper = has_var("tvBO_UPPER");
            if lower && upper {
                let sub = unwrap_single_mrow_node(slot_to_node(slots.get(1)));
                let sup = unwrap_single_mrow_node(slot_to_node(slots.get(2)));
                Some(MathNode::with_children("munderover", vec![base, sub, sup]))
            } else if upper {
                let sup =
                    unwrap_single_mrow_node(slot_to_node(slots.get(2).or_else(|| slots.get(1))));
                let mut mover = MathNode::with_children("mover", vec![base, sup]);
                if mover.children[1].tag == "mo"
                    && mover.children[1]
                        .text
                        .chars()
                        .next()
                        .is_some_and(crate::symbols::is_accent)
                {
                    mover.set_attr("accent", "true");
                }
                Some(mover)
            } else {
                let sub = unwrap_single_mrow_node(slot_to_node(slots.get(1)));
                let mut munder = MathNode::with_children("munder", vec![base, sub]);
                if munder.children[1].tag == "mo"
                    && munder.children[1]
                        .text
                        .chars()
                        .next()
                        .is_some_and(crate::symbols::is_accent)
                {
                    munder.set_attr("accentunder", "true");
                }
                Some(munder)
            }
        }

        "tmSUM" | "tmPROD" | "tmCOPROD" | "tmUNION" | "tmINTER" => {
            let op_ch = match selector {
                "tmSUM" => "\u{2211}",
                "tmPROD" => "\u{220F}",
                "tmCOPROD" => "\u{2210}",
                "tmUNION" => "\u{22C3}",
                "tmINTER" => "\u{22C2}",
                _ => "\u{2211}",
            };
            let op = MathNode::leaf("mo", op_ch);
            let body = slot_to_node(slots.first());
            let lower = has_var("tvBO_LOWER");
            let upper = has_var("tvBO_UPPER");
            let is_sum_style = has_var("tvBO_SUM");

            let op_node = if !lower && !upper {
                op
            } else if lower && !upper {
                let sub = slot_to_node(slots.get(1));
                let tag = if is_sum_style { "munder" } else { "msub" };
                MathNode::with_children(tag, vec![op, sub])
            } else if !lower && upper {
                let sup = slot_to_node(slots.get(2).or_else(|| slots.get(1)));
                let tag = if is_sum_style { "mover" } else { "msup" };
                MathNode::with_children(tag, vec![op, sup])
            } else {
                let sub = slot_to_node(slots.get(1));
                let sup = slot_to_node(slots.get(2));
                let tag = if is_sum_style {
                    "munderover"
                } else {
                    "msubsup"
                };
                MathNode::with_children(tag, vec![op, sub, sup])
            };

            let mut mstyle = MathNode::with_children("mstyle", vec![op_node, body]);
            mstyle.set_attr("displaystyle", "true");
            Some(mstyle)
        }

        "tmSUMOP" | "tmINTOP" => {
            let is_sumop = selector == "tmSUMOP";
            let lower = has_var("tvBO_LOWER");
            let upper = has_var("tvBO_UPPER");
            let op_slot = slot_to_node(slots.get(3).or_else(|| slots.last()));
            let mut op_style = MathNode::with_children("mstyle", vec![op_slot]);
            op_style.set_attr("mathsize", "140%");
            op_style.set_attr("displaystyle", "true");

            let op_wrapped = if lower && !upper {
                let sub = slot_to_node(slots.get(1));
                let tag = if is_sumop { "munder" } else { "msub" };
                MathNode::with_children(tag, vec![op_style, sub])
            } else if upper && !lower {
                let sup = slot_to_node(slots.get(2).or_else(|| slots.get(1)));
                let tag = if is_sumop { "mover" } else { "msup" };
                MathNode::with_children(tag, vec![op_style, sup])
            } else if lower && upper {
                let sub = slot_to_node(slots.get(1));
                let sup = slot_to_node(slots.get(2));
                let tag = if is_sumop { "munderover" } else { "msubsup" };
                MathNode::with_children(tag, vec![op_style, sub, sup])
            } else {
                op_style
            };

            if let Some(first_slot) = slots.first() {
                if !first_slot.is_empty_option && !first_slot.objects.is_empty() {
                    let body = slot_to_node(Some(first_slot));
                    return Some(MathNode::with_children("mrow", vec![op_wrapped, body]));
                }
            }
            Some(op_wrapped)
        }

        "tmINTEG" => {
            let is_double = has_var("tvINT_2");
            let is_triple = has_var("tvINT_3");
            let is_loop = has_var("tvINT_LOOP");
            let is_cw = has_var("tvINT_CW_LOOP");
            let is_ccw = has_var("tvINT_CCW_LOOP");

            let int_ch = if is_ccw {
                "\u{2233}"
            } else if is_cw {
                "\u{2232}"
            } else if is_loop && is_triple {
                "\u{2230}"
            } else if is_loop && is_double {
                "\u{222F}"
            } else if is_loop {
                "\u{222E}"
            } else if is_triple {
                "\u{222D}"
            } else if is_double {
                "\u{222C}"
            } else {
                "\u{222B}"
            };

            let mut op = MathNode::leaf("mo", int_ch);
            if has_var("tvINT_EXPAND") {
                op.set_attr("stretchy", "true");
            }
            let body = slot_to_node(slots.first());
            let lower = has_var("tvBO_LOWER");
            let upper = has_var("tvBO_UPPER");
            let is_sum_style = has_var("tvBO_SUM");

            let op_node = if !lower && !upper {
                op
            } else if lower && !upper {
                let sub = slot_to_node(slots.get(1));
                let tag = if is_sum_style { "munder" } else { "msub" };
                MathNode::with_children(tag, vec![op, sub])
            } else if !lower && upper {
                let sup = slot_to_node(slots.get(2).or_else(|| slots.get(1)));
                let tag = if is_sum_style { "mover" } else { "msup" };
                MathNode::with_children(tag, vec![op, sup])
            } else {
                let sub = slot_to_node(slots.get(1));
                let sup = slot_to_node(slots.get(2));
                let tag = if is_sum_style {
                    "munderover"
                } else {
                    "msubsup"
                };
                MathNode::with_children(tag, vec![op, sub, sup])
            };

            let mrow = MathNode::with_children("mrow", vec![op_node, body]);
            let mut mstyle = MathNode::with_children("mstyle", vec![mrow]);
            mstyle.set_attr("displaystyle", "true");
            Some(mstyle)
        }

        _ => None,
    }
}
