use crate::service::{
    self, ConvertDocumentRequest, ConvertSnippetRequest, DocumentTarget, ServiceErrorKind,
};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn document_xml(path: &Path) -> String {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

#[test]
fn document_contract_preserves_math_font_and_mathtype_policies() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("mixed.docx");
    std::fs::write(&input, crate::docx::test_support::mixed_document()).unwrap();
    let output = directory.path().join("omml.docx");
    let request = ConvertDocumentRequest {
        input_path: input.to_string_lossy().into_owned(),
        output_path: Some(output.to_string_lossy().into_owned()),
        target: DocumentTarget::Omml,
        math_font: Some("STIX Two Math".into()),
        ..Default::default()
    };
    assert_eq!(service::convert_document(&request).unwrap().converted, 2);
    assert!(document_xml(&output).contains("STIX Two Math"));

    let output = directory.path().join("mathtype.docx");
    let request = ConvertDocumentRequest {
        output_path: Some(output.to_string_lossy().into_owned()),
        target: DocumentTarget::Mathtype,
        embed_mode: crate::EmbedMode::OmmlFallback,
        retypeset_modern: false,
        ..request
    };
    let result = service::convert_document(&request).unwrap();
    assert_eq!(result.converted, 2);
    assert_eq!(result.errors, 0);
    assert!(document_xml(&output).contains("AlternateContent"));
}

#[test]
fn document_failures_distinguish_missing_cancelled_and_execution_errors() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.docx");
    let request = ConvertDocumentRequest {
        input_path: input.to_string_lossy().into_owned(),
        target: DocumentTarget::Omml,
        ..Default::default()
    };
    assert_eq!(
        service::convert_document(&request).unwrap_err().kind,
        ServiceErrorKind::NotFound
    );
    std::fs::write(&input, crate::docx::test_support::mixed_document()).unwrap();
    let stop = AtomicBool::new(true);
    assert_eq!(
        service::convert_document_with_cancel(&request, Some(&stop))
            .unwrap_err()
            .kind,
        ServiceErrorKind::Cancelled
    );

    let invalid = directory.path().join("directory.docx");
    std::fs::create_dir(&invalid).unwrap();
    let request = ConvertDocumentRequest {
        input_path: invalid.to_string_lossy().into_owned(),
        ..request
    };
    assert_eq!(
        service::convert_document(&request).unwrap_err().kind,
        ServiceErrorKind::Execution
    );
}

#[test]
fn format_hints_retain_autodetection_and_distinct_invalid_or_unsupported_errors() {
    let request = ConvertSnippetRequest {
        symbol_notation: Default::default(),
        data: "<math><mi>x</mi></math>".into(),
        from: "unrecognized_hint".into(),
        to: "latex".into(),
        font_pt: 12.0,
    };
    assert_eq!(service::convert_snippet(&request).unwrap().result, "x");
    let invalid = ConvertSnippetRequest {
        font_pt: f32::NAN,
        ..request
    };
    assert_eq!(
        service::convert_snippet(&invalid).unwrap_err().kind,
        ServiceErrorKind::InvalidInput
    );
    let unsupported = ConvertSnippetRequest {
        symbol_notation: Default::default(),
        data: r"\enclose{longdiv}{144}".into(),
        from: "latex".into(),
        to: "omml".into(),
        font_pt: 12.0,
    };
    assert_eq!(
        service::convert_snippet(&unsupported).unwrap_err().kind,
        ServiceErrorKind::Unsupported
    );
}

#[test]
fn direct_picture_conversion_returns_encoded_content_for_the_caller() {
    let request = ConvertSnippetRequest {
        symbol_notation: Default::default(),
        data: "x+1".into(),
        from: "latex".into(),
        to: "picture".into(),
        font_pt: 12.0,
    };
    let output = service::convert_snippet(&request).unwrap();
    assert_eq!(output.artifacts.len(), 2);
    let emf = output
        .artifacts
        .iter()
        .find(|artifact| artifact.kind == service::ArtifactKind::Emf)
        .unwrap();
    let png = output
        .artifacts
        .iter()
        .find(|artifact| artifact.kind == service::ArtifactKind::Png)
        .unwrap();
    assert_eq!(&emf.bytes[40..44], b" EMF");
    assert!(png.bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(!emf.best_effort);
    assert!(!png.best_effort);
    assert!(output.width_pt.unwrap() > 0.0);
    assert!(output.mathml.unwrap().contains("<math"));
    assert!(output.result.is_empty());
}

#[test]
fn conversion_contracts_default_to_textbook_notation() {
    assert_eq!(
        crate::SymbolNotation::default(),
        crate::SymbolNotation::Textbook
    );
    assert_eq!(
        ConvertSnippetRequest::default().symbol_notation,
        crate::SymbolNotation::Textbook
    );
    assert_eq!(
        ConvertDocumentRequest::default().symbol_notation,
        crate::SymbolNotation::Textbook
    );
    assert_eq!(
        crate::docx::Options::default().symbol_notation,
        crate::SymbolNotation::Textbook
    );
}
