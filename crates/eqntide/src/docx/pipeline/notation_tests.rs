use super::*;
use crate::docx::test_support::source_package;
use crate::{latex::parse_latex_to_mathml, SymbolNotation};

#[test]
fn document_notation_renders_textbook_previews_and_keeps_canonical_ole_and_omml() {
    for formula in [
        r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD",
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

        let canonical = parse_latex_to_mathml(formula).unwrap();
        let omml = crate::xml::to_string(&crate::mathml_to_omml(&canonical).unwrap());
        let source = source_package(&omml);
        let (default_ole, _) = convert_bytes_with(&source, &Options::default()).unwrap();

        for (mode, preview) in [
            (EmbedMode::Preview, PreviewFormat::Emf),
            (EmbedMode::Preview, PreviewFormat::Png),
            (EmbedMode::OmmlFallback, PreviewFormat::Emf),
        ] {
            let mut previews = Vec::new();
            let mut omml_outputs = Vec::new();
            let mut invariant_parts = std::collections::BTreeMap::new();
            for notation in [SymbolNotation::Ams, SymbolNotation::Textbook] {
                let selected_source = crate::mtef::select_tex_source(None, &canonical);
                let canonical_mtef = crate::mtef::build_mtef_with_source(
                    &crate::mathml_to_mtef_bytes(&canonical).unwrap(),
                    notation,
                    selected_source.as_deref(),
                );
                let (output, summary) = convert_bytes_with(
                    &source,
                    &Options {
                        symbol_notation: notation,
                        mode,
                        preview,
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(summary.converted, 1);
                assert_eq!(summary.errors, 0);
                let package = Package::read(&output).unwrap();
                let mut ole_count = 0;
                let mut emf_count = 0;
                let mut preview_bytes = None;
                for entry in &package.entries {
                    let Some(bytes) = package.get(&entry.name) else {
                        continue;
                    };
                    if !changes_preview && entry.name.ends_with(".bin") {
                        if notation == SymbolNotation::Ams {
                            invariant_parts.insert(entry.name.clone(), bytes.to_vec());
                        } else {
                            assert_eq!(bytes, invariant_parts.get(&entry.name).unwrap());
                        }
                    }
                    if entry.name.ends_with(".png") {
                        preview_bytes = Some(bytes.to_vec());
                    }
                    let decoded = if entry.name.ends_with(".bin") {
                        crate::mtef::decode::ole_to_mathml(bytes)
                    } else if entry.name.ends_with(".emf") {
                        crate::extract_mtef_from_emf(bytes)
                            .and_then(|stream| crate::mtef_to_mathml(&stream))
                    } else {
                        None
                    };
                    let Some(decoded) = decoded else {
                        continue;
                    };
                    if decoded.to_latex() != canonical.to_latex() {
                        continue;
                    }
                    let stream = if entry.name.ends_with(".bin") {
                        crate::extract_mtef_from_ole(bytes).unwrap()
                    } else {
                        crate::extract_mtef_from_emf(bytes).unwrap()
                    };
                    assert_eq!(stream, canonical_mtef, "{formula} / {notation:?}");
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
                        has_backsim || (has_parallel && notation == SymbolNotation::Textbook)
                    );
                    assert_eq!(decoded.to_latex(), canonical.to_latex());
                    assert!(decoded.to_xml().contains(relation));
                    assert_eq!(decoded.to_xml().contains('∥'), has_parallel);
                    assert!(!decoded.to_xml().contains(other_relation));
                    assert!(!decoded.to_xml().contains('⫽'));
                    assert_eq!(
                        decoded.to_xml().contains('△'),
                        formula.contains(r"\triangle")
                    );
                    if entry.name.ends_with(".bin") {
                        ole_count += 1;
                    } else {
                        emf_count += 1;
                        preview_bytes = Some(bytes.to_vec());
                    }
                }
                assert_eq!(ole_count, 1);
                if mode == EmbedMode::Preview {
                    if preview == PreviewFormat::Emf {
                        assert_eq!(emf_count, 1);
                    }
                    previews.push(preview_bytes.expect("preview image bytes"));
                }
                if mode == EmbedMode::OmmlFallback {
                    let xml = std::str::from_utf8(package.get(DOC_XML_PATH).unwrap()).unwrap();
                    assert!(xml.contains(relation));
                    assert_eq!(xml.contains('∥'), has_parallel);
                    assert!(!xml.contains(other_relation));
                    assert!(!xml.contains('⫽'));
                    let root = crate::xml::parse(xml.as_bytes()).unwrap();
                    let equation = root
                        .iter()
                        .into_iter()
                        .find(|element| element.is(crate::omml::decode::NS_M, "oMath"))
                        .unwrap();
                    omml_outputs.push(crate::xml::to_string(equation));
                }
            }
            if mode == EmbedMode::OmmlFallback {
                assert_eq!(omml_outputs[0], omml_outputs[1]);
            }
            if mode == EmbedMode::Preview {
                assert_eq!(
                    previews[0] == previews[1],
                    !changes_preview,
                    "preview equality for {formula} / {preview:?}"
                );
            }
        }

        // To OMML always emits canonical characters.
        let (output, summary) = crate::docx::convert_bytes_to_omml_with(
            &default_ole,
            &crate::docx::ToOmmlOptions::default(),
        )
        .unwrap();
        assert_eq!(summary.converted, 1);
        let package = Package::read(&output).unwrap();
        let root = crate::xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
        let equation = root
            .iter()
            .into_iter()
            .find(|element| element.is(crate::omml::decode::NS_M, "oMath"))
            .unwrap();
        let recovered = crate::omml_to_mathml(equation).unwrap();
        assert!(recovered.to_xml().contains(relation));
        assert_eq!(recovered.to_xml().contains('∥'), has_parallel);
        assert!(!recovered.to_xml().contains(other_relation));
        assert!(!recovered.to_xml().contains('⫽'));
        assert_eq!(recovered.to_latex(), canonical.to_latex());
    }
}

#[test]
fn damaged_alternate_content_ole_preserves_canonical_omml_fallback() {
    let math = parse_latex_to_mathml(r"AB \parallel CD \backsim EF").unwrap();
    let source = source_package(&crate::xml::to_string(
        &crate::mathml_to_omml(&math).unwrap(),
    ));
    let (output, _) = convert_bytes_with(
        &source,
        &Options {
            mode: EmbedMode::OmmlFallback,
            ..Default::default()
        },
    )
    .unwrap();
    let mut package = Package::read(&output).unwrap();
    let ole_names: Vec<_> = package
        .entries
        .iter()
        .filter(|entry| entry.name.ends_with(".bin"))
        .map(|entry| entry.name.clone())
        .collect();
    for name in ole_names {
        package.set(&name, b"damaged".to_vec());
    }
    let damaged = package.write().unwrap();
    let (output, summary) =
        crate::convert_bytes_to_omml_with(&damaged, &crate::ToOmmlOptions::default()).unwrap();
    assert_eq!(summary.converted, 1);
    let package = Package::read(&output).unwrap();
    let xml = std::str::from_utf8(package.get(DOC_XML_PATH).unwrap()).unwrap();
    assert!(xml.contains('∽'));
    assert!(xml.contains('∥'));
    assert!(!xml.contains('∼'));
    assert!(!xml.contains('⫽'));
}

#[test]
fn batch_docx_converts_bidirectionally_between_textbook_and_ams() {
    fn extract_single_equation(docx_bytes: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let package = Package::read(docx_bytes).unwrap();
        let mut ole_mtef = None;
        let mut emf_mtef = None;
        let mut emf_bytes = None;
        for entry in &package.entries {
            let Some(bytes) = package.get(&entry.name) else {
                continue;
            };
            if entry.name.ends_with(".bin") {
                ole_mtef = Some(crate::extract_mtef_from_ole(bytes).unwrap());
            } else if entry.name.ends_with(".emf") {
                emf_mtef = Some(crate::extract_mtef_from_emf(bytes).unwrap());
                emf_bytes = Some(bytes.to_vec());
            }
        }
        (
            ole_mtef.expect("OLE MTEF stream"),
            emf_mtef.expect("EMF embedded MTEF stream"),
            emf_bytes.expect("EMF preview bytes"),
        )
    }

    let formula = r"\triangle ABC \backsim \triangle DEF \quad AB \parallel CD";
    let canonical = parse_latex_to_mathml(formula).unwrap();
    let canonical_omml = crate::xml::to_string(&crate::mathml_to_omml(&canonical).unwrap());
    let legacy_textbook_omml = canonical_omml.replace('∥', "⫽");
    assert!(legacy_textbook_omml.contains('⫽'));

    let canonical_source = source_package(&canonical_omml);
    let legacy_textbook_source = source_package(&legacy_textbook_omml);

    let textbook_opts = Options {
        symbol_notation: SymbolNotation::Textbook,
        ..Default::default()
    };
    let ams_opts = Options {
        symbol_notation: SymbolNotation::Ams,
        ..Default::default()
    };

    // Baseline outputs from canonical OMML in each notation.
    let (baseline_textbook_docx, sum_tb) =
        convert_bytes_with(&canonical_source, &textbook_opts).unwrap();
    let (baseline_ams_docx, sum_ams) = convert_bytes_with(&canonical_source, &ams_opts).unwrap();
    assert_eq!((sum_tb.converted, sum_tb.errors), (1, 0));
    assert_eq!((sum_ams.converted, sum_ams.errors), (1, 0));

    let (tb_ole_mtef, tb_emf_mtef, tb_emf) = extract_single_equation(&baseline_textbook_docx);
    let (ams_ole_mtef, ams_emf_mtef, ams_emf) = extract_single_equation(&baseline_ams_docx);
    assert_ne!(tb_emf, ams_emf);
    assert_eq!(tb_ole_mtef, tb_emf_mtef);
    assert_eq!(ams_ole_mtef, ams_emf_mtef);
    assert!(tb_ole_mtef.windows(9).any(|win| win == b"Yu Gothic"));
    assert!(tb_ole_mtef.windows(9).any(|win| win == b"MS Gothic"));
    assert!(!tb_ole_mtef.windows(13).any(|win| win == b"Malgun Gothic"));
    assert!(ams_ole_mtef.windows(13).any(|win| win == b"Malgun Gothic"));
    assert!(!ams_ole_mtef.windows(9).any(|win| win == b"Yu Gothic"));
    assert!(!ams_ole_mtef.windows(9).any(|win| win == b"MS Gothic"));

    // Direction 1 (Textbook -> AMS):
    // 1a. Legacy OMML containing `⫽` (`U+2AFD`) converts to full AMS (vertical `∥` body + Malgun Gothic MTEF;
    //     non-ASCII pre-normalization `⫽` omits the comment safely rather than storing non-ASCII).
    let (legacy_to_ams_docx, sum_legacy_ams) =
        convert_bytes_with(&legacy_textbook_source, &ams_opts).unwrap();
    assert_eq!((sum_legacy_ams.converted, sum_legacy_ams.errors), (1, 0));
    let (legacy_ams_ole, legacy_ams_emf_mtef, _legacy_ams_emf) =
        extract_single_equation(&legacy_to_ams_docx);
    let legacy_ams_expected = crate::mtef::build_mtef_with_notation(
        &crate::mathml_to_mtef_bytes(&canonical).unwrap(),
        SymbolNotation::Ams,
    );
    assert_eq!(legacy_ams_ole, legacy_ams_expected);
    assert_eq!(legacy_ams_emf_mtef, legacy_ams_expected);
    assert_eq!(
        crate::mtef_to_mathml(&legacy_ams_ole).unwrap().to_latex(),
        crate::mtef_to_mathml(&ams_ole_mtef).unwrap().to_latex()
    );

    // 1b. Existing Textbook MathType OLE re-typesets cleanly to AMS (Malgun Gothic MTEF + AMS EMF).
    let (ole_tb_to_ams_docx, sum_tb_to_ams) =
        convert_bytes_with(&baseline_textbook_docx, &ams_opts).unwrap();
    assert_eq!((sum_tb_to_ams.converted, sum_tb_to_ams.errors), (1, 0));
    let (re_ams_ole, re_ams_emf_mtef, re_ams_emf) = extract_single_equation(&ole_tb_to_ams_docx);
    assert_eq!(re_ams_ole, ams_ole_mtef);
    assert_eq!(re_ams_emf_mtef, ams_emf_mtef);
    assert_eq!(re_ams_emf, ams_emf);

    // Direction 2 (AMS -> Textbook):
    // 2a. Existing AMS MathType OLE re-typesets cleanly to Textbook (Yu Gothic MTEF + Textbook EMF).
    let (ole_ams_to_tb_docx, sum_ams_to_tb) =
        convert_bytes_with(&baseline_ams_docx, &textbook_opts).unwrap();
    assert_eq!((sum_ams_to_tb.converted, sum_ams_to_tb.errors), (1, 0));
    let (re_tb_ole, re_tb_emf_mtef, re_tb_emf) = extract_single_equation(&ole_ams_to_tb_docx);
    assert_eq!(re_tb_ole, tb_ole_mtef);
    assert_eq!(re_tb_emf_mtef, tb_emf_mtef);
    assert_eq!(re_tb_emf, tb_emf);

    // 2b. Legacy OMML containing `⫽` (`U+2AFD`) also normalizes MTEF to canonical `0x2225` and matches baseline Textbook body.
    let (legacy_to_tb_docx, sum_legacy_tb) =
        convert_bytes_with(&legacy_textbook_source, &textbook_opts).unwrap();
    assert_eq!((sum_legacy_tb.converted, sum_legacy_tb.errors), (1, 0));
    let (legacy_tb_ole, legacy_tb_emf_mtef, _legacy_tb_emf) =
        extract_single_equation(&legacy_to_tb_docx);
    let legacy_tb_expected = crate::mtef::build_mtef_with_notation(
        &crate::mathml_to_mtef_bytes(&canonical).unwrap(),
        SymbolNotation::Textbook,
    );
    assert_eq!(legacy_tb_ole, legacy_tb_expected);
    assert_eq!(legacy_tb_emf_mtef, legacy_tb_expected);
    assert_eq!(
        crate::mtef_to_mathml(&legacy_tb_ole).unwrap().to_latex(),
        crate::mtef_to_mathml(&tb_ole_mtef).unwrap().to_latex()
    );

    // Both Textbook and AMS MathType OLE documents convert to identical canonical OMML.
    for (label, docx_bytes) in [
        ("textbook_ole", &baseline_textbook_docx),
        ("ams_ole", &baseline_ams_docx),
    ] {
        let (omml_docx, sum_omml) = crate::docx::convert_bytes_to_omml_with(
            docx_bytes,
            &crate::docx::ToOmmlOptions::default(),
        )
        .unwrap();
        assert_eq!((sum_omml.converted, sum_omml.errors), (1, 0), "{label}");
        let package = Package::read(&omml_docx).unwrap();
        let xml = std::str::from_utf8(package.get(DOC_XML_PATH).unwrap()).unwrap();
        assert!(xml.contains('∽'), "{label}");
        assert!(xml.contains('∥'), "{label}");
        assert!(!xml.contains('⫽'), "{label}");
        assert!(!xml.contains('∼'), "{label}");
    }
}
