//! Package conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn parse_flat_opc_package_parts(
    xml_str: &str,
    skip_binaries: bool,
) -> Result<HashMap<String, PartData>> {
    let stripped = xml_str.strip_prefix('\u{feff}').unwrap_or(xml_str);
    let mut reader = Reader::from_str(stripped);
    let mut scope: Vec<NsDecl> = Vec::new();
    let mut parts: HashMap<String, PartData> = HashMap::new();

    // Locate the root <pkg:package> element and push its namespace scope.
    loop {
        let pos = reader.buffer_position();
        match reader.read_event().map_err(|err| xml_err(err, pos))? {
            Event::Eof => return Err(Error::Xml("document is empty".into())),
            Event::Decl(_) | Event::DocType(_) | Event::Comment(_) | Event::PI(_) => {}
            Event::Text(text) => {
                let raw = std::str::from_utf8(&text).map_err(|err| xml_err(err, pos))?;
                if !raw.trim().is_empty() {
                    return Err(xml_err("text outside the root element", pos));
                }
            }
            Event::Start(start) => {
                let root_el = element_from_start(&start, &mut scope, pos)?;
                let is_pkg = root_el.is(NS_PKG, "package")
                    || root_el.is(NS_PKG_LEGACY, "package")
                    || root_el.local == "package";
                if !is_pkg {
                    return Err(Error::Xml("expected <pkg:package> root element".into()));
                }
                break;
            }
            Event::Empty(empty) => {
                let root_el = element_from_start(&empty, &mut scope, pos)?;
                let is_pkg = root_el.is(NS_PKG, "package")
                    || root_el.is(NS_PKG_LEGACY, "package")
                    || root_el.local == "package";
                if !is_pkg {
                    return Err(Error::Xml("expected <pkg:package> root element".into()));
                }
                return Ok(parts);
            }
            _ => return Err(xml_err("unexpected XML event before root element", pos)),
        }
    }

    // Iterate direct children of <pkg:package>, skipping bloated parts before DOM allocation.
    loop {
        let pos = reader.buffer_position();
        match reader.read_event().map_err(|err| xml_err(err, pos))? {
            Event::Eof => {
                return Err(Error::Xml(
                    "unexpected end of document (unclosed <pkg:package>)".into(),
                ));
            }
            Event::End(_) => break,
            Event::Empty(_)
            | Event::Text(_)
            | Event::GeneralRef(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::PI(_)
            | Event::Decl(_)
            | Event::DocType(_) => {}
            Event::Start(start) => {
                let part_scope_mark = scope.len();
                let part_el = element_from_start(&start, &mut scope, pos)?;
                let is_part = part_el.is(NS_PKG, "part")
                    || part_el.is(NS_PKG_LEGACY, "part")
                    || part_el.local == "part";
                if !is_part {
                    skip_xml_subtree(&mut reader)?;
                    scope.truncate(part_scope_mark);
                    continue;
                }
                let Some(raw_name) = part_attr(&part_el, "name") else {
                    skip_xml_subtree(&mut reader)?;
                    scope.truncate(part_scope_mark);
                    continue;
                };
                let norm_name = normalize_part_name(raw_name).to_ascii_lowercase();
                if is_bloated_part_name(&norm_name)
                    || (skip_binaries
                        && !norm_name.ends_with("document.xml")
                        && !norm_name.ends_with(".rels"))
                {
                    skip_xml_subtree(&mut reader)?;
                    scope.truncate(part_scope_mark);
                    continue;
                }
                let content_type = part_attr(&part_el, "contenttype").unwrap_or("").to_owned();
                let part_data =
                    read_package_part_body(&mut reader, &mut scope, content_type, skip_binaries)?;
                scope.truncate(part_scope_mark);
                parts.insert(norm_name, part_data);
            }
        }
    }

    Ok(parts)
}

/// Internal conversion stage helper.
fn read_package_part_body(
    reader: &mut Reader<&[u8]>,
    scope: &mut Vec<NsDecl>,
    content_type: String,
    skip_binaries: bool,
) -> Result<PartData> {
    let mut xml_data = None;
    let mut binary_data = None;

    loop {
        let pos = reader.buffer_position();
        match reader.read_event().map_err(|err| xml_err(err, pos))? {
            Event::Eof => {
                return Err(Error::Xml(
                    "unexpected end of document (unclosed <pkg:part>)".into(),
                ));
            }
            Event::End(_) => break,
            Event::Empty(_)
            | Event::Text(_)
            | Event::GeneralRef(_)
            | Event::CData(_)
            | Event::Comment(_)
            | Event::PI(_)
            | Event::Decl(_)
            | Event::DocType(_) => {}
            Event::Start(start) => {
                let sub_scope_mark = scope.len();
                let sub_el = element_from_start(&start, scope, pos)?;
                if sub_el.local.eq_ignore_ascii_case("xmldata") {
                    if xml_data.is_none() {
                        xml_data = parse_xml_data_child(reader, scope)?;
                    } else {
                        skip_xml_subtree(reader)?;
                    }
                } else if sub_el.local.eq_ignore_ascii_case("binarydata") {
                    if skip_binaries {
                        skip_xml_subtree(reader)?;
                    } else {
                        let b64_text = read_binary_data_text(reader)?;
                        binary_data = base64_decode(&b64_text);
                    }
                } else {
                    skip_xml_subtree(reader)?;
                }
                scope.truncate(sub_scope_mark);
            }
        }
    }

    Ok(PartData {
        content_type,
        xml_data,
        binary_data,
    })
}

/// Internal conversion stage helper.
fn skip_xml_subtree(reader: &mut Reader<&[u8]>) -> Result<()> {
    let mut depth: usize = 1;
    while depth > 0 {
        let pos = reader.buffer_position();
        match reader.read_event().map_err(|err| xml_err(err, pos))? {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            Event::Eof => {
                return Err(Error::Xml(
                    "unexpected end of document while skipping XML element".into(),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Internal conversion stage helper.
fn read_binary_data_text(reader: &mut Reader<&[u8]>) -> Result<String> {
    let mut out = String::new();
    let mut depth: usize = 1;
    while depth > 0 {
        let pos = reader.buffer_position();
        match reader.read_event().map_err(|err| xml_err(err, pos))? {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            Event::Text(text) => {
                let raw = std::str::from_utf8(&text).map_err(|err| xml_err(err, pos))?;
                out.push_str(raw);
            }
            Event::CData(cdata) => {
                let raw = std::str::from_utf8(&cdata).map_err(|err| xml_err(err, pos))?;
                out.push_str(raw);
            }
            Event::Eof => {
                return Err(Error::Xml(
                    "unexpected end of document inside <pkg:binaryData>".into(),
                ));
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Internal conversion stage helper.
fn parse_xml_data_child(
    reader: &mut Reader<&[u8]>,
    scope: &mut Vec<NsDecl>,
) -> Result<Option<Element>> {
    let mut stack: Vec<Element> = Vec::new();
    let mut marks: Vec<usize> = Vec::new();
    let mut first_root: Option<Element> = None;

    loop {
        let pos = reader.buffer_position();
        match reader.read_event().map_err(|err| xml_err(err, pos))? {
            Event::Eof => {
                return Err(Error::Xml(
                    "unexpected end of document inside <pkg:xmlData>".into(),
                ));
            }
            Event::Start(start) => {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(Error::Xml(format!(
                        "excessive depth in document: {MAX_XML_DEPTH} (byte offset {pos})"
                    )));
                }
                marks.push(scope.len());
                let element = element_from_start(&start, scope, pos)?;
                stack.push(element);
            }
            Event::Empty(empty) => {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(Error::Xml(format!(
                        "excessive depth in document: {MAX_XML_DEPTH} (byte offset {pos})"
                    )));
                }
                let mark = scope.len();
                let element = element_from_start(&empty, scope, pos)?;
                scope.truncate(mark);
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(Node::Element(element));
                } else if first_root.is_none() {
                    first_root = Some(element);
                }
            }
            Event::End(_) => {
                if let Some(element) = stack.pop() {
                    scope.truncate(marks.pop().unwrap_or(0));
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(Node::Element(element));
                    } else if first_root.is_none() {
                        first_root = Some(element);
                    }
                } else {
                    return Ok(first_root);
                }
            }
            Event::Text(text) => {
                let raw = std::str::from_utf8(&text).map_err(|err| xml_err(err, pos))?;
                let normalized = normalize_newlines(raw);
                let unescaped = quick_xml::escape::unescape(&normalized)
                    .map_err(|err| xml_err(err, pos))?
                    .into_owned();
                if let Some(parent) = stack.last_mut() {
                    push_text(parent, unescaped);
                }
            }
            Event::GeneralRef(entity_ref) => {
                let text = if let Some(ch) = entity_ref
                    .resolve_char_ref()
                    .map_err(|err| xml_err(err, pos))?
                {
                    ch.to_string()
                } else {
                    let name = entity_ref.decode().map_err(|err| xml_err(err, pos))?;
                    quick_xml::escape::resolve_xml_entity(&name)
                        .ok_or_else(|| xml_err(format!("unrecognized entity '&{name};'"), pos))?
                        .to_owned()
                };
                if let Some(parent) = stack.last_mut() {
                    push_text(parent, text);
                }
            }
            Event::CData(cdata) => {
                let raw = std::str::from_utf8(&cdata).map_err(|err| xml_err(err, pos))?;
                if let Some(parent) = stack.last_mut() {
                    push_text(parent, normalize_newlines(raw));
                }
            }
            Event::Comment(comment) => {
                if let Some(parent) = stack.last_mut() {
                    let raw = std::str::from_utf8(&comment).map_err(|err| xml_err(err, pos))?;
                    parent.children.push(Node::Comment(raw.to_owned()));
                }
            }
            Event::PI(pi_node) => {
                if let Some(parent) = stack.last_mut() {
                    let raw = std::str::from_utf8(&pi_node).map_err(|err| xml_err(err, pos))?;
                    parent.children.push(Node::Pi(raw.to_owned()));
                }
            }
            Event::Decl(_) | Event::DocType(_) => {}
        }
    }
}
