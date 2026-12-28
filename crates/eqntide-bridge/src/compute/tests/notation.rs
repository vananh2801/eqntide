use std::io::{Cursor, Read};

use super::*;
use crate::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

#[test]
fn snippet_and_batch_render_textbook_previews_and_keep_canonical_omml_and_mtef() {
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

        let canonical = eqntide::latex::parse_latex_to_mathml(formula).unwrap();

        let mut invariant_previews = std::collections::BTreeMap::new();
        let mut picture_emf = Vec::new();
        let mut picture_png = Vec::new();
        let mut invariant_results = std::collections::BTreeMap::new();
        for notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
            let mtef_body = eqntide::mathml_to_mtef_bytes(&canonical).unwrap();
            let verified_source = eqntide::mtef::select_tex_source(Some(formula), &canonical);
            let canonical_mtef = eqntide::mtef::build_mtef_with_source(
                &mtef_body,
                notation,
                verified_source.as_deref(),
            );
            for target in [
                "omml",
                "flat_opc_omml",
                "mathtype",
                "flat_opc_mathtype",
                "picture",
                "pptx_omml",
            ] {
                let response = convert_snippet(&ConvertSnippetRequest {
                    data: formula.into(),
                    from: "latex".into(),
                    to: target.into(),
                    font_pt: 12.0,
                    symbol_notation: Some(notation),
                    ..Default::default()
                })
                .expect(target);

                if !changes_preview && matches!(target, "omml" | "flat_opc_omml" | "pptx_omml") {
                    if notation == SymbolNotation::Ams {
                        invariant_results.insert(target, response.result.clone());
                    } else {
                        assert_eq!(
                            &response.result,
                            invariant_results.get(target).unwrap(),
                            "{target}"
                        );
                    }
                }
                if let Some(latex) = &response.output.latex {
                    assert_eq!(*latex, formula, "{target}");
                }
                if let Some(mathml) = &response.output.mathml {
                    assert_eq!(*mathml, canonical.to_xml(), "{target}");
                }
                match target {
                    "omml" | "flat_opc_omml" | "mathtype" | "flat_opc_mathtype" | "pptx_omml" => {
                        let decoded = eqntide::flat_opc_to_mathml(&response.result).unwrap();
                        assert!(decoded.to_xml().contains(relation), "{target}");
                        assert_eq!(decoded.to_xml().contains('∥'), has_parallel, "{target}");
                        assert!(!decoded.to_xml().contains(other_relation), "{target}");
                        assert!(!decoded.to_xml().contains('⫽'), "{target}");
                        assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target}");
                    }
                    _ => {}
                }
                if let Some(emf_path) = response.output.emf_path {
                    let emf_bytes = std::fs::read(&emf_path).unwrap();
                    let mtef = eqntide::extract_mtef_from_emf(&emf_bytes).unwrap();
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
                    assert_eq!(mtef, canonical_mtef, "{formula} / {target}");
                    if !changes_preview {
                        if notation == SymbolNotation::Ams {
                            invariant_previews.insert((target, "emf"), emf_bytes.clone());
                        } else {
                            assert_eq!(
                                &emf_bytes,
                                invariant_previews.get(&(target, "emf")).unwrap()
                            );
                        }
                    }
                    let decoded = eqntide::mtef_to_mathml(&mtef).unwrap();
                    assert!(decoded.to_xml().contains(relation), "{target} emf");
                    assert_eq!(decoded.to_xml().contains('∥'), has_parallel, "{target} emf");
                    assert!(!decoded.to_xml().contains(other_relation), "{target} emf");
                    assert!(!decoded.to_xml().contains('⫽'), "{target} emf");
                    assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target} emf");
                    if target == "picture" {
                        picture_emf.push(emf_bytes);
                    }
                    let _ = std::fs::remove_file(emf_path);
                }
                if let Some(png_path) = response.output.png_path {
                    if !changes_preview {
                        let png_bytes = std::fs::read(&png_path).unwrap();
                        if notation == SymbolNotation::Ams {
                            invariant_previews.insert((target, "png"), png_bytes);
                        } else {
                            assert_eq!(
                                &png_bytes,
                                invariant_previews.get(&(target, "png")).unwrap()
                            );
                        }
                    }
                    if target == "picture" {
                        picture_png.push(std::fs::read(&png_path).unwrap());
                    }
                    let _ = std::fs::remove_file(png_path);
                }
                if let Some(pptx_path) = response.output.pptx_path {
                    let bytes = std::fs::read(&pptx_path).unwrap();
                    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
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
                    let _ = std::fs::remove_file(pptx_path);
                }
            }

            let batch = convert_snippets_with_default_notation(
                &ConvertSnippetsRequest {
                    action_id: None,
                    source_app: Some("word".into()),
                    operation: Some("toggle_tex".into()),
                    items: vec![
                        ConvertSnippetBatchItem {
                            id: Some("omml-item".into()),
                            data: formula.into(),
                            from: "latex".into(),
                            to: "flat_opc_omml".into(),
                            font_pt: 12.0,
                            symbol_notation: None,
                        },
                        ConvertSnippetBatchItem {
                            id: Some("mt-item".into()),
                            data: formula.into(),
                            from: "latex".into(),
                            to: "flat_opc_mathtype".into(),
                            font_pt: 12.0,
                            symbol_notation: None,
                        },
                    ],
                },
                notation,
            )
            .unwrap();
            assert_eq!(batch.summary.converted, 2);
            for item in &batch.results {
                let decoded = eqntide::flat_opc_to_mathml(item.result.as_deref().unwrap()).unwrap();
                assert!(decoded.to_xml().contains(relation));
                assert_eq!(decoded.to_xml().contains('∥'), has_parallel);
                assert!(!decoded.to_xml().contains(other_relation));
                assert!(!decoded.to_xml().contains('⫽'));
                assert_eq!(decoded.to_latex(), canonical.to_latex());
            }
        }

        assert_eq!(picture_emf.len(), 2);
        assert_eq!(picture_emf[0] == picture_emf[1], !changes_preview);
        assert_eq!(picture_png.len(), 2);
        assert_eq!(picture_png[0] == picture_png[1], !changes_preview);
    }
}

#[test]
fn toggle_tex_round_trip_decodes_textbook_symbols_under_both_notations() {
    let formula = r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD \quad a \sim b";
    let canonical = eqntide::latex::parse_latex_to_mathml(formula).unwrap();

    for source_target in ["omml", "flat_opc_omml", "flat_opc_mathtype"] {
        let exported = convert_snippet(&ConvertSnippetRequest {
            data: formula.into(),
            from: "latex".into(),
            to: source_target.into(),
            font_pt: 12.0,
            symbol_notation: Some(SymbolNotation::Textbook),
            ..Default::default()
        })
        .unwrap();
        let from_hint = if source_target == "omml" {
            "omml"
        } else {
            "flat_opc"
        };
        for payload in [exported.result.clone(), exported.result.replace('∥', "⫽")] {
            let expected_toggled = if source_target == "flat_opc_mathtype" {
                formula.to_owned()
            } else {
                canonical.to_latex()
            };
            for active_notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
                let toggled = convert_snippet(&ConvertSnippetRequest {
                    data: payload.clone(),
                    from: from_hint.into(),
                    to: "latex".into(),
                    font_pt: 12.0,
                    symbol_notation: Some(active_notation),
                    ..Default::default()
                })
                .unwrap();
                assert_eq!(
                    toggled.result, expected_toggled,
                    "{source_target} under {active_notation:?}"
                );
            }
        }
    }
}

#[test]
fn read_only_versioned_settings_discovery_applies_textbook_preview_without_mutating() {
    let config_dir = tempfile::tempdir().unwrap();
    let settings_file = config_dir.path().join("settings.1.10.0.json");
    let raw_json = r#"{"target":"mathtype","symbol_notation":"vietnamese"}"#;
    std::fs::write(&settings_file, raw_json).unwrap();

    let resolved = eqntide::config::load_symbol_notation_in_dir(config_dir.path(), "1.11.0");
    assert_eq!(resolved, SymbolNotation::Textbook);
    assert!(!config_dir.path().join("settings.1.11.0.json").exists());
    assert_eq!(std::fs::read_to_string(&settings_file).unwrap(), raw_json);
    assert_eq!(std::fs::read_dir(config_dir.path()).unwrap().count(), 1);

    let batch = convert_snippets_with_default_notation(
        &ConvertSnippetsRequest {
            action_id: None,
            source_app: Some("word".into()),
            operation: Some("toggle_tex".into()),
            items: vec![
                ConvertSnippetBatchItem {
                    id: Some("settings-driven-omml".into()),
                    data: r"AB \parallel CD \backsim EF".into(),
                    from: "latex".into(),
                    to: "omml".into(),
                    font_pt: 12.0,
                    symbol_notation: None,
                },
                ConvertSnippetBatchItem {
                    id: Some("settings-driven-emf".into()),
                    data: r"AB \parallel CD \backsim EF".into(),
                    from: "latex".into(),
                    to: "emf_base64".into(),
                    font_pt: 12.0,
                    symbol_notation: None,
                },
            ],
        },
        resolved,
    )
    .unwrap();
    let omml = batch.results[0].result.as_deref().unwrap();
    assert!(omml.contains('∽'));
    assert!(omml.contains('∥'));
    assert!(!omml.contains('∼'));
    assert!(!omml.contains('⫽'));

    let emf_bytes = eqntide::base64_decode(batch.results[1].result.as_deref().unwrap()).unwrap();
    let canonical_math =
        eqntide::latex::parse_latex_to_mathml(r"AB \parallel CD \backsim EF").unwrap();
    let verified_source =
        eqntide::mtef::select_tex_source(Some(r"AB \parallel CD \backsim EF"), &canonical_math);
    let canonical_mtef = eqntide::mtef::build_mtef_with_source(
        &eqntide::mathml_to_mtef_bytes(&canonical_math).unwrap(),
        SymbolNotation::Textbook,
        verified_source.as_deref(),
    );
    let expected_vn = eqntide::render_emf_with_mtef(
        &eqntide::apply_symbol_notation(&canonical_math, SymbolNotation::Textbook),
        12.0,
        Some(&canonical_mtef),
    )
    .unwrap()
    .emf;
    assert_eq!(emf_bytes, expected_vn);
    let embedded_mtef = eqntide::extract_mtef_from_emf(&emf_bytes).unwrap();
    assert!(embedded_mtef.windows(9).any(|win| win == b"Yu Gothic"));
    assert!(embedded_mtef
        .windows(15)
        .any(|win| win == b"WinAllCodePages"));
    let decoded_mtef = eqntide::mtef_to_mathml(&embedded_mtef).unwrap();
    assert!(decoded_mtef.to_xml().contains('∽'));
    assert!(decoded_mtef.to_xml().contains('∥'));
    assert!(!decoded_mtef.to_xml().contains('∼'));
    assert!(!decoded_mtef.to_xml().contains('⫽'));
    assert_eq!(decoded_mtef.to_latex(), canonical_math.to_latex());
}

#[test]
fn settings_fallback_and_aliases_drive_toggle_tex_snippet_and_batch_previews() {
    let directory = tempfile::tempdir().unwrap();
    let settings_path = directory.path().join("settings.1.11.0.json");
    for (settings, expected) in [
        (None, SymbolNotation::Textbook),
        (Some("{}"), SymbolNotation::Textbook),
        (
            Some(r#"{"symbol_notation":"textbook"}"#),
            SymbolNotation::Textbook,
        ),
        (
            Some(r#"{"symbol_notation":"vietnamese"}"#),
            SymbolNotation::Textbook,
        ),
        (Some(r#"{"symbol_notation":"ams"}"#), SymbolNotation::Ams),
        (
            Some(r#"{"symbol_notation":"international"}"#),
            SymbolNotation::Ams,
        ),
    ] {
        if let Some(settings) = settings {
            std::fs::write(&settings_path, settings).unwrap();
        }
        let fallback = eqntide::config::load_symbol_notation_in_dir(directory.path(), "1.11.0");
        assert_eq!(fallback, expected);
        for formula in [r"A \backsim B \parallel C", r"a \sim b"] {
            let math = eqntide::latex::parse_latex_to_mathml(formula).unwrap();
            let verified_source = eqntide::mtef::select_tex_source(Some(formula), &math);
            let mtef = eqntide::mtef::build_mtef_with_source(
                &eqntide::mathml_to_mtef_bytes(&math).unwrap(),
                expected,
                verified_source.as_deref(),
            );
            let expected_emf = eqntide::render_emf_with_mtef(
                &eqntide::apply_symbol_notation(&math, expected),
                12.0,
                Some(&mtef),
            )
            .unwrap()
            .emf;
            let request: ConvertSnippetRequest = serde_json::from_value(serde_json::json!({
                "data": formula, "from": "latex", "to": "emf_base64"
            }))
            .unwrap();
            assert_eq!(request.symbol_notation, None);
            // Resolve the isolated settings directory without changing process environment.
            let service_request = eqntide::service::ConvertSnippetRequest {
                symbol_notation: request.symbol_notation.unwrap_or(fallback),
                ..(&request).into()
            };
            let snippet = eqntide::service::convert_snippet(&service_request).unwrap();
            assert_eq!(
                eqntide::base64_decode(&snippet.result).unwrap(),
                expected_emf
            );
            let batch = convert_snippets_with_default_notation(
                &ConvertSnippetsRequest {
                    action_id: None,
                    source_app: Some("word".into()),
                    operation: Some("toggle_tex".into()),
                    items: vec![ConvertSnippetBatchItem {
                        id: None,
                        data: formula.into(),
                        from: "latex".into(),
                        to: "emf_base64".into(),
                        font_pt: 12.0,
                        symbol_notation: None,
                    }],
                },
                fallback,
            )
            .unwrap();
            assert_eq!(batch.summary.converted, 1);
            assert_eq!(
                eqntide::base64_decode(batch.results[0].result.as_deref().unwrap()).unwrap(),
                expected_emf
            );
        }
        if let Some(settings) = settings {
            assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), settings);
        } else {
            assert!(!settings_path.exists());
        }
    }
}

#[test]
fn toggle_tex_decodes_mathtype_plain_malgun_gothic_backsim_and_renders_active_notation() {
    let stream = b"\x05\x00\x00\x07\x00DSMT7\x00\x00\x0a\x01\x00\x13WinAllCodePages\x00\x11\x06Malgun Gothic\x00\x08\x05\x00\x02\x00\x7f\x3d\x22\x00";
    let math = eqntide::mtef_to_mathml(stream).unwrap();
    let source_emf = eqntide::render_emf_with_mtef(&math, 12.0, Some(stream))
        .unwrap()
        .emf;
    let mut previews = Vec::new();
    for notation in [SymbolNotation::Textbook, SymbolNotation::Ams] {
        let verified_source = eqntide::mtef::select_tex_source(None, &math);
        let canonical_mtef = eqntide::mtef::build_mtef_with_source(
            &eqntide::mathml_to_mtef_bytes(&math).unwrap(),
            notation,
            verified_source.as_deref(),
        );
        let mut request = ConvertSnippetRequest {
            data: eqntide::base64_encode(&source_emf),
            from: "emf_base64".into(),
            to: "latex".into(),
            font_pt: 12.0,
            symbol_notation: Some(notation),
            ..Default::default()
        };
        assert_eq!(convert_snippet(&request).unwrap().result, r"\backsim");
        request.to = "emf_base64".into();
        let preview = eqntide::base64_decode(&convert_snippet(&request).unwrap().result).unwrap();
        let expected = eqntide::render_emf_with_mtef(
            &eqntide::apply_symbol_notation(&math, notation),
            12.0,
            Some(&canonical_mtef),
        )
        .unwrap()
        .emf;
        assert_eq!(preview, expected);
        assert_eq!(
            eqntide::mtef_to_mathml(&eqntide::extract_mtef_from_emf(&preview).unwrap())
                .unwrap()
                .to_latex(),
            r"\backsim"
        );
        previews.push(preview);
    }
    assert_ne!(previews[0], previews[1]);
}
