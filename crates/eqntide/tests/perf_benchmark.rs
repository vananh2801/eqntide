use std::io::{Cursor, Read, Write};
use std::time::Instant;

use eqntide::docx::{
    convert_bytes_to_omml_with, convert_bytes_with, Options, PreviewFormat, ToOmmlOptions,
};
use eqntide::latex::parse_latex_to_mathml;
use eqntide::omml::encode::mathml_to_omml_xml;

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

#[test]
#[ignore = "performance benchmark: run manually with cargo test -p eqntide --release --test perf_benchmark -- --ignored --nocapture"]
fn perf_single_large_and_mixed_workloads() {
    // Warm up OnceLock<Fonts> and Rayon pool
    let warmup_docx = make_omml_docx(4);
    let _ = convert_bytes_with(&warmup_docx, &Options::default()).unwrap();

    // 1. Single large document: 600 equations
    let large_omml_docx = make_omml_docx(600);

    let started = Instant::now();
    let (mt_emf_docx, sum_emf) = convert_bytes_with(
        &large_omml_docx,
        &Options {
            preview: PreviewFormat::Emf,
            font_pt: None,
            ..Options::default()
        },
    )
    .unwrap();
    let dt_emf = started.elapsed();
    assert_eq!(sum_emf.converted, 600);

    let started = Instant::now();
    let (mt_png_docx, sum_png) = convert_bytes_with(
        &large_omml_docx,
        &Options {
            preview: PreviewFormat::Png,
            ..Options::default()
        },
    )
    .unwrap();
    let dt_png = started.elapsed();
    assert_eq!(sum_png.converted, 600);

    let started = Instant::now();
    let (_omml_back, sum_to_omml) =
        convert_bytes_to_omml_with(&mt_emf_docx, &ToOmmlOptions::default()).unwrap();
    let dt_to_omml = started.elapsed();
    assert_eq!(sum_to_omml.converted, 600);

    let mixed_docx = make_mixed_docx(600);
    for retypeset_modern in [true, false] {
        let started = Instant::now();
        let (_, summary) = convert_bytes_with(
            &mixed_docx,
            &Options {
                retypeset_modern,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(summary.converted, if retypeset_modern { 600 } else { 400 });
        assert_eq!(summary.errors, 0);
        eprintln!(
            "[Mixed 600 eqs -> MathType, retypeset_modern={retypeset_modern}] {:.1}ms",
            started.elapsed().as_secs_f64() * 1e3
        );
    }
    let started = Instant::now();
    let (_, summary) = convert_bytes_to_omml_with(&mixed_docx, &ToOmmlOptions::default()).unwrap();
    assert_eq!(summary.converted, 400);
    assert_eq!(summary.errors, 0);
    eprintln!(
        "[Mixed 600 eqs -> OMML] {:.1}ms",
        started.elapsed().as_secs_f64() * 1e3
    );

    eprintln!(
        "[Single 600 eqs] OMML->MT(EMF)={:.1}ms (size={}KB) | OMML->MT(PNG)={:.1}ms (size={}KB) | MT->OMML={:.1}ms",
        dt_emf.as_secs_f64() * 1e3,
        mt_emf_docx.len() / 1024,
        dt_png.as_secs_f64() * 1e3,
        mt_png_docx.len() / 1024,
        dt_to_omml.as_secs_f64() * 1e3,
    );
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
