use super::*;
use crate::docx::test_support::source_package;
use crate::{latex::parse_latex_to_mathml, SymbolNotation};

#[test]
fn document_notation_renders_vietnamese_previews_and_keeps_canonical_ole_and_omml() {
    let canonical =
        parse_latex_to_mathml(r"\triangle ABC \sim \triangle DEF \quad AB \parallel CD").unwrap();
    let omml = crate::xml::to_string(&crate::mathml_to_omml(&canonical).unwrap());
    let source = source_package(&omml);
    let (international_ole, _) = convert_bytes_with(&source, &Options::default()).unwrap();

    for (mode, preview) in [
        (EmbedMode::Preview, PreviewFormat::Emf),
        (EmbedMode::Preview, PreviewFormat::Png),
        (EmbedMode::OmmlFallback, PreviewFormat::Emf),
    ] {
        let mut previews = Vec::new();
        for notation in [SymbolNotation::International, SymbolNotation::Vietnamese] {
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
                if entry.name.ends_with(".png") {
                    preview_bytes = Some(bytes.to_vec());
                }
                let decoded = if entry.name.ends_with(".bin") {
                    assert!(!bytes.windows(12).any(|win| win == b"Cambria Math"));
                    crate::mtef::decode::ole_to_mathml(bytes)
                } else if entry.name.ends_with(".emf") {
                    crate::extract_mtef_from_emf(bytes).and_then(|stream| {
                        assert!(!stream.windows(12).any(|win| win == b"Cambria Math"));
                        crate::mtef_to_mathml(&stream)
                    })
                } else {
                    None
                };
                let Some(decoded) = decoded else {
                    continue;
                };
                if !decoded.to_latex().contains(r"\parallel") {
                    continue;
                }
                assert_eq!(decoded.to_latex(), canonical.to_latex());
                assert!(decoded.to_xml().contains('∼'));
                assert!(decoded.to_xml().contains('∥'));
                assert!(!decoded.to_xml().contains('∽'));
                assert!(!decoded.to_xml().contains('⫽'));
                assert!(decoded.to_xml().contains('△'));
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
                assert!(xml.contains('∼'));
                assert!(xml.contains('∥'));
                assert!(!xml.contains('∽'));
                assert!(!xml.contains('⫽'));
            }
        }
        if mode == EmbedMode::Preview {
            assert_ne!(
                previews[0], previews[1],
                "expected distinct Vietnamese preview for {preview:?}"
            );
        }
    }

    // To OMML always emits canonical international characters.
    let (output, summary) = crate::docx::convert_bytes_to_omml_with(
        &international_ole,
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
    assert!(recovered.to_xml().contains('∼'));
    assert!(recovered.to_xml().contains('∥'));
    assert!(!recovered.to_xml().contains('∽'));
    assert!(!recovered.to_xml().contains('⫽'));
    assert_eq!(recovered.to_latex(), canonical.to_latex());
}

#[test]
fn damaged_alternate_content_ole_preserves_canonical_omml_fallback() {
    let math = parse_latex_to_mathml(r"AB \parallel CD \sim EF").unwrap();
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
    assert!(xml.contains('∼'));
    assert!(xml.contains('∥'));
    assert!(!xml.contains('∽'));
    assert!(!xml.contains('⫽'));
}
