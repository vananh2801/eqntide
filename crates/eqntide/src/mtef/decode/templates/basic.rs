//! Basic MTEF template family.

use super::*;

/// Decode one template in this structure family.
pub(super) fn convert(
    selector: &str,
    variations: &[&str],
    slots: &[ParsedSlot],
) -> Option<MathNode> {
    let has_var = |name: &str| variations.contains(&name);
    match selector {
        "tmFRACT" => {
            let num = slot_to_node(slots.first());
            let den = slot_to_node(slots.get(1));
            if has_var("tvFR_SLASH") && has_var("tvFR_BASE") {
                return Some(MathNode::with_children(
                    "mrow",
                    vec![num, MathNode::leaf("mo", "/"), den],
                ));
            }
            let mut mfrac = MathNode::with_children("mfrac", vec![num, den]);
            if has_var("tvFR_SLASH") {
                mfrac.set_attr("bevelled", "true");
            }
            if has_var("tvFR_SMALL") {
                mfrac.set_attr("displaystyle", "false");
            }
            Some(mfrac)
        }

        "tmROOT" => {
            let radicand = slot_to_node(slots.first());
            if has_var("tvROOT_NTH") {
                let degree = slot_to_node(slots.get(1));
                Some(MathNode::with_children("mroot", vec![radicand, degree]))
            } else {
                Some(MathNode::with_children("msqrt", vec![radicand]))
            }
        }

        "tmSUP" => {
            let base = slot_to_node(slots.first());
            let sup_idx = if slots.len() >= 3 { 2 } else { 1 };
            let sup = slot_to_node(slots.get(sup_idx));
            if has_var("tvSU_PRECEDES") {
                Some(wrap_prescript_node(base, MathNode::new("none"), sup))
            } else {
                Some(MathNode::with_children("msup", vec![base, sup]))
            }
        }
        "tmSUB" => {
            let base = slot_to_node(slots.first());
            let sub = slot_to_node(slots.get(1));
            if has_var("tvSU_PRECEDES") {
                Some(wrap_prescript_node(base, sub, MathNode::new("none")))
            } else {
                Some(MathNode::with_children("msub", vec![base, sub]))
            }
        }
        "tmSUBSUP" => {
            let base = slot_to_node(slots.first());
            let sub = slot_to_node(slots.get(1));
            let sup = slot_to_node(slots.get(2));
            if has_var("tvSU_PRECEDES") {
                Some(wrap_prescript_node(base, sub, sup))
            } else {
                Some(MathNode::with_children("msubsup", vec![base, sub, sup]))
            }
        }

        _ => None,
    }
}
