//! Streaming bulk Flat OPC equation extractor for document-order batch conversion.

use std::borrow::Cow;
use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::mtef::decode::{mtef_to_mathml, ole_to_mathml};
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf};
use crate::omml::decode::{omml_to_mathml, NS_M};
use crate::xml::{self, intern_ns, intern_prefix, Attr, Element, Node, XML_NS};

use super::super::consts::{NS_MC, NS_O, NS_W};
use super::super::to_omml::{collect_imagedata_rids, get_r_attr};
use super::{
    base64_decode, document_relationships, find_package_part, is_bloated_part_name,
    normalize_part_name, related_binary, FlatOpcBatchExtractOutcome, FlatOpcDiagnosticPayload,
    FlatOpcExtractedItem, FlatOpcTargetKind, PartData, NS_PKG, NS_PKG_LEGACY,
};

const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const MAX_XML_DEPTH: usize = 256;

type NsDecl = (Option<Cow<'static, str>>, Cow<'static, str>);

/// Extract and decode all equations or inline shape containers from a multi-equation
/// Flat OPC (`<pkg:package>`) document in exact document order.
///
/// Skips bloated non-content parts (`styles.xml`, `theme/*`, `docProps/*`, `customXml/*`, etc.)
/// while streaming the package, checks `expected_count` before decoding, and decodes matched
/// containers in parallel via Rayon.
pub fn extract_flat_opc_equations_in_order(
    xml_str: &str,
    target_kind: FlatOpcTargetKind,
    expected_count: Option<usize>,
) -> Result<FlatOpcBatchExtractOutcome> {
    let skip_binaries = target_kind == FlatOpcTargetKind::OMaths;
    let parts = parse_flat_opc_package_parts(xml_str, skip_binaries)?;
    let document = find_package_part(&parts, "word/document.xml", "document.xml")
        .and_then(|part| part.xml_data.as_ref())
        .ok_or_else(|| Error::Xml("missing word/document.xml in Flat OPC package".into()))?;

    let mut containers: Vec<&Element> = Vec::new();
    match target_kind {
        FlatOpcTargetKind::OMaths => collect_omaths_in_order(document, &mut containers),
        FlatOpcTargetKind::InlineShapes => {
            collect_inline_shapes_in_order(document, &mut containers)
        }
    }

    let extracted_count = containers.len();
    if expected_count.is_some_and(|expected| expected != extracted_count) {
        return Ok(FlatOpcBatchExtractOutcome::Mismatch { extracted_count });
    }

    let items = match target_kind {
        FlatOpcTargetKind::OMaths => {
            if containers.len() <= 1 {
                containers.into_iter().map(decode_omath_container).collect()
            } else {
                containers
                    .par_iter()
                    .map(|container| decode_omath_container(container))
                    .collect()
            }
        }
        FlatOpcTargetKind::InlineShapes => {
            let relationships = document_relationships(&parts);
            if containers.len() <= 1 {
                containers
                    .into_iter()
                    .map(|container| {
                        decode_inline_shape_container(container, &parts, &relationships)
                    })
                    .collect()
            } else {
                containers
                    .par_iter()
                    .map(|container| {
                        decode_inline_shape_container(container, &parts, &relationships)
                    })
                    .collect()
            }
        }
    };

    Ok(FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    })
}

fn parse_flat_opc_package_parts(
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

fn collect_omaths_in_order<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.is(NS_MC, "AlternateContent") || child.local == "AlternateContent" {
            if let Some(branch) = alternate_content_branch(child) {
                collect_omaths_in_order(branch, out);
            }
            continue;
        }
        if child.is(NS_M, "oMath") || child.local == "oMath" {
            out.push(child);
            continue;
        }
        collect_omaths_in_order(child, out);
    }
}

fn collect_inline_shapes_in_order<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        if child.is(NS_MC, "AlternateContent") || child.local == "AlternateContent" {
            if let Some(branch) = alternate_content_branch(child) {
                collect_inline_shapes_in_order(branch, out);
            }
            continue;
        }
        if child.is(NS_W, "object") || child.local == "object" {
            out.push(child);
            continue;
        }
        if child.is(NS_W, "pict") || child.local == "pict" {
            out.push(child);
            continue;
        }
        if child.is(NS_W, "drawing") || child.local == "drawing" {
            if drawing_has_inline(child) {
                out.push(child);
            }
            continue;
        }
        collect_inline_shapes_in_order(child, out);
    }
}

fn decode_omath_container(omml_el: &Element) -> FlatOpcExtractedItem {
    match omml_to_mathml(omml_el) {
        Ok(math) => FlatOpcExtractedItem {
            is_equation: true,
            ok: true,
            latex: Some(math.to_latex()),
            error: None,
            diagnostic_payload: None,
        },
        Err(err) => FlatOpcExtractedItem {
            is_equation: true,
            ok: false,
            latex: None,
            error: Some(format!("failed to decode OMML equation: {err}")),
            diagnostic_payload: Some(FlatOpcDiagnosticPayload::Text(
                "omml".into(),
                xml::to_string(omml_el),
            )),
        },
    }
}

fn decode_inline_shape_container(
    container: &Element,
    parts: &HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
) -> FlatOpcExtractedItem {
    let ole_el = container
        .iter()
        .into_iter()
        .find(|el| el.is(NS_O, "OLEObject") || el.local == "OLEObject");
    let prog_id_is_equation = ole_el
        .and_then(|el| part_attr(el, "progid"))
        .is_some_and(is_equation_ole_prog_id);
    let ole_bytes = ole_el
        .and_then(|el| get_r_attr(el, "id"))
        .and_then(|rid| related_binary(parts, relationships, rid));

    let img_rids = collect_imagedata_rids(container);
    let has_alt_marker = has_eqntide_alt_text(container);

    let mut saw_metafile_mtef = false;
    let mut first_metafile_failure: Option<(String, Vec<u8>, String)> = None;
    let mut fallback_metafile_bytes: Option<(String, Vec<u8>)> = None;

    for rid in &img_rids {
        let Some((part_name, part)) = related_part(parts, relationships, rid) else {
            continue;
        };
        let Some(img_bytes) = part.binary_data.as_deref() else {
            continue;
        };
        if is_raster_only_image(part_name, &part.content_type) {
            continue;
        }
        if fallback_metafile_bytes.is_none()
            && (part_name.ends_with(".emf")
                || part_name.ends_with(".wmf")
                || part.content_type.to_ascii_lowercase().contains("emf")
                || part.content_type.to_ascii_lowercase().contains("wmf"))
        {
            fallback_metafile_bytes = Some((
                metafile_filename(part_name, &part.content_type, img_bytes),
                img_bytes.to_vec(),
            ));
        }
        let Some(raw_mtef) = extract_metafile_mtef(part_name, &part.content_type, img_bytes) else {
            continue;
        };
        saw_metafile_mtef = true;
        let repaired_mtef = crate::ole::repair_legacy_metafile_mtef(raw_mtef, ole_bytes);
        if let Some(math) = mtef_to_mathml(&repaired_mtef) {
            return FlatOpcExtractedItem {
                is_equation: true,
                ok: true,
                latex: Some(math.to_latex()),
                error: None,
                diagnostic_payload: None,
            };
        }
        if first_metafile_failure.is_none() {
            first_metafile_failure = Some((
                metafile_filename(part_name, &part.content_type, img_bytes),
                img_bytes.to_vec(),
                "failed to decode MTEF from preview metafile".to_owned(),
            ));
        }
    }

    if let Some(bytes) = ole_bytes {
        if let Some(math) = ole_to_mathml(bytes) {
            return FlatOpcExtractedItem {
                is_equation: true,
                ok: true,
                latex: Some(math.to_latex()),
                error: None,
                diagnostic_payload: None,
            };
        }
    }

    if !(prog_id_is_equation || has_alt_marker || saw_metafile_mtef) {
        return FlatOpcExtractedItem {
            is_equation: false,
            ok: false,
            latex: None,
            error: None,
            diagnostic_payload: None,
        };
    }

    let (error_msg, diagnostic_payload) = if let Some(bytes) = ole_bytes {
        (
            "failed to decode MathType OLE MTEF stream".to_owned(),
            FlatOpcDiagnosticPayload::Binary("ole.bin".to_owned(), bytes.to_vec()),
        )
    } else if let Some((filename, bytes, msg)) = first_metafile_failure {
        (msg, FlatOpcDiagnosticPayload::Binary(filename, bytes))
    } else if let Some((filename, bytes)) = fallback_metafile_bytes {
        (
            "missing or unreadable MTEF payload in equation metafile".to_owned(),
            FlatOpcDiagnosticPayload::Binary(filename, bytes),
        )
    } else {
        (
            "missing or unreadable equation binary payload".to_owned(),
            FlatOpcDiagnosticPayload::Text("xml".to_owned(), xml::to_string(container)),
        )
    };

    FlatOpcExtractedItem {
        is_equation: true,
        ok: false,
        latex: None,
        error: Some(error_msg),
        diagnostic_payload: Some(diagnostic_payload),
    }
}

fn part_attr<'a>(element: &'a Element, local_lower: &str) -> Option<&'a str> {
    element
        .attrs
        .iter()
        .find(|attr| attr.local.eq_ignore_ascii_case(local_lower))
        .map(|attr| attr.value.as_str())
}

fn xml_err(err: impl std::fmt::Display, pos: u64) -> Error {
    Error::Xml(format!("{err} (byte offset {pos})"))
}

fn normalize_newlines(input: &str) -> String {
    if !input.contains('\r') {
        return input.to_owned();
    }
    input.replace("\r\n", "\n").replace('\r', "\n")
}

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

fn lookup_for_parse(scope: &[NsDecl], prefix: Option<&str>) -> Option<Cow<'static, str>> {
    lookup_in_scope(scope, prefix).or_else(|| prefix.and_then(default_known_ns).map(Cow::Borrowed))
}

fn split_qname(qname: &str) -> (Option<&str>, &str) {
    match qname.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, qname),
    }
}

fn element_from_start(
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

fn alternate_content_branch(alt: &Element) -> Option<&Element> {
    alt.elements()
        .find(|child| child.is(NS_MC, "Choice") || child.local == "Choice")
        .or_else(|| {
            alt.elements()
                .find(|child| child.is(NS_MC, "Fallback") || child.local == "Fallback")
        })
}

fn drawing_has_inline(drawing: &Element) -> bool {
    for child in drawing.elements() {
        if child.is(NS_WP, "inline") || child.local == "inline" {
            return true;
        }
        if child.is(NS_MC, "AlternateContent") || child.local == "AlternateContent" {
            if let Some(branch) = alternate_content_branch(child) {
                if drawing_has_inline(branch) {
                    return true;
                }
            }
        }
    }
    false
}

fn is_equation_ole_prog_id(prog_id: &str) -> bool {
    let trimmed = prog_id.trim();
    trimmed
        .get(..9)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("equation."))
        || trimmed
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("mathtype"))
}

fn has_eqntide_alt_text(container: &Element) -> bool {
    container.iter().into_iter().any(|element| {
        element.attrs.iter().any(|attr| {
            matches!(attr.local.as_str(), "alt" | "descr" | "title")
                && attr.value.to_ascii_lowercase().contains("eqntide equation")
        })
    })
}

fn related_part<'a>(
    parts: &'a HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
    relationship_id: &str,
) -> Option<(&'a str, &'a PartData)> {
    let target = relationships.get(relationship_id)?;
    let name = normalize_part_name(target).to_ascii_lowercase();
    parts
        .get_key_value(&name)
        .map(|(part_name, part)| (part_name.as_str(), part))
}

fn is_raster_only_image(part_name: &str, content_type: &str) -> bool {
    let lower_ct = content_type.to_ascii_lowercase();
    if lower_ct.contains("emf") || lower_ct.contains("wmf") {
        return false;
    }
    let lower_name = part_name.to_ascii_lowercase();
    lower_name.ends_with(".png")
        || lower_name.ends_with(".jpg")
        || lower_name.ends_with(".jpeg")
        || lower_name.ends_with(".gif")
        || lower_name.ends_with(".bmp")
        || lower_name.ends_with(".webp")
        || lower_name.ends_with(".tif")
        || lower_name.ends_with(".tiff")
}

fn extract_metafile_mtef(part_name: &str, content_type: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let lower_name = part_name.to_ascii_lowercase();
    let lower_ct = content_type.to_ascii_lowercase();
    if lower_name.ends_with(".wmf") || lower_ct.contains("wmf") {
        extract_mtef_from_wmf(bytes).or_else(|| extract_mtef_from_emf(bytes))
    } else {
        extract_mtef_from_emf(bytes).or_else(|| extract_mtef_from_wmf(bytes))
    }
}

fn metafile_filename(part_name: &str, content_type: &str, bytes: &[u8]) -> String {
    let lower_name = part_name.to_ascii_lowercase();
    let lower_ct = content_type.to_ascii_lowercase();
    if lower_name.ends_with(".wmf")
        || lower_ct.contains("wmf")
        || bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A])
    {
        "equation.wmf".to_owned()
    } else {
        "equation.emf".to_owned()
    }
}
