//! Diagnostics conversion stages.

use super::*;

/// Internal conversion stage helper.
pub(super) fn push_failure_diagnostic(
    diagnostics: &mut Vec<EquationDiagnostic>,
    eq_num: usize,
    xml_path: &str,
    detail: FailureDetail,
) {
    diagnostics.push(EquationDiagnostic {
        equation_index: eq_num,
        part_name: xml_path.to_owned(),
        stage: detail.stage.to_owned(),
        message: detail.error.to_string(),
        payload_kind: detail.payload_kind,
        text_payload: detail.text_payload,
        binary_payload: detail.binary_payload,
    });
}

/// Internal conversion stage helper.
pub(super) fn stage_for_ole_error(error: &Error) -> &'static str {
    match error {
        Error::InvalidOle(_) | Error::MissingPart(_) => "ole_lookup",
        Error::InvalidMtef(_) => "mtef_decode",
        Error::Xml(_) | Error::TooDeep => "omml_encode",
        _ => "ole_to_omml",
    }
}

/// Internal conversion stage helper.
pub(super) fn build_ole_failure_detail(
    ole_rid: Option<&str>,
    img_rids: &[String],
    lookup: &PartLookup<'_>,
    rel_map: &HashMap<String, String>,
    fallback_element: &Element,
    error: Error,
    stage: &'static str,
) -> FailureDetail {
    let ole_payload = ole_rid.and_then(|rid| {
        let part_path = rel_map.get(rid)?;
        let bytes = lookup.get(part_path)?;
        Some((part_basename(part_path, "ole.bin"), bytes.to_vec()))
    });
    let binary_payload = ole_payload.or_else(|| {
        img_rids.iter().find_map(|rid| {
            let part_path = rel_map.get(rid)?;
            let bytes = lookup.get(part_path)?;
            Some((part_basename(part_path, "equation.emf"), bytes.to_vec()))
        })
    });
    let (payload_kind, text_payload) = if binary_payload.is_none() {
        (
            Some("xml".to_owned()),
            Some(crate::xml::to_string(fallback_element)),
        )
    } else {
        (None, None)
    };
    FailureDetail {
        stage,
        error,
        payload_kind,
        text_payload,
        binary_payload,
    }
}

/// Internal conversion stage helper.
pub(super) fn build_metafile_failure_detail(
    stage: &'static str,
    target_path: &str,
    img_bytes: &[u8],
    error: Error,
) -> FailureDetail {
    FailureDetail {
        stage,
        error,
        payload_kind: None,
        text_payload: None,
        binary_payload: Some((
            part_basename(target_path, "equation.emf"),
            img_bytes.to_vec(),
        )),
    }
}

/// Internal conversion stage helper.
fn part_basename(part_path: &str, fallback: &str) -> String {
    part_path
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}
