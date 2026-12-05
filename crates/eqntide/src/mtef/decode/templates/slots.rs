//! Slots conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn slot_to_node(slot: Option<&ParsedSlot>) -> MathNode {
    let Some(slot) = slot else {
        return MathNode::new("mrow");
    };
    if slot.is_pile {
        return build_pile_node(slot.pile_halign, &slot.pile_lines);
    }
    MathNode::with_children("mrow", convert_objs(&slot.objects))
}

/// Internal conversion stage helper.
pub(super) fn build_pile_node(halign: &str, lines: &[Vec<MtefObj>]) -> MathNode {
    let mut mtable = MathNode::new("mtable");
    match halign {
        "left" => mtable.set_attr("columnalign", "left"),
        "right" => mtable.set_attr("columnalign", "right"),
        "dec" => mtable.set_attr("groupalign", "decimalpoint"),
        _ => {}
    }
    for line_objs in lines {
        let mrow = MathNode::with_children("mrow", convert_objs(line_objs));
        let mtd = MathNode::with_children("mtd", vec![mrow]);
        let mtr = MathNode::with_children("mtr", vec![mtd]);
        mtable.children.push(mtr);
    }
    mtable
}

/// Internal conversion stage helper.
pub(super) fn extract_template_slots(
    selector: &str,
    variations: &[&str],
    subobjects: &[MtefObj],
) -> Vec<ParsedSlot> {
    let mut slots = Vec::new();
    let mut current_slot: Vec<MtefObj> = Vec::new();
    let mut direct_pile_seen = false;

    let flush_slot = |slots: &mut Vec<ParsedSlot>, items: Vec<MtefObj>| {
        if items.is_empty() {
            slots.push(ParsedSlot {
                is_empty_option: true,
                is_pile: false,
                pile_halign: "center",
                pile_lines: Vec::new(),
                objects: Vec::new(),
            });
            return;
        }
        if items.len() == 1 {
            if let MtefObj::Line { is_null, objects } = &items[0] {
                slots.push(ParsedSlot {
                    is_empty_option: *is_null && objects.is_empty(),
                    is_pile: false,
                    pile_halign: "center",
                    pile_lines: Vec::new(),
                    objects: objects.clone(),
                });
                return;
            }
        }
        slots.push(ParsedSlot {
            is_empty_option: false,
            is_pile: false,
            pile_halign: "center",
            pile_lines: Vec::new(),
            objects: items,
        });
    };

    for obj in subobjects {
        match obj {
            MtefObj::SizeMarker => {
                if !current_slot.is_empty() {
                    flush_slot(&mut slots, std::mem::take(&mut current_slot));
                }
            }
            MtefObj::Meta => {}
            MtefObj::Pile { halign, lines } => {
                if !current_slot.is_empty() {
                    flush_slot(&mut slots, std::mem::take(&mut current_slot));
                }
                let mut pile_lines = Vec::new();
                for line in lines {
                    if let MtefObj::Line { objects, .. } = line {
                        pile_lines.push(objects.clone());
                    } else if is_math_obj(line) {
                        pile_lines.push(vec![line.clone()]);
                    }
                }
                slots.push(ParsedSlot {
                    is_empty_option: false,
                    is_pile: true,
                    pile_halign: halign,
                    pile_lines,
                    objects: Vec::new(),
                });
                direct_pile_seen = true;
            }
            MtefObj::Line { .. } => {
                if !current_slot.is_empty() {
                    flush_slot(&mut slots, std::mem::take(&mut current_slot));
                }
                flush_slot(&mut slots, vec![obj.clone()]);
            }
            MtefObj::Char { mt_code, .. } => {
                if is_trailing_single_fence_char(
                    selector,
                    variations,
                    *mt_code,
                    &current_slot,
                    direct_pile_seen,
                ) {
                    continue;
                }
                current_slot.push(obj.clone());
            }
            _ => {
                current_slot.push(obj.clone());
            }
        }
    }
    if !current_slot.is_empty() {
        flush_slot(&mut slots, current_slot);
    }
    slots
}
