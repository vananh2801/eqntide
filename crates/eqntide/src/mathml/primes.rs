//! Derivative marks share the baseline of their base, including inside tensors.

use super::MathNode;

/// Moves the same slots in the math tree and its parallel source scopes.
#[derive(Clone, Copy)]
pub(crate) enum PrimePlacement {
    /// Replace a superscript with a linear row.
    Row,
    /// Retain the lower script on the primed base.
    Subscript,
    /// Keep left scripts and remove the right pair if its lower slot is absent.
    Tensor {
        /// Whether both right slots become empty.
        remove_pair: bool,
    },
}

impl MathNode {
    /// Resolve a pure derivative on a legacy or programmatically built script node.
    pub(crate) fn derivative(&self) -> Option<(PrimePlacement, u8)> {
        let (index, placement) = match (self.tag.as_str(), self.children.as_slice()) {
            ("msup", [_, _]) => (1, PrimePlacement::Row),
            ("msubsup", [_, _, _]) => (2, PrimePlacement::Subscript),
            ("mmultiscripts", [_, sub, sup, ..])
                if sub.tag != "mprescripts" && sup.tag != "mprescripts" =>
            {
                (
                    2,
                    PrimePlacement::Tensor {
                        remove_pair: sub.tag == "none",
                    },
                )
            }
            _ => return None,
        };
        let order = prime_token_count(&self.children[index])?;
        // Numeric primes denote angular minutes and seconds.
        if order > 3 || is_number(&self.children[0]) {
            return None;
        }
        Some((placement, order))
    }

    /// Convert a pure right-hand derivative mark into an ordinary operator.
    pub(crate) fn normalize_derivative(&mut self) -> Option<PrimePlacement> {
        let (placement, order) = self.derivative()?;
        let mark = Self::leaf("mo", prime_glyph_for_count(order));
        placement.apply(
            &mut self.children,
            |children| Self::with_children("mrow", children),
            mark,
            || Self::new("none"),
        );
        match placement {
            PrimePlacement::Row => self.tag = "mrow".into(),
            PrimePlacement::Subscript => self.tag = "msub".into(),
            PrimePlacement::Tensor { .. } => {}
        }
        Some(placement)
    }
}

impl PrimePlacement {
    /// Replace the superscript with a mark, preserving the base and all other slots.
    pub(crate) fn apply<T>(
        self,
        children: &mut Vec<T>,
        row: impl FnOnce(Vec<T>) -> T,
        mark: T,
        none: impl FnOnce() -> T,
    ) {
        match self {
            Self::Row => {
                children[1] = mark;
                return;
            }
            Self::Subscript => {
                children.remove(2);
            }
            Self::Tensor { remove_pair: true } => {
                children.drain(1..3);
            }
            Self::Tensor { remove_pair: false } => children[2] = none(),
        }
        let base = children.remove(0);
        children.insert(0, row(vec![base, mark]));
    }
}

/// Canonicalize one through three ASCII apostrophes or a Unicode prime glyph.
pub(crate) fn prime_glyph(text: &str) -> Option<&'static str> {
    match text {
        "'" | "′" => Some("′"),
        "''" | "″" => Some("″"),
        "'''" | "‴" => Some("‴"),
        _ => None,
    }
}

/// Count only pure prime tokens, including grouped and nested TeX marks.
pub(crate) fn prime_token_count(node: &MathNode) -> Option<u8> {
    if node.tag == "mo" && node.children.is_empty() {
        let mut total = 0u8;
        let text = node.text.trim();
        if text.is_empty() {
            return None;
        }
        for ch in text.chars() {
            let add = match ch {
                '\'' | '\u{2032}' => 1,
                '\u{2033}' => 2,
                '\u{2034}' => 3,
                _ => return None,
            };
            total = total.saturating_add(add);
        }
        return (total > 0).then_some(total);
    }
    if node.tag == "mrow" && !node.children.is_empty() {
        let mut total = 0u8;
        for child in &node.children {
            total = total.saturating_add(prime_token_count(child)?);
        }
        return (total > 0).then_some(total);
    }
    if node.tag == "msup" && node.children.len() == 2 {
        let base_count = prime_token_count(&node.children[0])?;
        let sup_count = prime_token_count(&node.children[1])?;
        return base_count.checked_add(sup_count);
    }
    None
}

/// Return the combined glyph for a first, second or third derivative.
pub(crate) fn prime_glyph_for_count(count: u8) -> &'static str {
    match count {
        1 => "\u{2032}",
        2 => "\u{2033}",
        _ => "\u{2034}",
    }
}

fn is_number(node: &MathNode) -> bool {
    node.tag == "mn"
        || (node.tag == "mrow" && !node.children.is_empty() && node.children.iter().all(is_number))
}
