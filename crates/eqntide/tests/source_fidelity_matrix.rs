//! End-to-end source, body, and preview verification across real MathType fixtures and batch DOCX.

use std::io::{Cursor, Write as _};

use eqntide::docx::{convert_bytes_with, flat_opc_to_decoded, EmbedMode, Options};
use eqntide::latex::parse_latex_to_mathml;
use eqntide::mtef::decode::{try_mtef_to_decoded, try_ole_to_decoded};
use eqntide::mtef::{build_mtef, build_mtef_with_source, wrap_equation_native};
use eqntide::ole::{extract_mtef_from_emf, extract_mtef_from_ole, make_ole};
use eqntide::render::emf::render_emf_with_mtef;
use eqntide::service::{convert_flat_opc_batch, ConvertFlatOpcBatchRequest, FlatOpcSelection};
use eqntide::{mathml_to_flat_opc, mathml_to_mtef_bytes, FlatOpcMode, SymbolNotation};

/// Minimal self-contained MathType `\text{(c.g.c)}` OLE MTEF stream (`text1_mathtype.docx`).
const MATHTYPE_TEXT_SAMPLE_HEX: &str = concat!(
    "050100070c44534d54370001662254655820496e707574204c616e6775616765005c74657874",
    "7b28632e672e63297d001357696e416c6c4261736963436f6465506167657300110554696d65",
    "73204e657720526f6d616e00110353796d626f6c001105436f7572696572204e657700110",
    "44d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f4150f4100f445",
    "f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f40f48f417f48f41",
    "00f21a5f445f45f45f45f45f410f0c01000100010202020200020001010100030001000400",
    "000a010010000000000000000f01020081280002008163000200812e00020081670002008",
    "12e00020081630002008129000000",
);

fn decode_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect()
}

fn wrap_flat_opc_with_parts(doc_xml: &str, ole: &[u8], emf: &[u8]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
  <pkg:part pkg:name="/_rels/.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml">
    <pkg:xmlData>
      <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
      </Relationships>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/_rels/document.xml.rels" pkg:contentType="application/vnd.openxmlformats-package.relationships+xml">
    <pkg:xmlData>
      <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
        <Relationship Id="rIdOle1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
        <Relationship Id="rIdImg1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
      </Relationships>
    </pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/document.xml" pkg:contentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml">
    <pkg:xmlData>{doc_xml}</pkg:xmlData>
  </pkg:part>
  <pkg:part pkg:name="/word/embeddings/oleObject1.bin" pkg:contentType="application/vnd.openxmlformats-officedocument.oleObject">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
  <pkg:part pkg:name="/word/media/equation1.emf" pkg:contentType="image/x-emf">
    <pkg:binaryData>{}</pkg:binaryData>
  </pkg:part>
</pkg:package>"#,
        eqntide::base64_encode(ole),
        eqntide::base64_encode(emf),
    )
}

#[test]
fn task_4_1_external_mathtype_edits_broken_links_and_batch_matrix() {
    // 1. External MathType Toggle TeX sample (`\text{(c.g.c)}`).
    let mt_sample = decode_hex(MATHTYPE_TEXT_SAMPLE_HEX);
    let mt_decoded = try_mtef_to_decoded(&mt_sample).unwrap().unwrap();
    assert_eq!(
        mt_decoded.verified_source.as_deref(),
        Some(r"\text{(c.g.c)}")
    );
    let mt_emf = render_emf_with_mtef(&mt_decoded.math, 12.0, Some(&mt_sample)).unwrap();
    assert_eq!(
        extract_mtef_from_emf(&mt_emf.emf).unwrap(),
        mt_sample,
        "external MathType MTEF survives EMF preview roundtrip"
    );

    // 2. External MathType edit (`1` -> `3` without comment, modeling `text2_mathtype.docx`):
    //    body updates to `3`, `verified_source` is None, batch Toggle LaTeX falls back cleanly.
    let edited_math = parse_latex_to_mathml(r"\mathbf{x^2-2x+3=0}").unwrap();
    let edited_mtef = build_mtef(&mathml_to_mtef_bytes(&edited_math).unwrap());
    let edited_ole = make_ole(&wrap_equation_native(&edited_mtef)).unwrap();
    let edited_emf = render_emf_with_mtef(&edited_math, 12.0, Some(&edited_mtef))
        .unwrap()
        .emf;
    let doc_xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p><w:r><w:object><v:shape id="s1" o:ole="" style="width:10pt;height:10pt"><v:imagedata r:id="rIdImg1"/></v:shape><o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ObjectID="_1" r:id="rIdOle1"/></w:object></w:r></w:p></w:body></w:document>"#;
    let edited_pkg = wrap_flat_opc_with_parts(doc_xml, &edited_ole, &edited_emf);
    let edited_decoded = flat_opc_to_decoded(&edited_pkg).unwrap();
    assert_eq!(edited_decoded.verified_source, None);
    assert!(edited_decoded.math.to_latex().contains('3'));
    let toggle_edited = convert_flat_opc_batch(&ConvertFlatOpcBatchRequest {
        flat_opc: edited_pkg.into(),
        target_kind: FlatOpcSelection::InlineShapes,
        expected_count: Some(1),
    })
    .unwrap();
    assert_eq!(
        toggle_edited.items[0].latex.as_deref(),
        Some(edited_decoded.math.to_latex().as_str())
    );

    // 3. Stale comment on preview + broken OLE link precedence (`\mathbf{B}+3` preview over `\mathit{A}+1` OLE).
    let ole_src = r"\mathit{A}+1";
    let ole_math = parse_latex_to_mathml(ole_src).unwrap();
    let ole_mtef = build_mtef_with_source(
        &mathml_to_mtef_bytes(&ole_math).unwrap(),
        SymbolNotation::Textbook,
        Some(ole_src),
    );
    let ole_bin = make_ole(&wrap_equation_native(&ole_mtef)).unwrap();
    let preview_src = r"\mathbf{B}+3";
    let preview_math = parse_latex_to_mathml(preview_src).unwrap();
    let preview_mtef = build_mtef_with_source(
        &mathml_to_mtef_bytes(&preview_math).unwrap(),
        SymbolNotation::Textbook,
        Some(preview_src),
    );
    let preview_emf = render_emf_with_mtef(&preview_math, 12.0, Some(&preview_mtef))
        .unwrap()
        .emf;
    let broken_link_pkg = wrap_flat_opc_with_parts(doc_xml, &ole_bin, &preview_emf);
    let broken_decoded = flat_opc_to_decoded(&broken_link_pkg).unwrap();
    assert_eq!(broken_decoded.math.to_latex(), r"\mathbf{B}+3");
    assert_eq!(broken_decoded.verified_source.as_deref(), Some(preview_src));

    let stale_mtef = build_mtef_with_source(
        &mathml_to_mtef_bytes(&preview_math).unwrap(),
        SymbolNotation::Textbook,
        Some(r"\mathbf{B}+1"),
    );
    let stale_emf = render_emf_with_mtef(&preview_math, 12.0, Some(&stale_mtef))
        .unwrap()
        .emf;
    let stale_pkg = wrap_flat_opc_with_parts(doc_xml, &ole_bin, &stale_emf);
    let stale_decoded = flat_opc_to_decoded(&stale_pkg).unwrap();
    assert_eq!(stale_decoded.math.to_latex(), r"\mathbf{B}+3");
    assert_eq!(stale_decoded.verified_source, None);

    // 4. Batch DOCX conversion (`convert_bytes_with`) across ASCII OMML + Vietnamese OMML:
    //    OLE and EMF share byte-identical MTEF; ASCII writes record 102, Vietnamese omits safely.
    let ascii_omml = eqntide::mathml_to_omml_xml(
        &parse_latex_to_mathml(r"\triangle ABC \backsim \triangle DEF").unwrap(),
    )
    .unwrap();
    let vi_omml =
        eqntide::mathml_to_omml_xml(&parse_latex_to_mathml(r"x\text{ (điều kiện 1)}").unwrap())
            .unwrap();
    let batch_doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body><w:p>{ascii_omml}{vi_omml}</w:p></w:body>
</w:document>"#
    );
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="xml" ContentType="application/xml"/>
</Types>"#;
    let mut zip_writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let file_opts = zip::write::SimpleFileOptions::default();
    zip_writer
        .start_file("[Content_Types].xml", file_opts)
        .unwrap();
    zip_writer.write_all(ct_xml.as_bytes()).unwrap();
    zip_writer
        .start_file("word/document.xml", file_opts)
        .unwrap();
    zip_writer.write_all(batch_doc.as_bytes()).unwrap();
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let (converted_docx, summary) = convert_bytes_with(
        &src_docx,
        &Options {
            mode: EmbedMode::Preview,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!((summary.converted, summary.errors), (2, 0));

    let mut archive = zip::ZipArchive::new(Cursor::new(converted_docx)).unwrap();
    for (index, expected_source) in [
        Some(
            parse_latex_to_mathml(r"\triangle ABC \backsim \triangle DEF")
                .unwrap()
                .to_latex(),
        ),
        None,
    ]
    .into_iter()
    .enumerate()
    {
        let idx = index + 1;
        let mut ole = Vec::new();
        std::io::Read::read_to_end(
            &mut archive
                .by_name(&format!("word/embeddings/oleObject{idx}.bin"))
                .unwrap(),
            &mut ole,
        )
        .unwrap();
        let mut emf = Vec::new();
        std::io::Read::read_to_end(
            &mut archive
                .by_name(&format!("word/media/equation{idx}.emf"))
                .unwrap(),
            &mut emf,
        )
        .unwrap();
        let ole_mtef = extract_mtef_from_ole(&ole).unwrap();
        let emf_mtef = extract_mtef_from_emf(&emf).unwrap();
        assert_eq!(ole_mtef, emf_mtef);
        let decoded = try_ole_to_decoded(&ole).unwrap().unwrap();
        assert_eq!(decoded.verified_source, expected_source);
        if index == 1 {
            assert_eq!(
                decoded.math.to_latex(),
                parse_latex_to_mathml(r"x\text{ (điều kiện 1)}")
                    .unwrap()
                    .to_latex()
            );
        }
    }

    // Also smoke-check `mathml_to_flat_opc` for generated comment fidelity.
    let flat = mathml_to_flat_opc(
        &parse_latex_to_mathml("a+b").unwrap(),
        FlatOpcMode::ModernMathtypeOleEmf,
        12.0,
    )
    .unwrap();
    assert_eq!(
        flat_opc_to_decoded(&flat)
            .unwrap()
            .verified_source
            .as_deref(),
        Some("a+b")
    );
}
