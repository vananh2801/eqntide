use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use eqntide::latex::parse_latex_to_mathml;
use eqntide::mtef::decode::{mtef_to_mathml, ole_to_mathml};
use eqntide::mtef::encode::mathml_to_mtef_bytes;
use eqntide::mtef::{build_mtef, check_mathtype_unsupported, make_equation_native};
use eqntide::ole::{extract_mtef_from_emf, extract_mtef_from_ole, make_ole};
use eqntide::omml::{check_omml_unsupported, mathml_to_omml_xml, omml_to_mathml, NS_M};
use eqntide::render::emf::render_emf_with_mtef;
use eqntide::render::render_preview;
use eqntide::render::svg::render_svg;
use eqntide::service::ConvertSnippetRequest;
use eqntide::service::{convert_snippet, decode_input_to_mathml};
use eqntide::xml;
use eqntide::{
    base64_decode, base64_encode, convert_bytes_to_omml_with, convert_bytes_with, emf_to_omml_xml,
    flat_opc_to_mathml, mathml_to_flat_opc, mathml_to_latex, ole_to_omml_xml, EmbedMode,
    FlatOpcMode, MathNode, Options, PreviewFormat, ToOmmlOptions,
};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

struct MatrixCase {
    name: &'static str,
    latex: &'static str,
    expected_tokens: &'static [&'static str],
}

fn collect_tokens(node: &MathNode, out: &mut String) {
    if !node.text.is_empty() {
        out.push_str(&node.text);
        out.push(' ');
    }
    for child in &node.children {
        collect_tokens(child, out);
    }
}

fn assert_has_tokens(node: &MathNode, expected: &[&str], context: &str) {
    let mut flat = String::new();
    collect_tokens(node, &mut flat);
    let compact: String = flat
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    for tok in expected {
        assert!(
            flat.contains(tok) || compact.contains(tok),
            "{context}: expected token `{tok}` in `{flat}` (xml: {})",
            node.to_xml()
        );
    }
}

fn matrix_cases() -> Vec<MatrixCase> {
    vec![
        MatrixCase {
            name: "fraction_sqrt_quadratic",
            latex: r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
            expected_tokens: &["x", "b", "4", "a", "c", "2"],
        },
        MatrixCase {
            name: "display_and_slash_fractions",
            latex: r"\dfrac{a}{b} + \tfrac{1}{2} + \sfrac{3}{4} + \atopfrac{n}{k}",
            expected_tokens: &["a", "b", "1", "2", "3", "4", "n", "k"],
        },
        MatrixCase {
            name: "nth_root_and_scripts",
            latex: r"\sqrt[3]{x^2 + y_1} + \prescript{235}{92}{U}",
            expected_tokens: &["3", "x", "2", "y", "1", "235", "92", "U"],
        },
        MatrixCase {
            name: "definite_integral_limits",
            latex: r"\int\limits_{0}^{\infty} e^{-x^2} dx = \frac{\sqrt{\pi}}{2}",
            expected_tokens: &["0", "∞", "e", "x", "π", "2"],
        },
        MatrixCase {
            name: "double_triple_contour_integrals",
            latex: r"\iint_{D} f + \iiint_{V} g + \oint_{C} h",
            expected_tokens: &["D", "f", "V", "g", "C", "h"],
        },
        MatrixCase {
            name: "big_operators_sum_prod_union",
            latex: r"\sum_{i=1}^{n} i + \prod_{k=1}^{m} x_k + \bigcup_{j \in J} A_j",
            expected_tokens: &["i", "1", "n", "k", "m", "x", "j", "J", "A"],
        },
        MatrixCase {
            name: "bigop_nolimits_placement",
            latex: r"\bigwedge\nolimits_{a}^{b} P",
            expected_tokens: &["a", "b", "P"],
        },
        MatrixCase {
            name: "fences_dirac_intervals",
            latex: r"\langle \psi | \phi \rangle + \left[ a, b \right) + \left\| \frac{1}{2} x \right\|",
            expected_tokens: &["ψ", "ϕ", "a", "b", "1", "2", "x"],
        },
        MatrixCase {
            name: "fences_floor_ceil_double_bracket",
            latex: r"\left\lfloor \frac{x}{2} \right\rfloor + \left\lceil \frac{y}{3} \right\rceil + \left\llbracket z \right\rrbracket",
            expected_tokens: &["x", "2", "y", "3", "z"],
        },
        MatrixCase {
            name: "matrices_and_cases",
            latex: r"\begin{pmatrix} a & b \\ c & d \end{pmatrix} + \begin{cases} x & x > 0 \\ -x & x \le 0 \end{cases}",
            expected_tokens: &["a", "b", "c", "d", "x", "0"],
        },
        MatrixCase {
            name: "embellishments_dots_primes_harpoons",
            latex: r"\dot{x} + \ddot{y} + \check{a} + \mathring{b} + {u}'' + \overleftharpoon{v}",
            expected_tokens: &["x", "y", "a", "b", "u", "v"],
        },
        MatrixCase {
            name: "bars_braces_underparen",
            latex: r"\overline{AB} + \underline{CD} + \overbrace{x+y}^{n} + \underparen{PQ}",
            expected_tokens: &["A", "B", "C", "D", "x", "y", "n", "P", "Q"],
        },
        MatrixCase {
            name: "labeled_extensible_arrows",
            latex: r"A \overset{f}{\underset{g}{\rightarrow}} B + C \overset{k_1}{\underset{k_2}{\leftrightharpoons}} D",
            expected_tokens: &["A", "f", "g", "B", "C", "k", "1", "2", "D"],
        },
        MatrixCase {
            name: "greek_styled_and_symbols",
            latex: r"\alpha + \beta + \Gamma + \Omega + \mathbb{R} + \mathcal{L} + \forall x \in \mathbb{N}",
            expected_tokens: &["α", "β", "Γ", "Ω", "R", "∀", "∈", "x", "N"],
        },
        MatrixCase {
            name: "mathtype_only_longdiv_and_roundedbox",
            latex: r"\enclose{longdiv}{144} + \enclose{roundedbox}{x+y}",
            expected_tokens: &["144", "x", "y"],
        },
    ]
}

#[test]
fn matrix_full_format_roundtrip_across_palette_categories() {
    for case in matrix_cases() {
        let math = parse_latex_to_mathml(case.latex).unwrap_or_else(|error| {
            panic!("[{}] parse_latex_to_mathml failed: {error}", case.name)
        });
        assert_has_tokens(&math, case.expected_tokens, case.name);

        // 1. MathML XML roundtrip
        let mml_xml = math.to_xml();
        let mml_reparsed = MathNode::parse(&mml_xml)
            .unwrap_or_else(|error| panic!("[{}] MathNode::parse failed: {error}", case.name));
        assert_has_tokens(
            &mml_reparsed,
            case.expected_tokens,
            &format!("{}:mathml", case.name),
        );

        // 2. LaTeX output + re-parse
        let exported_latex = mathml_to_latex(&math);
        assert!(
            !exported_latex.trim().is_empty(),
            "[{}] exported latex is empty",
            case.name
        );
        let latex_reparsed = parse_latex_to_mathml(&exported_latex).unwrap_or_else(|error| {
            panic!(
                "[{}] re-parsing exported latex `{exported_latex}` failed: {error}",
                case.name
            )
        });
        assert_has_tokens(
            &latex_reparsed,
            case.expected_tokens,
            &format!("{}:latex", case.name),
        );

        // 3. OMML <-> MathML <-> Flat OPC (when supported by OMML)
        if check_omml_unsupported(&math).is_none() {
            let omml_xml = mathml_to_omml_xml(&math).unwrap_or_else(|error| {
                panic!("[{}] mathml_to_omml_xml failed: {error}", case.name)
            });
            let omml_el = xml::parse(omml_xml.as_bytes()).expect("valid OMML XML");
            assert!(omml_el.local == "oMath" || omml_el.local == "oMathPara");
            let from_omml = omml_to_mathml(&omml_el)
                .unwrap_or_else(|error| panic!("[{}] omml_to_mathml failed: {error}", case.name));
            assert_has_tokens(
                &from_omml,
                case.expected_tokens,
                &format!("{}:omml", case.name),
            );

            let flat_omml = mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, 12.0)
                .unwrap_or_else(|error| panic!("[{}] flat_opc OMML failed: {error}", case.name));
            assert!(flat_omml.contains("<pkg:package"));
            assert!(flat_omml.contains("oMath"));
            let from_flat_omml = flat_opc_to_mathml(&flat_omml).unwrap_or_else(|error| {
                panic!("[{}] flat_opc_to_mathml OMML failed: {error}", case.name)
            });
            assert_has_tokens(
                &from_flat_omml,
                case.expected_tokens,
                &format!("{}:flat_opc_omml", case.name),
            );
        }

        // 4. MathType MTEF <-> OLE <-> EMF <-> Flat OPC <-> OMML (when supported by MathType)
        if check_mathtype_unsupported(&math).is_none() {
            let records = mathml_to_mtef_bytes(&math).unwrap_or_else(|error| {
                panic!("[{}] mathml_to_mtef_bytes failed: {error}", case.name)
            });
            assert!(!records.is_empty());
            let full_mtef = build_mtef(&records);
            assert_eq!(full_mtef[0], 5, "[{}] expected MTEF v5", case.name);

            let from_mtef = mtef_to_mathml(&full_mtef)
                .unwrap_or_else(|| panic!("[{}] mtef_to_mathml failed", case.name));
            assert_has_tokens(
                &from_mtef,
                case.expected_tokens,
                &format!("{}:mtef", case.name),
            );

            // OLE compound binary roundtrip
            let native_stream = make_equation_native(&records);
            let ole_bytes = make_ole(&native_stream)
                .unwrap_or_else(|error| panic!("[{}] make_ole failed: {error}", case.name));
            assert_eq!(
                &ole_bytes[0..8],
                &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]
            );
            assert_eq!(ole_bytes.len() % 512, 0);

            let extracted_mtef = extract_mtef_from_ole(&ole_bytes)
                .unwrap_or_else(|| panic!("[{}] extract_mtef_from_ole failed", case.name));
            assert_eq!(extracted_mtef, full_mtef);

            let from_ole = ole_to_mathml(&ole_bytes)
                .unwrap_or_else(|| panic!("[{}] ole_to_mathml failed", case.name));
            assert_has_tokens(
                &from_ole,
                case.expected_tokens,
                &format!("{}:ole", case.name),
            );

            // EMF with embedded MTEF roundtrip
            let emf = render_emf_with_mtef(&math, 12.0, Some(&full_mtef)).unwrap_or_else(|error| {
                panic!("[{}] render_emf_with_mtef failed: {error}", case.name)
            });
            assert!(emf.width_pt > 0.0 && emf.height_pt > 0.0);
            assert_eq!(&emf.emf[40..44], b" EMF");
            let emf_mtef = extract_mtef_from_emf(&emf.emf)
                .unwrap_or_else(|| panic!("[{}] extract_mtef_from_emf failed", case.name));
            assert_eq!(emf_mtef, full_mtef);

            // Cross OLE/EMF -> OMML helpers when OMML also supports the formula
            if check_omml_unsupported(&math).is_none() {
                let omml_from_ole = ole_to_omml_xml(&ole_bytes).unwrap_or_else(|error| {
                    panic!("[{}] ole_to_omml_xml failed: {error}", case.name)
                });
                assert!(omml_from_ole.contains("oMath"));
                let omml_from_emf = emf_to_omml_xml(&emf.emf).unwrap_or_else(|error| {
                    panic!("[{}] emf_to_omml_xml failed: {error}", case.name)
                });
                assert!(omml_from_emf.contains("oMath"));
            }

            // Flat OPC MathType OLE+EMF roundtrip
            let flat_mt = mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, 12.0)
                .unwrap_or_else(|error| {
                    panic!("[{}] flat_opc MathType failed: {error}", case.name)
                });
            assert!(flat_mt.contains("Equation.DSMT4"));
            assert!(flat_mt.contains("pkg:binaryData"));
            let from_flat_mt = flat_opc_to_mathml(&flat_mt).unwrap_or_else(|error| {
                panic!(
                    "[{}] flat_opc_to_mathml MathType failed: {error}",
                    case.name
                )
            });
            assert_has_tokens(
                &from_flat_mt,
                case.expected_tokens,
                &format!("{}:flat_opc_mathtype", case.name),
            );

            // Generated Flat OPC & standalone `render_emf` route through the shared source builder
            let decoded_mt = eqntide::flat_opc_to_decoded(&flat_mt).unwrap_or_else(|error| {
                panic!("[{}] flat_opc_to_decoded failed: {error}", case.name)
            });
            let generated_emf = eqntide::render_emf(&math, 12.0)
                .unwrap_or_else(|error| panic!("[{}] render_emf failed: {error}", case.name));
            let generated_emf_mtef = extract_mtef_from_emf(&generated_emf.emf)
                .unwrap_or_else(|| panic!("[{}] generated EMF missing MTEF comment", case.name));
            let decoded_gen_emf = eqntide::try_mtef_to_decoded(&generated_emf_mtef)
                .unwrap()
                .unwrap();
            assert_eq!(
                decoded_mt.verified_source, decoded_gen_emf.verified_source,
                "[{}] Flat OPC and render_emf source mismatch",
                case.name
            );
            let generated_src = math.to_latex();
            if generated_src.is_ascii()
                && eqntide::latex::is_verified_latex(&generated_src, &decoded_mt.math)
            {
                assert_eq!(
                    decoded_mt.verified_source.as_deref(),
                    Some(generated_src.as_str()),
                    "[{}] expected verified generated LaTeX",
                    case.name
                );
            }
        }

        // 5. Visual raster (PNG) and vector (SVG) outputs
        let png = render_preview(&math, 12.0)
            .unwrap_or_else(|error| panic!("[{}] render_preview PNG failed: {error}", case.name));
        assert!(png.png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.width_pt > 0.0 && png.height_pt > 0.0);

        let svg = render_svg(&math, 12.0)
            .unwrap_or_else(|error| panic!("[{}] render_svg failed: {error}", case.name));
        assert!(svg.svg.contains("<svg") && svg.svg.contains("</svg>"));
        assert!(svg.width_pt > 0.0 && svg.height_pt > 0.0);
    }
}

#[test]
fn matrix_legacy_fixtures_ole_and_emf_convert_cleanly() {
    let fixture_dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/legacy_preview"
    ));
    for (stem, expected_tokens) in [
        ("angle", &["O", "u", "v"][..]),
        ("fraction", &["π", "3"][..]),
        ("system", &["u", "n"][..]),
    ] {
        let ole_bytes =
            fs::read(fixture_dir.join(format!("{stem}.ole"))).expect("read ole fixture");
        let emf_bytes =
            fs::read(fixture_dir.join(format!("{stem}.emf"))).expect("read emf fixture");

        let from_ole =
            ole_to_mathml(&ole_bytes).unwrap_or_else(|| panic!("ole_to_mathml failed for {stem}"));
        assert_has_tokens(&from_ole, expected_tokens, &format!("fixture:{stem}:ole"));

        let omml_from_ole = ole_to_omml_xml(&ole_bytes)
            .unwrap_or_else(|error| panic!("ole_to_omml_xml failed for {stem}: {error}"));
        assert!(omml_from_ole.contains("oMath"));

        let omml_from_emf = emf_to_omml_xml(&emf_bytes)
            .unwrap_or_else(|error| panic!("emf_to_omml_xml failed for {stem}: {error}"));
        assert!(omml_from_emf.contains("oMath"));

        let mtef_ole = extract_mtef_from_ole(&ole_bytes).expect("extract mtef from ole");
        let mtef_emf = extract_mtef_from_emf(&emf_bytes).expect("extract mtef from emf");
        assert!(
            mtef_ole
                .windows(mtef_emf.len())
                .any(|window| window == mtef_emf.as_slice()),
            "{stem}: legacy EMF bare MTEF records must match paired OLE stream"
        );
        let decoded = mtef_to_mathml(&mtef_ole).expect("decode mtef");
        let latex = mathml_to_latex(&decoded);
        assert!(!latex.is_empty());

        let png = render_preview(&decoded, 12.0).expect("render png from legacy fixture");
        assert!(png.png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let svg = render_svg(&decoded, 12.0).expect("render svg from legacy fixture");
        assert!(svg.svg.contains("<svg"));
    }
}

fn build_synthetic_omml_docx(equations_latex: &[&str]) -> Vec<u8> {
    let mut paragraphs = String::new();
    for (idx, latex) in equations_latex.iter().enumerate() {
        let math = parse_latex_to_mathml(latex).expect("parse latex for docx");
        let omml = mathml_to_omml_xml(&math).expect("encode omml for docx");
        paragraphs.push_str(&format!(
            "<w:p><w:r><w:t xml:space=\"preserve\">Eq {idx}: </w:t></w:r>{omml}<w:r><w:t>.</w:t></w:r></w:p>"
        ));
    }

    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"
            xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <w:body>{paragraphs}<w:sectPr/></w:body>
</w:document>"#
    );
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;
    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;

    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts).unwrap();
        zip.write_all(content_types.as_bytes()).unwrap();
        zip.start_file("_rels/.rels", opts).unwrap();
        zip.write_all(rels.as_bytes()).unwrap();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(doc_xml.as_bytes()).unwrap();
        zip.start_file("word/_rels/document.xml.rels", opts)
            .unwrap();
        zip.write_all(doc_rels.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buf.into_inner()
}

fn read_zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("open zip");
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        let name = file.name().unwrap().into_owned();
        out.push((name, data));
    }
    out
}

#[test]
fn matrix_docx_end_to_end_smart_targets() {
    let formulas = [
        r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
        r"\int_{0}^{1} x^2 dx",
        r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}",
        r"\prescript{14}{6}{C}",
        r"\alpha + \beta = \gamma",
    ];
    let src_docx = build_synthetic_omml_docx(&formulas);

    // 1. OMML -> MathType (EMF preview)
    let (mt_emf_docx, summary_emf) = convert_bytes_with(
        &src_docx,
        &Options {
            mode: EmbedMode::Preview,
            font_pt: None,
            preview: PreviewFormat::Emf,
            ..Options::default()
        },
    )
    .expect("convert_bytes_with EMF");
    assert_eq!(summary_emf.found, formulas.len());
    assert_eq!(summary_emf.converted, formulas.len());
    assert_eq!(summary_emf.errors, 0);

    let entries = read_zip_entries(&mt_emf_docx);
    let doc_xml = entries
        .iter()
        .find(|(name, _)| name == "word/document.xml")
        .map(|(_, data)| String::from_utf8(data.clone()).unwrap())
        .unwrap();
    let doc_el = xml::parse(doc_xml.as_bytes()).unwrap();
    assert_eq!(
        doc_el
            .iter()
            .into_iter()
            .filter(|element| element.is(NS_M, "oMath"))
            .count(),
        0,
        "Preview mode must replace all oMath elements"
    );
    assert!(doc_xml.contains("Equation.DSMT4"));

    let bins: Vec<_> = entries
        .iter()
        .filter(|(name, _)| name.starts_with("word/embeddings/") && name.ends_with(".bin"))
        .collect();
    let emfs: Vec<_> = entries
        .iter()
        .filter(|(name, _)| name.starts_with("word/media/") && name.ends_with(".emf"))
        .collect();
    assert_eq!(bins.len(), formulas.len());
    assert_eq!(emfs.len(), formulas.len());
    for ((bin_name, bin), (emf_name, emf)) in bins.iter().zip(emfs.iter()) {
        let ole_mtef =
            extract_mtef_from_ole(bin).unwrap_or_else(|| panic!("missing MTEF in {bin_name}"));
        let emf_mtef =
            extract_mtef_from_emf(emf).unwrap_or_else(|| panic!("missing MTEF in {emf_name}"));
        assert_eq!(ole_mtef, emf_mtef, "OLE/EMF MTEF mismatch");
    }

    // 2. OMML -> MathType (PNG preview)
    let (mt_png_docx, summary_png) = convert_bytes_with(
        &src_docx,
        &Options {
            mode: EmbedMode::Preview,
            font_pt: Some(12.0),
            preview: PreviewFormat::Png,
            ..Options::default()
        },
    )
    .expect("convert_bytes_with PNG");
    assert_eq!(summary_png.converted, formulas.len());
    let png_entries = read_zip_entries(&mt_png_docx);
    let pngs: Vec<_> = png_entries
        .iter()
        .filter(|(name, _)| name.starts_with("word/media/") && name.ends_with(".png"))
        .collect();
    assert_eq!(pngs.len(), formulas.len());
    for (_, data) in pngs {
        assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    // 3. OMML -> MathType (OmmlFallback via mc:AlternateContent)
    let (fallback_docx, summary_fb) = convert_bytes_with(
        &src_docx,
        &Options {
            mode: EmbedMode::OmmlFallback,
            font_pt: Some(12.0),
            preview: PreviewFormat::Emf,
            ..Options::default()
        },
    )
    .expect("convert_bytes_with OmmlFallback");
    assert_eq!(summary_fb.converted, formulas.len());
    let fb_doc = read_zip_entries(&fallback_docx)
        .into_iter()
        .find(|(name, _)| name == "word/document.xml")
        .map(|(_, data)| String::from_utf8(data).unwrap())
        .unwrap();
    assert!(fb_doc.contains("mc:AlternateContent"));
    assert!(fb_doc.contains("Equation.DSMT4"));
    assert!(fb_doc.contains("oMath"));

    // 4. Reverse MathType -> OMML with default options (defaults to Cambria Math)
    let (omml_back_docx, rev_summary) =
        convert_bytes_to_omml_with(&mt_emf_docx, &ToOmmlOptions::default())
            .expect("convert_bytes_to_omml_with");
    assert_eq!(rev_summary.found, formulas.len());
    assert_eq!(rev_summary.converted, formulas.len());
    let rev_entries = read_zip_entries(&omml_back_docx);
    let rev_doc = rev_entries
        .iter()
        .find(|(name, _)| name == "word/document.xml")
        .map(|(_, data)| String::from_utf8(data.clone()).unwrap())
        .unwrap();
    let rev_el = xml::parse(rev_doc.as_bytes()).unwrap();
    assert_eq!(
        rev_el
            .iter()
            .into_iter()
            .filter(|element| element.is(NS_M, "oMath"))
            .count(),
        formulas.len()
    );
    assert!(rev_doc.contains("Cambria Math"));
    assert!(rev_doc.contains("m:ctrlPr"));
    assert!(
        !rev_entries.iter().any(
            |(name, _)| name.starts_with("word/embeddings/") || name.starts_with("word/media/")
        ),
        "orphaned OLE/media files must be cleaned up"
    );

    // 5. Re-typeset existing MathType through the smart target API.
    let (_, summary) = convert_bytes_with(&mt_emf_docx, &Options::default()).unwrap();
    assert_eq!(summary.converted, formulas.len());
    let (custom_font_docx, summary) = convert_bytes_to_omml_with(
        &mt_emf_docx,
        &ToOmmlOptions {
            math_font: Some("STIX Two Math".into()),
            ..ToOmmlOptions::default()
        },
    )
    .unwrap();
    assert_eq!(summary.converted, formulas.len());
    let custom_font_entries = read_zip_entries(&custom_font_docx);
    let document = custom_font_entries
        .iter()
        .find(|(name, _)| name == "word/document.xml")
        .unwrap();
    assert!(String::from_utf8_lossy(&document.1).contains("STIX Two Math"));
}

#[test]
fn matrix_service_snippet_conversions_and_422_guards() {
    let latex = r"\frac{x+1}{2} + \int_{0}^{\pi} \sin t\,dt";
    let math = parse_latex_to_mathml(latex).unwrap();
    let mathml_xml = math.to_xml();
    let omml_xml = mathml_to_omml_xml(&math).unwrap();
    let flat_omml = mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, 12.0).unwrap();
    let mtef_records = mathml_to_mtef_bytes(&math).unwrap();
    let full_mtef = build_mtef(&mtef_records);
    let ole_b64 = base64_encode(&make_ole(&make_equation_native(&mtef_records)).unwrap());
    let emf_b64 = base64_encode(
        &render_emf_with_mtef(&math, 12.0, Some(&full_mtef))
            .unwrap()
            .emf,
    );

    let inputs = [
        ("latex", latex),
        ("mathml", mathml_xml.as_str()),
        ("omml", omml_xml.as_str()),
        ("flat_opc", flat_omml.as_str()),
        ("ole_base64", ole_b64.as_str()),
        ("emf_base64", emf_b64.as_str()),
    ];

    for (from_fmt, data) in inputs {
        let decoded = decode_input_to_mathml(data, from_fmt)
            .unwrap_or_else(|error| panic!("decode_input_to_mathml({from_fmt}) failed: {error}"));
        assert_has_tokens(&decoded, &["x", "1", "2", "0", "π", "t"], from_fmt);

        for to_fmt in [
            "flat_opc_omml",
            "flat_opc_mathtype",
            "omml",
            "mathml",
            "latex",
            "emf_base64",
            "png_base64",
        ] {
            let res = convert_snippet(&ConvertSnippetRequest {
                symbol_notation: Default::default(),
                data: data.into(),
                from: from_fmt.into(),
                to: to_fmt.into(),
                font_pt: 12.0,
            })
            .unwrap_or_else(|error| {
                panic!("convert_snippet({from_fmt} -> {to_fmt}) failed: {error}")
            });

            assert!(
                res.artifacts.is_empty(),
                "inline outputs require no host artifacts"
            );

            match to_fmt {
                "flat_opc_omml" => assert!(res.result.contains("oMath")),
                "flat_opc_mathtype" => {
                    assert!(res.result.contains("Equation.DSMT4"));
                    assert!(res.width_pt.unwrap_or(0.0) > 0.0);
                    assert!(res.height_pt.unwrap_or(0.0) > 0.0);
                }
                "omml" => assert!(res.result.contains("oMath")),
                "mathml" => assert!(res.result.contains("<math")),
                "latex" => assert!(!res.result.trim().is_empty()),
                "emf_base64" => {
                    let bytes = base64_decode(&res.result).unwrap();
                    assert_eq!(&bytes[40..44], b" EMF");
                }
                "png_base64" => {
                    let bytes = base64_decode(&res.result).unwrap();
                    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
                }
                _ => unreachable!(),
            }
        }
    }

    // Unknown target returns 400
    let err = convert_snippet(&ConvertSnippetRequest {
        symbol_notation: Default::default(),
        data: "x+1".into(),
        from: "latex".into(),
        to: "unknown_target".into(),
        font_pt: 12.0,
    })
    .unwrap_err();
    assert_eq!(err.kind, eqntide::service::ServiceErrorKind::InvalidInput);

    // Unsupported OMML construct returns 422
    let err_422 = convert_snippet(&ConvertSnippetRequest {
        symbol_notation: Default::default(),
        data: r"\enclose{longdiv}{144}".into(),
        from: "latex".into(),
        to: "omml".into(),
        font_pt: 12.0,
    })
    .unwrap_err();
    assert_eq!(
        err_422.kind,
        eqntide::service::ServiceErrorKind::Unsupported
    );
}

#[test]
fn matrix_mixed_document_smart_targets_and_modern_policy() {
    let (modern, _) = convert_bytes_with(
        &build_synthetic_omml_docx(&["z", "modern"]),
        &Options::default(),
    )
    .unwrap();
    let native = mathml_to_omml_xml(&parse_latex_to_mathml("native").unwrap()).unwrap();
    let legacy = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/legacy_preview/angle.ole"
    ))
    .unwrap();
    let legacy_preview = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/legacy_preview/angle.emf"
    ))
    .unwrap();
    let mut entries = read_zip_entries(&modern);
    for (name, data) in &mut entries {
        if name == "word/document.xml" {
            let document = String::from_utf8(data.clone()).unwrap();
            *data = document
                .replacen("Equation.DSMT4", "Equation.3", 1)
                .replace("<w:body>", &format!("<w:body><w:p>{native}</w:p>"))
                .into_bytes();
        } else if name == "word/embeddings/oleObject1.bin" {
            *data = legacy.clone();
        } else if name == "word/media/equation1.emf" {
            *data = legacy_preview.clone();
        }
    }
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in &entries {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    let mixed = writer.finish().unwrap().into_inner();
    for retypeset_modern in [true, false] {
        let (output, summary) = convert_bytes_with(
            &mixed,
            &Options {
                retypeset_modern,
                ..Options::default()
            },
        )
        .unwrap();
        let expected_count = if retypeset_modern { 3 } else { 2 };
        assert_eq!(summary.found, expected_count);
        assert_eq!(summary.converted, expected_count);
        assert_eq!(summary.errors, 0);
        let output_entries = read_zip_entries(&output);
        let document = output_entries
            .iter()
            .find(|(name, _)| name == "word/document.xml")
            .unwrap();
        let document = String::from_utf8(document.1.clone()).unwrap();
        assert_eq!(document.matches("Equation.DSMT4").count(), 3);
        assert!(!document.contains("Equation.3"));
        assert!(!document.contains("<m:oMath>"));
        assert!(!output_entries
            .iter()
            .any(|(name, _)| name == "word/embeddings/oleObject1.bin"));
        let original_modern = entries
            .iter()
            .find(|(name, _)| name == "word/embeddings/oleObject2.bin")
            .unwrap();
        if retypeset_modern {
            assert!(!output_entries
                .iter()
                .any(|(name, _)| name == &original_modern.0));
        } else {
            assert!(output_entries.contains(original_modern));
        }
        let mut tokens = String::new();
        for (name, data) in &output_entries {
            if name.starts_with("word/embeddings/") {
                collect_tokens(&ole_to_mathml(data).unwrap(), &mut tokens);
            }
        }
        let tokens: String = tokens
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        for token in ["native", "O", "u", "v", "modern"] {
            assert!(tokens.contains(token), "missing {token}: {tokens}");
        }
    }
    let (output, summary) = convert_bytes_to_omml_with(&mixed, &ToOmmlOptions::default()).unwrap();
    assert_eq!(summary.found, 2);
    assert_eq!(summary.converted, 2);
    assert_eq!(summary.errors, 0);
    let output_entries = read_zip_entries(&output);
    assert!(!output_entries
        .iter()
        .any(|(name, _)| name.starts_with("word/embeddings/") || name.starts_with("word/media/")));
    let document = output_entries
        .iter()
        .find(|(name, _)| name == "word/document.xml")
        .unwrap();
    let root = xml::parse(&document.1).unwrap();
    let equations: Vec<_> = root
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "oMath"))
        .collect();
    assert_eq!(equations.len(), 3);
    for (equation, expected) in
        equations
            .iter()
            .zip([&["native"][..], &["O", "u", "v"], &["modern"]])
    {
        assert_has_tokens(
            &omml_to_mathml(equation).unwrap(),
            expected,
            "mixed To OMML",
        );
    }
    assert_eq!(
        xml::to_string(equations[0]),
        xml::to_string(&xml::parse(native.as_bytes()).unwrap())
    );
}

#[test]
fn matrix_auto_uses_document_context_and_fixed_size_overrides_it() {
    let source = build_synthetic_omml_docx(&["x+1"]);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, mut bytes) in read_zip_entries(&source) {
        if name == "word/document.xml" {
            let document = String::from_utf8(bytes).unwrap().replace(
                "<w:p>",
                r#"<w:p><w:pPr><w:rPr><w:sz w:val="32"/></w:rPr></w:pPr>"#,
            );
            bytes = document.into_bytes();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    let source = writer.finish().unwrap().into_inner();
    let preview = |font_pt| {
        let (bytes, summary) = convert_bytes_with(
            &source,
            &Options {
                font_pt,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(summary.converted, 1);
        read_zip_entries(&bytes)
            .into_iter()
            .find(|(name, _)| name.ends_with(".emf"))
            .unwrap()
            .1
    };
    assert_eq!(preview(None), preview(Some(16.0)));
    assert_ne!(preview(None), preview(Some(11.0)));
}

#[test]
fn matrix_textbook_notation_changes_only_mathtype_previews_and_keeps_canonical_omml_mtef() {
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

        use eqntide::service::{convert_snippet, ConvertSnippetRequest};
        use eqntide::{extract_mtef_from_emf, mtef_to_mathml, SymbolNotation};

        let source = build_synthetic_omml_docx(&[formula]);

        let (ams_docx, ams_summary) = convert_bytes_with(
            &source,
            &Options {
                symbol_notation: SymbolNotation::Ams,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(Options::default().symbol_notation, SymbolNotation::Textbook);
        let (textbook_docx, textbook_summary) =
            convert_bytes_with(&source, &Options::default()).unwrap();
        assert_eq!(ams_summary.converted, 1);
        assert_eq!(textbook_summary.converted, 1);

        let ams_entries = read_zip_entries(&ams_docx);
        let textbook_entries = read_zip_entries(&textbook_docx);
        let ams_emf = ams_entries
            .iter()
            .find(|(name, _)| name.ends_with(".emf"))
            .unwrap()
            .1
            .clone();
        let textbook_emf = textbook_entries
            .iter()
            .find(|(name, _)| name.ends_with(".emf"))
            .unwrap()
            .1
            .clone();
        assert_eq!(ams_emf == textbook_emf, !changes_preview);
        let ams_mtef = extract_mtef_from_emf(&ams_emf).unwrap();
        let textbook_mtef = extract_mtef_from_emf(&textbook_emf).unwrap();
        assert_eq!(ams_mtef == textbook_mtef, !changes_preview);
        assert!(!ams_mtef.windows(9).any(|window| window == b"Yu Gothic"));
        assert!(!ams_mtef.windows(9).any(|window| window == b"MS Gothic"));
        assert!(!textbook_mtef
            .windows(13)
            .any(|window| window == b"Malgun Gothic"));
        assert_eq!(
            ams_mtef
                .windows(13)
                .any(|window| window == b"Malgun Gothic"),
            has_backsim
        );
        assert_eq!(
            ams_mtef
                .windows(15)
                .any(|window| window == b"WinAllCodePages"),
            has_backsim
        );
        assert_eq!(
            mtef_to_mathml(&ams_mtef).unwrap().to_latex(),
            mtef_to_mathml(&textbook_mtef).unwrap().to_latex()
        );
        assert_eq!(
            textbook_mtef.windows(9).any(|win| win == b"Yu Gothic"),
            has_backsim
        );
        assert_eq!(
            textbook_mtef.windows(9).any(|win| win == b"MS Gothic"),
            has_parallel
        );
        assert!(!textbook_mtef.windows(13).any(|win| win == b"Malgun Gothic"));
        assert_eq!(
            textbook_mtef
                .windows(15)
                .any(|win| win == b"WinAllCodePages"),
            has_backsim || has_parallel
        );
        let decoded_mtef = mtef_to_mathml(&textbook_mtef).unwrap();
        assert!(decoded_mtef.to_xml().contains(relation));
        assert_eq!(decoded_mtef.to_xml().contains('∥'), has_parallel);
        assert!(!decoded_mtef.to_xml().contains(other_relation));
        assert!(!decoded_mtef.to_xml().contains('⫽'));

        let mut omml_outputs = Vec::new();
        for mathtype_docx in [&ams_docx, &textbook_docx] {
            let (omml_docx, omml_summary) =
                convert_bytes_to_omml_with(mathtype_docx, &ToOmmlOptions::default()).unwrap();
            assert_eq!(omml_summary.converted, 1);
            let omml_doc = read_zip_entries(&omml_docx)
                .into_iter()
                .find(|(name, _)| name == "word/document.xml")
                .unwrap()
                .1;
            let omml_xml = String::from_utf8(omml_doc).unwrap();
            assert!(omml_xml.contains(relation) && omml_xml.contains('∥') == has_parallel);
            assert!(!omml_xml.contains(other_relation) && !omml_xml.contains('⫽'));
            omml_outputs.push(omml_xml);
        }
        assert_eq!(omml_outputs[0], omml_outputs[1]);

        for target in ["omml", "flat_opc_omml", "pptx_omml"] {
            let resp = convert_snippet(&ConvertSnippetRequest {
                data: formula.into(),
                from: "latex".into(),
                to: target.into(),
                font_pt: 12.0,
                symbol_notation: SymbolNotation::Textbook,
            })
            .unwrap();
            assert!(resp.result.contains(relation) && resp.result.contains('∥') == has_parallel);
            assert!(!resp.result.contains(other_relation) && !resp.result.contains('⫽'));
        }
    }
}
