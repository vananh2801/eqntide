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
fn snippet_notation_renders_textbook_previews_and_keeps_canonical_omml_and_mtef() {
    for formula in [
        r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD",
        r"a \backsim b",
        r"a \parallel b",
        r"a \sim b",
    ] {
        let has_backsim = formula.contains(r"\backsim");
        let has_parallel = formula.contains(r"\parallel");
        let changes_preview = has_backsim || has_parallel;
        let relation = if has_backsim {
            '∽'
        } else if has_parallel {
            '∥'
        } else {
            '∼'
        };
        let other_relation = if has_backsim { '∼' } else { '∽' };

        let latex = formula;
        let canonical = parse_latex_to_mathml(latex).unwrap();
        let ams_math = apply_symbol_notation(&canonical, SymbolNotation::Ams);
        let textbook_math = apply_symbol_notation(&canonical, SymbolNotation::Textbook);
        let mtef_body = crate::mathml_to_mtef_bytes(&canonical).unwrap();
        let verified_source = crate::mtef::select_tex_source(Some(latex), &canonical);
        let canonical_mtef = crate::mtef::build_mtef_with_source(
            &mtef_body,
            SymbolNotation::Textbook,
            verified_source.as_deref(),
        );
        let ams_mtef = crate::mtef::build_mtef_with_source(
            &mtef_body,
            SymbolNotation::Ams,
            verified_source.as_deref(),
        );
        let ams_emf_with_mtef = crate::render_emf_with_mtef(&ams_math, 12.0, Some(&ams_mtef))
            .unwrap()
            .emf;
        let textbook_emf_with_mtef =
            crate::render_emf_with_mtef(&textbook_math, 12.0, Some(&canonical_mtef))
                .unwrap()
                .emf;
        let ams_png = crate::render_preview(&ams_math, 12.0).unwrap().png;
        let textbook_png = crate::render_preview(&textbook_math, 12.0).unwrap().png;
        assert_eq!(
            ams_emf_with_mtef == textbook_emf_with_mtef,
            !changes_preview
        );
        assert_eq!(ams_png == textbook_png, !changes_preview);

        let mut invariant_results = std::collections::BTreeMap::new();
        for notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
            let expected_emf_with_mtef = if notation == SymbolNotation::Textbook {
                &textbook_emf_with_mtef
            } else {
                &ams_emf_with_mtef
            };
            let expected_png = if notation == SymbolNotation::Textbook {
                &textbook_png
            } else {
                &ams_png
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
                if !changes_preview {
                    let content = if matches!(target, "mathtype" | "flat_opc_mathtype") {
                        extract_flat_opc_binary_part(
                            &response.result,
                            "application/vnd.openxmlformats-officedocument.oleObject",
                        )
                    } else {
                        response.result.as_bytes().to_vec()
                    };
                    if notation == SymbolNotation::Ams {
                        invariant_results.insert(target, content);
                    } else {
                        assert_eq!(&content, invariant_results.get(target).unwrap(), "{target}");
                    }
                }
                if let Some(response_latex) = &response.latex {
                    assert_eq!(response_latex, latex);
                }
                if let Some(mathml) = &response.mathml {
                    assert_eq!(*mathml, canonical.to_xml());
                }
                match target {
                    "omml" | "flat_opc_omml" | "pptx_omml" => {
                        assert!(!response.result.contains(other_relation), "{target}");
                        assert!(!response.result.contains('⫽'), "{target}");
                        let decoded = crate::flat_opc_to_mathml(&response.result).unwrap();
                        assert!(decoded.to_xml().contains(relation), "{target}");
                        assert_eq!(decoded.to_xml().contains('∥'), has_parallel, "{target}");
                        assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target}");
                    }
                    "mathtype" | "flat_opc_mathtype" => {
                        let decoded = crate::flat_opc_to_mathml(&response.result).unwrap();
                        assert!(decoded.to_xml().contains(relation), "{target}");
                        assert_eq!(decoded.to_xml().contains('∥'), has_parallel, "{target}");
                        assert!(!decoded.to_xml().contains(other_relation), "{target}");
                        assert!(!decoded.to_xml().contains('⫽'), "{target}");
                        assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target}");

                        let emf_bytes =
                            extract_flat_opc_binary_part(&response.result, "image/x-emf");
                        assert_eq!(&emf_bytes, expected_emf_with_mtef, "{target} emf");
                        let mtef = crate::extract_mtef_from_emf(&emf_bytes).unwrap();
                        assert_eq!(
                            mtef.windows(9).any(|win| win == b"Yu Gothic"),
                            has_backsim && (notation == SymbolNotation::Textbook)
                        );
                        assert_eq!(
                            mtef.windows(9).any(|win| win == b"MS Gothic"),
                            has_parallel && (notation == SymbolNotation::Textbook)
                        );
                        assert_eq!(
                            mtef.windows(13).any(|win| win == b"Malgun Gothic"),
                            has_backsim && !(notation == SymbolNotation::Textbook)
                        );
                        assert_eq!(
                            mtef.windows(15).any(|win| win == b"WinAllCodePages"),
                            has_backsim || (has_parallel && notation == SymbolNotation::Textbook)
                        );
                        let mtef_decoded = crate::mtef_to_mathml(&mtef).unwrap();
                        assert!(mtef_decoded.to_xml().contains(relation));
                        assert_eq!(mtef_decoded.to_xml().contains('∥'), has_parallel);
                        assert_eq!(mtef_decoded.to_latex(), canonical.to_latex());
                    }
                    "latex" => assert_eq!(response.result, latex),
                    "mathml" => assert_eq!(response.result, canonical.to_xml()),
                    "emf" | "emf_base64" => {
                        let emf_bytes = crate::base64_decode(&response.result).unwrap();
                        assert_eq!(&emf_bytes, expected_emf_with_mtef, "{target}");
                        let mtef = crate::extract_mtef_from_emf(&emf_bytes).unwrap();
                        assert_eq!(
                            mtef.windows(9).any(|win| win == b"Yu Gothic"),
                            has_backsim && (notation == SymbolNotation::Textbook)
                        );
                        assert_eq!(
                            mtef.windows(9).any(|win| win == b"MS Gothic"),
                            has_parallel && (notation == SymbolNotation::Textbook)
                        );
                        assert_eq!(
                            mtef.windows(13).any(|win| win == b"Malgun Gothic"),
                            has_backsim && !(notation == SymbolNotation::Textbook)
                        );
                        assert_eq!(
                            mtef.windows(15).any(|win| win == b"WinAllCodePages"),
                            has_backsim || (has_parallel && notation == SymbolNotation::Textbook)
                        );
                        let mtef_decoded = crate::mtef_to_mathml(&mtef).unwrap();
                        assert!(mtef_decoded.to_xml().contains(relation), "{target} mtef");
                        assert_eq!(
                            mtef_decoded.to_xml().contains('∥'),
                            has_parallel,
                            "{target} mtef"
                        );
                        assert!(
                            !mtef_decoded.to_xml().contains(other_relation),
                            "{target} mtef"
                        );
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
                            assert_eq!(
                                &artifact.bytes, expected_emf_with_mtef,
                                "{target} artifact"
                            );
                            let stream = crate::extract_mtef_from_emf(&artifact.bytes).unwrap();
                            assert_eq!(
                                stream.windows(9).any(|win| win == b"Yu Gothic"),
                                has_backsim && (notation == SymbolNotation::Textbook)
                            );
                            assert_eq!(
                                stream.windows(9).any(|win| win == b"MS Gothic"),
                                has_parallel && (notation == SymbolNotation::Textbook)
                            );
                            assert_eq!(
                                stream.windows(13).any(|win| win == b"Malgun Gothic"),
                                has_backsim && !(notation == SymbolNotation::Textbook)
                            );
                            assert_eq!(
                                stream.windows(15).any(|win| win == b"WinAllCodePages"),
                                has_backsim
                                    || (has_parallel && notation == SymbolNotation::Textbook)
                            );
                            let decoded = crate::mtef_to_mathml(&stream).unwrap();
                            assert!(decoded.to_xml().contains(relation));
                            assert_eq!(decoded.to_xml().contains('∥'), has_parallel);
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
                            assert!(slide.contains(relation));
                            assert_eq!(slide.contains('∥'), has_parallel);
                            assert!(!slide.contains(other_relation));
                            assert!(!slide.contains('⫽'));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn document_service_renders_textbook_mathtype_preview_and_keeps_canonical_omml_and_mtef() {
    for formula in [r"AB \parallel CD \backsim EF", r"a \sim b"] {
        let has_backsim = formula.contains(r"\backsim");
        let has_parallel = formula.contains(r"\parallel");
        let changes_preview = has_backsim || has_parallel;
        let relation = if has_backsim {
            '∽'
        } else if has_parallel {
            '∥'
        } else {
            '∼'
        };
        let other_relation = if has_backsim { '∼' } else { '∽' };

        use crate::docx::{test_support::source_package, Options};
        use crate::service::{convert_document, ConvertDocumentRequest};
        let math = parse_latex_to_mathml(formula).unwrap();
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
                            if decoded.to_latex() == math.to_latex() {
                                return bytes;
                            }
                        }
                    }
                }
            }
            panic!("missing geometry emf in {}", path.display());
        };

        let mut invariant_parts = std::collections::BTreeMap::new();
        for (label, notation) in [
            ("ams", SymbolNotation::Ams),
            ("textbook", SymbolNotation::Textbook),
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
                let mut archive =
                    zip::ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
                let mut found = false;
                for index in 0..archive.len() {
                    let mut entry = archive.by_index(index).unwrap();
                    if entry.name().unwrap().ends_with(".bin") && target == "mathtype" {
                        let mut bytes = Vec::new();
                        entry.read_to_end(&mut bytes).unwrap();
                        if let Some(decoded) = crate::mtef::decode::ole_to_mathml(&bytes) {
                            if decoded.to_latex() == math.to_latex() {
                                if !changes_preview {
                                    if notation == SymbolNotation::Ams {
                                        invariant_parts.insert("mtef", bytes.clone());
                                    } else {
                                        assert_eq!(&bytes, invariant_parts.get("mtef").unwrap());
                                    }
                                }
                                let stream = crate::extract_mtef_from_ole(&bytes).unwrap();
                                assert_eq!(
                                    stream.windows(9).any(|win| win == b"Yu Gothic"),
                                    has_backsim && (notation == SymbolNotation::Textbook)
                                );
                                assert_eq!(
                                    stream.windows(9).any(|win| win == b"MS Gothic"),
                                    has_parallel && (notation == SymbolNotation::Textbook)
                                );
                                assert_eq!(
                                    stream.windows(13).any(|win| win == b"Malgun Gothic"),
                                    has_backsim && !(notation == SymbolNotation::Textbook)
                                );
                                assert_eq!(
                                    stream.windows(15).any(|win| win == b"WinAllCodePages"),
                                    has_backsim
                                        || (has_parallel && notation == SymbolNotation::Textbook)
                                );
                                let xml = decoded.to_xml();
                                assert!(xml.contains(relation));
                                assert_eq!(xml.contains('∥'), has_parallel, "{label}: {xml}");
                                assert!(
                                    !xml.contains('⫽') && !xml.contains(other_relation),
                                    "{label}: {xml}"
                                );
                                found = true;
                            }
                        }
                    } else if entry.name().unwrap() == "word/document.xml" && target == "omml" {
                        let mut xml = String::new();
                        entry.read_to_string(&mut xml).unwrap();
                        if !changes_preview {
                            if notation == SymbolNotation::Ams {
                                invariant_parts.insert("omml", xml.as_bytes().to_vec());
                            } else {
                                assert_eq!(xml.as_bytes(), invariant_parts.get("omml").unwrap());
                            }
                        }
                        assert!(xml.contains(relation));
                        assert_eq!(xml.contains('∥'), has_parallel, "{label}: {xml}");
                        assert!(
                            !xml.contains('⫽') && !xml.contains(other_relation),
                            "{label}: {xml}"
                        );
                        found = true;
                    }
                }
                assert!(found, "{label}/{target}");
            }
        }

        let ams_emf = extract_geometry_emf(&directory.path().join("output-ams-mathtype.docx"));
        let textbook_emf =
            extract_geometry_emf(&directory.path().join("output-textbook-mathtype.docx"));
        assert_eq!(ams_emf == textbook_emf, !changes_preview);
        assert_eq!(
            crate::extract_mtef_from_emf(&ams_emf).unwrap()
                == crate::extract_mtef_from_emf(&textbook_emf).unwrap(),
            !changes_preview
        );
    }
}

#[test]
fn toggle_tex_decodes_both_canonical_and_legacy_textbook_exports_to_canonical_latex() {
    let canonical = parse_latex_to_mathml(
        r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD \quad a \sim b",
    )
    .unwrap()
    .to_latex();
    let exported_omml = convert_snippet(&ConvertSnippetRequest {
        data: canonical.as_str().into(),
        from: "latex".into(),
        to: "omml".into(),
        font_pt: 12.0,
        symbol_notation: SymbolNotation::Textbook,
    })
    .unwrap()
    .result;
    assert!(exported_omml.contains('∽'));
    assert!(exported_omml.contains('∥'));
    assert!(exported_omml.contains('△'));
    assert!(exported_omml.contains('∼'));
    assert!(!exported_omml.contains('⫽'));

    let exported_mathtype = convert_snippet(&ConvertSnippetRequest {
        data: canonical.as_str().into(),
        from: "latex".into(),
        to: "flat_opc_mathtype".into(),
        font_pt: 12.0,
        symbol_notation: SymbolNotation::Textbook,
    })
    .unwrap()
    .result;

    let legacy_textbook_omml = exported_omml.replace('∥', "⫽");

    for (from_format, payload) in [
        ("omml", exported_omml.as_str()),
        ("omml", legacy_textbook_omml.as_str()),
        ("flat_opc_mathtype", exported_mathtype.as_str()),
    ] {
        for active_notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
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
