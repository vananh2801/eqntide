//! Shared mixed-document fixtures for core conversion, service, and CLI tests.

use crate::MathNode;
use std::io::{Cursor, Write};

const WORKSHEET_FORMS: [&str; 3] = [
    r"g=\qty[output-decimal-marker={,}]{9.81}{m/s^2}",
    r"\vec{F}=m\vec{a}",
    r"\pdv{f}{x}{y}",
];

/// Native equation markup for synthetic document fixtures.
pub const NATIVE: &str = "<m:oMath><m:r><m:t>native</m:t></m:r></m:oMath>";
/// Legacy equation markup for synthetic document fixtures.
pub const LEGACY: &str =
    r#"<w:r><w:object><o:OLEObject ProgID="Equation.3" r:id="legacy"/></w:object></w:r>"#;
/// Modern equation markup for synthetic document fixtures.
pub const MODERN: &str = r#"<w:r><w:object><v:shape><v:imagedata r:id="preview"/></v:shape><o:OLEObject ProgID="Equation.DSMT4" r:id="modern"/></w:object></w:r>"#;
/// Metafile equation markup for synthetic document fixtures.
pub const METAFILE: &str =
    r#"<w:r><w:pict><v:shape><v:imagedata r:id="metafile"/></v:shape></w:pict></w:r>"#;

/// Build a story part with all namespaces needed by the mixed fixtures.
pub(crate) fn document(body: &str) -> String {
    format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
xmlns:o="urn:schemas-microsoft-com:office:office"
xmlns:v="urn:schemas-microsoft-com:vml"
xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
<w:body><w:p>{body}</w:p></w:body></w:document>"#
    )
}

/// Make real MTEF v3 data containing a legacy variable.
pub(crate) fn legacy_mtef() -> Vec<u8> {
    vec![3, 1, 1, 3, 10, 10, 1, 2, 0x83, b'z', 0, 0]
}

/// Package MTEF inside a minimal WMF META_ESCAPE record.
pub(crate) fn wmf(mtef: &[u8]) -> Vec<u8> {
    let mut comment = b"AppsMFCC".to_vec();
    comment.extend_from_slice(&[0, 0]);
    comment.extend_from_slice(&(mtef.len() as u32).to_le_bytes());
    comment.extend_from_slice(&(mtef.len() as u32).to_le_bytes());
    comment.extend_from_slice(mtef);
    let record_len = (10 + comment.len()).div_ceil(2) * 2;
    let mut bytes = vec![0; 18];
    bytes.extend_from_slice(&((record_len / 2) as u32).to_le_bytes());
    bytes.extend_from_slice(&0x0626u16.to_le_bytes());
    bytes.extend_from_slice(&15u16.to_le_bytes());
    bytes.extend_from_slice(&(comment.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&comment);
    bytes.resize(18 + record_len, 0);
    bytes
}

/// Build a package with modern OLE/EMF, legacy v3 OLE, and standalone v3 WMF parts.
pub fn source_package(body: &str) -> Vec<u8> {
    let mathml = MathNode::with_children("math", vec![MathNode::leaf("mi", "modern")]);
    let records = crate::mathml_to_mtef_bytes(&mathml).unwrap();
    let modern = crate::make_ole(&crate::make_equation_native(&records)).unwrap();
    let mtef = legacy_mtef();
    let mut legacy_native = crate::make_equation_native(&[]);
    legacy_native.truncate(28);
    legacy_native[8..12].copy_from_slice(&(mtef.len() as u32).to_le_bytes());
    legacy_native.extend_from_slice(&mtef);
    let legacy = crate::make_ole(&legacy_native).unwrap();
    let preview = crate::render_emf(&mathml, 12.0).unwrap().emf;
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="legacy" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject3.bin"/>
<Relationship Id="modern" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject" Target="embeddings/oleObject1.bin"/>
<Relationship Id="preview" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation2.emf"/>
<Relationship Id="metafile" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/legacy.wmf"/>
</Relationships>"#;
    let ct = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="xml" ContentType="application/xml"/>
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>
<Default Extension="wmf" ContentType="image/x-wmf"/>
<Default Extension="emf" ContentType="image/x-emf"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/embeddings/oleObject3.bin" ContentType="application/vnd.openxmlformats-officedocument.oleObject"/>
</Types>"#;
    let doc = document(body);
    let wmf = wmf(&mtef);
    let parts = [
        ("[Content_Types].xml", ct.as_bytes()),
        ("word/document.xml", doc.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/embeddings/oleObject1.bin", modern.as_slice()),
        ("word/embeddings/oleObject3.bin", legacy.as_slice()),
        ("word/media/equation2.emf", preview.as_slice()),
        ("word/media/legacy.wmf", wmf.as_slice()),
    ];
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Return the canonical mixed three-format fixture.
pub fn mixed_document() -> Vec<u8> {
    source_package(&format!("{NATIVE}{LEGACY}{MODERN}"))
}

/// Produce a legacy OLE decoding failure with an exact binary diagnostic payload.
pub fn corrupt_legacy_document() -> Vec<u8> {
    let mut package = super::package::Package::read(&source_package(LEGACY)).unwrap();
    package.set("word/embeddings/oleObject3.bin", b"CORRUPT-LEGACY".to_vec());
    package.write().unwrap()
}

/// Build a Vietnamese worksheet with three supported equations and a struck box.
pub fn physics_worksheet() -> Vec<u8> {
    let mut body = String::from("<w:r><w:t>Bài tập Vật lý</w:t></w:r>");
    for source in WORKSHEET_FORMS {
        let math = crate::latex::parse_latex_to_mathml(source).unwrap();
        body.push_str(&crate::mathml_to_omml_xml(&math).unwrap());
    }
    body.push_str(r#"<m:oMath><m:borderBox><m:borderBoxPr><m:hideTop m:val="1"/><m:hideBot m:val="1"/><m:hideLeft m:val="1"/><m:hideRight m:val="1"/><m:strikeV m:val="1"/></m:borderBoxPr><m:e><m:r><m:t>y</m:t></m:r></m:e></m:borderBox></m:oMath><w:r><w:t>Đáp án</w:t></w:r>"#);
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name,data) in [
        ("[Content_Types].xml",r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_owned()),
        ("word/document.xml",document(&body))
    ]{
        archive.start_file(name,zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(data.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

/// Verify paired equation payloads, text and ordered mathematical content.
pub fn assert_physics_worksheet(data: &[u8], target: &str) {
    let package = super::package::Package::read(data).unwrap();
    let xml = package.get("word/document.xml").unwrap();
    let text = std::str::from_utf8(xml).unwrap();
    for token in ["Bài tập Vật lý", "Đáp án", "strikeV", ">y<"] {
        assert!(text.contains(token), "{token}");
    }
    let doc = crate::xml::parse(xml).unwrap();
    let equations: Vec<_> = doc
        .iter()
        .into_iter()
        .filter(|node| node.is(crate::omml::decode::NS_M, "oMath"))
        .collect();
    if target == "mathtype" {
        assert_eq!(equations.len(), 1);
        let mut records = Vec::new();
        let mut previews = Vec::new();
        for path in package.part_names() {
            if path.ends_with(".bin") {
                records.push(crate::extract_mtef_from_ole(package.get(&path).unwrap()).unwrap());
            }
            if path.ends_with(".emf") {
                previews.push(crate::extract_mtef_from_emf(package.get(&path).unwrap()).unwrap());
            }
        }
        assert_eq!(records.len(), 3);
        assert_eq!(previews.len(), 3);
        for bytes in records {
            assert!(previews.contains(&bytes));
            assert!(crate::mtef_to_mathml(&bytes).is_some());
        }
    } else {
        assert_eq!(equations.len(), 4);
        for (source, node) in WORKSHEET_FORMS.into_iter().zip(equations) {
            let math = crate::omml_to_mathml(node).unwrap();
            assert!(
                crate::latex::is_verified_latex(source, &math),
                "{source} vs {}",
                math.to_latex()
            );
            if source.starts_with("g=") {
                assert!(!math.find_all("mspace").is_empty());
            }
        }
    }
}
