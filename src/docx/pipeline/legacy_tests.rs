use super::*;
use crate::omml::decode::NS_M;
use crate::{extract_mtef_from_emf, MathNode};
use std::io::{Cursor, Write};

fn make_legacy_wmf_docx(preview_emf: &[u8]) -> Vec<u8> {
    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:v="urn:schemas-microsoft-com:vml">
  <w:body>
    <w:p>
      <w:r>
        <w:pict>
          <v:shape id="_x0000_i1025" style="width:10pt;height:10pt">
            <v:imagedata r:id="rId1"/>
          </v:shape>
        </w:pict>
      </w:r>
    </w:p>
  </w:body>
</w:document>"#;

    let rels_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/legacy_equation.emf"/>
</Relationships>"#;

    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Default Extension="wmf" ContentType="image/x-wmf"/>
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
    zip_writer.write_all(doc_xml.as_bytes()).unwrap();
    zip_writer
        .start_file("word/_rels/document.xml.rels", file_opts)
        .unwrap();
    zip_writer.write_all(rels_xml.as_bytes()).unwrap();
    zip_writer
        .start_file("word/media/legacy_equation.emf", file_opts)
        .unwrap();
    zip_writer.write_all(preview_emf).unwrap();
    zip_writer.finish().unwrap().into_inner()
}

#[test]
fn test_normalize_legacy_wmf_to_modern_mathtype() {
    let node = MathNode::with_children("math", vec![MathNode::leaf("mi", "x")]);
    let preview = crate::render::emf::render_emf(&node, 12.0).unwrap();
    let src_docx = make_legacy_wmf_docx(&preview.emf);

    // Normalize the standalone metafile to Modern MathType.
    let (converted_docx, summary) = convert_bytes(&src_docx).unwrap();

    assert_eq!(summary.found, 1);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&converted_docx).unwrap();
    // Old image should be cleaned up
    assert!(!package.contains("word/media/legacy_equation.emf"));
    // New oleObject1.bin and equation1.emf should exist
    assert!(package.contains("word/embeddings/oleObject1.bin"));
    assert!(package.contains("word/media/equation1.emf"));

    // Verify document.xml has Equation.DSMT4 ProgID
    let doc_str = String::from_utf8(package.get("word/document.xml").unwrap().to_vec()).unwrap();
    assert!(doc_str.contains("Equation.DSMT4"));

    // Verify the generated EMF contains valid embedded MTEF
    let new_emf = package.get("word/media/equation1.emf").unwrap();
    let extracted_mtef = extract_mtef_from_emf(new_emf).expect("extract MTEF from normalized EMF");
    assert_eq!(extracted_mtef[0], 5);
}

#[test]
fn test_normalize_legacy_wmf_to_modern_omml() {
    let node = MathNode::with_children("math", vec![MathNode::leaf("mi", "y")]);
    let preview = crate::render::emf::render_emf(&node, 12.0).unwrap();
    let src_docx = make_legacy_wmf_docx(&preview.emf);

    // Normalize the standalone metafile to native OMML.
    let (converted_docx, summary) = crate::docx::convert_bytes_to_omml_with(
        &src_docx,
        &ToOmmlOptions {
            math_font: None,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(summary.found, 1);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&converted_docx).unwrap();
    let doc_el = xml::parse(package.get("word/document.xml").unwrap()).unwrap();
    let omaths: Vec<_> = doc_el
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "oMath"))
        .collect();
    assert_eq!(omaths.len(), 1);
}

#[test]
fn test_normalize_retypesets_existing_mathtype_dsmt4() {
    // Create an OMML equation and convert it to MathType DSMT4 first
    let omml = r#"<m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:oMath>"#;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip_writer = zip::ZipWriter::new(&mut buf);
        let file_opts = zip::write::SimpleFileOptions::default();
        zip_writer
            .start_file("[Content_Types].xml", file_opts)
            .unwrap();
        zip_writer.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#).unwrap();
        zip_writer
            .start_file("word/document.xml", file_opts)
            .unwrap();
        let doc_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body><w:p>{omml}</w:p></w:body>
</w:document>"#
        );
        zip_writer.write_all(doc_xml.as_bytes()).unwrap();
        zip_writer.finish().unwrap();
    }
    let src_omml_docx = buf.into_inner();
    let (dsmt4_docx, _) = crate::docx::convert_bytes(&src_omml_docx).unwrap();

    // Re-typeset a document that already contains Equation.DSMT4.
    let (retypeset_docx, summary) = convert_bytes(&dsmt4_docx).unwrap();
    assert_eq!(summary.found, 1);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&retypeset_docx).unwrap();
    let doc_str = String::from_utf8(package.get("word/document.xml").unwrap().to_vec()).unwrap();
    assert!(doc_str.contains("Equation.DSMT4"));
}

#[test]
fn test_normalize_to_mathtype_skips_unsupported_constructs() {
    let mut node = crate::service::parse_latex_to_mathml(r"\enclose{verticalstrike}{x}").unwrap();
    // MTEF cannot represent verticalstrike; test AlternateContent whose Fallback is OMML with strikeV.
    let _ = &mut node;
    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
            xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
            xmlns:o="urn:schemas-microsoft-com:office:office"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <w:body><w:p>
    <mc:AlternateContent>
      <mc:Choice Requires="wpg"><w:r><w:object><o:OLEObject Type="Embed" ProgID="Equation.3" r:id="rIdMissing"/></w:object></w:r></mc:Choice>
      <mc:Fallback><m:oMath><m:borderBox><m:borderBoxPr><m:hideTop m:val="1"/><m:hideBot m:val="1"/><m:hideLeft m:val="1"/><m:hideRight m:val="1"/><m:strikeV m:val="1"/></m:borderBoxPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:borderBox></m:oMath></mc:Fallback>
    </mc:AlternateContent>
  </w:p></w:body>
</w:document>"#;
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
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
    zip_writer.write_all(doc_xml.as_bytes()).unwrap();
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let (out_docx, summary) = convert_bytes(&src_docx).unwrap();
    assert_eq!(summary.found, 1);
    assert_eq!(summary.converted, 0);
    assert_eq!(summary.skipped, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&out_docx).unwrap();
    assert!(!package.contains("word/embeddings/oleObject1.bin"));
}

#[test]
fn test_chunked_retypeset_over_200_equations_matches_bytes_output() {
    let mut body = String::new();
    for _ in 0..200 {
        body.push_str("<w:p><m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>2</m:t></m:r></m:oMath></w:p>");
    }
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body>{body}</w:body>
</w:document>"#
    );
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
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
    zip_writer.write_all(doc_xml.as_bytes()).unwrap();
    let omml_src = zip_writer.finish().unwrap().into_inner();

    let (mt_src, _) = crate::docx::convert_bytes(&omml_src).unwrap();
    let (bytes_output, sum_bytes) = convert_bytes(&mt_src).unwrap();
    assert_eq!(sum_bytes.found, 200);
    assert_eq!(sum_bytes.converted, 200);

    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let in_path = dir.join("mt.docx");
    let out_path = dir.join("retypeset.docx");
    std::fs::write(&in_path, &mt_src).unwrap();

    let sum_file = convert(&in_path, &out_path).unwrap();
    assert_eq!(sum_file, sum_bytes);

    let pkg_bytes = Package::read(&bytes_output).unwrap();
    let pkg_file = Package::read(&std::fs::read(&out_path).unwrap()).unwrap();
    assert_eq!(pkg_bytes.part_names(), pkg_file.part_names());
    for index in 201..=400 {
        let bin = format!("word/embeddings/oleObject{index}.bin");
        let img = format!("word/media/equation{index}.emf");
        assert_eq!(pkg_bytes.get(&bin), pkg_file.get(&bin), "mismatch {bin}");
        assert_eq!(pkg_bytes.get(&img), pkg_file.get(&img), "mismatch {img}");
    }
}
