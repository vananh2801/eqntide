//! Xml conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn part_attr<'a>(element: &'a Element, local_lower: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.local.eq_ignore_ascii_case(local_lower))
        .map(|attr| attr.value.as_str())
}

/// Internal conversion stage helper.
pub(super) fn xml_err(err: impl std::fmt::Display, pos: u64) -> Error {
    Error::Xml(format!("{err} (byte offset {pos})"))
}

/// Internal conversion stage helper.
pub(super) fn normalize_newlines(input: &str) -> String {
    if !input.contains('\r') {
        return input.to_owned();
    }
    input.replace("\r\n", "\n").replace('\r', "\n")
}

/// Internal conversion stage helper.
fn default_known_ns(prefix: &str) -> Option<&'static str> {
    match prefix {
        "w" => Some("http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
        "m" => Some("http://schemas.openxmlformats.org/officeDocument/2006/math"),
        "r" => Some("http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
        "v" => Some("urn:schemas-microsoft-com:vml"),
        "o" => Some("urn:schemas-microsoft-com:office:office"),
        "mc" => Some("http://schemas.openxmlformats.org/markup-compatibility/2006"),
        "pkg" => Some("http://schemas.microsoft.com/office/2006/xmlPackage"),
        "a" => Some("http://schemas.openxmlformats.org/drawingml/2006/main"),
        "pic" => Some("http://schemas.openxmlformats.org/drawingml/2006/picture"),
        "wp" => Some("http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"),
        "w14" => Some("http://schemas.microsoft.com/office/word/2010/wordml"),
        _ => None,
    }
}

/// Internal conversion stage helper.
fn lookup_in_scope(scope: &[NsDecl], prefix: Option<&str>) -> Option<Cow<'static, str>> {
    if prefix == Some("xml") {
        return Some(Cow::Borrowed(XML_NS));
    }
    for (decl_prefix, uri) in scope.iter().rev() {
        if decl_prefix.as_deref() == prefix {
            return if uri.is_empty() {
                None
            } else {
                Some(uri.clone())
            };
        }
    }
    None
}

/// Internal conversion stage helper.
fn lookup_for_parse(scope: &[NsDecl], prefix: Option<&str>) -> Option<Cow<'static, str>> {
    lookup_in_scope(scope, prefix).or_else(|| prefix.and_then(default_known_ns).map(Cow::Borrowed))
}

/// Internal conversion stage helper.
fn split_qname(qname: &str) -> (Option<&str>, &str) {
    match qname.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, qname),
    }
}

/// Internal conversion stage helper.
pub(super) fn element_from_start(
    start: &BytesStart<'_>,
    scope: &mut Vec<NsDecl>,
    pos: u64,
) -> Result<Element> {
    let qname_bytes = start.name();
    let qname = std::str::from_utf8(qname_bytes.as_ref()).map_err(|err| xml_err(err, pos))?;

    let mut nsdecls: Vec<NsDecl> = Vec::new();
    let mut raw_attrs: Vec<(String, String)> = Vec::new();
    for attr_res in start.attributes() {
        let attr = attr_res.map_err(|err| xml_err(err, pos))?;
        let key = std::str::from_utf8(attr.key.as_ref()).map_err(|err| xml_err(err, pos))?;
        let raw = std::str::from_utf8(&attr.value).map_err(|err| xml_err(err, pos))?;
        let normalized: String = normalize_newlines(raw)
            .chars()
            .map(|ch| if ch == '\n' || ch == '\t' { ' ' } else { ch })
            .collect();
        let value = quick_xml::escape::unescape(&normalized)
            .map_err(|err| xml_err(err, pos))?
            .into_owned();
        if key == "xmlns" {
            nsdecls.push((None, intern_ns(&value)));
        } else if let Some(prefix) = key.strip_prefix("xmlns:") {
            nsdecls.push((Some(intern_prefix(prefix)), intern_ns(&value)));
        } else {
            raw_attrs.push((key.to_owned(), value));
        }
    }
    scope.extend(nsdecls.iter().cloned());

    let (eprefix, elocal) = split_qname(qname);
    let ens = match eprefix {
        Some(prefix) => Some(lookup_for_parse(scope, Some(prefix)).ok_or_else(|| {
            Error::Xml(format!(
                "unbound namespace prefix '{prefix}' (byte offset {pos})"
            ))
        })?),
        None => lookup_for_parse(scope, None),
    };

    let mut attrs = Vec::with_capacity(raw_attrs.len());
    for (key, value) in raw_attrs {
        let (prefix, local) = split_qname(&key);
        let ns = match prefix {
            Some(prefix) => Some(lookup_for_parse(scope, Some(prefix)).ok_or_else(|| {
                Error::Xml(format!(
                    "unbound namespace prefix '{prefix}' (byte offset {pos})"
                ))
            })?),
            None => None,
        };
        attrs.push(Attr {
            prefix: prefix.map(intern_prefix),
            local: local.to_owned(),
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
pub(super) fn push_text(parent: &mut Element, text: String) {
    if text.is_empty() {
        return;
    }
    if let Some(Node::Text(last)) = parent.children.last_mut() {
        last.push_str(&text);
    } else {
        parent.children.push(Node::Text(text));
    }
}
