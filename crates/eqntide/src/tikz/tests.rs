//! Metadata, span analysis, and real TeX toolchain regressions.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flate2::{write::ZlibEncoder, Compression};

use super::*;

const PICTURE: &str = r"\begin{tikzpicture}\draw (0,0) rectangle (2,1);\end{tikzpicture}";
const PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAX+XDSwAAAABJRU5ErkJggg==";

fn source() -> TikzSourceMetadata {
    TikzSourceMetadata {
        v: TIKZ_METADATA_VERSION,
        code: format!("{PICTURE}\n% Đồ thị 😀"),
        template: DEFAULT_TIKZ_TEMPLATE.into(),
        engine: TikzEngine::Lualatex,
        dpi: 300,
        background: TikzBackground::White,
    }
}

#[test]
fn metadata_round_trips_replaces_and_preserves_png_dimensions() {
    let original = crate::base64_decode(PNG_BASE64).unwrap();
    assert_eq!(read_png_dimensions(&original).unwrap(), (1, 1));
    assert_eq!(extract_tikz_metadata_from_png(&original).unwrap(), None);
    let source = source();
    let plain = png_with_text(&original, 0, &serde_json::to_vec(&source).unwrap());
    assert_eq!(
        extract_tikz_metadata_from_png(&plain).unwrap(),
        Some(source.clone())
    );

    let mut edited = source;
    edited.dpi = 144;
    let embedded = embed_tikz_metadata_in_png(&plain, &edited).unwrap();
    let marker = b"EqnTideTikZ\0\x01\x00\x00\x00";
    assert_eq!(
        embedded
            .windows(marker.len())
            .filter(|window| *window == marker)
            .count(),
        1
    );
    assert_eq!(
        embedded
            .windows(4)
            .filter(|window| *window == b"iTXt")
            .count(),
        1
    );
    assert_eq!(read_png_dimensions(&embedded).unwrap(), (1, 1));
    assert_eq!(
        extract_tikz_metadata_from_png(&embedded).unwrap(),
        Some(edited.clone())
    );

    let package = format!(
        r#"<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
        <pkg:part><pkg:binaryData>YWJj</pkg:binaryData></pkg:part>
        <pkg:part><pkg:binaryData>{PNG_BASE64}</pkg:binaryData></pkg:part>
        <pkg:part><pkg:binaryData>
        <![CDATA[{}]]>
        </pkg:binaryData></pkg:part></pkg:package>"#,
        crate::base64_encode(&embedded)
    );
    assert_eq!(
        extract_tikz_from_flat_opc(&package).unwrap(),
        Some((edited, embedded))
    );
}

#[test]
fn metadata_rejects_truncated_chunks_bad_checksums_and_oversized_text() {
    let original = crate::base64_decode(PNG_BASE64).unwrap();
    let encoded = embed_tikz_metadata_in_png(&original, &source()).unwrap();
    assert!(extract_tikz_metadata_from_png(&encoded[..encoded.len() - 1]).is_err());
    let mut bad_crc = encoded;
    let text_crc = bad_crc.len() - 13;
    bad_crc[text_crc] ^= 1;
    assert!(extract_tikz_metadata_from_png(&bad_crc).is_err());

    let mut compressor = ZlibEncoder::new(Vec::new(), Compression::default());
    compressor
        .write_all(&vec![b' '; 4 * 1024 * 1024 + 1])
        .unwrap();
    let oversized = png_with_text(&original, 1, &compressor.finish().unwrap());
    assert!(extract_tikz_metadata_from_png(&oversized)
        .unwrap_err()
        .to_string()
        .contains("size limit"));
}

#[test]
fn shape_tags_keep_source_when_template_is_too_large() {
    let mut source = source();
    let tag = encode_shape_tag(&source);
    assert!(tag.starts_with(TIKZ_SHAPE_TAG_PREFIX));
    assert_eq!(decode_shape_tag(&tag), Some(source.clone()));
    source.template = "🙂".repeat(8_000);
    let tag = encode_shape_tag(&source);
    assert!(tag.len() <= 32_000);
    source.template.clear();
    assert_eq!(decode_shape_tag(&tag), Some(source.clone()));
    source.code = "x".repeat(32_000);
    assert!(encode_shape_tag(&source).is_empty());
    assert_eq!(decode_shape_tag("unrelated"), None);
}

#[test]
fn templates_can_be_saved_replaced_and_reset_in_a_config_directory() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("config");
    assert_eq!(load_tikz_template_in(&dir), DEFAULT_TIKZ_TEMPLATE);
    let alias_only = DEFAULT_TIKZ_TEMPLATE.replace(include_str!("font_packages.tex"), "");
    let previous = alias_only.replace(include_str!("alias_packages.tex"), "");
    for saved in [previous, alias_only.replace('\n', "\r\n")] {
        save_tikz_template_in(&dir, &saved).unwrap();
        assert_eq!(load_tikz_template_in(&dir), DEFAULT_TIKZ_TEMPLATE);
        assert_eq!(
            std::fs::read_to_string(tikz_template_path_in(&dir)).unwrap(),
            saved
        );
    }
    let customized = alias_only.replace(
        r"\begin{document}",
        "\\usepackage{lmodern}\n\\begin{document}",
    );
    save_tikz_template_in(&dir, &customized).unwrap();
    assert_eq!(load_tikz_template_in(&dir), customized);
    save_tikz_template_in(&dir, "custom {{TIKZ_CODE}}").unwrap();
    assert_eq!(load_tikz_template_in(&dir), "custom {{TIKZ_CODE}}");
    assert_eq!(reset_tikz_template_in(&dir).unwrap(), DEFAULT_TIKZ_TEMPLATE);
    assert_eq!(load_tikz_template_in(&dir), DEFAULT_TIKZ_TEMPLATE);
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);

    let full = format!("\n{DEFAULT_TIKZ_TEMPLATE}");
    assert_eq!(compose_tex_document(&full, "unused"), full);
    assert_eq!(
        compose_tex_document(PICTURE, "start {{TIKZ_CODE}} end"),
        format!("start {PICTURE} end")
    );
    assert_eq!(
        compose_tex_document(PICTURE, "start\n\\end{document}"),
        format!("start\n\n{PICTURE}\n\\end{{document}}")
    );
}

#[test]
fn compatibility_preamble_preserves_plain_and_commented_source_exactly() {
    for code in [
        PICTURE,
        r"\tikz\node {$\frac{\alpha}{2}\leqslant\varnothing\implies\beta$};",
        r"\tikz\node {$x$}; % \underhat{x}",
        r"\tikz\node {$x$}; \\% \underhat{x}",
        r"\verb*|\underhat{x}%| \\underhat",
        r"\underhatted{x}",
    ] {
        assert_eq!(
            compose_tex_document(code, DEFAULT_TIKZ_TEMPLATE),
            DEFAULT_TIKZ_TEMPLATE.replace(TIKZ_CODE_PLACEHOLDER, code),
            "{code}"
        );
    }
    let incomplete = r"\documentclass{article} % \begin{document}
\underhat{x}";
    assert_eq!(compose_tex_document(incomplete, "unused"), incomplete);
}

#[test]
fn compatibility_preamble_injects_only_referenced_definitions_at_the_document_boundary() {
    let input = concat!(
        "\\documentclass{article}\r\n",
        "% Invalid insertion point: \\begin{document}\r\n",
        "\\newcommand{\\preambleonly}{\\underdot{x}}\r\n",
        "\\begin% Start of the body\r\n",
        "{document}\r\n",
        "\\newcommand{\\bodymacro}{\\underhat{x}}\r\n",
        "\\% followed by $x \\estimates \\bodymacro$\r\n",
        "% \\enclose{box}{x}\r\n",
        "\\end{document}\r\n",
    );
    let expected = input.replace(
        r"\begin%",
        concat!(
            "% EqnTide LaTeX compatibility definitions\n",
            "\\providecommand{\\estimates}{\\mathrel{\\widehat{=}}}\n",
            "\\providecommand{\\underhat}[1]{\\underset{\\hat{}}{#1}}\n",
            "\\begin%",
        ),
    );
    assert_eq!(compose_tex_document(input, "unused"), expected);
    assert_eq!(compose_tex_document(&expected, "unused"), expected);
    assert!(has_compat_definition("underhat"));
    assert!(!has_compat_definition(r"\underhat"));
    assert!(!has_compat_definition("frac"));
}

#[test]
fn shared_math_catalog_has_compatibility_definitions() {
    use crate::catalog::{command_origin, tikz_math_commands, LatexOrigin, SYMBOLS};

    let missing: Vec<_> = tikz_math_commands()
        .iter()
        .filter(|command| {
            matches!(
                command.origin,
                LatexOrigin::CompatMacro | LatexOrigin::CtanPackage(_)
            )
        })
        .map(|command| command.name)
        .chain(
            SYMBOLS
                .iter()
                .filter(|symbol| {
                    matches!(symbol.group, "GreekLower" | "GreekUpper")
                        && command_origin(symbol.name) == Some(LatexOrigin::CompatMacro)
                })
                .map(|symbol| symbol.name),
        )
        .filter(|name| !has_compat_definition(name))
        .collect();
    assert!(
        missing.is_empty(),
        "Missing TikZ compatibility definitions: {missing:?}"
    );
}

#[test]
fn compatibility_preamble_respects_loaded_packages_and_user_macros() {
    let input = r"\documentclass{article}
\usepackage[option={]}]{amsmath, cancel}
\RequirePackage % Package list continues on the next line.
  {mathtools, mathrsfs, x% Split a package name over two lines.
frac}
\newcommand{\estimates}{=}
\def\underhat#1{#1}
\begin{document}
\renewcommand*\estimates{\approx}
\providecommand*{\undercheck}[1]{#1}
\DeclareMathOperator*{\omicron}{o}
\DeclareRobustCommand* \underbreve[1]{#1}
\edef\dprime{d}
\gdef\trprime{t}
\xdef\carriagereturn{r}
\let\underddot\underhat
$\cancel{x}\bcancel{y}\xcancel{z}\prescript{a}{b}{X}\overbracket{a}\mathscr{X}\sfrac{1}{2}$
$\estimates\underhat{x}\undercheck{x}\omicron\underbreve{x}\dprime\trprime\carriagereturn\underddot{x}$
\end{document}";
    assert_eq!(compose_tex_document(input, "unused"), input);

    let commented = r"\documentclass{article}
% \usepackage{cancel}
% \def\underhat#1{#1}
\begin{document}
$\cancel{\underhat{x}}$
\end{document}";
    let composed = compose_tex_document(commented, "unused");
    assert!(composed.contains(r"\providecommand{\cancel}"));
    assert!(composed.contains(r"\providecommand{\underhat}"));
}

#[test]
fn compatibility_preamble_selects_tikz_bodies_only_when_tikz_is_loaded() {
    let body = r"\begin{document}$\rectangle+\enclose{top left}{x}$\end{document}";
    let without_tikz = format!("\\documentclass{{article}}\n% \\usepackage{{tikz}}\n{body}");
    let composed = compose_tex_document(&without_tikz, "unused");
    assert!(composed.contains(r"\providecommand{\rectangle}{\mathord{\text{\framebox"));
    assert!(composed.contains(r"\providecommand{\enclose}[2]{\boxed{#2}}"));
    assert!(!composed.contains(r"\eqntideEncloseMark"));

    for preamble in [
        r"\documentclass[border=1pt, tikz]{standalone}",
        r"\documentclass[tikz = true]{standalone}",
        "\\documentclass{article}\n\\usepackage{tikz}",
        "\\documentclass{article}\n\\usepackage[options]{foo, pgfplots}",
        "\\documentclass{article}\n\\RequirePackage{circuitikz}",
        "\\documentclass{article}\n\\usepackage{tikz-cd}",
    ] {
        let composed = compose_tex_document(&format!("{preamble}\n{body}"), "unused");
        assert!(composed.contains(r"\providecommand{\rectangle}{\mathord{\tikz"));
        assert!(composed.contains(r"\providecommand{\enclose}[2]{\tikz"));
        assert_eq!(
            composed
                .matches(r"\providecommand{\eqntideEncloseMark}")
                .count(),
            1
        );
        assert_eq!(composed.matches(r"\providecommand").count(), 3);
    }
}

#[test]
fn real_pdflatex_renders_all_compatibility_commands() {
    if !has_pdflatex() {
        return;
    }
    let code = r"\begin{tikzpicture}
\node[anchor=west] at (0,0) {$\doubleoverline{a}\doubleunderline{b}\atopfrac{a}{b}\tsfrac{a}{b}\overaccent{a}{b}\estimates\rectangle\smallcirc$};
\node[anchor=west] at (0,-1) {$\underdot{x}\underddot{x}\underdddot{x}\underddddot{x}\underbreve{x}\undercheck{x}\underhat{x}\underring{x}\underleftharpoon{x}\underrightharpoon{x}$};
\node[anchor=west] at (0,-2) {$\enclose{top left}{x}\enclose{longdiv}{144}\enclose{roundedbox}{x+y}\enclose{circle}{x}\enclose{horizontalstrike verticalstrike}{x}\enclose{actuarial}{n}\enclose{phasorangle}{\theta}$};
\node[anchor=west] at (0,-3) {$\enclose{box updiagonalstrike downdiagonalstrike}{x}\enclose{bottom right}{x}$};
\node[anchor=west] at (0,-4) {$\Alpha\Beta\Chi\Epsilon\Eta\Iota\Kappa\Mu\Nu\Omicron\Rho\Tau\Zeta\omicron$};
\node[anchor=west] at (0,-5) {$x^{\dprime} y^{\trprime}\nsubset A\notni x\overparen{ab}\underparen{ab}\overgroup{ab}\undergroup{ab}\overleftharpoon{x}\overrightharpoon{x}$};
\node[anchor=west] at (0,-6) {$\neswarrow\nwsearrow\parallelogram\lambdabar\oiiint_{S}\Digamma\carriagereturn$};
\node[anchor=west] at (0,-7) {$\cancel{x}\bcancel{x}\xcancel{x}\prescript{a}{b}{X}\overbracket{ab}\underbracket{ab}\sfrac{1}{2}\llbracket x\rrbracket\wideparen{ab}$};
\node[anchor=west] at (0,-8) {$\underaccent{\circ}{x}\undertilde{x}\iddots\oiint_{S}\ointclockwise\ointctrclockwise\varointclockwise\mathscr{F}\quad 90\degree$};
\end{tikzpicture}";
    let request = TikzCompileRequest {
        code: code.into(),
        template: Some(DEFAULT_TIKZ_TEMPLATE.into()),
        engine: TikzEngine::Pdflatex,
        dpi: 72,
        ..TikzCompileRequest::default()
    };
    let output =
        compile_tikz_png(&request, None).unwrap_or_else(|error| panic!("{error}\n{}", error.log));
    assert!(output.width_px > 0 && output.height_px > 0);
    assert_eq!(output.metadata.code, code);
    eprintln!("pdflatex compiled and rendered the compatibility commands");
}

#[test]
fn real_pdflatex_renders_graphical_compatibility_fallbacks_without_tikz() {
    if !has_pdflatex() {
        return;
    }
    let request = TikzCompileRequest {
        code: r"\documentclass{standalone}
\usepackage{amsmath,amssymb}
\begin{document}
$\rectangle\enclose{longdiv}{144}\parallelogram\carriagereturn
 \cancel{x}\bcancel{x}\xcancel{x}\overbracket{ab}\underbracket{ab}$
\end{document}"
            .into(),
        template: Some(DEFAULT_TIKZ_TEMPLATE.into()),
        engine: TikzEngine::Pdflatex,
        dpi: 72,
        ..TikzCompileRequest::default()
    };
    let output =
        compile_tikz_png(&request, None).unwrap_or_else(|error| panic!("{error}\n{}", error.log));
    assert!(output.width_px > 0 && output.height_px > 0);
}

#[test]
fn scans_picture_and_document_spans_in_utf16_while_skipping_comments() {
    let prefix = format!("😀 plain text\r\n  % {PICTURE}\r\n");
    let body = format!(
        "\\documentclass{{standalone}}\r\n\\begin{{document}}\r\n{PICTURE}\n\\end{{document}}"
    );
    let text = format!("{prefix}{PICTURE}\n  {body} tail");
    let start = prefix.encode_utf16().count();
    let first_end = start + PICTURE.encode_utf16().count();
    let analysis = analyze_tikz_spans(&text, Some(first_end + 7));
    assert_eq!(analysis.enclosing_index, Some(1));
    assert_eq!(
        analysis.matches,
        vec![
            TikzMatch {
                utf16_start: start,
                utf16_end: first_end,
                raw: PICTURE.into(),
                code: PICTURE.into()
            },
            TikzMatch {
                utf16_start: first_end + 3,
                utf16_end: first_end + 3 + body.encode_utf16().count(),
                raw: body.clone(),
                code: body.replace("\r\n", "\n"),
            },
        ]
    );
    let commented = format!(
        "\\\\begin{{tikzpicture}} % \\begin{{tikzpicture}}\n\\% {PICTURE}\n\\begin{{tikzpicture}}"
    );
    assert_eq!(analyze_tikz_spans(&commented, None).matches.len(), 1);
}

#[test]
fn real_pdflatex_renders_png_and_checks_svg_backend() {
    if !has_pdflatex() {
        return;
    }
    let req = TikzCompileRequest {
        code: PICTURE.into(),
        template: Some(DEFAULT_TIKZ_TEMPLATE.into()),
        dpi: 20,
        ..TikzCompileRequest::default()
    };
    let output =
        compile_tikz_png(&req, None).unwrap_or_else(|error| panic!("{error}\n{}", error.log));
    assert_eq!(output.metadata.dpi, 72);
    assert!(output.width_px > output.height_px && output.height_px > 20);
    assert!((output.width_pt - output.width_px as f32).abs() < f32::EPSILON);
    assert_eq!(
        read_png_dimensions(&output.png).unwrap(),
        (output.width_px, output.height_px)
    );
    assert_eq!(
        extract_tikz_metadata_from_png(&output.png).unwrap(),
        Some(output.metadata)
    );
    match compile_tikz_svg(&req, None) {
        Ok(svg) => {
            assert!(svg.svg.contains("<svg") && svg.svg.contains("<path"));
            assert!(!svg.svg.contains("data:image/png;base64"));
        }
        Err(error) => assert_eq!(
            error.missing_tool.as_deref(),
            Some("dvisvgm"),
            "{error}\n{}",
            error.log,
        ),
    }
}

#[test]
fn real_pdflatex_reports_tex_error_context() {
    if !has_pdflatex() {
        return;
    }
    let req = TikzCompileRequest {
        code: PICTURE.replace(r"\draw", r"\EqnTideUndefinedCommand"),
        template: Some(DEFAULT_TIKZ_TEMPLATE.into()),
        ..TikzCompileRequest::default()
    };
    let error = compile_tikz_png(&req, None).unwrap_err();
    assert!(
        error.summary.contains("Undefined control sequence"),
        "{error:?}"
    );
    assert!(error.summary.contains("l."), "{error:?}");
    assert!(error.log.contains("EqnTideUndefinedCommand"));
}

#[test]
fn real_pdflatex_observes_timeout_and_cancellation() {
    if !has_pdflatex() {
        return;
    }
    let mut req = TikzCompileRequest {
        code:
            "\\documentclass{article}\n\\begin{document}\n\\loop\\iftrue\\repeat\n\\end{document}"
                .into(),
        timeout: Duration::from_millis(250),
        ..TikzCompileRequest::default()
    };
    let error = compile_tikz_png(&req, None).unwrap_err();
    assert!(error.timed_out && !error.cancelled, "{error:?}");

    req.timeout = Duration::from_secs(5);
    let cancel = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(250));
            cancel.store(true, Ordering::Relaxed);
        });
        let error = compile_tikz_png(&req, Some(&cancel)).unwrap_err();
        assert!(error.cancelled && !error.timed_out, "{error:?}");
    });
}

fn png_with_text(png: &[u8], compressed: u8, payload: &[u8]) -> Vec<u8> {
    let (prefix, end) = png.split_at(png.len() - 12);
    let mut data = b"iTXtEqnTideTikZ\0".to_vec();
    data.extend_from_slice(&[compressed, 0, 0, 0]);
    data.extend_from_slice(payload);
    let mut output = prefix.to_vec();
    output.extend_from_slice(&((data.len() - 4) as u32).to_be_bytes());
    output.extend_from_slice(&data);
    output.extend_from_slice(&crc32fast::hash(&data).to_be_bytes());
    output.extend_from_slice(end);
    output
}

fn has_pdflatex() -> bool {
    let available = detect_available_tex_engines().contains(&TikzEngine::Pdflatex);
    if !available {
        eprintln!("skipping TikZ toolchain test: pdflatex is unavailable");
    }
    available
}

#[test]
fn office_breaks_end_comments_without_shifting_raw_spans() {
    let raw = "\\begin{tikzpicture}\r% note\u{b}  \\draw (0,0) -- (1,1);\r\n\n\\end{tikzpicture}";
    let analysis = analyze_tikz_spans(
        &format!("😀{raw} tail"),
        Some(2 + raw.encode_utf16().count()),
    );
    assert_eq!(analysis.enclosing_index, Some(0));
    let picture = &analysis.matches[0];
    assert_eq!(picture.utf16_start, 2);
    assert_eq!(picture.utf16_end, 2 + raw.encode_utf16().count());
    assert_eq!(picture.raw, raw);
    assert_eq!(
        picture.code,
        "\\begin{tikzpicture}\n% note\n  \\draw (0,0) -- (1,1);\n\n\\end{tikzpicture}"
    );
}

#[test]
fn find_tikzpicture_byte_spans_handles_options_nesting_comments_escapes_and_wrappers() {
    assert!(find_tikzpicture_byte_spans("no pictures here").is_empty());

    let tex_doc = concat!(
        "\\documentclass{article}\n",
        "\\begin{document}\n",
        "Before $a$\n",
        "\\begin{tikzpicture}[scale=1.5]\n",
        "  % \\end{tikzpicture} ignored in comment\r",
        "  \\node at (0,0) {$x^2$};\u{000b}",
        "  \\begin{tikzpicture}\n",
        "    \\draw (0,0) -- (1,1);\n",
        "  \\end{tikzpicture}\n",
        "\\end{tikzpicture}\n",
        "Middle $b$\n",
        "\\\\begin{tikzpicture}\n",
        "\\begin{tikzpicture}\n",
        "  % unclosed trailing block\n",
        "After $c$\n",
        "\\end{document}",
    );
    let spans = find_tikzpicture_byte_spans(tex_doc);
    assert_eq!(spans.len(), 1);
    let (start, end) = spans[0];
    let extracted = &tex_doc[start..end];
    assert!(extracted.starts_with(r"\begin{tikzpicture}[scale=1.5]"));
    assert!(extracted.ends_with(r"\end{tikzpicture}"));
    assert!(extracted.contains(r"\draw (0,0) -- (1,1);"));
    assert!(!extracted.contains("Before $a$"));
    assert!(!extracted.contains("Middle $b$"));

    // Escaped backslash before `\` still starts a real `tikzpicture`, while single `\` + `\` escapes it.
    let escaped = concat!(
        "\\\\begin{tikzpicture}\\end{tikzpicture} ",
        "\\\\\\begin{tikzpicture}\\draw (0,0);\\end{tikzpicture}",
    );
    let escaped_spans = find_tikzpicture_byte_spans(escaped);
    assert_eq!(escaped_spans.len(), 1);
    assert_eq!(
        &escaped[escaped_spans[0].0..escaped_spans[0].1],
        r"\begin{tikzpicture}\draw (0,0);\end{tikzpicture}"
    );
}

#[test]
fn alias_compatibility_defers_to_local_definitions_and_native_providers() {
    let custom = r"\documentclass{article}
\usepackage{esint,yhmath,gensymb}
\NewDocumentCommand{\doubleoverline}{m}{#1}
\DeclareDocumentCommand\doubleunderline{m}{#1}
\NewCommandCopy{\atopfrac}{\frac}
\begin{document}
$\doubleoverline{x}\doubleunderline{y}\atopfrac{a}{b}\wideparen{AB}\ointclockwise 90\degree$
\end{document}";
    assert_eq!(compose_tex_document(custom, DEFAULT_TIKZ_TEMPLATE), custom);
    let direct = compose_tex_document(
        r"\tikz\node {$\doubleoverline{x}\doubleunderline{y}$};",
        DEFAULT_TIKZ_TEMPLATE,
    );
    assert!(direct.contains(r"\providecommand{\doubleoverline}[1]{\overline{\overline{#1}}}"));
    assert_eq!(compose_tex_document(&direct, "unused"), direct);
}

#[test]
fn default_tikz_fonts_are_optional_and_included_in_standalone_export() {
    let document = compose_tex_document(PICTURE, DEFAULT_TIKZ_TEMPLATE);
    let (preamble, _) = document.split_once(r"\begin{document}").unwrap();
    for package in ["tgtermes", "newtxmath", "anyfontsize"] {
        let guarded = format!(r"\IfFileExists{{{package}.sty}}{{\usepackage{{{package}}}}}{{}}");
        assert_eq!(preamble.matches(&guarded).count(), 1, "{package}");
    }
    assert!(preamble.contains(r"\usepackage[no-math]{fontspec}"));
    assert!(preamble.contains(r"\setmainfont{TeX Gyre Termes}"));
}

#[test]
fn real_pdflatex_default_aliases_and_missing_optional_styles() {
    if !has_pdflatex() {
        return;
    }
    let missing = DEFAULT_TIKZ_TEMPLATE.replace(".sty}", "-eqntide-missing.sty}");
    let plain = r"\tikz\node {$\wideparen{AB}\ointclockwise\prescript{A}{Z}{X}90\degree$};";
    let mixed = r"\begin{tikzpicture}
\node at (0,0) {$a\div b\quad\sin x\quad\doubleoverline{x}\quad\atopfrac{a}{b}$};
\ifdefined\unit
  \node at (0,-1) {$\unit[per-mode=symbol]{\per\second}\quad\unit[per-mode=symbol]{\joule\per\mole\per\kelvin}\quad\ang{;30;15}\quad\ang{;;45}$};
  \node at (0,-2) {$\qtylist{1;2;3}{\volt}\quad\qtyrange{20}{30}{\degreeCelsius}\quad\qty[uncertainty-mode=separate]{9.81(2)}{\metre}$};
  \node at (0,1) {$\unit{\kilo\ohm}\SI{5}{\meter}\qty[per-mode=symbol]{5}{\metre\per\second}$};
\fi
\ifdefined\divisionsymbol
  \node at (0,-3) {$\va{F}\vdot\vu{i}\quad\va*{v}\cross\vu*{\alpha}\quad\pdv*{f}{x}{y}\quad\dv*[2]{x}{t}$};
  \node at (0,2) {$\quantity(x)\vb{F}\divergence F\braket{a}{b}\braket{a|b}\dv{x}{t}$};
\fi
\ifdefined\Braket\node at (0,3) {$\Braket{a|X|b}$};\fi
\ifdefined\bm\node at (0,4) {$\bm{\omega}$};\fi
\ifdefined\ce\node at (0,5) {$\ce{^{235}_{92}U}$};\fi
\end{tikzpicture}";
    for (template, code) in [(DEFAULT_TIKZ_TEMPLATE, mixed), (missing.as_str(), plain)] {
        let request = TikzCompileRequest {
            code: code.into(),
            template: Some(template.into()),
            engine: TikzEngine::Pdflatex,
            dpi: 72,
            ..Default::default()
        };
        let result = compile_tikz_png(&request, None)
            .unwrap_or_else(|error| panic!("{error}\n{}", error.log));
        assert_eq!(result.metadata.code, code);
        assert_eq!(result.metadata.template, template);
    }
}
