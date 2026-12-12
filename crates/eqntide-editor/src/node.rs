//! Editor tree nodes, identifiers, and structural node classification.
//!
//! Each [`Node`] carries a stable [`NodeId`] across snapshots so the UI can
//! correlate rendered layout regions with editing targets and preserve undo state.

use eqntide::MathNode;

/// Monotonic identifier uniquely assigned to each node in an [`crate::Editor`] tree.
pub type NodeId = u64;

/// Editable MathML-shaped node stored inside [`crate::Editor`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// Stable node identifier within the editor session.
    pub id: NodeId,
    /// MathML element tag name (e.g., `"mi"`, `"mfrac"`, `"mtable"`).
    pub tag: String,
    /// Character content for token elements; empty for structural containers.
    pub text: String,
    /// Preserved MathML attributes in `(name, value)` order.
    pub attrs: Vec<(String, String)>,
    /// Ordered child nodes.
    pub children: Vec<Node>,
}

impl Node {
    /// Returns `true` if this node is a MathML token element (`mi`, `mn`, `mo`, `mtext`, `ms`).
    pub fn is_token(&self) -> bool {
        matches!(self.tag.as_str(), "mi" | "mn" | "mo" | "mtext" | "ms")
    }

    /// Returns `true` if this node is a linear row-like container (`math`, `mrow`, `mtd`, `msqrt`).
    pub fn is_row(&self) -> bool {
        matches!(self.tag.as_str(), "math" | "mrow" | "mtd" | "msqrt")
    }

    /// Returns `true` if this node has an unrecognized tag preserved atomically by the editor.
    pub fn is_opaque(&self) -> bool {
        is_opaque_tag(&self.tag)
    }

    /// Returns `true` if this `<mo>` acts as a stretchy or prefix/infix/postfix fence delimiter.
    pub fn is_fence_delimiter(&self) -> bool {
        if self.tag != "mo" {
            return false;
        }
        let mut is_stretchy = false;
        let mut is_non_stretchy = false;
        let mut has_edge_form = false;
        let mut has_infix_form = false;
        for (key, value) in &self.attrs {
            match (key.as_str(), value.as_str()) {
                ("stretchy", "true") => is_stretchy = true,
                ("stretchy", "false") => is_non_stretchy = true,
                ("form", "prefix" | "postfix") => has_edge_form = true,
                ("form", "infix") => has_infix_form = true,
                _ => {}
            }
        }
        if is_non_stretchy {
            return false;
        }
        let trimmed = self.text.trim();
        if trimmed.is_empty() {
            return is_stretchy || has_edge_form;
        }
        (is_stretchy || has_edge_form || has_infix_form) && is_delimiter_text(trimmed)
    }

    /// Returns the value of attribute `name` if present.
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value.as_str()))
    }

    /// Converts this editor subtree back into a [`MathNode`] AST without losing attributes or opaque nodes.
    pub fn to_math_node(&self) -> MathNode {
        MathNode {
            tag: self.tag.clone(),
            text: self.text.clone(),
            attrs: self.attrs.clone(),
            children: self.children.iter().map(Node::to_math_node).collect(),
        }
    }

    /// Recursively finds an immutable reference to the node matching `id`.
    pub(crate) fn find(&self, id: NodeId) -> Option<&Node> {
        if self.id == id {
            Some(self)
        } else {
            self.children.iter().find_map(|child| child.find(id))
        }
    }

    /// Recursively finds a mutable reference to the node matching `id`.
    pub(crate) fn find_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        if self.id == id {
            Some(self)
        } else {
            self.children
                .iter_mut()
                .find_map(|child| child.find_mut(id))
        }
    }

    /// Populates `path` with child indices from `self` down to `id`, returning `true` if found.
    pub(crate) fn path(&self, id: NodeId, path: &mut Vec<usize>) -> bool {
        if self.id == id {
            return true;
        }
        for (index, child) in self.children.iter().enumerate() {
            path.push(index);
            if child.path(id, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// Follows a validated child-index `path` from `self` to a descendant node.
    pub(crate) fn at(&self, path: &[usize]) -> &Node {
        path.iter().fold(self, |node, index| &node.children[*index])
    }
}

/// Returns `true` for MathML tags without editor rules, which remain atomic and are preserved verbatim.
pub fn is_opaque_tag(tag: &str) -> bool {
    !matches!(
        tag,
        "math"
            | "mrow"
            | "mtd"
            | "msqrt"
            | "mi"
            | "mn"
            | "mo"
            | "mtext"
            | "ms"
            | "mfrac"
            | "mroot"
            | "msub"
            | "msup"
            | "msubsup"
            | "munder"
            | "mover"
            | "munderover"
            | "mtable"
            | "mtr"
            | "mlabeledtr"
            | "mfenced"
            | "menclose"
            | "mstyle"
            | "mpadded"
            | "mphantom"
            | "mspace"
            | "mmultiscripts"
            | "mprescripts"
            | "none"
    )
}

/// Imports a [`MathNode`] subtree into [`Node`]s with fresh monotonic [`NodeId`]s,
/// wrapping direct `<mtext>` children of structural containers in `<mrow>` slots.
pub(crate) fn import_math_node(math: &MathNode, next_id: &mut NodeId) -> Node {
    let id = *next_id;
    *next_id += 1;
    let mut node = Node {
        id,
        tag: math.tag.clone(),
        text: math.text.clone(),
        attrs: math.attrs.clone(),
        children: Vec::with_capacity(math.children.len()),
    };
    let needs_text_rows = !node.is_row() && !node.is_opaque() && !node.is_token();
    for child in &math.children {
        let child = import_math_node(child, next_id);
        if needs_text_rows && child.tag == "mtext" {
            // A row gives the text slot Math-mode insertion points on either side.
            node.children.push(Node {
                id: *next_id,
                tag: "mrow".into(),
                text: String::new(),
                attrs: Vec::new(),
                children: vec![child],
            });
            *next_id += 1;
        } else {
            node.children.push(child);
        }
    }
    node
}

/// Returns `true` if `node` is an empty token (excluding fences) or contains only effectively empty nodes.
pub(crate) fn is_effectively_empty(node: &Node) -> bool {
    (node.is_token() && !node.is_fence_delimiter() && node.text.is_empty())
        || ((node.is_row() || is_style_wrapper_tag(&node.tag))
            && node.text.is_empty()
            && node.children.iter().all(is_effectively_empty))
}

/// Returns `true` if `tag` denotes a structural MathML container that wraps child slots.
pub(crate) fn is_structure_tag(tag: &str) -> bool {
    matches!(
        tag,
        "mfrac"
            | "mroot"
            | "msqrt"
            | "msub"
            | "msup"
            | "msubsup"
            | "munder"
            | "mover"
            | "munderover"
            | "mmultiscripts"
            | "menclose"
            | "mfenced"
    )
}

/// Returns `true` if `tag` is a transparent presentation wrapper (`mstyle`, `mpadded`, `mphantom`).
pub(crate) fn is_style_wrapper_tag(tag: &str) -> bool {
    matches!(tag, "mstyle" | "mpadded" | "mphantom")
}

/// Returns `true` if `node` acts as a variable-arity row or transparent style wrapper during editing.
pub(crate) fn is_variable_arity_container(node: &Node) -> bool {
    node.is_row() || is_style_wrapper_tag(&node.tag)
}

/// Returns `true` if `node` is an `<mrow>` whose leading child is an opening/infix fence delimiter.
pub(crate) fn is_fence_mrow(node: &Node) -> bool {
    node.tag == "mrow"
        && node.children.first().is_some_and(|child| {
            child.is_fence_delimiter()
                && !child
                    .attrs
                    .iter()
                    .any(|(key, value)| key == "form" && value == "postfix")
        })
}

/// Matches `<mrow><mo empty/>...<mo>|</mo></mrow>` evaluation-bar bases (e.g. `\left. x \right|_{0}^{1}`).
pub(crate) fn is_fenced_eval_bar_base(node: &Node) -> bool {
    if node.tag != "mrow" || node.children.len() < 2 {
        return false;
    }
    let first = &node.children[0];
    let last = &node.children[node.children.len() - 1];
    first.tag == "mo" && first.text.trim().is_empty() && is_eval_bar_base(last)
}

/// Returns `true` if `children[child_idx]` is the sole non-delimiter child between adjacent fence delimiters.
pub(crate) fn is_sole_in_fence_segment(children: &[Node], child_idx: usize) -> bool {
    child_idx > 0
        && children
            .get(child_idx - 1)
            .is_some_and(Node::is_fence_delimiter)
        && children
            .get(child_idx + 1)
            .is_none_or(Node::is_fence_delimiter)
}

/// Returns `true` if `idx` sits directly in an empty segment between adjacent fence delimiters.
pub(crate) fn is_empty_fence_gap(children: &[Node], idx: usize) -> bool {
    idx > 0
        && children.get(idx - 1).is_some_and(Node::is_fence_delimiter)
        && children.get(idx).is_none_or(Node::is_fence_delimiter)
}

/// Returns `true` if `parent` is a three-child `<mrow>` template split by `/`, `→`, or `|`
/// (`{#?}/{#?}`, `\lim_{#? \to #?}`, or `\left\langle #? \middle| #? \right\rangle`).
pub(crate) fn is_binary_slot_template_row(parent: &Node) -> bool {
    parent.tag == "mrow"
        && !is_fence_mrow(parent)
        && parent.children.len() == 3
        && parent.children[1].tag == "mo"
        && matches!(parent.children[1].text.trim(), "/" | "→" | "|")
}

/// Returns `true` if `tag` is one of the MathML script/limit containers used by big operators.
pub(crate) fn is_big_op_script_tag(tag: &str) -> bool {
    matches!(
        tag,
        "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover"
    )
}

/// Returns `true` if `text` is a single recognized big-operator or integral glyph.
pub(crate) fn is_big_op_glyph(text: &str) -> bool {
    let mut chars = text.trim().chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => {
            eqntide::symbols::is_big_op(ch)
                || eqntide::symbols::is_integral(ch)
                || matches!(ch, '\u{2231}' | '\u{2A03}'..='\u{2A06}')
        }
        _ => false,
    }
}

/// Resets `node` in place to an empty element with the given `tag`, preserving its [`NodeId`].
pub(crate) fn clear_as_tag(node: &mut Node, tag: &str) {
    node.tag = tag.into();
    node.text.clear();
    node.attrs.clear();
    node.children.clear();
}

/// Matches `render::layout::delimiter::is_eval_bar_base` for standalone `|` bases.
pub(crate) fn is_eval_bar_base(node: &Node) -> bool {
    let text = node.text.trim();
    if (node.tag == "mo" || node.tag == "mi") && (text == "|" || text == "\u{2223}") {
        return true;
    }
    if node.tag == "mrow" && node.children.len() == 1 {
        let child = &node.children[0];
        let child_text = child.text.trim();
        return (child.tag == "mo" || child.tag == "mi")
            && (child_text == "|" || child_text == "\u{2223}");
    }
    false
}

/// Returns `true` if `trimmed` is a single recognized fence delimiter character.
fn is_delimiter_text(trimmed: &str) -> bool {
    let mut chars = trimmed.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => {
            eqntide::symbols::is_open(ch)
                || eqntide::symbols::is_close(ch)
                || eqntide::symbols::is_bar(ch)
                || matches!(ch, '\u{2329}' | '\u{232A}')
        }
        _ => false,
    }
}
