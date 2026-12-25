use super::*;

mod contracts;
mod notation;
mod source_fidelity;

#[test]
fn document_conversion_rejects_every_obsolete_alias_with_400() {
    for target in [
        "upgrade_omml",
        "upgrade_mathtype",
        "legacy_to_omml",
        "legacy_to_mathtype",
        "upgrade_modern_omml",
        "upgrade_modern_mathtype",
        "mathtype_to_omml",
        "omml_to_mathtype",
    ] {
        let request = ConvertDocumentRequest {
            input_path: "missing.docx".into(),
            output_path: None,
            target: target.into(),
            preview: PreviewFormat::Emf,
            font_pt: Some(12.0),
            ..Default::default()
        };
        let error = convert_document(&request).unwrap_err();
        assert_eq!(
            error.kind,
            crate::service::ServiceErrorKind::InvalidInput,
            "{target}"
        );
        assert!(error.message.contains("unknown document target"), "{error}");
    }
}

#[test]
fn document_conversion_canonical_targets_normalize_mixed_documents() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("mixed.docx");
    std::fs::write(&source, crate::docx::test_support::mixed_document()).unwrap();
    for (target, expected) in [("omml", 2), ("mathtype", 3)] {
        let request = ConvertDocumentRequest {
            input_path: source.to_string_lossy().into_owned(),
            output_path: Some(
                temp.path()
                    .join(format!("{target}.docx"))
                    .to_string_lossy()
                    .into_owned(),
            ),
            target: target.into(),
            preview: PreviewFormat::Emf,
            font_pt: None,
            ..Default::default()
        };
        let (response, diagnostics) =
            convert_document_with_cancel_and_diagnostics(&request, None).unwrap();
        assert_eq!(response.found, expected);
        assert_eq!(response.converted, expected);
        assert_eq!(response.errors, 0);
        assert!(diagnostics.is_empty());
    }
}

#[test]
fn both_document_targets_return_legacy_binary_diagnostics() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("legacy.docx");
    std::fs::write(
        &source,
        crate::docx::test_support::corrupt_legacy_document(),
    )
    .unwrap();
    for target in ["omml", "mathtype"] {
        let request = ConvertDocumentRequest {
            input_path: source.to_string_lossy().into_owned(),
            output_path: Some(
                temp.path()
                    .join(format!("{target}.docx"))
                    .to_string_lossy()
                    .into_owned(),
            ),
            target: target.into(),
            preview: PreviewFormat::Emf,
            font_pt: None,
            ..Default::default()
        };
        let (response, diagnostics) =
            convert_document_with_cancel_and_diagnostics(&request, None).unwrap();
        assert_eq!(response.errors, 1);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].binary_payload.as_ref().unwrap().1,
            b"CORRUPT-LEGACY"
        );
    }
}

#[test]
fn document_font_size_contract_and_validation() {
    let request = ConvertDocumentRequest {
        input_path: "missing.docx".into(),
        ..Default::default()
    };
    assert_eq!(request.font_pt, None);
    for invalid in [0.0, f32::NAN, f32::INFINITY] {
        let error = convert_document(&ConvertDocumentRequest {
            font_pt: Some(invalid),
            ..request.clone()
        })
        .unwrap_err();
        assert_eq!(error.kind, ServiceErrorKind::InvalidInput);
        assert!(error.message.contains("font_pt"));
    }
}
