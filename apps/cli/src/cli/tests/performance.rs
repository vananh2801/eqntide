//! Manual CLI directory workload, separate from engine performance coverage.

use eqntide::docx::{convert_bytes_with, Options};
use eqntide::latex::parse_latex_to_mathml;
use eqntide::omml::encode::mathml_to_omml_xml;
use std::io::{Cursor, Read, Write};
use std::time::Instant;

const SAMPLE_LATEX: &[&str] = &[
    r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
    r"\int_0^\infty e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}",
    r"\sum_{k=1}^{n} k^2 = \frac{n(n+1)(2n+1)}{6}",
    r"\alpha_i + \beta_{i,j} \le \gamma^{k+1}",
    r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
    r"\begin{pmatrix} a & b \\ c & d \end{pmatrix} \begin{pmatrix} x \\ y \end{pmatrix}",
];

fn make_omml_docx(equation_count: usize) -> Vec<u8> {
    let sample_ommls: Vec<String> = SAMPLE_LATEX
        .iter()
        .map(|latex| {
            let mml = parse_latex_to_mathml(latex).expect("valid sample latex");
            mathml_to_omml_xml(&mml).expect("valid omml")
        })
        .collect();

    let mut body = String::with_capacity(equation_count * 512);
    for i in 0..equation_count {
        body.push_str("<w:p><w:r><w:t>Eq </w:t></w:r>");
        body.push_str(&sample_ommls[i % sample_ommls.len()]);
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

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    writer.start_file("[Content_Types].xml", opts).unwrap();
    writer.write_all(ct_xml.as_bytes()).unwrap();
    writer.start_file("word/document.xml", opts).unwrap();
    writer.write_all(doc_xml.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

// Build equal groups of native OMML, legacy OLE, and modern MathType equations.
fn make_mixed_docx(equation_count: usize) -> Vec<u8> {
    assert_eq!(equation_count % 3, 0);
    let (modern, _) =
        convert_bytes_with(&make_omml_docx(equation_count * 2 / 3), &Options::default()).unwrap();
    let native = mathml_to_omml_xml(&parse_latex_to_mathml("native").unwrap()).unwrap();
    let legacy = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/legacy_preview/angle.ole"
    ))
    .unwrap();
    let legacy_preview = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/legacy_preview/angle.emf"
    ))
    .unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(modern)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "word/document.xml" {
            data = String::from_utf8(data)
                .unwrap()
                .replacen("Equation.DSMT4", "Equation.3", equation_count / 3)
                .replace(
                    "<w:body>",
                    &format!(
                        "<w:body>{}",
                        format!("<w:p>{native}</w:p>").repeat(equation_count / 3)
                    ),
                )
                .into_bytes();
        } else if let Some(number) = name
            .strip_prefix("word/embeddings/oleObject")
            .and_then(|suffix| suffix.strip_suffix(".bin"))
            .and_then(|number| number.parse::<usize>().ok())
        {
            if number <= equation_count / 3 {
                data = legacy.clone();
            }
        }
        if let Some(number) = name
            .strip_prefix("word/media/equation")
            .and_then(|suffix| suffix.strip_suffix(".emf"))
            .and_then(|number| number.parse::<usize>().ok())
        {
            if number <= equation_count / 3 {
                data = legacy_preview.clone();
            }
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
#[ignore = "manual CLI workload: cargo test -p eqntide-cli performance -- --ignored --nocapture"]
fn directory_batch_workload() {
    // 2. Multi-file CLI directory batch: 64 files x 12 equations = 768 equations
    let temp_dir = tempfile::tempdir().unwrap();
    let in_dir = temp_dir.path().join("in");
    let out_dir = temp_dir.path().join("out");
    std::fs::create_dir_all(&in_dir).unwrap();
    let small_docx = make_mixed_docx(12);
    for i in 0..64 {
        std::fs::write(in_dir.join(format!("doc_{i:02}.docx")), &small_docx).unwrap();
    }

    let started = Instant::now();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = super::super::run_with_io(
        [
            "eqntide-cli",
            in_dir.to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
            "--quiet",
        ],
        &mut stdout,
        &mut stderr,
    );
    let dt_batch = started.elapsed();
    assert_eq!(code, 0, "stderr: {}", String::from_utf8_lossy(&stderr));
    eprintln!(
        "[CLI Batch 64x12=768 eqs] total={:.1}ms",
        dt_batch.as_secs_f64() * 1e3
    );
}
