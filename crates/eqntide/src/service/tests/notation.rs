use crate::service::{convert_snippet, ArtifactKind, ConvertSnippetRequest};
use crate::{apply_symbol_notation, latex::parse_latex_to_mathml, SymbolNotation};
use std::io::{Cursor, Read};

fn extract_flat_opc_binary_part(flat_opc: &str, content_type: &str) -> Vec<u8> {
    const NS_PKG: &str = "http://schemas.microsoft.com/office/2006/xmlPackage";
    let root = crate::xml::parse(flat_opc.as_bytes()).unwrap();
    let part = root
        .iter()
        .into_iter()
        .find(|el| el.local == "part" && el.attr(Some(NS_PKG), "contentType") == Some(content_type))
        .unwrap_or_else(|| panic!("missing Flat OPC part with contentType={content_type}"));
    let data = part
        .iter()
        .into_iter()
        .find(|el| el.local == "binaryData")
        .unwrap();
    crate::base64_decode(&data.text().split_whitespace().collect::<String>()).unwrap()
}

#[test]
fn snippet_notation_renders_vietnamese_previews_and_keeps_canonical_omml_and_mtef() {
    let latex = r"\triangle ABC \sim \triangle DEF \quad AB \parallel CD";
    let canonical = parse_latex_to_mathml(latex).unwrap();
    let intl_math = apply_symbol_notation(&canonical, SymbolNotation::International);
    let vn_math = apply_symbol_notation(&canonical, SymbolNotation::Vietnamese);
    let canonical_mtef = crate::mtef::build_mtef(&crate::mathml_to_mtef_bytes(&canonical).unwrap());
    let intl_emf_with_mtef = crate::render_emf_with_mtef(&intl_math, 12.0, Some(&canonical_mtef))
        .unwrap()
        .emf;
    let vn_emf_with_mtef = crate::render_emf_with_mtef(&vn_math, 12.0, Some(&canonical_mtef))
        .unwrap()
        .emf;
    let intl_png = crate::render_preview(&intl_math, 12.0).unwrap().png;
    let vn_png = crate::render_preview(&vn_math, 12.0).unwrap().png;
    assert_ne!(intl_emf_with_mtef, vn_emf_with_mtef);
    assert_ne!(intl_png, vn_png);

    for notation in [SymbolNotation::International, SymbolNotation::Vietnamese] {
        let expected_emf_with_mtef = if notation == SymbolNotation::Vietnamese {
            &vn_emf_with_mtef
        } else {
            &intl_emf_with_mtef
        };
        let expected_png = if notation == SymbolNotation::Vietnamese {
            &vn_png
        } else {
            &intl_png
        };

        for target in [
            "omml",
            "flat_opc_omml",
            "mathtype",
            "flat_opc_mathtype",
            "picture",
            "pptx_omml",
            "emf",
            "emf_base64",
            "png",
            "png_base64",
            "latex",
            "mathml",
        ] {
            let response = convert_snippet(&ConvertSnippetRequest {
                data: latex.into(),
                from: "latex".into(),
                to: target.into(),
                font_pt: 12.0,
                symbol_notation: notation,
            })
            .unwrap();
            if let Some(latex) = &response.latex {
                assert_eq!(*latex, canonical.to_latex());
            }
            if let Some(mathml) = &response.mathml {
                assert_eq!(*mathml, canonical.to_xml());
            }
            match target {
                "omml" | "flat_opc_omml" | "pptx_omml" => {
                    assert!(!response.result.contains('∽'), "{target}");
                    assert!(!response.result.contains('⫽'), "{target}");
                    let decoded = crate::flat_opc_to_mathml(&response.result).unwrap();
                    assert!(decoded.to_xml().contains('∼'), "{target}");
                    assert!(decoded.to_xml().contains('∥'), "{target}");
                    assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target}");
                }
                "mathtype" | "flat_opc_mathtype" => {
                    let decoded = crate::flat_opc_to_mathml(&response.result).unwrap();
                    assert!(decoded.to_xml().contains('∼'), "{target}");
                    assert!(decoded.to_xml().contains('∥'), "{target}");
                    assert!(!decoded.to_xml().contains('∽'), "{target}");
                    assert!(!decoded.to_xml().contains('⫽'), "{target}");
                    assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target}");

                    let emf_bytes = extract_flat_opc_binary_part(&response.result, "image/x-emf");
                    assert_eq!(&emf_bytes, expected_emf_with_mtef, "{target} emf");
                    let mtef = crate::extract_mtef_from_emf(&emf_bytes).unwrap();
                    assert!(!mtef.windows(12).any(|win| win == b"Cambria Math"));
                    let mtef_decoded = crate::mtef_to_mathml(&mtef).unwrap();
                    assert!(mtef_decoded.to_xml().contains('∼'));
                    assert!(mtef_decoded.to_xml().contains('∥'));
                    assert_eq!(mtef_decoded.to_latex(), canonical.to_latex());
                }
                "latex" => assert_eq!(response.result, canonical.to_latex()),
                "mathml" => assert_eq!(response.result, canonical.to_xml()),
                "emf" | "emf_base64" => {
                    let emf_bytes = crate::base64_decode(&response.result).unwrap();
                    assert_eq!(&emf_bytes, expected_emf_with_mtef, "{target}");
                    let mtef = crate::extract_mtef_from_emf(&emf_bytes).unwrap();
                    assert!(!mtef.windows(12).any(|win| win == b"Cambria Math"));
                    let mtef_decoded = crate::mtef_to_mathml(&mtef).unwrap();
                    assert!(mtef_decoded.to_xml().contains('∼'), "{target} mtef");
                    assert!(mtef_decoded.to_xml().contains('∥'), "{target} mtef");
                    assert!(!mtef_decoded.to_xml().contains('∽'), "{target} mtef");
                    assert!(!mtef_decoded.to_xml().contains('⫽'), "{target} mtef");
                    assert_eq!(
                        mtef_decoded.to_latex(),
                        canonical.to_latex(),
                        "{target} mtef"
                    );
                }
                "png" | "png_base64" => assert_eq!(
                    crate::base64_decode(&response.result).unwrap(),
                    *expected_png
                ),
                _ => {}
            }
            for artifact in response.artifacts {
                match artifact.kind {
                    ArtifactKind::Emf => {
                        assert_eq!(&artifact.bytes, expected_emf_with_mtef, "{target} artifact");
                        let stream = crate::extract_mtef_from_emf(&artifact.bytes).unwrap();
                        assert!(!stream.windows(12).any(|win| win == b"Cambria Math"));
                        let decoded = crate::mtef_to_mathml(&stream).unwrap();
                        assert!(decoded.to_xml().contains('∼'));
                        assert!(decoded.to_xml().contains('∥'));
                        assert_eq!(decoded.to_latex(), canonical.to_latex());
                    }
                    ArtifactKind::Png => assert_eq!(&artifact.bytes, expected_png),
                    ArtifactKind::Pptx => {
                        let mut archive =
                            zip::ZipArchive::new(Cursor::new(&artifact.bytes)).unwrap();
                        let mut slide = String::new();
                        archive
                            .by_name("ppt/slides/slide1.xml")
                            .unwrap()
                            .read_to_string(&mut slide)
                            .unwrap();
                        assert!(slide.contains('∼'));
                        assert!(slide.contains('∥'));
                        assert!(!slide.contains('∽'));
                        assert!(!slide.contains('⫽'));
                    }
                }
            }
        }
    }
}

#[test]
fn document_service_renders_vietnamese_mathtype_preview_and_keeps_canonical_omml_and_mtef() {
    use crate::docx::{test_support::source_package, Options};
    use crate::service::{convert_document, ConvertDocumentRequest};
    let math = parse_latex_to_mathml(r"AB \parallel CD \sim EF").unwrap();
    let source = source_package(&crate::xml::to_string(
        &crate::mathml_to_omml(&math).unwrap(),
    ));
    let (ole_source, _) = crate::convert_bytes_with(&source, &Options::default()).unwrap();
    let directory = tempfile::tempdir().unwrap();

    let extract_geometry_emf = |path: &std::path::Path| -> Vec<u8> {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            if entry.name().unwrap().ends_with(".emf") {
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if let Some(stream) = crate::extract_mtef_from_emf(&bytes) {
                    if let Some(decoded) = crate::mtef_to_mathml(&stream) {
                        if decoded.to_latex().contains(r"\parallel") {
                            return bytes;
                        }
                    }
                }
            }
        }
        panic!("missing geometry emf in {}", path.display());
    };

    for (label, notation) in [
        ("intl", SymbolNotation::International),
        ("vn", SymbolNotation::Vietnamese),
    ] {
        for target in ["omml", "mathtype"] {
            let input = directory
                .path()
                .join(format!("input-{label}-{target}.docx"));
            let output = directory
                .path()
                .join(format!("output-{label}-{target}.docx"));
            std::fs::write(
                &input,
                if target == "omml" {
                    &ole_source
                } else {
                    &source
                },
            )
            .unwrap();
            let response = convert_document(&ConvertDocumentRequest {
                input_path: input.to_string_lossy().into_owned(),
                output_path: Some(output.to_string_lossy().into_owned()),
                target: target.into(),
                symbol_notation: notation,
                ..Default::default()
            })
            .unwrap();
            assert_eq!(response.converted, 1);
            let mut archive = zip::ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
            let mut found = false;
            for index in 0..archive.len() {
                let mut entry = archive.by_index(index).unwrap();
                if entry.name().unwrap().ends_with(".bin") && target == "mathtype" {
                    let mut bytes = Vec::new();
                    entry.read_to_end(&mut bytes).unwrap();
                    assert!(!bytes.windows(12).any(|win| win == b"Cambria Math"));
                    if let Some(decoded) = crate::mtef::decode::ole_to_mathml(&bytes) {
                        if decoded.to_latex().contains(r"\parallel") {
                            let xml = decoded.to_xml();
                            assert!(xml.contains('∥') && xml.contains('∼'), "{label}: {xml}");
                            assert!(!xml.contains('⫽') && !xml.contains('∽'), "{label}: {xml}");
                            found = true;
                        }
                    }
                } else if entry.name().unwrap() == "word/document.xml" && target == "omml" {
                    let mut xml = String::new();
                    entry.read_to_string(&mut xml).unwrap();
                    assert!(xml.contains('∥') && xml.contains('∼'), "{label}: {xml}");
                    assert!(!xml.contains('⫽') && !xml.contains('∽'), "{label}: {xml}");
                    found = true;
                }
            }
            assert!(found, "{label}/{target}");
        }
    }

    let intl_emf = extract_geometry_emf(&directory.path().join("output-intl-mathtype.docx"));
    let vn_emf = extract_geometry_emf(&directory.path().join("output-vn-mathtype.docx"));
    assert_ne!(intl_emf, vn_emf);
    assert_eq!(
        crate::extract_mtef_from_emf(&intl_emf).unwrap(),
        crate::extract_mtef_from_emf(&vn_emf).unwrap()
    );
}

#[test]
fn toggle_tex_decodes_both_canonical_and_legacy_vietnamese_exports_to_canonical_latex() {
    let canonical =
        parse_latex_to_mathml(r"\triangle ABC \sim \triangle DEF \quad AB \parallel CD")
            .unwrap()
            .to_latex();
    let exported_omml = convert_snippet(&ConvertSnippetRequest {
        data: canonical.as_str().into(),
        from: "latex".into(),
        to: "omml".into(),
        font_pt: 12.0,
        symbol_notation: SymbolNotation::Vietnamese,
    })
    .unwrap()
    .result;
    assert!(exported_omml.contains('∼'));
    assert!(exported_omml.contains('∥'));
    assert!(exported_omml.contains('△'));
    assert!(!exported_omml.contains('∽'));
    assert!(!exported_omml.contains('⫽'));

    let exported_mathtype = convert_snippet(&ConvertSnippetRequest {
        data: canonical.as_str().into(),
        from: "latex".into(),
        to: "flat_opc_mathtype".into(),
        font_pt: 12.0,
        symbol_notation: SymbolNotation::Vietnamese,
    })
    .unwrap()
    .result;

    let legacy_vn_omml = exported_omml.replace('∼', "∽").replace('∥', "⫽");

    for (from_format, payload) in [
        ("omml", exported_omml.as_str()),
        ("omml", legacy_vn_omml.as_str()),
        ("flat_opc_mathtype", exported_mathtype.as_str()),
    ] {
        for active_notation in [SymbolNotation::International, SymbolNotation::Vietnamese] {
            let decoded_latex = convert_snippet(&ConvertSnippetRequest {
                data: payload.into(),
                from: from_format.into(),
                to: "latex".into(),
                font_pt: 12.0,
                symbol_notation: active_notation,
            })
            .unwrap()
            .result;
            assert_eq!(
                decoded_latex, canonical,
                "{from_format} under {active_notation:?}"
            );
        }
    }
}
