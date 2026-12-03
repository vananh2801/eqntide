//! Unit tests for MathType-to-OMML `.docx` conversion and failure diagnostics.

use super::*;
use crate::docx::{convert_bytes_with, EmbedMode, Options, PreviewFormat};
use std::io::{Cursor, Write};

fn make_minimal_omml_docx(omml_xml: &str) -> Vec<u8> {
    let ct = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body><w:p>{omml_xml}</w:p></w:body>
</w:document>"#
    );
    let mut zip_writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let file_opts = zip::write::SimpleFileOptions::default();
    zip_writer
        .start_file("[Content_Types].xml", file_opts)
        .unwrap();
    zip_writer.write_all(ct.as_bytes()).unwrap();
    zip_writer
        .start_file("word/document.xml", file_opts)
        .unwrap();
    zip_writer.write_all(doc.as_bytes()).unwrap();
    zip_writer.finish().unwrap().into_inner()
}

#[test]
fn relationships_resolve_relative_targets_and_skip_external_resources() {
    let rels = xml::parse(
        br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Target="media/equation.emf"/>
<Relationship Id="rId2" Target="../embeddings/equation.bin"/>
<Relationship Id="rId3" Target="https://example.test/equation" TargetMode="External"/>
</Relationships>"#,
    )
    .unwrap();

    let map = build_rel_map(&rels, "word/header1.xml");
    assert_eq!(map.get("rId1"), Some(&"word/media/equation.emf".to_owned()));
    assert_eq!(map.get("rId2"), Some(&"embeddings/equation.bin".to_owned()));
    assert!(!map.contains_key("rId3"));
}

#[test]
fn test_docx_convert_standalone_emf_with_mtef_to_omml() {
    let node = crate::mathml::MathNode::with_children(
        "math",
        vec![crate::mathml::MathNode::leaf("mi", "z")],
    );
    let preview = crate::render::emf::render_emf(&node, 12.0).unwrap();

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
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
</Relationships>"#;

    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Default Extension="emf" ContentType="image/x-emf"/>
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
        .start_file("word/media/equation1.emf", file_opts)
        .unwrap();
    zip_writer.write_all(&preview.emf).unwrap();
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let (omml_docx, summary) = convert_bytes_to_omml(&src_docx).unwrap();
    assert_eq!(summary.found, 1);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&omml_docx).unwrap();
    let doc_el = xml::parse(package.get("word/document.xml").unwrap()).unwrap();
    let omaths: Vec<_> = doc_el
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "oMath"))
        .collect();
    assert_eq!(omaths.len(), 1);
}

#[test]
fn test_docx_roundtrip_preview_and_fallback_modes() {
    let omml = r#"<m:oMath><m:f><m:num><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:num><m:den><m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e><m:r><m:t>y</m:t></m:r></m:e></m:rad></m:den></m:f></m:oMath>"#;
    let src_docx = make_minimal_omml_docx(omml);

    // 1. Convert OMML -> MathType (Preview mode)
    let (mt_docx, sum1) = convert_bytes_with(&src_docx, &Options::default()).unwrap();
    assert_eq!(sum1.found, 1);
    assert_eq!(sum1.converted, 1);

    // 2. Convert MathType -> OMML with math_font
    let (omml_docx, sum2) = convert_bytes_to_omml_with(
        &mt_docx,
        &ToOmmlOptions {
            math_font: Some("Cambria Math".into()),
            ..ToOmmlOptions::default()
        },
    )
    .unwrap();
    assert_eq!(sum2.found, 1);
    assert_eq!(sum2.converted, 1);
    assert_eq!(sum2.errors, 0);

    // Verify oleObject1.bin and preview image were cleaned up
    let package = Package::read(&omml_docx).unwrap();
    assert!(!package.contains("word/embeddings/oleObject1.bin"));
    let doc_el = xml::parse(package.get("word/document.xml").unwrap()).unwrap();
    let omaths: Vec<_> = doc_el
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "oMath"))
        .collect();
    assert_eq!(omaths.len(), 1);
    assert!(omaths[0].find(NS_M, "f").is_some());

    // 3. Also test OmmlFallback mode -> OMML
    let (fb_docx, _) = convert_bytes_with(
        &src_docx,
        &Options {
            mode: EmbedMode::OmmlFallback,
            font_pt: Some(12.0),
            preview: PreviewFormat::Emf,
            ..Options::default()
        },
    )
    .unwrap();
    let (_, sum3) = convert_bytes_to_omml(&fb_docx).unwrap();
    assert_eq!(sum3.found, 1);
    assert_eq!(sum3.converted, 1);
}

#[test]
fn test_docx_to_omml_skips_unsupported_ole_and_preserves_resources() {
    let convertible = crate::service::parse_latex_to_mathml(r"\frac{a}{b}").unwrap();
    let unsupported = crate::service::parse_latex_to_mathml(r"\enclose{longdiv}{144}").unwrap();

    let make_ole_and_emf = |math: &MathNode| -> (Vec<u8>, Vec<u8>) {
        let eq_bytes = crate::mtef::encode::mathml_to_mtef_bytes(math).unwrap();
        let native = crate::mtef::make_equation_native(&eq_bytes);
        let ole_bin = crate::ole::make_ole(&native).unwrap();
        let complete_mtef = crate::mtef::build_mtef(&eq_bytes);
        let preview =
            crate::render::emf::render_emf_with_mtef(math, 12.0, Some(&complete_mtef)).unwrap();
        (ole_bin, preview.emf)
    };

    let (ole1, emf1) = make_ole_and_emf(&convertible);
    let (ole2, emf2) = make_ole_and_emf(&unsupported);

    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
        xmlns:v="urn:schemas-microsoft-com:vml"
        xmlns:o="urn:schemas-microsoft-com:office:office">
  <w:body>
<w:p>
  <w:r><w:object><v:shape id="_x0000_i1025" style="width:10pt;height:10pt"><v:imagedata r:id="rIdImg1"/></v:shape><o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ShapeID="_x0000_i1025" r:id="rIdOle1"/></w:object></w:r>
  <w:r><w:object><v:shape id="_x0000_i1026" style="width:10pt;height:10pt"><v:imagedata r:id="rIdImg2"/></v:shape><o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ShapeID="_x0000_i1026" r:id="rIdOle2"/></w:object></w:r>
</w:p>
  </w:body>
</w:document>"#;

    let rels_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rIdOle1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
  <Relationship Id="rIdImg1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
  <Relationship Id="rIdOle2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject2.bin"/>
  <Relationship Id="rIdImg2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation2.emf"/>
</Relationships>"#;

    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Default Extension="emf" ContentType="image/x-emf"/>
  <Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>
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
        .start_file("word/embeddings/oleObject1.bin", file_opts)
        .unwrap();
    zip_writer.write_all(&ole1).unwrap();
    zip_writer
        .start_file("word/media/equation1.emf", file_opts)
        .unwrap();
    zip_writer.write_all(&emf1).unwrap();
    zip_writer
        .start_file("word/embeddings/oleObject2.bin", file_opts)
        .unwrap();
    zip_writer.write_all(&ole2).unwrap();
    zip_writer
        .start_file("word/media/equation2.emf", file_opts)
        .unwrap();
    zip_writer.write_all(&emf2).unwrap();
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let (omml_docx, summary) = convert_bytes_to_omml(&src_docx).unwrap();
    assert_eq!(summary.found, 2);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.skipped, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&omml_docx).unwrap();
    assert!(!package.contains("word/embeddings/oleObject1.bin"));
    assert!(!package.contains("word/media/equation1.emf"));
    assert!(package.contains("word/embeddings/oleObject2.bin"));
    assert!(package.contains("word/media/equation2.emf"));

    let doc_el = xml::parse(package.get("word/document.xml").unwrap()).unwrap();
    let omaths: Vec<_> = doc_el
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "oMath"))
        .collect();
    assert_eq!(omaths.len(), 1);
    assert!(omaths[0].find(NS_M, "f").is_some());
    let oles: Vec<_> = doc_el
        .iter()
        .into_iter()
        .filter(|element| element.local == "OLEObject")
        .collect();
    assert_eq!(oles.len(), 1);
}

#[test]
fn test_docx_to_omml_skips_unsupported_standalone_emf() {
    let unsupported = crate::service::parse_latex_to_mathml(r"\enclose{roundedbox}{x+y}").unwrap();
    let eq_bytes = crate::mtef::encode::mathml_to_mtef_bytes(&unsupported).unwrap();
    let mtef = crate::mtef::build_mtef(&eq_bytes);
    let preview =
        crate::render::emf::render_emf_with_mtef(&unsupported, 12.0, Some(&mtef)).unwrap();

    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
        xmlns:v="urn:schemas-microsoft-com:vml">
  <w:body><w:p><w:r><w:pict><v:shape id="_x0000_i1025" style="width:10pt;height:10pt"><v:imagedata r:id="rId1"/></v:shape></w:pict></w:r></w:p></w:body>
</w:document>"#;
    let rels_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation1.emf"/>
</Relationships>"#;
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Default Extension="emf" ContentType="image/x-emf"/>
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
        .start_file("word/media/equation1.emf", file_opts)
        .unwrap();
    zip_writer.write_all(&preview.emf).unwrap();
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let (omml_docx, summary) = convert_bytes_to_omml(&src_docx).unwrap();
    assert_eq!(summary.found, 1);
    assert_eq!(summary.converted, 0);
    assert_eq!(summary.skipped, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&omml_docx).unwrap();
    assert!(package.contains("word/media/equation1.emf"));
    let doc_el = xml::parse(package.get("word/document.xml").unwrap()).unwrap();
    assert_eq!(
        doc_el
            .iter()
            .into_iter()
            .filter(|element| element.is(NS_M, "oMath"))
            .count(),
        0
    );
}

#[test]
fn test_docx_to_omml_honors_settings_math_font_and_defaults_to_cambria_math() {
    let omml = r#"<m:oMath><m:f><m:num><m:r><m:t>x</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath>"#;
    let src_docx = make_minimal_omml_docx(omml);
    let (mt_docx, _) = convert_bytes_with(&src_docx, &Options::default()).unwrap();

    // 1. Default conversion without settings.xml emits Cambria Math on m:r and m:ctrlPr
    let (default_omml_docx, _) = convert_bytes_to_omml(&mt_docx).unwrap();
    let pkg_default = Package::read(&default_omml_docx).unwrap();
    let doc_default =
        String::from_utf8(pkg_default.get("word/document.xml").unwrap().to_vec()).unwrap();
    assert!(doc_default.contains(r#"w:ascii="Cambria Math""#));
    assert!(doc_default.contains("m:ctrlPr"));

    // 2. Document with word/settings.xml <m:mathFont m:val="Latin Modern Math"/> is honored
    let mut pkg_with_settings = Package::read(&mt_docx).unwrap();
    let settings_xml = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <m:mathPr><m:mathFont m:val="Latin Modern Math"/></m:mathPr>
</w:settings>"#;
    pkg_with_settings.set("word/settings.xml", settings_xml.to_vec());
    let mt_with_settings = pkg_with_settings.write().unwrap();

    let (honored_omml_docx, _) = convert_bytes_to_omml(&mt_with_settings).unwrap();
    let pkg_honored = Package::read(&honored_omml_docx).unwrap();
    let doc_honored =
        String::from_utf8(pkg_honored.get("word/document.xml").unwrap().to_vec()).unwrap();
    assert!(doc_honored.contains(r#"w:ascii="Latin Modern Math""#));
    assert!(!doc_honored.contains("Cambria Math"));
}

#[test]
fn unreadable_relationships_abort_in_place_cleanup() {
    let src = make_minimal_omml_docx("<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>");
    let (mt, _) = convert_bytes_with(&src, &Options::default()).unwrap();
    let mut package = Package::read(&mt).unwrap();
    package.set(
        "customXml/_rels/item1.xml.rels",
        b"<Relationships><broken></Relationships>".to_vec(),
    );
    let original = package.write().unwrap();
    let path = std::env::temp_dir().join(format!("eqntide-rels-{}.docx", uuid::Uuid::new_v4()));
    std::fs::write(&path, &original).unwrap();
    assert!(matches!(convert_to_omml(&path, &path), Err(Error::Xml(_))));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn multi_object_run_at_chunk_boundary_keeps_later_sibling_paths() {
    let src = make_minimal_omml_docx("<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>");
    let (mt, _) = convert_bytes_with(&src, &Options::default()).unwrap();
    let mut package = Package::read(&mt).unwrap();
    let mut root = package.load_xml(DOC_XML_PATH).unwrap().unwrap();
    let run = root
        .iter()
        .into_iter()
        .find(|element| element.is(NS_W, "r") && element.find(NS_W, "object").is_some())
        .unwrap()
        .clone();
    let mut para = Element::new(Some(NS_W), Some("w"), "p");
    for _ in 1..TO_OMML_CHUNK_SIZE {
        para.push(run.clone());
    }
    let mut double = run.clone();
    double.push(run.find(NS_W, "object").unwrap().clone());
    para.push(double);
    let mut link = Element::new(Some(NS_W), Some("w"), "hyperlink");
    link.push(run.clone());
    para.push(link);
    para.push(run);
    let mut body = Element::new(Some(NS_W), Some("w"), "body");
    body.push(para);
    root.children.clear();
    root.push(body);
    package.set(DOC_XML_PATH, xml::to_bytes(&root));

    let (mut out, summary) =
        convert_package_to_omml_with_cancel(package, &ToOmmlOptions::default(), None).unwrap();
    assert_eq!(summary.converted, TO_OMML_CHUNK_SIZE + 3);
    let result = out.load_xml(DOC_XML_PATH).unwrap().unwrap();
    let para = result.find(NS_W, "body").unwrap().find(NS_W, "p").unwrap();
    let mut children = para.elements();
    for _ in 0..=TO_OMML_CHUNK_SIZE {
        assert!(children.next().unwrap().is(NS_M, "oMath"));
    }
    assert!(children.next().unwrap().find(NS_M, "oMath").is_some());
    assert!(children.next().unwrap().is(NS_M, "oMath"));
    assert!(children.next().is_none());
}

#[test]
fn test_chunked_mathtype_to_omml_over_300_equations_matches_bytes_and_cleans_orphans() {
    let mut body = String::new();
    for _ in 0..300 {
        body.push_str("<w:p><m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:oMath></w:p>");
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
    zip_writer
        .start_file("word/media/untouched.png", file_opts)
        .unwrap();
    zip_writer.write_all(b"keep-image").unwrap();
    let omml_src = zip_writer.finish().unwrap().into_inner();

    let (mt_docx, sum1) = convert_bytes_with(&omml_src, &Options::default()).unwrap();
    assert_eq!(sum1.converted, 300);

    let (bytes_omml, sum_bytes) = convert_bytes_to_omml(&mt_docx).unwrap();
    assert_eq!(sum_bytes.found, 300);
    assert_eq!(sum_bytes.converted, 300);
    assert_eq!(sum_bytes.errors, 0);

    let dir = std::env::temp_dir().join(format!("eqntide_chunked_m2o_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mt_path = dir.join("mt.docx");
    let omml_path = dir.join("omml.docx");
    std::fs::write(&mt_path, &mt_docx).unwrap();

    let sum_file = convert_to_omml(&mt_path, &omml_path).unwrap();
    assert_eq!(sum_file, sum_bytes);

    let pkg_bytes = Package::read(&bytes_omml).unwrap();
    let pkg_file = Package::read(&std::fs::read(&omml_path).unwrap()).unwrap();
    assert_eq!(pkg_bytes.part_names(), pkg_file.part_names());
    assert_eq!(
        pkg_file.get("word/document.xml"),
        pkg_bytes.get("word/document.xml")
    );
    assert_eq!(
        pkg_file.get("word/media/untouched.png").unwrap(),
        b"keep-image"
    );
    assert!(!pkg_file.contains("word/embeddings/oleObject1.bin"));
    assert!(!pkg_file.contains("word/media/equation1.emf"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn convert_bytes_to_omml_with_diagnostics_captures_corrupt_ole_binary_payloads() {
    let src_omml = make_minimal_omml_docx(
        "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath><m:oMath><m:r><m:t>y</m:t></m:r></m:oMath>",
    );
    let (mt_docx, mt_summary) = convert_bytes_with(&src_omml, &Options::default()).unwrap();
    assert_eq!(mt_summary.converted, 2);

    // Corrupt both OLE objects and strip EMF MTEF fallback so decoding must fail cleanly.
    let mut pkg = Package::read(&mt_docx).unwrap();
    let bad_ole_1 = b"CORRUPT-OLE-BYTES-ONE".to_vec();
    let bad_ole_2 = b"CORRUPT-OLE-BYTES-TWO".to_vec();
    pkg.set("word/embeddings/oleObject1.bin", bad_ole_1.clone());
    pkg.set("word/embeddings/oleObject2.bin", bad_ole_2.clone());
    pkg.set("word/media/equation1.emf", b"NO-MTEF-EMF-1".to_vec());
    pkg.set("word/media/equation2.emf", b"NO-MTEF-EMF-2".to_vec());
    let corrupted = pkg.write().unwrap();

    let (_, summary, diagnostics) =
        convert_bytes_to_omml_with_diagnostics(&corrupted, &ToOmmlOptions::default(), None)
            .unwrap();

    assert_eq!(summary.found, 2);
    assert_eq!(summary.converted, 0);
    assert_eq!(summary.errors, 2);
    assert_eq!(diagnostics.len(), 2);

    assert_eq!(diagnostics[0].equation_index, 1);
    assert_eq!(diagnostics[0].part_name, DOC_XML_PATH);
    assert_eq!(
        diagnostics[0].binary_payload,
        Some(("oleObject1.bin".to_owned(), bad_ole_1))
    );

    assert_eq!(diagnostics[1].equation_index, 2);
    assert_eq!(diagnostics[1].part_name, DOC_XML_PATH);
    assert_eq!(
        diagnostics[1].binary_payload,
        Some(("oleObject2.bin".to_owned(), bad_ole_2))
    );
}

#[test]
fn mixed_native_legacy_modern_and_wmf_convert_to_omml_and_remove_orphans() {
    use crate::docx::test_support::{source_package, LEGACY, METAFILE, MODERN, NATIVE};
    let source = source_package(&format!("{NATIVE}{LEGACY}{MODERN}{METAFILE}"));
    let original = Package::read(&source).unwrap();
    let original_root = xml::parse(original.get(DOC_XML_PATH).unwrap()).unwrap();
    let original_omml = original_root
        .iter()
        .into_iter()
        .find(|node| node.is(NS_M, "oMath"))
        .unwrap()
        .clone();
    let (bytes, summary, diagnostics) =
        convert_bytes_to_omml_with_diagnostics(&source, &ToOmmlOptions::default(), None).unwrap();
    assert_eq!(
        summary,
        ConversionSummary {
            found: 3,
            converted: 3,
            ..Default::default()
        }
    );
    assert!(diagnostics.is_empty());
    let package = Package::read(&bytes).unwrap();
    let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
    let equations: Vec<_> = root
        .iter()
        .into_iter()
        .filter(|node| node.is(NS_M, "oMath"))
        .collect();
    assert_eq!(equations.len(), 4);
    assert_eq!(equations[0], &original_omml);
    assert!(find_mathtype_ole_in_subtree(&root).is_empty());
    for part in [
        "word/embeddings/oleObject1.bin",
        "word/embeddings/oleObject3.bin",
        "word/media/equation2.emf",
        "word/media/legacy.wmf",
    ] {
        assert!(!package.contains(part), "{part}");
    }
    assert!(collect_referenced_rids(&root).is_empty());
    let ct = xml::parse(package.get(CT_PATH).unwrap()).unwrap();
    assert!(!ct
        .elements()
        .any(|element| element.attr(None, "PartName") == Some("/word/embeddings/oleObject3.bin")));
}

fn sized_source(body: &str, styles: Option<&str>) -> Vec<u8> {
    let mut package = Package::read(&crate::docx::test_support::source_package(body)).unwrap();
    let math = MathNode::parse("<math><mfrac><mi>x</mi><mi>y</mi></mfrac></math>").unwrap();
    let records = crate::mathml_to_mtef_bytes(&math).unwrap();
    package.set(
        "word/embeddings/oleObject1.bin",
        crate::make_ole(&crate::make_equation_native(&records)).unwrap(),
    );
    // Use the fraction OLE directly rather than the fixture's variable preview.
    package.remove("word/media/equation2.emf");
    if let Some(styles) = styles {
        package.set(
            "word/styles.xml",
            format!(r#"<w:styles xmlns:w="{NS_W}">{styles}</w:styles>"#).into_bytes(),
        );
    }
    package.write().unwrap()
}

fn assert_equation_sizes(bytes: &[u8], expected: &[&str]) {
    let mut package = Package::read(bytes).unwrap();
    let root = package.load_xml(DOC_XML_PATH).unwrap().unwrap();
    let equations: Vec<_> = root
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "oMath"))
        .collect();
    assert_eq!(equations.len(), expected.len());
    for (equation, expected_size) in equations.into_iter().zip(expected) {
        let mut count = 0;
        for element in equation
            .iter()
            .into_iter()
            .filter(|element| element.is(NS_M, "r") || element.is(NS_M, "ctrlPr"))
        {
            count += 1;
            let properties = element.find(NS_W, "rPr").unwrap();
            for local in ["sz", "szCs"] {
                assert_eq!(
                    properties
                        .find(NS_W, local)
                        .unwrap()
                        .attr(Some(NS_W), "val"),
                    Some(*expected_size)
                );
            }
        }
        assert!(count > 0);
        assert!(equation
            .iter()
            .into_iter()
            .any(|element| element.is(NS_M, "ctrlPr")));
    }
}

#[test]
fn auto_omml_matches_visible_text_in_stale_fourteen_point_document() {
    let body = format!(
        r#"<w:pPr><w:rPr><w:sz w:val="28"/></w:rPr></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>before</w:t></w:r>{}<w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>after</w:t></w:r>"#,
        crate::docx::test_support::MODERN
    );
    let styles = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="28"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:rPr><w:sz w:val="28"/></w:rPr></w:style>"#;
    let input = sized_source(&body, Some(styles));
    let (output, summary) = convert_bytes_to_omml(&input).unwrap();
    assert_eq!(summary.converted, 1);
    assert_equation_sizes(&output, &["24"]);
    let (output, _) = convert_bytes_to_omml_with(
        &input,
        &ToOmmlOptions {
            font_pt: Some(11.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert_equation_sizes(&output, &["22"]);
}

#[test]
fn auto_omml_uses_heading_and_body_styles_and_fixed_overrides_both() {
    let equation = crate::docx::test_support::MODERN;
    let body = format!(
        r#"<w:pPr><w:pStyle w:val="Heading"/></w:pPr>{equation}</w:p><w:p><w:pPr><w:pStyle w:val="Body"/></w:pPr>{equation}"#
    );
    let styles = r#"<w:style w:type="paragraph" w:styleId="Heading"><w:rPr><w:sz w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Body"><w:rPr><w:sz w:val="26"/></w:rPr></w:style>"#;
    let input = sized_source(&body, Some(styles));
    let (output, _) = convert_bytes_to_omml(&input).unwrap();
    assert_equation_sizes(&output, &["32", "26"]);
    let (output, _) = convert_bytes_to_omml_with(
        &input,
        &ToOmmlOptions {
            font_pt: Some(11.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert_equation_sizes(&output, &["22", "22"]);
}

#[test]
fn auto_omml_without_metadata_uses_twelve_points() {
    let input = sized_source(crate::docx::test_support::MODERN, None);
    let (output, _) = convert_bytes_to_omml(&input).unwrap();
    assert_equation_sizes(&output, &["24"]);
}

#[test]
fn alternate_content_fallback_preserves_size_in_auto_and_accepts_fixed_override() {
    for size in [
        "",
        r#"<w:rPr><w:sz w:val="30"/><w:szCs w:val="30"/></w:rPr>"#,
    ] {
        let body = format!(
            r#"<mc:AlternateContent><mc:Choice Requires="w">{}</mc:Choice><mc:Fallback><m:oMath><m:r>{size}<m:t>x</m:t></m:r></m:oMath></mc:Fallback></mc:AlternateContent>"#,
            crate::docx::test_support::LEGACY
        );
        let mut package = Package::read(&crate::docx::test_support::source_package(&body)).unwrap();
        package.set("word/embeddings/oleObject3.bin", b"broken".to_vec());
        let input = package.write().unwrap();
        for (font_pt, expected) in [
            (None, if size.is_empty() { "24" } else { "30" }),
            (Some(11.0), "22"),
        ] {
            let (output, summary) = convert_bytes_to_omml_with(
                &input,
                &ToOmmlOptions {
                    font_pt,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(summary.converted, 1);
            let mut output = Package::read(&output).unwrap();
            let root = output.load_xml(DOC_XML_PATH).unwrap().unwrap();
            for local in ["sz", "szCs"] {
                assert_eq!(
                    root.iter()
                        .into_iter()
                        .find(|element| element.is(NS_W, local))
                        .unwrap()
                        .attr(Some(NS_W), "val"),
                    Some(expected)
                );
            }
        }
    }
}
