//! Unit tests for Flat OPC packaging, single-equation parsing, and batch extraction.

use super::*;
use crate::mathml::MathNode;
use crate::mtef::make_equation_native;
use crate::mtef::mtef_to_mathml;

mod omml;

#[test]
fn test_base64_roundtrip() {
    let cases: &[&[u8]] = &[
        b"",
        b"f",
        b"fo",
        b"foo",
        b"foob",
        b"fooba",
        b"foobar",
        b"Hello World \x00\x01\x02\xFF\xFE\xFD",
    ];
    for data in cases {
        let encoded = base64_encode(data);
        let decoded = base64_decode(&encoded).expect("valid decode");
        assert_eq!(&decoded, *data);
    }

    // Test with whitespace and newlines
    let formatted = "SGVs bG8g V29y\r\n bGQ=";
    let decoded = base64_decode(formatted).expect("decode with whitespace");
    assert_eq!(decoded, b"Hello World");
}

#[test]
fn test_flat_opc_roundtrip_omml() {
    let math = MathNode::parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();

    let opc_xml =
        mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, 12.0).expect("package OMML flat OPC");
    assert!(opc_xml.contains("pkg:package"));
    assert!(opc_xml.contains("/word/document.xml"));
    assert!(opc_xml.contains("m:oMath"));
    assert!(opc_xml.contains(r#"w:ascii="Cambria Math""#));

    let recovered = flat_opc_to_mathml(&opc_xml).expect("parse OMML flat OPC");
    assert_eq!(recovered.find_all("mi")[0].text, "x");
    assert_eq!(recovered.find_all("mo")[0].text, "+");
    assert_eq!(recovered.find_all("mn")[0].text, "1");
}

#[test]
fn test_flat_opc_roundtrip_mathtype_ole() {
    let math =
        MathNode::parse("<math><mi>y</mi><mo>=</mo><msup><mi>x</mi><mn>2</mn></msup></math>")
            .unwrap();

    let opc_xml = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0)
        .expect("package MathType flat OPC");
    assert!(opc_xml.contains("pkg:package"));
    assert!(opc_xml.contains("/word/embeddings/oleObject"));
    assert!(opc_xml.contains("/word/media/equation"));
    assert!(opc_xml.contains("Equation.DSMT4"));

    let root = xml::parse(opc_xml.as_bytes()).unwrap();
    let object = root
        .iter()
        .into_iter()
        .find(|element| element.is(NS_O, "OLEObject"))
        .unwrap();
    let identifier = object.attr(None, "ObjectID").unwrap();
    assert!(identifier.strip_prefix('_').unwrap().parse::<i32>().is_ok());

    let recovered = flat_opc_to_mathml(&opc_xml).expect("parse MathType flat OPC");
    let mi_list = recovered.find_all("mi");
    assert!(mi_list.iter().any(|node| node.text == "y"));
    assert!(mi_list.iter().any(|node| node.text == "x"));
    let mn_list = recovered.find_all("mn");
    assert!(mn_list.iter().any(|node| node.text == "2"));
}

#[test]
fn ole_and_emf_embed_identical_independently_readable_mtef() {
    for source in [
        "<math><mi>x</mi><mo>+</mo><mn>1</mn></math>",
        "<math><mfrac><mi>π</mi><mn>3</mn></mfrac><mo>+</mo><mn>1</mn></math>",
        "<math><mtable><mtr><mtd><mi>x</mi></mtd><mtd><mn>2</mn></mtd></mtr></mtable></math>",
    ] {
        let math = MathNode::parse(source).unwrap();
        let selected = crate::mtef::select_tex_source(None, &math);
        let expected = crate::mtef::build_mtef_with_source(
            &mathml_to_mtef_bytes(&math).unwrap(),
            crate::SymbolNotation::default(),
            selected.as_deref(),
        );
        let package = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
        let root = xml::parse(package.as_bytes()).unwrap();
        let mut ole_mtef = None;
        let mut emf_mtef = None;
        for part in root.elements() {
            let Some(binary) = part.find(NS_PKG, "binaryData") else {
                continue;
            };
            let bytes = base64_decode(&binary.text()).unwrap();
            match part.attr(Some(NS_PKG), "contentType") {
                Some(CT_OLEOBJECT) => ole_mtef = crate::ole::extract_mtef_from_ole(&bytes),
                Some(CT_EMF) => emf_mtef = extract_mtef_from_emf(&bytes),
                _ => {}
            }
        }
        let ole = ole_mtef.expect("OLE must contain MTEF");
        let emf = emf_mtef.expect("EMF preview must also contain MTEF");
        assert_eq!(ole, expected);
        assert_eq!(emf, expected);
        let from_ole = mtef_to_mathml(&ole).expect("decode OLE without its EMF preview");
        let from_emf = mtef_to_mathml(&emf).expect("decode EMF without its OLE object");
        assert_eq!(from_ole.to_xml(), from_emf.to_xml());
    }
}

#[test]
fn legacy_headerless_preview_is_recovered_only_when_ole_matches() {
    let math = MathNode::parse("<math><mfrac><mi>π</mi><mn>3</mn></mfrac></math>").unwrap();
    let raw = mathml_to_mtef_bytes(&math).unwrap();
    assert_eq!(raw[0], 3); // Template tag was mistaken for MTEF v3.
    let complete = crate::mtef::build_mtef(&raw);
    let ole = make_ole(&make_equation_native(&raw)).unwrap();
    assert_eq!(
        crate::ole::repair_legacy_metafile_mtef(raw.clone(), Some(&ole)),
        complete
    );
    assert_eq!(
        crate::ole::repair_legacy_metafile_mtef(raw.clone(), None),
        raw
    );
    let package = mathml_to_flat_opc_with_metrics_and_source(
        &math,
        FlatOpcMode::ModernMathtypeOleEmf,
        12.0,
        crate::SymbolNotation::default(),
        None,
    )
    .unwrap()
    .xml;
    let root = xml::parse(package.as_bytes()).unwrap();
    let preview = root
        .elements()
        .find(|part| part.attr(Some(NS_PKG), "contentType") == Some(CT_EMF))
        .unwrap();
    let original = preview.find(NS_PKG, "binaryData").unwrap().text();
    let legacy = render_emf_with_mtef(&math, 12.0, Some(&raw)).unwrap();
    let package = package.replace(&original, &base64_encode(&legacy.emf));
    let recovered = flat_opc_to_mathml(&package).unwrap();
    assert_eq!(recovered.to_latex(), r"\frac{\pi}{3}");
}

#[test]
fn prefer_emf_mtef_and_fall_back_to_ole_when_preview_is_unreadable() {
    let old = MathNode::parse("<math><mi>x</mi></math>").unwrap();
    let new = MathNode::parse("<math><mi>y</mi></math>").unwrap();
    let package = mathml_to_flat_opc(&old, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
    let root = xml::parse(package.as_bytes()).unwrap();
    let preview = root
        .elements()
        .find(|part| part.attr(Some(NS_PKG), "contentType") == Some(CT_EMF))
        .unwrap();
    let original = preview.find(NS_PKG, "binaryData").unwrap().text();
    let replacement = crate::render_emf(&new, 12.0).unwrap();
    let updated = package.replace(&original, &base64_encode(&replacement.emf));
    assert_eq!(flat_opc_to_mathml(&updated).unwrap().to_latex(), "y");
    let damaged = package.replace(&original, &base64_encode(b"damaged EMF"));
    assert_eq!(flat_opc_to_mathml(&damaged).unwrap().to_latex(), "x");
}

#[test]
fn ole_and_emf_reuse_identical_mtef_bytes_including_source_comment() {
    let source = r"\mathit{ABC}+\mathbf{x^2-2x+1=0}";
    let math = crate::latex::parse_latex_to_mathml(source).unwrap();
    let expected = crate::mtef::build_mtef_with_source(
        &mathml_to_mtef_bytes(&math).unwrap(),
        crate::SymbolNotation::Textbook,
        Some(source),
    );
    let packaged = mathml_to_flat_opc_with_metrics_and_source(
        &math,
        FlatOpcMode::ModernMathtypeOleEmf,
        12.0,
        crate::SymbolNotation::Textbook,
        Some(source),
    )
    .unwrap();
    let root = xml::parse(packaged.xml.as_bytes()).unwrap();
    let mut ole_mtef = None;
    let mut emf_mtef = None;
    let mut emf_bytes = None;
    for part in root.elements() {
        let Some(binary) = part.find(NS_PKG, "binaryData") else {
            continue;
        };
        let bytes = base64_decode(&binary.text()).unwrap();
        match part.attr(Some(NS_PKG), "contentType") {
            Some(CT_OLEOBJECT) => ole_mtef = crate::ole::extract_mtef_from_ole(&bytes),
            Some(CT_EMF) => {
                emf_mtef = extract_mtef_from_emf(&bytes);
                emf_bytes = Some(bytes);
            }
            _ => {}
        }
    }
    assert_eq!(ole_mtef.as_deref(), Some(expected.as_slice()));
    assert_eq!(emf_mtef.as_deref(), Some(expected.as_slice()));
    assert_eq!(packaged.emf, emf_bytes);

    let decoded = flat_opc_to_decoded_with_kind(&packaged.xml, FlatOpcInputKind::Auto).unwrap();
    assert_eq!(decoded.verified_source.as_deref(), Some(source));
}

#[test]
fn conflicting_ole_and_preview_preserve_preview_precedence_and_verified_source_rules() {
    let ole_source = r"\mathit{A}+1";
    let preview_source = r"\mathbf{B}+3";
    let ole_math = crate::latex::parse_latex_to_mathml(ole_source).unwrap();
    let preview_math = crate::latex::parse_latex_to_mathml(preview_source).unwrap();

    // Base package carries OLE (`\mathit{A}+1` with verified source).
    let base = mathml_to_flat_opc_with_metrics_and_source(
        &ole_math,
        FlatOpcMode::ModernMathtypeOleEmf,
        12.0,
        crate::SymbolNotation::Textbook,
        Some(ole_source),
    )
    .unwrap();
    let root = xml::parse(base.xml.as_bytes()).unwrap();
    let original_emf_b64 = root
        .elements()
        .find(|part| part.attr(Some(NS_PKG), "contentType") == Some(CT_EMF))
        .unwrap()
        .find(NS_PKG, "binaryData")
        .unwrap()
        .text();

    // 1. Broken OLE link: preview has `\mathbf{B}+3` with verified source, OLE has `\mathit{A}+1`.
    let preview_with_source_mtef = crate::mtef::build_mtef_with_source(
        &mathml_to_mtef_bytes(&preview_math).unwrap(),
        crate::SymbolNotation::Textbook,
        Some(preview_source),
    );
    let preview_with_source_emf =
        render_emf_with_mtef(&preview_math, 12.0, Some(&preview_with_source_mtef)).unwrap();
    let broken_link = base.xml.replace(
        &original_emf_b64,
        &base64_encode(&preview_with_source_emf.emf),
    );
    let decoded = flat_opc_to_decoded_with_kind(&broken_link, FlatOpcInputKind::Auto).unwrap();
    assert_eq!(decoded.math.to_latex(), r"\mathbf{B}+3");
    assert_eq!(decoded.verified_source.as_deref(), Some(preview_source));

    // 2. Broken OLE link where preview has no comment: preview body wins and OLE source never leaks.
    let preview_no_source_mtef =
        crate::mtef::build_mtef(&mathml_to_mtef_bytes(&preview_math).unwrap());
    let preview_no_source_emf =
        render_emf_with_mtef(&preview_math, 12.0, Some(&preview_no_source_mtef)).unwrap();
    let broken_link_no_comment = base.xml.replace(
        &original_emf_b64,
        &base64_encode(&preview_no_source_emf.emf),
    );
    let decoded =
        flat_opc_to_decoded_with_kind(&broken_link_no_comment, FlatOpcInputKind::Auto).unwrap();
    assert_eq!(decoded.math.to_latex(), r"\mathbf{B}+3");
    assert_eq!(decoded.verified_source, None);

    // 3. Stale comment on preview (`\mathbf{B}+1` on body `\mathbf{B}+3`): body wins, comment rejected.
    let stale_preview_mtef = crate::mtef::build_mtef_with_source(
        &mathml_to_mtef_bytes(&preview_math).unwrap(),
        crate::SymbolNotation::Textbook,
        Some(r"\mathbf{B}+1"),
    );
    let stale_preview_emf =
        render_emf_with_mtef(&preview_math, 12.0, Some(&stale_preview_mtef)).unwrap();
    let stale_comment_pkg = base
        .xml
        .replace(&original_emf_b64, &base64_encode(&stale_preview_emf.emf));
    let decoded =
        flat_opc_to_decoded_with_kind(&stale_comment_pkg, FlatOpcInputKind::Auto).unwrap();
    assert_eq!(decoded.math.to_latex(), r"\mathbf{B}+3");
    assert_eq!(decoded.verified_source, None);

    // 4. Unreadable preview falls back to OLE body and OLE's verified source.
    let damaged_preview = base
        .xml
        .replace(&original_emf_b64, &base64_encode(b"damaged EMF"));
    let decoded = flat_opc_to_decoded_with_kind(&damaged_preview, FlatOpcInputKind::Auto).unwrap();
    assert_eq!(decoded.math.to_latex(), "A+1");
    assert_eq!(decoded.verified_source.as_deref(), Some(ole_source));

    // 5. Unreadable preview with stale OLE comment falls back to OLE body and rejects stale source.
    let stale_ole_mtef = crate::mtef::build_mtef_with_source(
        &mathml_to_mtef_bytes(&ole_math).unwrap(),
        crate::SymbolNotation::Textbook,
        Some(r"\mathit{A}+9"),
    );
    let stale_ole = make_ole(&crate::mtef::wrap_equation_native(&stale_ole_mtef)).unwrap();
    let original_ole_b64 = root
        .elements()
        .find(|part| part.attr(Some(NS_PKG), "contentType") == Some(CT_OLEOBJECT))
        .unwrap()
        .find(NS_PKG, "binaryData")
        .unwrap()
        .text();
    let damaged_preview_stale_ole =
        damaged_preview.replace(&original_ole_b64, &base64_encode(&stale_ole));
    let decoded =
        flat_opc_to_decoded_with_kind(&damaged_preview_stale_ole, FlatOpcInputKind::Auto).unwrap();
    assert_eq!(decoded.math.to_latex(), "A+1");
    assert_eq!(decoded.verified_source, None);
}

#[test]
fn repeated_imports_have_distinct_parts_shapes_and_relationships() {
    let math = MathNode::parse("<math><mi>x</mi></math>").unwrap();
    let mut seen = std::collections::HashSet::new();
    for _ in 0..16 {
        let names = make_mathtype_part_names();
        for id in [
            names.shape_id,
            names.object_id,
            names.ole_target,
            names.image_target,
            names.uid,
        ] {
            assert!(seen.insert(id));
        }
        let package = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
        let root = xml::parse(package.as_bytes()).unwrap();
        let rels = root
            .elements()
            .find(|part| part.attr(Some(NS_PKG), "name") == Some("/word/_rels/document.xml.rels"))
            .unwrap();
        let data = rels.find(NS_PKG, "xmlData").unwrap();
        for relationship in data.elements().flat_map(|rel_root| rel_root.elements()) {
            assert!(seen.insert(relationship.attr(None, "Id").unwrap().to_owned()));
        }
    }
}

#[test]
fn package_keeps_relationships_and_media_parts_linked() {
    let math = MathNode::parse("<math><mi>x</mi></math>").unwrap();
    let opc = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
    let root = xml::parse(opc.as_bytes()).unwrap();
    let parts: Vec<_> = root.elements().collect();

    assert!(opc.contains("Id=\"rIdOle"));
    assert!(opc.contains("Id=\"rIdImage"));
    assert!(parts.iter().any(|part| {
        part.attr(Some(NS_PKG), "name")
            .is_some_and(|name| name.starts_with("/word/embeddings/oleObject"))
    }));
    assert!(parts.iter().any(|part| {
        part.attr(Some(NS_PKG), "name")
            .is_some_and(|name| name.starts_with("/word/media/equation"))
    }));
}

#[test]
fn fraction_picture_remains_editable_after_repeated_saves() {
    let mut math =
        MathNode::parse("<math><mfrac><mi>π</mi><mn>3</mn></mfrac><mo>+</mo><mn>1</mn></math>")
            .unwrap();
    for _ in 0..3 {
        let opc = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
        let picture_only = opc
            .replace("/word/embeddings/oleObject", "/word/embeddings/dummy")
            .replace("ProgID=\"Equation.DSMT4\"", "ProgID=\"Unknown\"");
        math = flat_opc_to_mathml(&picture_only).unwrap();
        assert_eq!(math.find_all("mfrac").len(), 1);
        assert!(math.find_all("mi").iter().any(|node| node.text == "π"));
        assert!(math.find_all("mn").iter().any(|node| node.text == "3"));
        assert!(math.find_all("mn").iter().any(|node| node.text == "1"));
        assert!(math.find_all("mo").iter().any(|node| node.text == "+"));
    }
}

#[test]
fn test_flat_opc_emf_mtef_fallback() {
    let math = MathNode::parse("<math><mi>a</mi><mo>+</mo><mi>b</mi></math>").unwrap();

    let opc_xml = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0)
        .expect("package MathType flat OPC");

    // Simulate a document where the OLE bin part was stripped or corrupted,
    // leaving only the vector EMF with EMR_COMMENT MTEF.
    let stripped_xml = opc_xml.replace("/word/embeddings/oleObject", "/word/embeddings/dummy");
    // Also remove the OLEObject node from document.xml to simulate standalone picture
    let stripped_xml = stripped_xml.replace("ProgID=\"Equation.DSMT4\"", "ProgID=\"Unknown\"");

    let recovered = flat_opc_to_mathml(&stripped_xml).expect("parse EMF MTEF fallback");
    let mi_list = recovered.find_all("mi");
    assert!(mi_list.iter().any(|node| node.text == "a"));
    assert!(mi_list.iter().any(|node| node.text == "b"));
}

#[test]
fn test_raw_snippet_fallback() {
    let raw_omml = r#"<w:p xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E=mc</m:t></m:r></m:oMath></w:p>"#;
    let recovered = flat_opc_to_mathml(raw_omml).expect("parse raw snippet");
    let tokens: Vec<(&str, &str)> = recovered.children[0]
        .children
        .iter()
        .map(|node| (node.tag.as_str(), node.text.as_str()))
        .collect();
    assert_eq!(tokens, [("mi", "E"), ("mo", "="), ("mi", "mc")]);
}

#[test]
fn test_wps_xmlpackage_namespace() {
    let math = MathNode::parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();
    let opc_xml = mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, 12.0).unwrap();
    let wps_opc = opc_xml.replace(
        "http://schemas.microsoft.com/office/2006/xml/packaging",
        "http://schemas.microsoft.com/office/2006/xmlPackage",
    );
    let recovered = flat_opc_to_mathml(&wps_opc).expect("should parse WPS xmlPackage");
    assert_eq!(recovered.find_all("mi")[0].text, "x");
}

#[test]
fn test_wps_xmlpackage_mathtype_ole() {
    let math =
        MathNode::parse("<math><mi>y</mi><mo>=</mo><msup><mi>x</mi><mn>2</mn></msup></math>")
            .unwrap();
    let opc_xml = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
    let wps_opc = opc_xml.replace(
        "http://schemas.microsoft.com/office/2006/xml/packaging",
        "http://schemas.microsoft.com/office/2006/xmlPackage",
    );
    let recovered = flat_opc_to_mathml(&wps_opc).expect("should parse WPS MathType xmlPackage");
    assert!(recovered.find_all("mi").iter().any(|node| node.text == "y"));
    assert!(recovered.find_all("mi").iter().any(|node| node.text == "x"));
    assert!(recovered.find_all("mn").iter().any(|node| node.text == "2"));
}

#[test]
fn test_bridge_decode_xmlpackage_omml() {
    let xml = r#"<?xml version="1.0" standalone="yes"?>
<?mso-application progid="Word.Document"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
        <w:body>
          <w:p>
            <m:oMath><m:r><m:t>x+1</m:t></m:r></m:oMath>
          </w:p>
        </w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
</pkg:package>"#;
    let math = crate::docx::flat_opc_to_mathml(xml).expect("decode xmlpackage");
    assert_eq!(math.to_latex(), "x+1");
}

#[test]
fn bulk_extract_omaths_preserves_order_skips_bloated_parts_and_guards_count() {
    let pkg = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/styles.xml" pkg:contentType="application/xml">
    <pkg:xmlData><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>ignored</m:t></m:r></m:oMath></w:styles></pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/theme/theme1.xml" pkg:contentType="application/xml">
    <pkg:xmlData><a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"/></pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                  xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
                  xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
        <w:body>
          <w:p>
            <m:oMath><m:r><m:t>a+1</m:t></m:r><m:oMath><m:r><m:t>nested</m:t></m:r></m:oMath></m:oMath>
            <mc:AlternateContent>
              <mc:Choice Requires="w14"><m:oMath><m:r><m:t>b+2</m:t></m:r></m:oMath></mc:Choice>
              <mc:Fallback><m:oMath><m:r><m:t>fallback_ignored</m:t></m:r></m:oMath></mc:Fallback>
            </mc:AlternateContent>
            <mc:AlternateContent>
              <mc:Fallback><m:oMath><m:r><m:t>c+3</m:t></m:r></m:oMath></mc:Fallback>
            </mc:AlternateContent>
          </w:p>
        </w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
</pkg:package>"#;

    let mismatch =
        extract_flat_opc_equations_in_order(pkg, FlatOpcTargetKind::OMaths, Some(2)).unwrap();
    assert_eq!(
        mismatch,
        FlatOpcBatchExtractOutcome::Mismatch { extracted_count: 3 }
    );

    let outcome =
        extract_flat_opc_equations_in_order(pkg, FlatOpcTargetKind::OMaths, Some(3)).unwrap();
    let FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    } = outcome
    else {
        panic!("expected Ok outcome");
    };
    assert_eq!(extracted_count, 3);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].latex.as_deref(), Some(r"a+1\mathrm{nested}"));
    assert_eq!(items[1].latex.as_deref(), Some("b+2"));
    assert_eq!(items[2].latex.as_deref(), Some("c+3"));
}

#[test]
fn bulk_extract_inline_shapes_handles_mixed_shapes_anchors_and_failures() {
    let math_one = MathNode::parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();
    let mtef_one = mathml_to_mtef_bytes(&math_one).unwrap();
    let ole_one = make_ole(&make_equation_native(&mtef_one)).unwrap();
    let complete_one = crate::mtef::build_mtef(&mtef_one);
    let emf_one = render_emf_with_mtef(&math_one, 12.0, Some(&complete_one)).unwrap();

    let math_two = MathNode::parse("<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>").unwrap();
    let mtef_two = mathml_to_mtef_bytes(&math_two).unwrap();
    let complete_two = crate::mtef::build_mtef(&mtef_two);
    let emf_two = render_emf_with_mtef(&math_two, 12.0, Some(&complete_two)).unwrap();

    let pkg = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/_rels/document.xml.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml">
    <pkg:xmlData>
      <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="rIdOle1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
        <Relationship Id="rIdImg1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
        <Relationship Id="rIdPng" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/photo.png"/>
        <Relationship Id="rIdImg2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation2.emf"/>
        <Relationship Id="rIdBadOle" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/badOle.bin"/>
      </Relationships>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                  xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
                  xmlns:v="urn:schemas-microsoft-com:vml"
                  xmlns:o="urn:schemas-microsoft-com:office:office"
                  xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
                  xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
                  xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"
                  xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
        <w:body>
          <w:p>
            <w:r>
              <w:object>
                <v:shape id="s1" o:ole=""><v:imagedata r:id="rIdImg1"/></v:shape>
                <o:OLEObject ProgID="Equation.DSMT4" r:id="rIdOle1"/>
              </w:object>
            </w:r>
            <w:r>
              <w:drawing>
                <wp:anchor><wp:docPr id="99" name="Floating"/></wp:anchor>
              </w:drawing>
            </w:r>
            <w:r>
              <mc:AlternateContent>
                <mc:Choice Requires="wps">
                  <w:drawing>
                    <wp:inline>
                      <wp:docPr id="2" name="Photo"/>
                      <a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:embed="rIdPng"/></pic:blipFill></pic:pic></a:graphicData></a:graphic>
                    </wp:inline>
                  </w:drawing>
                </mc:Choice>
                <mc:Fallback>
                  <w:pict><v:shape id="s_fallback"><v:imagedata r:id="rIdPng"/></v:shape></w:pict>
                </mc:Fallback>
              </mc:AlternateContent>
            </w:r>
            <w:r>
              <w:pict>
                <v:shape id="s3" alt="EqnTide equation"><v:imagedata r:id="rIdImg2"/></v:shape>
              </w:pict>
            </w:r>
            <w:r>
              <w:object>
                <v:shape id="s4" o:ole=""/>
                <o:OLEObject ProgID="Equation.DSMT4" r:id="rIdBadOle"/>
              </w:object>
            </w:r>
          </w:p>
        </w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/oleObject1.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/equation1.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/photo.png" pkg:contentType="image/png">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/equation2.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/badOle.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
</pkg:package>"#,
        base64_encode(&ole_one),
        base64_encode(&emf_one.emf),
        base64_encode(b"\x89PNG\r\n\x1a\n"),
        base64_encode(&emf_two.emf),
        base64_encode(b"CORRUPT-OLE-BYTES"),
    );

    let outcome =
        extract_flat_opc_equations_in_order(&pkg, FlatOpcTargetKind::InlineShapes, Some(4))
            .unwrap();
    let FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    } = outcome
    else {
        panic!("expected Ok outcome");
    };
    assert_eq!(extracted_count, 4);
    assert!(items[0].is_equation && items[0].ok);
    assert_eq!(items[0].latex.as_deref(), Some("x+1"));

    assert!(!items[1].is_equation && !items[1].ok);
    assert!(items[1].latex.is_none());
    assert!(items[1].error.is_none());

    assert!(items[2].is_equation && items[2].ok);
    assert_eq!(items[2].latex.as_deref(), Some(r"\frac{a}{b}"));

    assert!(items[3].is_equation && !items[3].ok);
    assert!(items[3].error.is_some());
    assert_eq!(
        items[3].diagnostic_payload,
        Some(FlatOpcDiagnosticPayload::Binary(
            "ole.bin".into(),
            b"CORRUPT-OLE-BYTES".to_vec()
        ))
    );
}

#[test]
fn bulk_extract_inline_shapes_edge_cases_nested_pict_non_eq_ole_legacy_repair_and_corrupt_metafile()
{
    // Legacy headerless MTEF in EMF preview repaired using matching OLE bytes (\frac{\pi}{3}).
    let legacy_math = MathNode::parse("<math><mfrac><mi>π</mi><mn>3</mn></mfrac></math>").unwrap();
    let legacy_raw = mathml_to_mtef_bytes(&legacy_math).unwrap();
    assert_eq!(legacy_raw[0], 3);
    let legacy_ole = make_ole(&make_equation_native(&legacy_raw)).unwrap();
    let legacy_emf = render_emf_with_mtef(&legacy_math, 12.0, Some(&legacy_raw)).unwrap();

    let pkg = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/_rels/document.xml.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml">
    <pkg:xmlData>
      <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="rIdLegOle" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/legacy.bin"/>
        <Relationship Id="rIdLegEmf" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/legacy.emf"/>
        <Relationship Id="rIdExcelOle" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/excel.bin"/>
        <Relationship Id="rIdExcelEmf" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/excel.emf"/>
        <Relationship Id="rIdBadEmf" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/broken.emf"/>
        <Relationship Id="rIdBadWmf" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/broken.wmf"/>
      </Relationships>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                  xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
                  xmlns:v="urn:schemas-microsoft-com:vml"
                  xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body>
          <w:p>
            <w:r>
              <w:object>
                <w:pict><v:shape id="nested" o:ole=""><v:imagedata r:id="rIdLegEmf"/></v:shape></w:pict>
                <o:OLEObject ProgID="Equation.DSMT4" r:id="rIdLegOle"/>
              </w:object>
            </w:r>
            <w:r>
              <w:object>
                <v:shape id="excel" o:ole=""><v:imagedata r:id="rIdExcelEmf"/></v:shape>
                <o:OLEObject ProgID="Excel.Sheet.12" r:id="rIdExcelOle"/>
              </w:object>
            </w:r>
            <w:r>
              <w:pict>
                <v:shape id="bad_emf" alt="EqnTide equation"><v:imagedata r:id="rIdBadEmf"/></v:shape>
              </w:pict>
            </w:r>
            <w:r>
              <w:pict>
                <v:shape id="bad_wmf" alt="EqnTide equation"><v:imagedata r:id="rIdBadWmf"/></v:shape>
              </w:pict>
            </w:r>
          </w:p>
        </w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/legacy.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/legacy.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/excel.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/excel.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/broken.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/broken.wmf" pkg:contentType="image/x-wmf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
</pkg:package>"#,
        base64_encode(&legacy_ole),
        base64_encode(&legacy_emf.emf),
        base64_encode(b"NOT-AN-EQUATION-EXCEL-OLE"),
        base64_encode(b"PLAIN-EMF-WITHOUT-MTEF"),
        base64_encode(b"BROKEN-EMF-PAYLOAD"),
        base64_encode(b"\xD7\xCD\xC6\x9ABROKEN-WMF"),
    );

    let outcome =
        extract_flat_opc_equations_in_order(&pkg, FlatOpcTargetKind::InlineShapes, Some(4))
            .unwrap();
    let FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    } = outcome
    else {
        panic!("expected Ok outcome");
    };
    assert_eq!(extracted_count, 4);

    // 0: <w:object> with nested <w:pict> is counted once and repairs legacy headerless MTEF.
    assert!(items[0].is_equation && items[0].ok);
    assert_eq!(items[0].latex.as_deref(), Some(r"\frac{\pi}{3}"));

    // 1: Non-equation Excel OLE is classified as non-equation with no error or payload.
    assert!(!items[1].is_equation && !items[1].ok);
    assert!(items[1].latex.is_none());
    assert!(items[1].error.is_none());
    assert!(items[1].diagnostic_payload.is_none());

    // 2: Corrupt EMF equation captures equation.emf binary payload.
    assert!(items[2].is_equation && !items[2].ok);
    assert_eq!(
        items[2].diagnostic_payload,
        Some(FlatOpcDiagnosticPayload::Binary(
            "equation.emf".into(),
            b"BROKEN-EMF-PAYLOAD".to_vec()
        ))
    );

    // 3: Corrupt WMF equation captures equation.wmf binary payload.
    assert!(items[3].is_equation && !items[3].ok);
    assert_eq!(
        items[3].diagnostic_payload,
        Some(FlatOpcDiagnosticPayload::Binary(
            "equation.wmf".into(),
            b"\xD7\xCD\xC6\x9ABROKEN-WMF".to_vec()
        ))
    );
}

#[test]
fn bulk_extract_parallel_omaths_preserves_exact_document_order() {
    let mut omath_xml = String::new();
    for idx in 1..=16usize {
        omath_xml.push_str(&format!("<m:oMath><m:r><m:t>x+{idx}</m:t></m:r></m:oMath>"));
    }
    let pkg = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                  xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
        <w:body><w:p>{omath_xml}</w:p></w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
</pkg:package>"#
    );

    let outcome =
        extract_flat_opc_equations_in_order(&pkg, FlatOpcTargetKind::OMaths, Some(16)).unwrap();
    let FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    } = outcome
    else {
        panic!("expected Ok outcome");
    };
    assert_eq!(extracted_count, 16);
    for (idx, item) in items.iter().enumerate() {
        assert!(item.is_equation && item.ok);
        assert_eq!(
            item.latex.as_deref(),
            Some(format!("x+{}", idx + 1).as_str())
        );
    }
}

#[test]
fn mixed_flat_opc_package_respects_omml_and_mathtype_kind_hints() {
    let mt_math = MathNode::parse("<math><mfrac><mi>x</mi><mi>y</mi></mfrac></math>").unwrap();
    let mtef_bytes = mathml_to_mtef_bytes(&mt_math).unwrap();
    let ole_bytes = make_ole(&make_equation_native(&mtef_bytes)).unwrap();
    let complete_mtef = crate::mtef::build_mtef(&mtef_bytes);
    let emf_pic = render_emf_with_mtef(&mt_math, 12.0, Some(&complete_mtef)).unwrap();

    let mixed_pkg = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/_rels/document.xml.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml">
    <pkg:xmlData>
      <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="rIdOle1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
        <Relationship Id="rIdImg1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
      </Relationships>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                  xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
                  xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
                  xmlns:v="urn:schemas-microsoft-com:vml"
                  xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body>
          <w:p>
            <w:r>
              <w:object>
                <v:shape id="s1" o:ole=""><v:imagedata r:id="rIdImg1"/></v:shape>
                <o:OLEObject ProgID="Equation.DSMT4" r:id="rIdOle1"/>
              </w:object>
            </w:r>
            <m:oMath><m:r><m:t>a+b</m:t></m:r></m:oMath>
          </w:p>
        </w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/oleObject1.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/equation1.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
</pkg:package>"#,
        base64_encode(&ole_bytes),
        base64_encode(&emf_pic.emf),
    );

    // An over-limit preview must not silently select another equation in the package.
    let records = crate::mtef::embellished_char(crate::mtef::TF_VARIABLE, 'x' as u32, &[2; 33]);
    let bad_preview =
        render_emf_with_mtef(&mt_math, 12.0, Some(&crate::mtef::build_mtef(&records))).unwrap();
    let oversized = mixed_pkg.replace(
        &base64_encode(&emf_pic.emf),
        &base64_encode(&bad_preview.emf),
    );
    let error = flat_opc_to_mathml(&oversized).unwrap_err();
    assert!(error.to_string().contains("32 embellishments"));
    let FlatOpcBatchExtractOutcome::Ok { items, .. } =
        extract_flat_opc_equations_in_order(&oversized, FlatOpcTargetKind::InlineShapes, Some(1))
            .unwrap()
    else {
        panic!("expected one inline shape")
    };
    assert!(!items[0].ok);
    assert!(items[0]
        .error
        .as_deref()
        .unwrap()
        .contains("32 embellishments"));

    // Explicit OMML hint extracts <m:oMath> and ignores sibling MathType OLE/EMF parts.
    assert_eq!(
        flat_opc_to_mathml_with_kind(&mixed_pkg, FlatOpcInputKind::Omml)
            .unwrap()
            .to_latex(),
        "a+b"
    );
    // Explicit MathType hint extracts MathType EMF/OLE and ignores sibling <m:oMath>.
    assert_eq!(
        flat_opc_to_mathml_with_kind(&mixed_pkg, FlatOpcInputKind::Mathtype)
            .unwrap()
            .to_latex(),
        r"\frac{x}{y}"
    );
    // Default auto mode remains backward-compatible (metafile -> ole -> omml).
    assert_eq!(
        flat_opc_to_mathml(&mixed_pkg).unwrap().to_latex(),
        r"\frac{x}{y}"
    );

    // Mismatched explicit hint on single-kind package returns an error instead of cross-decoding.
    let omml_only = mathml_to_flat_opc(
        &MathNode::parse("<math><mi>a</mi><mo>+</mo><mi>b</mi></math>").unwrap(),
        FlatOpcMode::ModernOmml,
        12.0,
    )
    .unwrap();
    let mathtype_only =
        mathml_to_flat_opc(&mt_math, FlatOpcMode::ModernMathtypeOleEmf, 12.0).unwrap();
    assert!(flat_opc_to_mathml_with_kind(&omml_only, FlatOpcInputKind::Mathtype).is_err());
    assert!(flat_opc_to_mathml_with_kind(&mathtype_only, FlatOpcInputKind::Omml).is_err());

    // Raw XML selection snippet with both <m:oMath> and <pkg:binaryData> honors explicit hints too.
    let raw_mixed = format!(
        r#"<w:p xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:pkg="{NS_PKG}"><m:oMath><m:r><m:t>a+b</m:t></m:r></m:oMath><pkg:binaryData>{}</pkg:binaryData></w:p>"#,
        base64_encode(&emf_pic.emf),
    );
    assert_eq!(
        flat_opc_to_mathml_with_kind(&raw_mixed, FlatOpcInputKind::Omml)
            .unwrap()
            .to_latex(),
        "a+b"
    );
    assert_eq!(
        flat_opc_to_mathml_with_kind(&raw_mixed, FlatOpcInputKind::Mathtype)
            .unwrap()
            .to_latex(),
        r"\frac{x}{y}"
    );
    assert_eq!(flat_opc_to_mathml(&raw_mixed).unwrap().to_latex(), "a+b");
}

#[test]
fn bulk_extract_respects_mtype_alternate_content_fallback_for_omaths_and_inline_shapes() {
    let math = MathNode::parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>").unwrap();
    let mtef_bytes = mathml_to_mtef_bytes(&math).unwrap();
    let ole_bytes = make_ole(&make_equation_native(&mtef_bytes)).unwrap();
    let complete_mtef = crate::mtef::build_mtef(&mtef_bytes);
    let emf_pic = render_emf_with_mtef(&math, 12.0, Some(&complete_mtef)).unwrap();

    let pkg = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/word/_rels/document.xml.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml">
    <pkg:xmlData>
      <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="rIdOle1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
        <Relationship Id="rIdImg1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
      </Relationships>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>
      <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                  xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
                  xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
                  xmlns:v="urn:schemas-microsoft-com:vml"
                  xmlns:o="urn:schemas-microsoft-com:office:office"
                  xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
                  xmlns:mtype="urn:mathtype:oleobject">
        <w:body>
          <w:p>
            <mc:AlternateContent>
              <mc:Choice Requires="mtype">
                <w:r>
                  <w:object>
                    <v:shape id="s1" o:ole=""><v:imagedata r:id="rIdImg1"/></v:shape>
                    <o:OLEObject ProgID="Equation.DSMT4" r:id="rIdOle1"/>
                  </w:object>
                </w:r>
              </mc:Choice>
              <mc:Fallback>
                <m:oMath><m:r><m:t>y+2</m:t></m:r></m:oMath>
              </mc:Fallback>
            </mc:AlternateContent>
            <mc:AlternateContent>
              <mc:Choice Requires="w14"><m:oMath><m:r><m:t>z+3</m:t></m:r></m:oMath></mc:Choice>
              <mc:Fallback><m:oMath><m:r><m:t>ignored_fallback</m:t></m:r></m:oMath></mc:Fallback>
            </mc:AlternateContent>
          </w:p>
        </w:body>
      </w:document>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/oleObject1.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/equation1.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
</pkg:package>"#,
        base64_encode(&ole_bytes),
        base64_encode(&emf_pic.emf),
    );

    let omath_outcome =
        extract_flat_opc_equations_in_order(&pkg, FlatOpcTargetKind::OMaths, Some(2)).unwrap();
    let FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    } = omath_outcome
    else {
        panic!("expected Ok outcome for OMaths");
    };
    assert_eq!(extracted_count, 2);
    assert_eq!(items[0].latex.as_deref(), Some("y+2"));
    assert_eq!(items[1].latex.as_deref(), Some("z+3"));

    let shape_outcome =
        extract_flat_opc_equations_in_order(&pkg, FlatOpcTargetKind::InlineShapes, Some(0))
            .unwrap();
    let FlatOpcBatchExtractOutcome::Ok {
        extracted_count: shape_count,
        items: shape_items,
    } = shape_outcome
    else {
        panic!("expected Ok outcome for InlineShapes");
    };
    assert_eq!(shape_count, 0);
    assert!(shape_items.is_empty());
}
