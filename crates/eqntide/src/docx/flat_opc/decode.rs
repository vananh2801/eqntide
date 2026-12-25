//! Decode conversion stages.

use super::*;

/// Internal conversion stage helper.
fn all_text(element: &Element) -> String {
    let mut out = String::new();
    fn walk(node_el: &Element, out: &mut String) {
        for child in &node_el.children {
            match child {
                Node::Text(text) => out.push_str(text),
                Node::Element(el) => walk(el, out),
                _ => {}
            }
        }
    }
    walk(element, &mut out);
    out
}

/// Internal conversion stage helper.
fn parse_package_part(child: &Element) -> Option<(String, PartData)> {
    if !child.is(NS_PKG, "part") && !child.is(NS_PKG_LEGACY, "part") && child.local != "part" {
        return None;
    }
    let name = child
        .attrs
        .iter()
        .find(|attr| attr.local == "name")
        .map(|attr| attr.value.as_str())
        .or_else(|| child.attr(Some(NS_PKG), "name"))
        .or_else(|| child.attr(Some(NS_PKG_LEGACY), "name"))
        .or_else(|| child.attr(None, "name"))?;
    let norm_name = normalize_part_name(name).to_ascii_lowercase();
    if is_bloated_part_name(&norm_name) {
        return None;
    }
    let content_type = child
        .attrs
        .iter()
        .find(|attr| attr.local.eq_ignore_ascii_case("contenttype"))
        .map(|attr| attr.value.as_str())
        .or_else(|| child.attr(Some(NS_PKG), "contentType"))
        .or_else(|| child.attr(Some(NS_PKG_LEGACY), "contentType"))
        .or_else(|| child.attr(None, "contentType"))
        .unwrap_or("")
        .to_owned();
    let mut xml_data = None;
    let mut binary_data = None;
    for sub in child.elements() {
        if sub.local.eq_ignore_ascii_case("xmldata") {
            xml_data = sub.elements().next().cloned();
        } else if sub.local.eq_ignore_ascii_case("binarydata") {
            binary_data = base64_decode(&all_text(sub));
        }
    }
    Some((
        norm_name,
        PartData {
            content_type,
            xml_data,
            binary_data,
        },
    ))
}

/// Internal conversion stage helper.
fn decoded_from_metafile(data: &[u8]) -> Option<Result<DecodedMtef>> {
    let mtef = extract_mtef_from_emf(data).or_else(|| extract_mtef_from_wmf(data))?;
    try_mtef_to_decoded(&mtef).transpose()
}

/// Internal conversion stage helper.
fn decoded_from_binary(data: &[u8]) -> Option<Result<DecodedMtef>> {
    decoded_from_metafile(data).or_else(|| try_ole_to_decoded(data).transpose())
}

/// Internal conversion stage helper.
fn first_omml_math(root: &Element) -> Option<DecodedMtef> {
    root.iter().into_iter().find_map(|element| {
        (element.is(NS_M, "oMath") || element.local == "oMath")
            .then(|| omml_to_mathml(element).ok())
            .flatten()
            .map(|math| DecodedMtef {
                math,
                verified_source: None,
            })
    })
}

/// Internal conversion stage helper.
fn ole_math_in_document(
    document: &Element,
    parts: &HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
) -> Option<Result<DecodedMtef>> {
    document.iter().into_iter().find_map(|element| {
        let is_candidate = element.is(NS_O, "OLEObject")
            || element.local == "OLEObject"
            || element.is(NS_W, "object")
            || element.local == "object";
        if !is_candidate {
            return None;
        }
        let relationship_id = element
            .attr(Some(NS_R), "id")
            .or_else(|| {
                element
                    .attrs
                    .iter()
                    .find(|attr| attr.local == "id")
                    .map(|attr| attr.value.as_str())
            })
            .or_else(|| element.attr(None, "id"))?;
        try_ole_to_decoded(related_binary(parts, relationships, relationship_id)?).transpose()
    })
}

/// Internal conversion stage helper.
fn metafile_math_in_document(
    document: &Element,
    parts: &HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
) -> Option<Result<DecodedMtef>> {
    let ole = document.iter().into_iter().find_map(|element| {
        if element.local != "OLEObject" {
            return None;
        }
        let id = element
            .attr(Some(NS_R), "id")
            .or_else(|| element.attr(None, "id"))?;
        related_binary(parts, relationships, id)
    });
    collect_imagedata_rids(document)
        .into_iter()
        .find_map(|relationship_id| {
            let data = related_binary(parts, relationships, &relationship_id)?;
            let mtef = extract_mtef_from_emf(data).or_else(|| extract_mtef_from_wmf(data))?;
            let mtef = crate::ole::repair_legacy_metafile_mtef(mtef, ole);
            try_mtef_to_decoded(&mtef).transpose()
        })
}

/// Internal conversion stage helper.
fn document_mathtype_math(
    document: &Element,
    parts: &HashMap<String, PartData>,
) -> Option<Result<DecodedMtef>> {
    let relationships = document_relationships(parts);
    metafile_math_in_document(document, parts, &relationships)
        .or_else(|| ole_math_in_document(document, parts, &relationships))
}

/// Internal conversion stage helper.
fn fallback_binary_math(parts: &HashMap<String, PartData>) -> Option<Result<DecodedMtef>> {
    let binaries: Vec<_> = parts
        .values()
        .filter_map(|part| part.binary_data.as_deref())
        .collect();
    binaries
        .iter()
        .find_map(|data| decoded_from_metafile(data))
        .or_else(|| {
            binaries
                .iter()
                .find_map(|data| try_ole_to_decoded(data).transpose())
        })
}

/// Internal conversion stage helper.
fn fallback_xml_math(parts: &HashMap<String, PartData>) -> Option<DecodedMtef> {
    parts
        .values()
        .filter_map(|part| part.xml_data.as_ref())
        .find_map(first_omml_math)
}

/// Internal conversion stage helper.
pub(super) fn extract_from_package(
    pkg_el: &Element,
    kind: FlatOpcInputKind,
) -> Result<DecodedMtef> {
    let mut parts: HashMap<String, PartData> = HashMap::new();

    for child in pkg_el.elements() {
        if let Some((name, part)) = parse_package_part(child) {
            parts.insert(name, part);
        }
    }

    let document = find_package_part(&parts, "word/document.xml", "document.xml")
        .and_then(|part| part.xml_data.as_ref());

    let math = match kind {
        FlatOpcInputKind::Auto => document
            .and_then(|doc| {
                document_mathtype_math(doc, &parts).or_else(|| first_omml_math(doc).map(Ok))
            })
            .or_else(|| fallback_binary_math(&parts))
            .or_else(|| fallback_xml_math(&parts).map(Ok)),
        FlatOpcInputKind::Omml => document
            .and_then(first_omml_math)
            .or_else(|| fallback_xml_math(&parts))
            .map(Ok),
        FlatOpcInputKind::Mathtype => document
            .and_then(|doc| document_mathtype_math(doc, &parts))
            .or_else(|| fallback_binary_math(&parts)),
    };

    if let Some(math_node) = math {
        return math_node;
    }

    let msg = match kind {
        FlatOpcInputKind::Auto => {
            "no math equation (<m:oMath>, OLE bin, or MTEF image) found in Flat OPC package"
        }
        FlatOpcInputKind::Omml => "no OMML equation (<m:oMath>) found in Flat OPC package",
        FlatOpcInputKind::Mathtype => {
            "no MathType equation (OLE bin or MTEF image) found in Flat OPC package"
        }
    };
    Err(Error::Xml(msg.into()))
}

/// Internal conversion stage helper.
fn raw_snippet_binary_math(root: &Element) -> Option<Result<DecodedMtef>> {
    let mut binaries = Vec::new();
    for el in root.iter() {
        if el.local == "binData" || el.local == "binaryData" {
            if let Some(data) = base64_decode(all_text(el).trim()) {
                binaries.push(data);
            }
        } else {
            for child in &el.children {
                if let Node::Text(text) = child {
                    if text.trim().len() > 100 {
                        if let Some(data) = base64_decode(text.trim()) {
                            binaries.push(data);
                        }
                    }
                }
            }
        }
    }
    // The order of binary parts in a selection must not decide which copy wins.
    binaries
        .iter()
        .find_map(|data| decoded_from_metafile(data))
        .or_else(|| binaries.iter().find_map(|data| decoded_from_binary(data)))
}

/// Internal conversion stage helper.
pub(super) fn extract_from_raw_snippet(
    root: &Element,
    kind: FlatOpcInputKind,
) -> Result<DecodedMtef> {
    let math = match kind {
        FlatOpcInputKind::Auto => first_omml_math(root)
            .map(Ok)
            .or_else(|| raw_snippet_binary_math(root)),
        FlatOpcInputKind::Omml => first_omml_math(root).map(Ok),
        FlatOpcInputKind::Mathtype => raw_snippet_binary_math(root),
    };
    if let Some(math_node) = math {
        return math_node;
    }

    let msg = match kind {
        FlatOpcInputKind::Auto => {
            "no math equation (<m:oMath> or embedded MTEF) found in XML snippet"
        }
        FlatOpcInputKind::Omml => "no OMML equation (<m:oMath>) found in XML snippet",
        FlatOpcInputKind::Mathtype => {
            "no MathType equation (embedded MTEF or OLE) found in XML snippet"
        }
    };
    Err(Error::Xml(msg.into()))
}
