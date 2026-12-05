//! A small, namespace-aware, *mutable* XML DOM.
//!
//! The Python original leans on `lxml` for three things: parsing, editing the
//! tree in place (swapping `m:oMath` for `mc:AlternateContent`), and
//! serialising it back with sensible namespace prefixes. Rust has no direct
//! equivalent that supports all three, so this module provides just enough:
//!
//! * [`parse`] builds an [`Element`] tree (namespaces resolved, prefixes kept),
//! * the tree can be edited freely,
//! * [`to_bytes`] writes it back, *reconciling* namespace prefixes on the fly:
//!   elements created in code only need to say "I am `{uri}local`, I would
//!   like the prefix `w`"; the serialiser reuses an in-scope prefix or adds an
//!   `xmlns` declaration where one is missing.

mod parse;
mod serialize;
pub use parse::parse;
pub use serialize::{to_bytes, to_string};

use std::borrow::Cow;
use std::fmt::Write as _;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::{Error, Result};

/// The namespace bound to the reserved `xml` prefix.
pub const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// Same limit libxml2 (and therefore lxml) applies by default.
const MAX_DEPTH: usize = 256;

/// `(prefix, uri)`; `prefix == None` is the default namespace.
type NsDecl = (Option<Cow<'static, str>>, Cow<'static, str>);

/// Intern common OOXML / MathML / VML / OLE namespace URIs as static slices so
/// parsed DOM nodes avoid allocating a fresh heap `String` per element/attribute.
pub(crate) fn intern_ns(source: &str) -> Cow<'static, str> {
    match source {
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/wordprocessingml/2006/main")
        }
        "http://schemas.openxmlformats.org/officeDocument/2006/math" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/officeDocument/2006/math")
        }
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/officeDocument/2006/relationships")
        }
        "urn:schemas-microsoft-com:vml" => Cow::Borrowed("urn:schemas-microsoft-com:vml"),
        "urn:schemas-microsoft-com:office:office" => {
            Cow::Borrowed("urn:schemas-microsoft-com:office:office")
        }
        "http://schemas.openxmlformats.org/markup-compatibility/2006" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/markup-compatibility/2006")
        }
        "http://schemas.openxmlformats.org/package/2006/relationships" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/package/2006/relationships")
        }
        "http://schemas.openxmlformats.org/package/2006/content-types" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/package/2006/content-types")
        }
        "http://schemas.openxmlformats.org/drawingml/2006/main" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/drawingml/2006/main")
        }
        "http://schemas.openxmlformats.org/drawingml/2006/picture" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/drawingml/2006/picture")
        }
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" => {
            Cow::Borrowed("http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing")
        }
        "http://schemas.microsoft.com/office/word/2010/wordml" => {
            Cow::Borrowed("http://schemas.microsoft.com/office/word/2010/wordml")
        }
        "http://schemas.microsoft.com/office/2006/xmlPackage" => {
            Cow::Borrowed("http://schemas.microsoft.com/office/2006/xmlPackage")
        }
        "http://www.w3.org/1998/Math/MathML" => Cow::Borrowed("http://www.w3.org/1998/Math/MathML"),
        XML_NS => Cow::Borrowed(XML_NS),
        "urn:mathtype:oleobject" => Cow::Borrowed("urn:mathtype:oleobject"),
        "" => Cow::Borrowed(""),
        _ => Cow::Owned(source.to_owned()),
    }
}

/// Intern common XML prefixes as static slices so DOM nodes avoid small heap `String`s.
pub(crate) fn intern_prefix(source: &str) -> Cow<'static, str> {
    match source {
        "w" => Cow::Borrowed("w"),
        "m" => Cow::Borrowed("m"),
        "r" => Cow::Borrowed("r"),
        "v" => Cow::Borrowed("v"),
        "o" => Cow::Borrowed("o"),
        "mc" => Cow::Borrowed("mc"),
        "a" => Cow::Borrowed("a"),
        "pic" => Cow::Borrowed("pic"),
        "wp" => Cow::Borrowed("wp"),
        "w14" => Cow::Borrowed("w14"),
        "w15" => Cow::Borrowed("w15"),
        "w16" => Cow::Borrowed("w16"),
        "wps" => Cow::Borrowed("wps"),
        "wpc" => Cow::Borrowed("wpc"),
        "pkg" => Cow::Borrowed("pkg"),
        "mtype" => Cow::Borrowed("mtype"),
        "xml" => Cow::Borrowed("xml"),
        _ => Cow::Owned(source.to_owned()),
    }
}

/// An attribute (namespace declarations are stored separately).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    /// Prefix as written (or hinted) — only meaningful when `ns` is `Some`.
    pub prefix: Option<Cow<'static, str>>,
    /// Local name.
    pub local: String,
    /// Namespace URI, if any.
    pub ns: Option<Cow<'static, str>>,
    /// Unescaped value.
    pub value: String,
}

/// A child of an [`Element`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// A nested element.
    Element(Element),
    /// Character data (already unescaped).
    Text(String),
    /// `<!-- … -->` (content only).
    Comment(String),
    /// `<? … ?>` (raw content between the delimiters).
    Pi(String),
}

/// An XML element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// Prefix as parsed / hinted. `None` means "default namespace (or none)".
    pub prefix: Option<Cow<'static, str>>,
    /// Local name.
    pub local: String,
    /// Namespace URI, if any.
    pub ns: Option<Cow<'static, str>>,
    /// Namespace declarations made *on this element*, in source order.
    pub nsdecls: Vec<(Option<Cow<'static, str>>, Cow<'static, str>)>,
    /// Attributes in source order.
    pub attrs: Vec<Attr>,
    /// Child nodes in document order.
    pub children: Vec<Node>,
}

impl Element {
    /// Create an empty element.
    pub fn new(ns: Option<&str>, prefix: Option<&str>, local: &str) -> Self {
        Element {
            prefix: prefix.map(intern_prefix),
            local: local.to_owned(),
            ns: ns.map(intern_ns),
            nsdecls: Vec::new(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Builder-style `xmlns[:prefix]="uri"` declaration on this element.
    pub fn with_nsdecl(mut self, prefix: Option<&str>, uri: &str) -> Self {
        self.nsdecls
            .push((prefix.map(intern_prefix), intern_ns(uri)));
        self
    }

    /// Set (or replace) an attribute.
    pub fn set_attr(&mut self, ns: Option<&str>, prefix: Option<&str>, local: &str, value: &str) {
        if let Some(a) = self
            .attrs
            .iter_mut()
            .find(|a| a.local == local && a.ns.as_deref() == ns)
        {
            a.value = value.to_owned();
            return;
        }
        self.attrs.push(Attr {
            prefix: prefix.map(intern_prefix),
            local: local.to_owned(),
            ns: ns.map(intern_ns),
            value: value.to_owned(),
        });
    }

    /// Look an attribute up by namespace + local name.
    pub fn attr(&self, ns: Option<&str>, local: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.local == local && a.ns.as_deref() == ns)
            .map(|a| a.value.as_str())
    }

    /// `true` when this element is `{ns}local`.
    pub fn is(&self, ns: &str, local: &str) -> bool {
        self.local == local && self.ns.as_deref() == Some(ns)
    }

    /// Append a child element.
    pub fn push(&mut self, child: Element) {
        self.children.push(Node::Element(child));
    }

    /// Iterate over direct child *elements*.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// First direct child `{ns}local` (lxml's `el.find("{ns}local")`).
    pub fn find(&self, ns: &str, local: &str) -> Option<&Element> {
        self.elements().find(|element| element.is(ns, local))
    }

    /// All direct children `{ns}local` (lxml's `el.findall("{ns}local")`).
    pub fn find_all(&self, ns: &str, local: &str) -> Vec<&Element> {
        self.elements()
            .filter(|element| element.is(ns, local))
            .collect()
    }

    /// Number of non-text children — what `len(el)` means in lxml.
    pub fn len(&self) -> usize {
        self.children
            .iter()
            .filter(|node| !matches!(node, Node::Text(_)))
            .count()
    }

    /// `true` when [`len`](Self::len) is zero.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Text before the first non-text child (lxml's `el.text`).
    pub fn text(&self) -> String {
        let mut out = String::new();
        for node in &self.children {
            match node {
                Node::Text(t) => out.push_str(t),
                _ => break,
            }
        }
        out
    }

    /// This element followed by every descendant element, in document order
    /// (lxml's `el.iter()`).
    pub fn iter(&self) -> Vec<&Element> {
        fn walk<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
            out.push(element);
            for c in element.elements() {
                walk(c, out);
            }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out
    }
}

#[cfg(test)]
mod tests;
