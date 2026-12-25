use super::*;
use std::io::{Cursor, Write};

#[test]
fn test_omml_to_mathtype_skips_unsupported_omml() {
    let doc_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body>
    <w:p>
      <m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:oMath>
      <m:oMath><m:borderBox><m:borderBoxPr><m:hideTop m:val="1"/><m:hideBot m:val="1"/><m:hideLeft m:val="1"/><m:hideRight m:val="1"/><m:strikeV m:val="1"/></m:borderBoxPr><m:e><m:r><m:t>y</m:t></m:r></m:e></m:borderBox></m:oMath>
    </w:p>
  </w:body>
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
    assert_eq!(summary.found, 2);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.skipped, 1);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&out_docx).unwrap();
    assert!(package.contains("word/embeddings/oleObject1.bin"));
    assert!(!package.contains("word/embeddings/oleObject2.bin"));
    let doc_el = xml::parse(package.get("word/document.xml").unwrap()).unwrap();
    assert_eq!(
        doc_el
            .iter()
            .into_iter()
            .filter(|element| element.is(crate::omml::decode::NS_M, "oMath"))
            .count(),
        1
    );
}

#[test]
fn test_parallel_omml_to_mathtype_deterministic_order_and_error_isolation() {
    let valid_eq = r#"<m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:oMath>"#;
    let unsupported_eq = r#"<m:oMath><m:borderBox><m:borderBoxPr><m:hideTop m:val="1"/><m:hideBot m:val="1"/><m:hideLeft m:val="1"/><m:hideRight m:val="1"/><m:strikeV m:val="1"/></m:borderBoxPr><m:e><m:r><m:t>y</m:t></m:r></m:e></m:borderBox></m:oMath>"#;
    // 300 wide glyphs at 12pt exceed MAX_WIDTH_PX (20_000) in PNG preview rendering,
    // triggering Error::PreviewTooLarge for just this equation.
    let bad_eq = format!(
        "<m:oMath><m:r><m:t>{}</m:t></m:r></m:oMath>",
        "W".repeat(300)
    );

    let mut body = String::new();
    for _ in 0..5 {
        body.push_str("<w:p>");
        body.push_str(valid_eq);
        body.push_str("</w:p>");
    }
    body.push_str("<w:p>");
    body.push_str(unsupported_eq);
    body.push_str("</w:p>");
    body.push_str("<w:p>");
    body.push_str(&bad_eq);
    body.push_str("</w:p>");
    for _ in 0..5 {
        body.push_str("<w:p>");
        body.push_str(valid_eq);
        body.push_str("</w:p>");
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
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let png_opts = Options {
        preview: PreviewFormat::Png,
        ..Options::default()
    };
    let (out_a, sum_a) = convert_bytes_with(&src_docx, &png_opts).unwrap();
    let (out_b, sum_b) = convert_bytes_with(&src_docx, &png_opts).unwrap();

    assert_eq!(sum_a.found, 12);
    assert_eq!(sum_a.converted, 10);
    assert_eq!(sum_a.skipped, 1);
    assert_eq!(sum_a.errors, 1);
    assert_eq!(sum_a, sum_b);

    let pkg_a = Package::read(&out_a).unwrap();
    let pkg_b = Package::read(&out_b).unwrap();
    for index in 1..=10 {
        let bin = format!("word/embeddings/oleObject{index}.bin");
        let img = format!("word/media/equation{index}.png");
        assert!(pkg_a.contains(&bin), "missing {bin}");
        assert!(pkg_a.contains(&img), "missing {img}");
        assert_eq!(pkg_a.get(&bin), pkg_b.get(&bin));
    }
    assert!(!pkg_a.contains("word/embeddings/oleObject11.bin"));
    assert_eq!(
        pkg_a.get("word/_rels/document.xml.rels"),
        pkg_b.get("word/_rels/document.xml.rels")
    );
}

#[test]
fn test_convert_with_cancel_writes_no_output_file() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let in_path = dir.join("in.docx");
    let out_path = dir.join("out.docx");

    let mut zip_writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let file_opts = zip::write::SimpleFileOptions::default();
    zip_writer
        .start_file("[Content_Types].xml", file_opts)
        .unwrap();
    zip_writer.write_all(br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#).unwrap();
    zip_writer
        .start_file("word/document.xml", file_opts)
        .unwrap();
    zip_writer.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p></w:body></w:document>"#).unwrap();
    std::fs::write(&in_path, zip_writer.finish().unwrap().into_inner()).unwrap();

    let cancel = AtomicBool::new(true);
    let err =
        convert_with_cancel(&in_path, &out_path, &Options::default(), Some(&cancel)).unwrap_err();
    assert!(matches!(err, Error::Cancelled));
    assert!(!out_path.exists());
}

#[test]
fn test_chunked_omml_to_mathtype_over_300_equations_is_deterministic() {
    let valid_eq = r#"<m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:oMath>"#;
    let skipped_eq = r#"<m:oMath><m:borderBox><m:borderBoxPr><m:hideTop m:val="1"/><m:hideBot m:val="1"/><m:hideLeft m:val="1"/><m:hideRight m:val="1"/><m:strikeV m:val="1"/></m:borderBoxPr><m:e><m:r><m:t>y</m:t></m:r></m:e></m:borderBox></m:oMath>"#;

    let mut body = String::new();
    for idx in 0..300 {
        body.push_str("<w:p>");
        if idx == 150 {
            body.push_str(skipped_eq);
        } else {
            body.push_str(valid_eq);
        }
        body.push_str("</w:p>");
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
    let header = b"<w:hdr xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'><w:p/></w:hdr>";
    zip_writer
        .start_file(
            "word/header1.xml",
            file_opts.compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
    zip_writer.write_all(header).unwrap();
    zip_writer
        .start_file("word/media/untouched.png", file_opts)
        .unwrap();
    zip_writer.write_all(b"keep-media").unwrap();
    let src_docx = zip_writer.finish().unwrap().into_inner();

    let (bytes_out, sum_bytes) = convert_bytes(&src_docx).unwrap();
    assert_eq!(sum_bytes.found, 300);
    assert_eq!(sum_bytes.converted, 299);
    assert_eq!(sum_bytes.skipped, 1);
    assert_eq!(sum_bytes.errors, 0);

    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let in_path = dir.join("in.docx");
    let out_path = dir.join("out.docx");
    std::fs::write(&in_path, &src_docx).unwrap();

    let sum_file = convert(&in_path, &out_path).unwrap();
    assert_eq!(sum_file, sum_bytes);

    let pkg_bytes = Package::read(&bytes_out).unwrap();
    let pkg_file = Package::read(&std::fs::read(&out_path).unwrap()).unwrap();
    let mut zip_archive = zip::ZipArchive::new(std::fs::File::open(&out_path).unwrap()).unwrap();
    assert_eq!(
        zip_archive
            .by_name("word/header1.xml")
            .unwrap()
            .compression(),
        zip::CompressionMethod::Stored
    );
    assert_eq!(pkg_file.get("word/header1.xml"), Some(header.as_slice()));
    drop(zip_archive);
    assert_eq!(pkg_bytes.part_names(), pkg_file.part_names());
    assert_eq!(
        pkg_file.get("word/media/untouched.png").unwrap(),
        b"keep-media"
    );
    for index in 1..=299 {
        let bin = format!("word/embeddings/oleObject{index}.bin");
        let img = format!("word/media/equation{index}.emf");
        assert_eq!(pkg_bytes.get(&bin), pkg_file.get(&bin), "mismatch {bin}");
        assert_eq!(pkg_bytes.get(&img), pkg_file.get(&img), "mismatch {img}");
    }
    assert!(!pkg_file.contains("word/embeddings/oleObject300.bin"));
}

#[test]
fn convert_bytes_with_diagnostics_captures_failing_omml_payload_and_clean_returns_empty() {
    // 1. Clean document produces zero diagnostics.
    let clean_docx = make_test_docx_body(
            "<w:p><m:oMath><m:r><m:t>x</m:t></m:r><m:r><m:t>+</m:t></m:r><m:r><m:t>1</m:t></m:r></m:oMath></w:p>",
        );
    let (_, clean_summary, clean_diags) =
        convert_bytes_with_diagnostics(&clean_docx, &Options::default(), None).unwrap();
    assert_eq!(clean_summary.converted, 1);
    assert_eq!(clean_summary.errors, 0);
    assert!(clean_diags.is_empty());

    // 2. One valid equation + one wide equation exceeding PNG preview width limit.
    let oversized_omml = format!(
        "<m:oMath><m:r><m:t>{}</m:t></m:r></m:oMath>",
        "W".repeat(300)
    );
    let mixed_body = format!(
        "<w:p><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></w:p>\
             <w:p>{oversized_omml}</w:p>"
    );
    let mixed_docx = make_test_docx_body(&mixed_body);
    let png_opts = Options {
        preview: PreviewFormat::Png,
        ..Options::default()
    };
    let (_, summary, diagnostics) =
        convert_bytes_with_diagnostics(&mixed_docx, &png_opts, None).unwrap();

    assert_eq!(summary.found, 2);
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.errors, 1);
    assert_eq!(diagnostics.len(), 1);

    let diag = &diagnostics[0];
    assert_eq!(diag.equation_index, 2);
    assert_eq!(diag.part_name, DOC_XML_PATH);
    assert_eq!(diag.stage, "render_preview");
    assert_eq!(diag.payload_kind.as_deref(), Some("omml"));
    assert!(diag
        .text_payload
        .as_deref()
        .is_some_and(|xml| xml.contains("oMath") && xml.contains("WWWW")));
    assert!(diag.binary_payload.is_none());
}

fn make_test_docx_body(body_xml: &str) -> Vec<u8> {
    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">
  <w:body>{body_xml}</w:body>
</w:document>"#
    );
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

    let mut zip_writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip_writer.start_file("[Content_Types].xml", opts).unwrap();
    std::io::Write::write_all(&mut zip_writer, ct_xml.as_bytes()).unwrap();
    zip_writer.start_file("word/document.xml", opts).unwrap();
    std::io::Write::write_all(&mut zip_writer, doc_xml.as_bytes()).unwrap();
    zip_writer.finish().unwrap().into_inner()
}

#[test]
fn extreme_part_indices_preserve_existing_parts_and_allow_conversion() {
    let input = make_test_docx_body("<w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>");
    let mut package = Package::read(&input).unwrap();
    let parts = [
        format!("word/embeddings/oleObject{}.bin", usize::MAX),
        format!("word/media/equation{}.emf", usize::MAX),
        String::from("word/embeddings/oleObject1.bin"),
    ];
    for part in &parts {
        package.set(part, b"existing".to_vec());
    }
    let (output, summary) = convert_bytes(&package.write().unwrap()).unwrap();
    assert_eq!(summary.converted, 1);
    let result = Package::read(&output).unwrap();
    for part in &parts {
        assert_eq!(result.get(part), Some(b"existing".as_slice()));
    }
    assert!(result.contains("word/embeddings/oleObject2.bin"));
}

#[test]
fn converted_ole_and_emf_preview_share_identical_mtef_bytes() {
    use crate::docx::test_support::source_package;
    use crate::ole::{extract_mtef_from_emf, extract_mtef_from_ole};

    let math = crate::latex::parse_latex_to_mathml(r"\frac{a}{b}+\text{(c.g.c)}").unwrap();
    let omml = crate::xml::to_string(&crate::mathml_to_omml(&math).unwrap());
    let selected = crate::mtef::select_tex_source(None, &math);
    let expected = crate::mtef::build_mtef_with_source(
        &crate::mathml_to_mtef_bytes(&math).unwrap(),
        crate::SymbolNotation::default(),
        selected.as_deref(),
    );
    let (output, summary) =
        convert_bytes_with(&source_package(&omml), &Options::default()).unwrap();
    assert_eq!(summary.errors, 0);
    let package = Package::read(&output).unwrap();
    let mut from_ole = Vec::new();
    let mut from_emf = Vec::new();
    for entry in &package.entries {
        let Some(bytes) = package.get(&entry.name) else {
            continue;
        };
        if entry.name.ends_with(".bin") {
            from_ole.extend(extract_mtef_from_ole(bytes));
        } else if entry.name.ends_with(".emf") {
            from_emf.extend(extract_mtef_from_emf(bytes));
        }
    }
    assert!(
        from_ole.contains(&expected),
        "OLE carries the generated MTEF"
    );
    assert!(from_emf.contains(&expected), "EMF carries the same bytes");
}

#[test]
fn batch_conversion_preserves_verified_source_generates_omml_fallback_and_omits_non_ascii_comment()
{
    use crate::docx::test_support::source_package;
    use crate::mtef::decode::{try_mtef_to_decoded, try_ole_to_decoded};
    use crate::ole::{extract_mtef_from_emf, make_ole};

    let verified_source = r"\mathit{ABC}+\mathrm{kg/m}";
    let verified_math = crate::latex::parse_latex_to_mathml(verified_source).unwrap();
    let verified_mtef = crate::mtef::build_mtef_with_source(
        &crate::mathml_to_mtef_bytes(&verified_math).unwrap(),
        crate::SymbolNotation::Textbook,
        Some(verified_source),
    );
    let verified_ole = make_ole(&crate::mtef::wrap_equation_native(&verified_mtef)).unwrap();
    let verified_emf =
        crate::render::emf::render_emf_with_mtef(&verified_math, 12.0, Some(&verified_mtef))
            .unwrap()
            .emf;

    let stale_math = crate::latex::parse_latex_to_mathml("a+b").unwrap();
    let stale_mtef = crate::mtef::build_mtef_with_source(
        &crate::mathml_to_mtef_bytes(&stale_math).unwrap(),
        crate::SymbolNotation::Textbook,
        Some("x+y"),
    );
    let stale_ole = make_ole(&crate::mtef::wrap_equation_native(&stale_mtef)).unwrap();
    let stale_emf = crate::render::emf::render_emf_with_mtef(&stale_math, 12.0, Some(&stale_mtef))
        .unwrap()
        .emf;

    let vi_math = crate::latex::parse_latex_to_mathml(r"\text{Bước 1}").unwrap();
    let vi_omml = crate::xml::to_string(&crate::mathml_to_omml(&vi_math).unwrap());
    let ascii_math = crate::latex::parse_latex_to_mathml(r"\frac{x}{2}").unwrap();
    let ascii_omml = crate::xml::to_string(&crate::mathml_to_omml(&ascii_math).unwrap());

    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            xmlns:v="urn:schemas-microsoft-com:vml"
            xmlns:o="urn:schemas-microsoft-com:office:office">
  <w:body>
    <w:p>
      <w:r><w:object><v:shape id="s1" o:ole="" style="width:10pt;height:10pt"><v:imagedata r:id="rId10"/></v:shape><o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ObjectID="_1" r:id="rId11"/></w:object></w:r>
      <w:r><w:object><v:shape id="s2" o:ole="" style="width:10pt;height:10pt"><v:imagedata r:id="rId12"/></v:shape><o:OLEObject Type="Embed" ProgID="Equation.DSMT4" ObjectID="_2" r:id="rId13"/></w:object></w:r>
      {vi_omml}
      {ascii_omml}
    </w:p>
  </w:body>
</w:document>"#
    );
    let rels_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId10" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/src1.emf"/>
  <Relationship Id="rId11" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/src1.bin"/>
  <Relationship Id="rId12" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/src2.emf"/>
  <Relationship Id="rId13" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/src2.bin"/>
</Relationships>"#;
    let ct_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>
  <Default Extension="emf" ContentType="image/x-emf"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

    let mut zip_writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let file_opts = zip::write::SimpleFileOptions::default();
    for (name, bytes) in [
        ("[Content_Types].xml", ct_xml.as_bytes()),
        ("word/_rels/document.xml.rels", rels_xml.as_bytes()),
        ("word/document.xml", doc_xml.as_bytes()),
        ("word/embeddings/src1.bin", &verified_ole),
        ("word/media/src1.emf", &verified_emf),
        ("word/embeddings/src2.bin", &stale_ole),
        ("word/media/src2.emf", &stale_emf),
    ] {
        zip_writer.start_file(name, file_opts).unwrap();
        zip_writer.write_all(bytes).unwrap();
    }
    let src_docx = zip_writer.finish().unwrap().into_inner();
    let _ = source_package;

    let opts = Options {
        retypeset_modern: true,
        ..Options::default()
    };
    let (out_docx, summary) = convert_bytes_with(&src_docx, &opts).unwrap();
    assert_eq!(summary.found, 4);
    assert_eq!(summary.converted, 4);
    assert_eq!(summary.errors, 0);

    let package = Package::read(&out_docx).unwrap();
    let mut ole_sources = Vec::new();
    let mut emf_sources = Vec::new();
    for index in 1..=4 {
        let ole = package
            .get(&format!("word/embeddings/oleObject{index}.bin"))
            .unwrap();
        let emf = package
            .get(&format!("word/media/equation{index}.emf"))
            .unwrap();
        let ole_mtef = crate::ole::extract_mtef_from_ole(ole).unwrap();
        let emf_mtef = extract_mtef_from_emf(emf).unwrap();
        assert_eq!(ole_mtef, emf_mtef, "eq #{index}");
        ole_sources.push(try_ole_to_decoded(ole).unwrap().unwrap().verified_source);
        emf_sources.push(
            try_mtef_to_decoded(&emf_mtef)
                .unwrap()
                .unwrap()
                .verified_source,
        );
    }
    assert_eq!(ole_sources, emf_sources);
    assert_eq!(ole_sources[0].as_deref(), Some(verified_source));
    assert_eq!(ole_sources[1].as_deref(), Some("a+b"));
    assert_eq!(ole_sources[2], None);
    assert_eq!(
        ole_sources[3].as_deref(),
        Some(ascii_math.to_latex().as_str())
    );
}
