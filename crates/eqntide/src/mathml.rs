//! A tiny MathML tree — the intermediate form between OMML and MTEF.
//!
//! The Python version passes `lxml` elements between the two stages. Only a
//! handful of facts are ever consulted (local tag name, leaf text, a couple of
//! attributes, children), so a plain owned tree is enough and much lighter.

mod classification;
mod primes;
mod scripts;

use crate::error::Result;
use crate::xml;

pub use classification::{
    is_decorative_under_over_child, is_eval_bar_base, is_fenced_eval_bar_base,
    is_non_ordinary_single_mo, is_ordinary_operator_attrs, labeled_arrow_operator_index,
    MathNodeView,
};
pub(crate) use classification::{script_decoration, under_over_indices, ScriptDecoration};
pub(crate) use primes::{prime_glyph, prime_glyph_for_count, prime_token_count};

/// One MathML element.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MathNode {
    /// Local tag name (`mi`, `mfrac`, `math`, …). MathML's namespace is implied.
    pub tag: String,
    /// Character data before the first child (lxml's `.text`).
    pub text: String,
    /// Attributes (`mathvariant`, `linethickness`, …).
    pub attrs: Vec<(String, String)>,
    /// Child elements.
    pub children: Vec<MathNode>,
}

impl MathNode {
    /// An empty element.
    pub fn new(tag: &str) -> Self {
        MathNode {
            tag: tag.to_owned(),
            ..Default::default()
        }
    }

    /// A leaf element carrying `text`.
    pub fn leaf(tag: &str, text: &str) -> Self {
        MathNode {
            tag: tag.to_owned(),
            text: text.to_owned(),
            ..Default::default()
        }
    }

    /// An ordinary-class `<mo>` element with zero horizontal spacing.
    pub fn ordinary_mo(text: &str) -> Self {
        let mut node = Self::leaf("mo", text);
        node.make_ordinary_mo();
        node
    }

    /// Whether this node is an `<mo>` whose `lspace` and `rspace` both parse to zero.
    pub fn is_ordinary_mo(&self) -> bool {
        self.tag == "mo" && is_ordinary_operator_attrs(&self.attrs)
    }

    /// Whether this node is a single non-stretchy `<mo>` atom eligible for `{...}`/`\mathord`
    /// (any non-`Ord` symbol plus explicit ordinary `.`).
    pub fn is_non_ordinary_single_mo(&self) -> bool {
        is_non_ordinary_single_mo(self)
    }

    /// Mark this `<mo>` node as an ordinary-class atom by setting zero `lspace` and `rspace`.
    pub fn make_ordinary_mo(&mut self) {
        self.set_attr("lspace", "0em");
        self.set_attr("rspace", "0em");
    }

    /// An element with the given children.
    pub fn with_children(tag: &str, children: Vec<MathNode>) -> Self {
        MathNode {
            tag: tag.to_owned(),
            children,
            ..Default::default()
        }
    }

    /// Set (or replace) an attribute.
    pub fn set_attr(&mut self, name: &str, value: &str) {
        if let Some(a) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            a.1 = value.to_owned();
        } else {
            self.attrs.push((name.to_owned(), value.to_owned()));
        }
    }

    /// Read an attribute.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// This node followed by all descendants, in document order.
    pub fn iter(&self) -> Vec<&MathNode> {
        fn walk<'a>(n: &'a MathNode, out: &mut Vec<&'a MathNode>) {
            out.push(n);
            for c in &n.children {
                walk(c, out);
            }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out
    }

    /// All *descendants* named `tag` (lxml's `el.findall(".//{mml}tag")`).
    pub fn find_all(&self, tag: &str) -> Vec<&MathNode> {
        self.iter()
            .into_iter()
            .skip(1)
            .filter(|n| n.tag == tag)
            .collect()
    }

    /// Convert a parsed XML element (e.g. a hand-written `<math>` snippet).
    pub fn from_xml(el: &xml::Element) -> MathNode {
        Self::read_element(el, true)
    }

    /// Delay script normalization until native LaTeX markers and primes are resolved.
    pub(crate) fn parse_latex_fragment(src: &str) -> Result<Self> {
        Ok(Self::read_element(&xml::parse(src.as_bytes())?, false))
    }

    fn read_element(el: &xml::Element, normalize: bool) -> Self {
        let mut node = MathNode {
            tag: el.local.clone(),
            text: el.text(),
            attrs: el
                .attrs
                .iter()
                .map(|a| (a.local.clone(), a.value.clone()))
                .collect(),
            children: el
                .elements()
                .map(|child| Self::read_element(child, normalize))
                .collect(),
        };
        if normalize {
            node.normalize_script_slots();
        }
        node
    }

    /// Parse MathML source text into a tree.
    pub fn parse(src: &str) -> Result<MathNode> {
        Ok(MathNode::from_xml(&xml::parse(src.as_bytes())?))
    }

    /// Convert this [`MathNode`] tree into an [`xml::Element`].
    pub fn to_xml_element(&self) -> xml::Element {
        let mut el = xml::Element::new(None, None, &self.tag);
        for (k, v) in &self.attrs {
            el.set_attr(None, None, k, v);
        }
        if !self.text.is_empty() {
            el.children.push(xml::Node::Text(self.text.clone()));
        }
        for child in &self.children {
            el.children.push(xml::Node::Element(child.to_xml_element()));
        }
        el
    }

    /// Serialise this [`MathNode`] tree to a MathML XML string.
    pub fn to_xml(&self) -> String {
        xml::to_string(&self.to_xml_element())
    }

    /// Serialise this [`MathNode`] tree to a LaTeX mathematical formula.
    pub fn to_latex(&self) -> String {
        crate::mathml_to_latex::mathml_to_latex(self)
    }
}

impl MathNodeView for MathNode {
    fn tag(&self) -> &str {
        &self.tag
    }

    fn text(&self) -> &str {
        &self.text
    }

    fn attrs(&self) -> &[(String, String)] {
        &self.attrs
    }

    fn children(&self) -> &[Self] {
        &self.children
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_mo_parses_zero_lengths_and_rejects_nonzero() {
        let constructed = MathNode::ordinary_mo(",");
        assert_eq!(constructed.tag, "mo");
        assert_eq!(constructed.text, ",");
        assert_eq!(constructed.attr("lspace"), Some("0em"));
        assert_eq!(constructed.attr("rspace"), Some("0em"));
        assert!(constructed.is_ordinary_mo());

        for zero in ["0", "0em", "0pt", "0px", "0mu", "0.0em", "0.0", " 0em "] {
            let mut node = MathNode::leaf("mo", "+");
            node.set_attr("lspace", zero);
            node.set_attr("rspace", "0em");
            assert!(node.is_ordinary_mo(), "expected zero length for {zero:?}");
        }

        for nonzero in ["0.1em", "1pt", "2px", "3mu", "0.1", "", "abc", "0rem", "em"] {
            let mut node = MathNode::leaf("mo", "+");
            node.set_attr("lspace", nonzero);
            node.set_attr("rspace", "0em");
            assert!(
                !node.is_ordinary_mo(),
                "expected non-zero rejection for {nonzero:?}"
            );
        }

        let missing_rspace = MathNode::parse(r#"<mo lspace="0em">+</mo>"#).unwrap();
        assert!(!missing_rspace.is_ordinary_mo());

        let non_mo = MathNode::parse(r#"<mi lspace="0em" rspace="0em">x</mi>"#).unwrap();
        assert!(!non_mo.is_ordinary_mo());
    }

    #[test]
    fn non_ordinary_single_mo_excludes_ord_and_fences() {
        for sym in [",", ";", ":", ".", "+", "-", "−", "=", "×", "]", "["] {
            assert!(
                MathNode::leaf("mo", sym).is_non_ordinary_single_mo(),
                "expected {sym:?} to be non-ordinary single <mo>"
            );
        }

        for ord_like in ["a", "1", ""] {
            assert!(
                !MathNode::leaf("mo", ord_like).is_non_ordinary_single_mo(),
                "expected {ord_like:?} to be excluded"
            );
        }

        assert!(!MathNode::leaf("mi", "a").is_non_ordinary_single_mo());
        assert!(!MathNode::leaf("mn", "1").is_non_ordinary_single_mo());
        assert!(!MathNode::leaf("mo", "+=").is_non_ordinary_single_mo());

        let mut stretchy = MathNode::leaf("mo", "(");
        stretchy.set_attr("stretchy", "true");
        assert!(!stretchy.is_non_ordinary_single_mo());

        let mut prefix = MathNode::leaf("mo", "(");
        prefix.set_attr("form", "prefix");
        assert!(!prefix.is_non_ordinary_single_mo());

        let mut postfix = MathNode::leaf("mo", ")");
        postfix.set_attr("form", "postfix");
        assert!(!postfix.is_non_ordinary_single_mo());
    }
}
