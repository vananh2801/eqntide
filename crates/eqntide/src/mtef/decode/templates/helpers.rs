//! Helpers conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn unwrap_single_mrow_node(mut node: MathNode) -> MathNode {
    if node.tag == "mrow" && node.children.len() == 1 {
        node.children.pop().unwrap_or_else(|| MathNode::new("mrow"))
    } else {
        node
    }
}

/// Internal conversion stage helper.
pub(super) fn wrap_prescript_node(
    base: MathNode,
    pre_sub: MathNode,
    pre_sup: MathNode,
) -> MathNode {
    let unwrapped = unwrap_single_mrow_node(base);
    if matches!(unwrapped.tag.as_str(), "msup" | "msub" | "msubsup")
        && !unwrapped.children.is_empty()
    {
        let mut post = unwrapped;
        let inner_base = std::mem::replace(&mut post.children[0], MathNode::new("mrow"));
        post.children[0] = MathNode::with_children(
            "mmultiscripts",
            vec![inner_base, MathNode::new("mprescripts"), pre_sub, pre_sup],
        );
        post
    } else {
        MathNode::with_children(
            "mmultiscripts",
            vec![unwrapped, MathNode::new("mprescripts"), pre_sub, pre_sup],
        )
    }
}

/// Internal conversion stage helper.
pub(super) fn normal_mi(text: &str) -> MathNode {
    let mut node = MathNode::leaf("mi", text);
    node.set_attr("mathvariant", "normal");
    node
}

/// Internal conversion stage helper.
pub(super) fn function_char(obj: &MtefObj) -> Option<char> {
    match obj {
        MtefObj::Char {
            typeface,
            mt_code,
            is_textmode: false,
            embells,
        } if *typeface == TF_FUNCTION && embells.is_empty() => u8::try_from(*mt_code)
            .ok()
            .filter(|byte| byte.is_ascii_alphabetic())
            .map(char::from),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn is_trailing_single_fence_char(
    selector: &str,
    variations: &[&str],
    code: u16,
    current_slot: &[MtefObj],
    direct_pile_seen: bool,
) -> bool {
    let has_line_or_pile = direct_pile_seen
        || current_slot
            .iter()
            .any(|obj| matches!(obj, MtefObj::Line { .. } | MtefObj::Pile { .. }));
    if !has_line_or_pile {
        return false;
    }
    let has_left = variations.contains(&"tvFENCE_L");
    let has_right = variations.contains(&"tvFENCE_R");
    let left_only = has_left && !has_right;
    let right_only = has_right && !has_left;
    let expected_left = match selector {
        "tmPAREN" => Some(0x0028),
        "tmBRACE" => Some(0x007B),
        "tmBRACK" => Some(0x005B),
        _ => None,
    };
    let expected_right = match selector {
        "tmPAREN" => Some(0x0029),
        "tmBRACE" => Some(0x007D),
        "tmBRACK" => Some(0x005D),
        _ => None,
    };
    (left_only && expected_left == Some(code)) || (right_only && expected_right == Some(code))
}

/// Internal conversion stage helper.
fn is_mt_space_code(typeface: u8, code: u16) -> bool {
    matches!(code, 0xEF01..=0xEF06 | 0xEF08)
        || (typeface == TF_SPACE && (0xEB01..=0xEB08).contains(&code))
}

/// Internal conversion stage helper.
fn is_non_base_code(code: u16) -> bool {
    matches!(code, 0x3001 | 0x3002)
}

/// Internal conversion stage helper.
pub(super) fn open_close_pair(open: u16) -> Option<u16> {
    match open {
        0x0028 => Some(0x0029),
        0x005B => Some(0x005D),
        0x007B => Some(0x007D),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn close_open_pair(close: u16) -> Option<u16> {
    match close {
        0x0029 => Some(0x0028),
        0x005D => Some(0x005B),
        0x007D => Some(0x007B),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn is_suitable_base(obj: &MtefObj) -> bool {
    match obj {
        MtefObj::Char {
            typeface, mt_code, ..
        } => !is_mt_space_code(*typeface, *mt_code) && !is_non_base_code(*mt_code),
        MtefObj::Tmpl {
            selector,
            subobjects,
            ..
        } => {
            if matches!(*selector, "tmSUP" | "tmSUB" | "tmSUBSUP") {
                if let Some(MtefObj::Line {
                    is_null: false,
                    objects,
                }) = subobjects.first()
                {
                    if !objects.is_empty() {
                        return false;
                    }
                }
            }
            true
        }
        MtefObj::Pile { .. } | MtefObj::Matrix { .. } => true,
        _ => false,
    }
}

/// Internal conversion stage helper.
pub(super) fn stretchy_fence_mo(text: &str, form: Option<&str>) -> MathNode {
    let mut node = MathNode::leaf("mo", text);
    node.set_attr("stretchy", "true");
    if let Some(form_val) = form {
        node.set_attr("form", form_val);
    }
    node
}

/// Internal conversion stage helper.
pub(super) fn is_suitable_prescript_base(obj: &MtefObj) -> bool {
    if is_suitable_base(obj) {
        return true;
    }
    matches!(
        obj,
        MtefObj::Tmpl {
            selector: "tmSUP" | "tmSUB" | "tmSUBSUP",
            variations,
            ..
        } if !variations.contains(&"tvSU_PRECEDES")
    )
}
