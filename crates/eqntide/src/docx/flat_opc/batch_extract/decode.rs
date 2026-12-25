//! Decode conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn collect_omaths_in_order<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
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

/// Internal conversion stage helper.
pub(super) fn collect_inline_shapes_in_order<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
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

/// Internal conversion stage helper.
pub(super) fn decode_omath_container(omml_el: &Element) -> FlatOpcExtractedItem {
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

/// Internal conversion stage helper.
pub(super) fn decode_inline_shape_container(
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
        if let Some(result) = crate::mtef::decode::try_mtef_to_decoded(&repaired_mtef).transpose() {
            return decoded_binary(result, || {
                FlatOpcDiagnosticPayload::Binary(
                    metafile_filename(part_name, &part.content_type, img_bytes),
                    img_bytes.to_vec(),
                )
            });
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
        if let Some(result) = crate::mtef::decode::try_ole_to_decoded(bytes).transpose() {
            return decoded_binary(result, || {
                FlatOpcDiagnosticPayload::Binary("ole.bin".to_owned(), bytes.to_vec())
            });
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

fn decoded_binary(
    result: crate::Result<crate::mtef::decode::DecodedMtef>,
    payload: impl FnOnce() -> FlatOpcDiagnosticPayload,
) -> FlatOpcExtractedItem {
    match result {
        Ok(decoded) => FlatOpcExtractedItem {
            is_equation: true,
            ok: true,
            latex: Some(
                decoded
                    .verified_source
                    .unwrap_or_else(|| decoded.math.to_latex()),
            ),
            error: None,
            diagnostic_payload: None,
        },
        Err(error) => FlatOpcExtractedItem {
            is_equation: true,
            ok: false,
            latex: None,
            error: Some(error.to_string()),
            diagnostic_payload: Some(payload()),
        },
    }
}
