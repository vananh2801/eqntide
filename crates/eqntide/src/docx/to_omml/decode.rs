//! Decode conversion stages.

use super::*;

// ── Decoding & Conversion Helpers ────────────────────────────────────────────

/// Return whether `prog_id` identifies a MathType or legacy Equation Editor OLE object.
pub(crate) fn is_mathtype_prog_id(prog_id: &str) -> bool {
    matches!(prog_id, "Equation.DSMT4" | "Equation.3" | "Equation.2")
        || prog_id.starts_with("Equation.DSMT")
}

/// Return whether an XML element is an `o:OLEObject` with a MathType `ProgID`.
pub(crate) fn is_mathtype_ole_element(element: &Element) -> bool {
    (element.is(NS_O, "OLEObject") || element.local == "OLEObject")
        && element
            .attr(None, "ProgID")
            .is_some_and(is_mathtype_prog_id)
}

/// Read an attribute in the OOXML relationships namespace (`r:`) or without namespace.
pub(crate) fn get_r_attr<'a>(element: &'a Element, local: &str) -> Option<&'a str> {
    element
        .attr(Some(NS_R), local)
        .or_else(|| element.attr(None, local))
}

/// Find every MathType `o:OLEObject` descendant within `element`.
pub(crate) fn find_mathtype_ole_in_subtree(element: &Element) -> Vec<&Element> {
    element
        .iter()
        .into_iter()
        .filter(|child| is_mathtype_ole_element(child))
        .collect()
}

/// Collect relationship IDs referenced by VML `<v:imagedata>` or DrawingML `<a:blip>` elements.
pub(crate) fn collect_imagedata_rids(element: &Element) -> Vec<String> {
    let mut out = Vec::new();
    for descendant in element.iter() {
        if descendant.is(NS_V, "imagedata") || descendant.local == "imagedata" {
            if let Some(rid) = get_r_attr(descendant, "id") {
                out.push(rid.to_owned());
            }
        } else if descendant.is(NS_A, "blip") || descendant.local == "blip" {
            if let Some(rid) = get_r_attr(descendant, "embed") {
                out.push(rid.to_owned());
            }
        }
    }
    out
}

/// Decode MTEF embedded inside an equation's preview metafile, repairing legacy streams if needed.
pub(crate) fn preferred_metafile_math(
    image_ids: &[String],
    ole_id: &str,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) -> Result<Option<MathNode>> {
    Ok(preferred_metafile_decoded(image_ids, ole_id, lookup, rel_map)?.map(|decoded| decoded.math))
}

/// Decode MTEF embedded inside an equation's preview metafile together with any independently
/// verified `TeX Input Language` source, repairing legacy streams if needed.
pub(crate) fn preferred_metafile_decoded(
    image_ids: &[String],
    ole_id: &str,
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) -> Result<Option<DecodedMtef>> {
    image_ids
        .iter()
        .find_map(|id| {
            let path = rel_map.get(id)?;
            let ole = rel_map
                .get(ole_id)
                .and_then(|ole_path| lookup.get(ole_path));
            let mtef = crate::ole::repair_legacy_metafile_mtef(
                mtef_from_metafile(path, lookup.get(path)?)?,
                ole,
            );
            try_mtef_to_decoded(&mtef).transpose()
        })
        .transpose()
}

/// Internal conversion stage helper.
pub(super) fn convert_ole_rid_to_omml_checked(
    rid: &str,
    image_ids: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    options: &ToOmmlOptions,
) -> Result<OmmlConvertOutcome> {
    let mathml = decode_ole_rid_to_mathml(rid, image_ids, lookup, rel_map)?;
    convert_mathml_to_omml_checked(&mathml, options)
}

/// Internal conversion stage helper.
fn decode_ole_rid_to_mathml(
    rid: &str,
    image_ids: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
) -> Result<MathNode> {
    if let Some(math) = preferred_metafile_math(image_ids, rid, lookup, rel_map)? {
        return Ok(math);
    }
    let target_path = rel_map
        .get(rid)
        .ok_or_else(|| Error::InvalidOle(format!("missing relationship target for {rid}")))?;
    let ole_bytes = lookup
        .get(target_path)
        .ok_or_else(|| Error::MissingPart(target_path.clone()))?;
    try_ole_to_mathml(ole_bytes)?
        .ok_or_else(|| Error::InvalidMtef(format!("failed to decode MTEF from {target_path}")))
}

/// Internal conversion stage helper.
pub(super) fn convert_mathml_to_omml_checked(
    mathml: &MathNode,
    options: &ToOmmlOptions,
) -> Result<OmmlConvertOutcome> {
    if let Some(reason) = crate::omml::check_omml_unsupported(mathml) {
        return Ok(OmmlConvertOutcome::Skipped(reason));
    }
    let canonical = crate::apply_symbol_notation(mathml, crate::SymbolNotation::Ams);
    let mut omml = mathml_to_omml(&canonical)?;
    if let Some(ref font) = options.math_font {
        apply_math_font(&mut omml, font);
    }
    if let Some(font_pt) = options.font_pt {
        apply_math_font_size(&mut omml, font_pt);
    }
    Ok(OmmlConvertOutcome::Converted(omml))
}

/// Internal conversion stage helper.
pub(super) fn mtef_from_metafile(path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    if path.to_ascii_lowercase().ends_with(".wmf") {
        extract_mtef_from_wmf(bytes).or_else(|| extract_mtef_from_emf(bytes))
    } else if path.to_ascii_lowercase().ends_with(".emf") {
        extract_mtef_from_emf(bytes).or_else(|| extract_mtef_from_wmf(bytes))
    } else {
        None
    }
}
