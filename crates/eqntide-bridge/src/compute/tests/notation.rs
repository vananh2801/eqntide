use std::io::{Cursor, Read};

use super::*;
use crate::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

#[test]
fn snippet_and_batch_render_vietnamese_previews_and_keep_canonical_omml_and_mtef() {
    let formula = r"\triangle ABC \sim \triangle DEF \quad AB \parallel CD";
    let canonical = eqntide::latex::parse_latex_to_mathml(formula).unwrap();

    let mut picture_emf = Vec::new();
    let mut picture_png = Vec::new();
    for notation in [SymbolNotation::International, SymbolNotation::Vietnamese] {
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

            if let Some(latex) = &response.latex {
                assert_eq!(*latex, canonical.to_latex(), "{target}");
            }
            if let Some(mathml) = &response.mathml {
                assert_eq!(*mathml, canonical.to_xml(), "{target}");
            }
            match target {
                "omml" | "flat_opc_omml" | "mathtype" | "flat_opc_mathtype" | "pptx_omml" => {
                    let decoded = eqntide::flat_opc_to_mathml(&response.result).unwrap();
                    assert!(decoded.to_xml().contains('∼'), "{target}");
                    assert!(decoded.to_xml().contains('∥'), "{target}");
                    assert!(!decoded.to_xml().contains('∽'), "{target}");
                    assert!(!decoded.to_xml().contains('⫽'), "{target}");
                    assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target}");
                }
                _ => {}
            }
            if let Some(emf_path) = response.emf_path {
                let emf_bytes = std::fs::read(&emf_path).unwrap();
                let mtef = eqntide::extract_mtef_from_emf(&emf_bytes).unwrap();
                assert!(!mtef.windows(12).any(|win| win == b"Cambria Math"));
                let decoded = eqntide::mtef_to_mathml(&mtef).unwrap();
                assert!(decoded.to_xml().contains('∼'), "{target} emf");
                assert!(decoded.to_xml().contains('∥'), "{target} emf");
                assert!(!decoded.to_xml().contains('∽'), "{target} emf");
                assert!(!decoded.to_xml().contains('⫽'), "{target} emf");
                assert_eq!(decoded.to_latex(), canonical.to_latex(), "{target} emf");
                if target == "picture" {
                    picture_emf.push(emf_bytes);
                }
                let _ = std::fs::remove_file(emf_path);
            }
            if let Some(png_path) = response.png_path {
                if target == "picture" {
                    picture_png.push(std::fs::read(&png_path).unwrap());
                }
                let _ = std::fs::remove_file(png_path);
            }
            if let Some(pptx_path) = response.pptx_path {
                let bytes = std::fs::read(&pptx_path).unwrap();
                let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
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
            assert!(decoded.to_xml().contains('∼'));
            assert!(decoded.to_xml().contains('∥'));
            assert!(!decoded.to_xml().contains('∽'));
            assert!(!decoded.to_xml().contains('⫽'));
            assert_eq!(decoded.to_latex(), canonical.to_latex());
        }
    }

    assert_eq!(picture_emf.len(), 2);
    assert_ne!(picture_emf[0], picture_emf[1]);
    assert_eq!(picture_png.len(), 2);
    assert_ne!(picture_png[0], picture_png[1]);
}

#[test]
fn toggle_tex_round_trip_decodes_vietnamese_symbols_under_both_notations() {
    let formula = r"\triangle ABC \sim \triangle DEF \quad AB \parallel CD";
    let canonical = eqntide::latex::parse_latex_to_mathml(formula).unwrap();

    for source_target in ["omml", "flat_opc_omml", "flat_opc_mathtype"] {
        let exported = convert_snippet(&ConvertSnippetRequest {
            data: formula.into(),
            from: "latex".into(),
            to: source_target.into(),
            font_pt: 12.0,
            symbol_notation: Some(SymbolNotation::Vietnamese),
            ..Default::default()
        })
        .unwrap();
        let from_hint = if source_target == "omml" {
            "omml"
        } else {
            "flat_opc"
        };
        for active_notation in [SymbolNotation::International, SymbolNotation::Vietnamese] {
            let toggled = convert_snippet(&ConvertSnippetRequest {
                data: exported.result.clone(),
                from: from_hint.into(),
                to: "latex".into(),
                font_pt: 12.0,
                symbol_notation: Some(active_notation),
                ..Default::default()
            })
            .unwrap();
            assert_eq!(
                toggled.result,
                canonical.to_latex(),
                "{source_target} under {active_notation:?}"
            );
        }
    }
}

#[test]
fn read_only_versioned_settings_discovery_applies_vietnamese_preview_without_mutating() {
    let config_dir = tempfile::tempdir().unwrap();
    let settings_file = config_dir.path().join("settings.1.10.0.json");
    let raw_json = r#"{"target":"mathtype","symbol_notation":"vietnamese"}"#;
    std::fs::write(&settings_file, raw_json).unwrap();

    let resolved = eqntide::config::load_symbol_notation_in_dir(config_dir.path(), "1.11.0");
    assert_eq!(resolved, SymbolNotation::Vietnamese);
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
                    data: r"AB \parallel CD \sim EF".into(),
                    from: "latex".into(),
                    to: "omml".into(),
                    font_pt: 12.0,
                    symbol_notation: None,
                },
                ConvertSnippetBatchItem {
                    id: Some("settings-driven-emf".into()),
                    data: r"AB \parallel CD \sim EF".into(),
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
    assert!(omml.contains('∼'));
    assert!(omml.contains('∥'));
    assert!(!omml.contains('∽'));
    assert!(!omml.contains('⫽'));

    let emf_bytes = eqntide::base64_decode(batch.results[1].result.as_deref().unwrap()).unwrap();
    let canonical_math = eqntide::latex::parse_latex_to_mathml(r"AB \parallel CD \sim EF").unwrap();
    let canonical_mtef =
        eqntide::mtef::build_mtef(&eqntide::mathml_to_mtef_bytes(&canonical_math).unwrap());
    let expected_vn = eqntide::render_emf_with_mtef(
        &eqntide::apply_symbol_notation(&canonical_math, SymbolNotation::Vietnamese),
        12.0,
        Some(&canonical_mtef),
    )
    .unwrap()
    .emf;
    assert_eq!(emf_bytes, expected_vn);
    let embedded_mtef = eqntide::extract_mtef_from_emf(&emf_bytes).unwrap();
    assert!(!embedded_mtef.windows(12).any(|win| win == b"Cambria Math"));
    let decoded_mtef = eqntide::mtef_to_mathml(&embedded_mtef).unwrap();
    assert!(decoded_mtef.to_xml().contains('∼'));
    assert!(decoded_mtef.to_xml().contains('∥'));
    assert!(!decoded_mtef.to_xml().contains('∽'));
    assert!(!decoded_mtef.to_xml().contains('⫽'));
    assert_eq!(decoded_mtef.to_latex(), canonical_math.to_latex());
}
