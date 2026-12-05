//! Parse conversion stages.

use super::*;

// ── Parsing ───────────────────────────────────────────────────────────────────

/// Internal conversion stage helper.
fn xml_err(error: impl std::fmt::Display, pos: u64) -> Error {
    Error::Xml(format!("{error} (byte offset {pos})"))
}

/// Normalise `\r\n` / `\r` to `\n`, as an XML processor must.
/// Internal conversion stage helper.
fn normalize_newlines(source: &str) -> String {
    if !source.contains('\r') {
        return source.to_owned();
    }
    source.replace("\r\n", "\n").replace('\r', "\n")
}

/// Internal conversion stage helper.
fn default_known_ns(prefix: &str) -> Option<&'static str> {
    match prefix {
        "w" => Some("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
        "m" => Some("http://schemas.openxmlformats.org/officeDocument/2006/math"),
        "r" => Some("http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
        "v" => Some("urn:schemas-microsoft-com:vml"),
        "o" => Some("urn:schemas-microsoft-com:office:office"),
        "pkg" => Some("http://schemas.microsoft.com/office/2006/xmlPackage"),
        "a" => Some("http://schemas.openxmlformats.org/drawingml/2006/main"),
        "pic" => Some("http://schemas.openxmlformats.org/drawingml/2006/picture"),
        "wp" => Some("http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"),
        "w14" => Some("http://schemas.microsoft.com/office/word/2010/wordml"),
        _ => None,
    }
}

/// Internal conversion stage helper.
pub(super) fn lookup_in_scope(scope: &[NsDecl], prefix: Option<&str>) -> Option<Cow<'static, str>> {
    if prefix == Some("xml") {
        return Some(Cow::Borrowed(XML_NS));
    }
    for (instruction, u) in scope.iter().rev() {
        if instruction.as_deref() == prefix {
            return if u.is_empty() { None } else { Some(u.clone()) };
        }
    }
    None
}

/// Internal conversion stage helper.
fn lookup_for_parse(scope: &[NsDecl], prefix: Option<&str>) -> Option<Cow<'static, str>> {
    lookup_in_scope(scope, prefix).or_else(|| prefix.and_then(default_known_ns).map(Cow::Borrowed))
}

/// Internal conversion stage helper.
fn split_qname(qualified_name: &str) -> (Option<&str>, &str) {
    match qualified_name.split_once(':') {
        Some((instruction, l)) => (Some(instruction), l),
        None => (None, qualified_name),
    }
}

/// Build an [`Element`] from a start tag; pushes its declarations onto `scope`.
/// Internal conversion stage helper.
fn element_from_start(
    error: &BytesStart<'_>,
    scope: &mut Vec<NsDecl>,
    pos: u64,
) -> Result<Element> {
    let qname_bytes = error.name();
    let qname = std::str::from_utf8(qname_bytes.as_ref()).map_err(|err| xml_err(err, pos))?;

    let mut nsdecls: Vec<NsDecl> = Vec::new();
    let mut raw_attrs: Vec<(String, String)> = Vec::new();
    for a in error.attributes() {
        let a = a.map_err(|err| xml_err(err, pos))?;
        let key = std::str::from_utf8(a.key.as_ref()).map_err(|err| xml_err(err, pos))?;
        let raw = std::str::from_utf8(&a.value).map_err(|err| xml_err(err, pos))?;
        // Attribute-value normalisation: literal whitespace becomes a space.
        let normalised: String = normalize_newlines(raw)
            .chars()
            .map(|character| {
                if character == '\n' || character == '\t' {
                    ' '
                } else {
                    character
                }
            })
            .collect();
        let value = quick_xml::escape::unescape(&normalised)
            .map_err(|err| xml_err(err, pos))?
            .into_owned();
        if key == "xmlns" {
            nsdecls.push((None, intern_ns(&value)));
        } else if let Some(instruction) = key.strip_prefix("xmlns:") {
            nsdecls.push((Some(intern_prefix(instruction)), intern_ns(&value)));
        } else {
            raw_attrs.push((key.to_owned(), value));
        }
    }
    scope.extend(nsdecls.iter().cloned());

    let (eprefix, elocal) = split_qname(qname);
    let ens = match eprefix {
        Some(instruction) => Some(lookup_for_parse(scope, Some(instruction)).ok_or_else(|| {
            Error::Xml(format!(
                "unbound namespace prefix '{instruction}' (byte offset {pos})"
            ))
        })?),
        None => lookup_for_parse(scope, None),
    };

    let mut attrs = Vec::with_capacity(raw_attrs.len());
    for (key, value) in raw_attrs {
        let (instruction, l) = split_qname(&key);
        let ns = match instruction {
            Some(instruction) => {
                Some(lookup_for_parse(scope, Some(instruction)).ok_or_else(|| {
                    Error::Xml(format!(
                        "unbound namespace prefix '{instruction}' (byte offset {pos})"
                    ))
                })?)
            }
            None => None,
        };
        attrs.push(Attr {
            prefix: instruction.map(intern_prefix),
            local: l.to_owned(),
            ns,
            value,
        });
    }

    Ok(Element {
        prefix: eprefix.map(intern_prefix),
        local: elocal.to_owned(),
        ns: ens,
        nsdecls,
        attrs,
        children: Vec::new(),
    })
}

/// Internal conversion stage helper.
fn push_text(parent: &mut Element, text: String) {
    if text.is_empty() {
        return;
    }
    if let Some(Node::Text(last)) = parent.children.last_mut() {
        last.push_str(&text);
    } else {
        parent.children.push(Node::Text(text));
    }
}

/// Parse an XML document (UTF-8) into its root [`Element`].
pub fn parse(data: &[u8]) -> Result<Element> {
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(data);
    let text =
        std::str::from_utf8(data).map_err(|error| Error::Xml(format!("invalid UTF-8: {error}")))?;

    XmlParser::new(text).parse()
}

/// Stateful parser context for one XML document.
///
/// Namespace scope follows the open-element stack, while `marks` records where
/// each element's declarations begin so closing an element restores its parent.
struct XmlParser<'a> {
    reader: Reader<&'a [u8]>,
    stack: Vec<Element>,
    marks: Vec<usize>,
    scope: Vec<NsDecl>,
    root: Option<Element>,
}

impl<'a> XmlParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            reader: Reader::from_str(text),
            stack: Vec::new(),
            marks: Vec::new(),
            scope: Vec::new(),
            root: None,
        }
    }

    fn parse(mut self) -> Result<Element> {
        let mut reader = self.reader;
        let stack = &mut self.stack;
        let marks = &mut self.marks;
        let scope = &mut self.scope;
        let root = &mut self.root;

        // Attach a finished element to its parent, or make it the root.
        fn attach(stack: &mut [Element], root: &mut Option<Element>, el: Element) -> Result<()> {
            if let Some(parent) = stack.last_mut() {
                parent.children.push(Node::Element(el));
                Ok(())
            } else if root.is_none() {
                *root = Some(el);
                Ok(())
            } else {
                Err(Error::Xml(
                    "extra content at the end of the document".into(),
                ))
            }
        }

        loop {
            let pos = reader.buffer_position();
            match reader.read_event().map_err(|error| xml_err(error, pos))? {
                Event::Eof => break,
                Event::Start(error) => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(Error::Xml(format!(
                            "excessive depth in document: {MAX_DEPTH} (byte offset {pos})"
                        )));
                    }
                    if stack.is_empty() && root.is_some() {
                        return Err(Error::Xml(
                            "extra content at the end of the document".into(),
                        ));
                    }
                    marks.push(scope.len());
                    let el = element_from_start(&error, scope, pos)?;
                    stack.push(el);
                }
                Event::Empty(error) => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(Error::Xml(format!(
                            "excessive depth in document: {MAX_DEPTH} (byte offset {pos})"
                        )));
                    }
                    let mark = scope.len();
                    let el = element_from_start(&error, scope, pos)?;
                    scope.truncate(mark);
                    attach(stack, root, el)?;
                }
                Event::End(_) => {
                    let el = stack
                        .pop()
                        .ok_or_else(|| xml_err("unexpected closing tag", pos))?;
                    scope.truncate(marks.pop().unwrap_or(0));
                    attach(stack, root, el)?;
                }
                Event::Text(text_event) => {
                    let raw =
                        std::str::from_utf8(&text_event).map_err(|error| xml_err(error, pos))?;
                    let raw = normalize_newlines(raw);
                    let txt = quick_xml::escape::unescape(&raw)
                        .map_err(|error| xml_err(error, pos))?
                        .into_owned();
                    match stack.last_mut() {
                        Some(parent) => push_text(parent, txt),
                        None if txt.trim().is_empty() => {}
                        None => return Err(xml_err("text outside the root element", pos)),
                    }
                }
                Event::GeneralRef(reference) => {
                    let txt = if let Some(ch) = reference
                        .resolve_char_ref()
                        .map_err(|error| xml_err(error, pos))?
                    {
                        ch.to_string()
                    } else {
                        let name = reference.decode().map_err(|error| xml_err(error, pos))?;
                        quick_xml::escape::resolve_xml_entity(&name)
                            .ok_or_else(|| xml_err(format!("unrecognized entity '&{name};'"), pos))?
                            .to_owned()
                    };
                    match stack.last_mut() {
                        Some(parent) => push_text(parent, txt),
                        None => return Err(xml_err("text outside the root element", pos)),
                    }
                }
                Event::CData(character) => {
                    let raw =
                        std::str::from_utf8(&character).map_err(|error| xml_err(error, pos))?;
                    let txt = normalize_newlines(raw);
                    match stack.last_mut() {
                        Some(parent) => push_text(parent, txt),
                        None => return Err(xml_err("CDATA outside the root element", pos)),
                    }
                }
                Event::Comment(character) => {
                    if let Some(parent) = stack.last_mut() {
                        let raw =
                            std::str::from_utf8(&character).map_err(|error| xml_err(error, pos))?;
                        parent.children.push(Node::Comment(raw.to_owned()));
                    }
                }
                Event::PI(instruction) => {
                    if let Some(parent) = stack.last_mut() {
                        let raw = std::str::from_utf8(&instruction)
                            .map_err(|error| xml_err(error, pos))?;
                        parent.children.push(Node::Pi(raw.to_owned()));
                    }
                }
                Event::Decl(_) | Event::DocType(_) => {}
            }
        }

        if !stack.is_empty() {
            return Err(Error::Xml(
                "unexpected end of document (unclosed element)".into(),
            ));
        }
        root.take()
            .ok_or_else(|| Error::Xml("document is empty".into()))
    }
}
