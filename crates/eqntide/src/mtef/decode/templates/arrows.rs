//! Arrows MTEF template family.

use super::*;
use crate::symbols::arrows::extensible_arrow_kind;

/// Decode one template in this structure family.
pub(super) fn convert(
    selector: &str,
    variations: &[&str],
    slots: &[ParsedSlot],
) -> Option<MathNode> {
    let has_var = |name: &str| variations.contains(&name);
    match selector {
        "tmARROW" => {
            let is_left = has_var("tvAR_LEFT");
            let is_right = has_var("tvAR_RIGHT");
            let is_double = has_var("tvAR_DOUBLE");
            let is_harpoon = has_var("tvAR_HARPOON");
            let is_topbottom = has_var("tvAR_TOPBOTTOM");
            let is_bottom = has_var("tvAR_BOTTOM");

            let arrow_ch = if is_harpoon {
                if is_double && is_left && !is_right {
                    "\u{21CB}"
                } else if is_left && !is_right {
                    if is_bottom && !is_topbottom {
                        "\u{21BD}"
                    } else {
                        "\u{21BC}"
                    }
                } else if is_right && !is_left {
                    if is_bottom && !is_topbottom {
                        "\u{21C1}"
                    } else {
                        "\u{21C0}"
                    }
                } else {
                    "\u{21CC}"
                }
            } else if is_double {
                if is_left && !is_right {
                    "\u{21C6}"
                } else {
                    "\u{21C4}"
                }
            } else if is_left && is_right {
                "\u{2194}"
            } else if is_left {
                "\u{2190}"
            } else {
                "\u{2192}"
            };
            let explicit = slots
                .last()
                .filter(|_| slots.len() >= if is_topbottom { 3 } else { 2 })
                .and_then(|slot| explicit_arrow(slot, is_harpoon));
            let op = MathNode::leaf("mo", explicit.as_deref().unwrap_or(arrow_ch));
            let slots = if explicit.is_some() {
                &slots[..slots.len() - 1]
            } else {
                slots
            };
            if is_topbottom {
                let top_slot = slot_to_node(slots.first());
                let bottom_slot = slot_to_node(slots.get(1));
                Some(MathNode::with_children(
                    "munderover",
                    vec![op, bottom_slot, top_slot],
                ))
            } else if is_bottom {
                let bottom_slot = slot_to_node(slots.get(1).or_else(|| slots.first()));
                Some(MathNode::with_children("munder", vec![op, bottom_slot]))
            } else {
                let top_slot = slot_to_node(slots.first());
                Some(MathNode::with_children("mover", vec![op, top_slot]))
            }
        }

        _ => None,
    }
}

fn explicit_arrow(slot: &ParsedSlot, is_harpoon: bool) -> Option<String> {
    let glyph = |record: &MtefObj| match record {
        MtefObj::Char {
            mt_code,
            typeface: crate::mtef::typeface::TF_EXPAND,
            ..
        } => char::from_u32((*mt_code).into()),
        _ => None,
    };
    let ch = match slot.objects.as_slice() {
        [record] => glyph(record).filter(|&ch| extensible_arrow_kind(ch).is_some())?,
        [upper, lower] if is_harpoon && (glyph(upper), glyph(lower)) == (Some('↼'), Some('⇁')) => {
            '⇋'
        }
        _ => return None,
    };
    Some(ch.to_string())
}
