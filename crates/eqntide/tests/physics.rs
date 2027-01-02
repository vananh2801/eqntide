//! Real package references and offline physics conversion checks.

mod physics {
    pub mod reference;
}

use eqntide::{
    latex::{is_verified_latex, parse_latex_to_mathml as parse},
    service::*,
    *,
};

fn forms() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    include_str!("physics/forms.tsv").lines().map(|row| {
        let mut fields = row.split('\t');
        let form = (
            fields.next().unwrap(),
            fields.next().unwrap(),
            fields.next().unwrap(),
        );
        assert!(fields.next().is_none());
        form
    })
}

fn convert_form(from: &str, to: &str, data: &str) -> String {
    convert_snippet(&ConvertSnippetRequest {
        from: from.into(),
        to: to.into(),
        data: data.into(),
        font_pt: 12.,
        symbol_notation: SymbolNotation::default(),
    })
    .unwrap()
    .result
}

fn equivalent(expected: &str, math: &MathNode) -> bool {
    let gaps = |node: &MathNode| {
        node.iter()
            .into_iter()
            .filter(|part| part.tag == "mspace")
            .map(|part| part.attr("width").unwrap_or("").to_owned())
            .collect::<Vec<_>>()
    };
    (is_verified_latex(expected, math)
        || parse(&math.to_latex()).is_ok_and(|normalized| is_verified_latex(expected, &normalized)))
        && gaps(&parse(expected).unwrap()) == gaps(math)
}

fn matrix(source: &str, expected: &str) {
    let formats = ["latex", "omml", "flat_opc_mathtype", "emf_base64"];
    for from in formats {
        let original = convert_form("latex", from, source);
        for to in formats {
            if from == to {
                continue;
            }
            let export = convert_form(from, to, &original);
            let returned = convert_form(to, from, &export);
            for (format, data) in [(to, &export), (from, &returned)] {
                let actual = decode_input_to_mathml(data, format).unwrap();
                assert!(
                    equivalent(expected, &actual),
                    "{source} {from} -> {to} ({format})\n{}\n{}",
                    parse(expected).unwrap().to_xml(),
                    actual.to_xml()
                );
            }
        }
    }
}

fn check_drawing(mut bytes: &[u8], minimum: usize) {
    let number = |record: &[u8], index: usize| {
        i32::from_le_bytes(record[index..index + 4].try_into().unwrap())
    };
    let mut bounds = [0, 0];
    let mut paths = 0;
    while !bytes.is_empty() {
        let size = number(bytes, 4) as usize;
        assert!(size >= 8);
        let (record, rest) = bytes.split_at(size);
        bytes = rest;
        match number(record, 0) {
            9 => bounds = [number(record, 8), number(record, 12)],
            27 | 54 => {
                for (index, limit) in bounds.iter().enumerate() {
                    let coordinate = number(record, 8 + index * 4);
                    assert!(
                        (0..=*limit).contains(&coordinate),
                        "point {coordinate} clipped at {limit}"
                    );
                }
            }
            62 => paths += 1,
            _ => {}
        }
    }
    assert!(paths >= minimum, "only {paths} paths for {minimum} glyphs");
}

fn check_body(source: &str, expected: &str) {
    let math = parse(source).unwrap();
    assert!(
        equivalent(expected, &math),
        "{source} {}\n{}",
        math.to_xml(),
        parse(expected).unwrap().to_xml()
    );
    let raw = mathml_to_mtef_bytes(&math).unwrap();
    let payload = mtef::build_mtef(&raw);
    let ole = make_ole(&mtef::wrap_equation_native(&payload)).unwrap();
    let body = try_ole_to_decoded(&ole).unwrap().unwrap();
    assert!(body.verified_source.is_none());
    assert!(
        equivalent(expected, &body.math),
        "{source} body: {}\n{}",
        body.math.to_xml(),
        math.to_xml()
    );
    assert!(
        equivalent(expected, &parse(&body.math.to_latex()).unwrap()),
        "{source} regenerated: {}",
        body.math.to_latex()
    );
    for size in [10., 24.] {
        let preview = render_emf_with_mtef(&math, size, Some(&payload)).unwrap();
        assert_eq!(
            extract_mtef_from_emf(&preview.emf),
            extract_mtef_from_ole(&ole)
        );
        let minimum = math
            .iter()
            .into_iter()
            .map(|node| node.text.chars().filter(|ch| !ch.is_whitespace()).count())
            .sum();
        check_drawing(&preview.emf, minimum);
    }
}

#[test]
fn baseline() {
    for source in [r"5\,\mathrm{m}", r"\vec{F}=m\vec{a}", r"\frac{1}{2}x^2"] {
        check_body(source, source);
        matrix(source, source);
    }
    for changed in [r"5\,\mathrm{m}^{3}", r"5\mathrm{m}^{2}", r"5\,m^{2}"] {
        assert!(!equivalent(r"5\,\mathrm{m}^{2}", &parse(changed).unwrap()));
    }
}

#[test]
fn isotope_scripts_share_one_base_across_formats() {
    let canonical = r"\prescript{235}{92}{\mathrm{U}}_{2}^{+}";
    let expected = parse(canonical).unwrap();
    let slots = &expected.children[0].children;
    assert_eq!(expected.children[0].tag, "mmultiscripts");
    assert_eq!(slots[3].tag, "mprescripts");
    assert_eq!(
        slots
            .iter()
            .map(|slot| slot.text.as_str())
            .collect::<Vec<_>>(),
        ["U", "2", "+", "", "92", "235"]
    );
    for source in [
        r"{}^{235}_{92}\mathrm{U}_{2}^{+}",
        r"{}_{92}^{235}\mathrm{U}^{+}_{2}",
        r"\prescript{235}{92}{\mathrm{U}_{2}^{+}}",
        r"\ce{^{235}_{92}U}_{2}^{+}",
        r"\ce{_{92}^{235}U}^{+}_{2}",
    ] {
        let actual = parse(source).unwrap();
        assert_eq!(actual, expected, "{source}");
        assert_eq!(actual.to_latex(), canonical);
    }
    check_body(canonical, canonical);
    matrix(r"{}_{92}^{235}\mathrm{U}^{+}_{2}", canonical);
}

#[test]
fn invalid_input() {
    for source in [
        r"\qtyrange{}{2}{m}",
        r"\qtyrange{1}{2}{}",
        r"\numlist{1;;3}",
        r"\qtylist{1;2;}{m}",
        r"\numrange{1}{}",
        r"\num[uncertainty-mode=other]{1(2)}",
        r"\num[uncertainty-mode=separate]{1.2()}",
        r"\unit[uncertainty-mode=compact]{m}",
        r"\numlist[per-mode=symbol]{1;2}",
        r"\qty{5}",
        r"\qty{5}{}",
        r"\qty(x)",
        r"\qty[bad=true]{1}{m}",
        r"\unit{\unknownunit}",
        r"\unit{m/}",
        r"\num{1e-}",
        r"\ang{1;2;3;4}",
        r"\ang{1;2;3;}",
        r"\ang{;;}",
        r"\ang{;x;15}",
        r"\num[output-decimal-marker={,}]{3.4",
        r"\qty{4}{\kilo}",
    ] {
        assert!(parse(source).is_err(), "{source}");
    }
    assert!(parse(&format!("\\num{{{}}}", "1".repeat(4097))).is_err());
}

#[test]
fn measurement_options_and_legacy_names() {
    assert!(parse(&format!(r"\numlist{{{}1}}", "1;".repeat(64))).is_err());
    assert!(parse(&format!(
        r"\qtylist{{{}1}}{{{}}}",
        "1;".repeat(63),
        r"\metre".repeat(64)
    ))
    .is_err());
    for (input, expected) in [
        (
            r"\num[uncertainty-mode=separate]{1.002(30)}+\num{1.20(3)}",
            r"1.002\pm 0.030+1.20(3)",
        ),
        (r"\num[uncertainty-mode=compact]{1.20(3)}", "1.20(3)"),
        (
            r"\qtyrange[per-mode=symbol]{1}{2}{\per\second}",
            r"1\,1/\mathrm{s}\text{ to }2\,1/\mathrm{s}",
        ),
        (
            r"\numlist[output-decimal-marker={,}]{1.0; 2.0}",
            r"1{,}0\text{ and }2{,}0",
        ),
    ] {
        assert!(equivalent(expected, &parse(input).unwrap()), "{input}");
    }
    assert!(!is_verified_latex(
        r"\qtylist{1;2}{m}",
        &parse(r"1\mathrm{m}\text{ and }2\,\mathrm{m}").unwrap()
    ));
}

#[test]
fn scoped_number_formats_preserve_digits_and_text() {
    for (source, expected) in [
        (
            r"\num[round-mode=places,round-precision=2]{9.995}+\num{3.4}",
            "10.00+3.4",
        ),
        (r"\num[round-mode=places,round-precision=0]{-2.5}", "-3"),
        (r"\num[round-mode=places,round-precision=2]{-0.001}", "0.00"),
        (
            r"\num[round-mode=places,output-decimal-marker={,}]{1.2}",
            "1{,}20",
        ),
        (r"\num[group-digits=integer]{1234}", "1234"),
        (
            r"\unit[per-mode=fraction]{\per\second}",
            r"\frac{1}{\mathrm{s}}",
        ),
        (r"\qty{1}{\bar}+\bar{x}", r"1\,\mathrm{bar}+\bar{x}"),
        (r"\numrange[range-phrase={ đến }]{1}{2}", r"1\text{ đến }2"),
        (
            r"\numlist[list-pair-separator={\text{ và }}]{1;2}",
            r"1\text{ và }2",
        ),
    ] {
        assert!(equivalent(expected, &parse(source).unwrap()), "{source}");
    }
    for invalid in [
        r"\unit{\kilo\percent}",
        r"\num[round-mode=places,round-precision=65]{1}",
        r"\num[round-mode=places]{1.2(3)}",
        r"\numrange[range-phrase={\alpha}]{1}{2}",
        r"\num[group-separator={\input}]{12345}",
        r"\num[list-pair-separator={ or }]{1}",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn school_edits_survive_repeated_omml_and_mathtype_conversions() {
    for input in [
        r"\vec{F}\cdot\vec{s}+\vec{v}\times\vec{B}",
        r"\hat{x}+\widehat{AB}+\overrightarrow{AB}",
        r"\phi+\varphi+\epsilon+\varepsilon",
        r"\qty[output-decimal-marker={,}]{9.81}{\metre\per\second\squared}",
        r"\numrange[range-phrase={\text{ đến }}]{1}{2}",
    ] {
        let mut omml = convert_form("latex", "omml", input);
        for digit in ["3", "4"] {
            let edited = format!("{input}+{digit}");
            let mut math = decode_input_to_mathml(&omml, "omml").unwrap();
            if digit == "3" {
                math.children.push(MathNode::leaf("mo", "+"));
                math.children.push(MathNode::leaf("mn", digit));
            } else {
                let mut last = &mut math;
                while !last.children.is_empty() {
                    last = last.children.last_mut().unwrap();
                }
                assert_eq!(last.text, "3");
                last.text = digit.into();
            }
            omml = mathml_to_omml_xml(&math).unwrap();
            let native = convert_form("omml", "flat_opc_mathtype", &omml);
            omml = convert_form("flat_opc_mathtype", "omml", &native);
            let decoded = decode_input_to_mathml(&omml, "omml").unwrap();
            assert!(
                equivalent(&edited, &decoded),
                "{edited}: {}",
                decoded.to_latex()
            );
        }
    }
}

#[test]
fn unit_mode_scope_and_limits() {
    for (source, expected) in [
        (
            r"\unit[per-mode=symbol]{\per\second}+\unit{\per\second}",
            r"1/\mathrm{s}+\mathrm{s}^{-1}",
        ),
        (
            r"\unit[per-mode=power]{\metre\per\second}",
            r"\mathrm{m}\,\mathrm{s}^{-1}",
        ),
        (r"\unit[per-mode=symbol]{m/s^2}", r"\mathrm{m/s^{2}}"),
        (r"\unit[per-mode=symbol]{m\per\second}", r"\mathrm{m/s}"),
    ] {
        assert!(equivalent(expected, &parse(source).unwrap()), "{source}");
    }
    assert!(parse(r"\unit{\metre\per}").is_err());
    for count in [64, 65] {
        let source = format!(r"\unit[per-mode=symbol]{{{}}}", r"\second".repeat(count));
        assert_eq!(parse(&source).is_ok(), count == 64);
    }
}

#[test]
fn measurements() {
    for (_, source, expected) in forms().filter(|form| form.0 == "siunitx") {
        check_body(source, expected);
        matrix(source, expected);
    }
}

#[test]
fn inventory() {
    for (literal, named) in [
        ("h", r"\hour"),
        ("T", r"\tesla"),
        ("d", r"\day"),
        ("fm", r"\femto\metre"),
        ("THz", r"\tera\hertz"),
        ("hPa", r"\hecto\pascal"),
    ] {
        assert_eq!(
            parse(&format!(r"\unit{{{literal}}}")).unwrap(),
            parse(&format!(r"\unit{{{named}}}")).unwrap()
        );
    }
    for invalid in [
        r"\unit{bq}",
        r"\unit{sv}",
        r"\unit{gy}",
        r"\unit{\tera}",
        r"\unit{\hecto}",
    ] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
    for &(name, symbol) in catalog::UNITS {
        let named = format!(r"\unit{{\{name}}}");
        let literal = format!(r"\si{{{}}}", symbol.replace('%', r"\%"));
        assert_eq!(parse(&named).unwrap(), parse(&literal).unwrap(), "{name}");
        matrix(&named, &named);
    }
    for &(name, prefix) in catalog::UNIT_PREFIXES {
        let named = format!(r"\unit{{\{name}\watt}}");
        let literal = format!(r"\unit{{{prefix}W}}");
        assert_eq!(parse(&named).unwrap(), parse(&literal).unwrap());
        matrix(&named, &named);
    }
}

#[test]
fn old_reciprocal_source_cannot_replace_body() {
    let original = r"\mathrm{s}^{-1}";
    let payload = mtef::build_mtef_with_source(
        &mathml_to_mtef_bytes(&parse(original).unwrap()).unwrap(),
        SymbolNotation::default(),
        Some(r"\unit[per-mode=symbol]{\per\second}"),
    );
    let decoded = try_mtef_to_decoded(&payload).unwrap().unwrap();
    assert_eq!(decoded.verified_source, None);
    assert!(equivalent(original, &decoded.math));
}

#[test]
fn stale_and_non_ascii() {
    let source = r"\qty{4.7}{\kilo\ohm}";
    let updated = source.replace("4.7", "5.6");
    let math = parse(&updated).unwrap();
    let payload = mtef::build_mtef_with_source(
        &mathml_to_mtef_bytes(&math).unwrap(),
        SymbolNotation::default(),
        Some(source),
    );
    let decoded = try_mtef_to_decoded(&payload).unwrap().unwrap();
    assert!(!is_verified_latex(
        r"\qty{5}{m}",
        &parse(r"5\mathrm{m}").unwrap()
    ));
    assert!(!is_verified_latex(r"\vb*{F}", &parse(r"\vb{F}").unwrap()));
    assert_eq!(decoded.verified_source, None);
    assert!(equivalent(&updated, &decoded.math));
    let mixed = format!(r"\text{{giá trị }}{source}");
    matrix(&mixed, &mixed);
    assert!(decode_input_to_mathml(
        &base64_encode(&render_emf_with_mtef(&math, 12., None).unwrap().emf),
        "emf_base64"
    )
    .is_err());
}

#[test]
fn editable_emf_needs_equation_records() {
    let empty = MathNode::new("math");
    assert!(render_emf_with_source(&empty, 12., SymbolNotation::default(), None).is_err());
    let picture = render_emf_with_mtef(&parse("x").unwrap(), 12., None).unwrap();
    assert!(extract_mtef_from_emf(&picture.emf).is_none());
}

#[test]
fn equations() {
    for (_, source, expected) in forms().filter(|form| form.0 != "siunitx") {
        check_body(source, expected);
        matrix(source, expected);
    }
}

#[test]
fn every_physics_command_has_a_provider_fixture() {
    for &(name, _, _) in catalog::COMMANDS {
        for &(provider, frame) in catalog::package_signatures(name) {
            // Only the measurement form is accepted in Equation.
            if name == "qty" && frame.is_empty() {
                continue;
            }
            assert!(
                forms().any(|(package, source, _)| {
                    package == provider
                        && source.split('\\').skip(1).any(|tail| {
                            tail.split(|ch: char| !ch.is_ascii_alphabetic() && ch != '*')
                                .next()
                                == Some(name)
                        })
                }),
                "missing {provider} fixture for \\{name}"
            );
        }
    }
}

#[test]
fn advanced_edits_and_invalid_forms() {
    for input in [
        r"\ce{H2O}",
        r"\ce{^{14}_6C}",
        r"\ce{^{14}_{6}C ->}",
        r"\ce{^{1}_{1}H + }",
        r"\pdv*[2]{f}{x}{y}",
        r"\dv*[]{x}{t}",
        r"\va*{}",
        r"\vu",
        r"\pdv[2]{f}{x}{y}",
        r"\quantity(x",
        r"\expval{X}{\expval{X}{A}}",
        r"\braket{a||b}",
    ] {
        assert!(parse(input).is_err(), "{input}");
    }
    for source in [
        r"\frac{\overrightarrow{AB}}{t}+\qty{5}{\metre\per\second\squared}+\ce{^{235}_{92}U}",
        r"\Braket{\frac{a}{b}|A|\phi}+z",
        r"\braket{\abs{x}}{\psi}+y",
        r"\ce{^{234}_{90}Th}+2",
        r"\dv[3]{y}{t}+5",
        r"\qty[per-mode=symbol,output-decimal-marker={,}]{1.20}{\metre\per\second\squared}",
    ] {
        check_body(source, source);
        matrix(source, source);
        let current = convert_form("latex", "omml", source);
        let canonical = convert_form("omml", "latex", &current);
        assert!(
            equivalent(source, &parse(&canonical).unwrap()),
            "{canonical}"
        );
    }
}

#[test]
fn vector_products_keep_bold_operators_without_source() {
    for (source, ordinary, glyph) in [(r"\vdot", r"\cdot", "⋅"), (r"\cross", r"\times", "×")] {
        let math = parse(source).unwrap();
        let raw = mathml_to_mtef_bytes(&math).unwrap();
        if glyph == "⋅" {
            // The explicit Times New Roman run must use its supported middle dot.
            assert!(raw.windows(5).any(|record| record == [2, 0, 120, 0xb7, 0]));
        }
        let payload = mtef::build_mtef(&raw);
        let body = mtef_to_mathml(&payload).unwrap();
        assert!(
            body.iter().into_iter().any(|node| node.tag == "mo"
                && node.text == glyph
                && node.attr("mathvariant") == Some("bold-italic")),
            "{}",
            body.to_xml()
        );
        assert!(!is_verified_latex(source, &parse(ordinary).unwrap()));
        assert!(is_verified_latex(source, &parse(&body.to_latex()).unwrap()));
    }
}

#[test]
fn vector_style_survives_other_explicit_font_definitions() {
    for extra in [
        r"\mathbb{R}",
        r"\parallel",
        r"\backsim",
        r"\parallel\backsim",
    ] {
        for notation in [SymbolNotation::Textbook, SymbolNotation::Ams] {
            let source = format!(r"\vb{{F}}+\vb*{{v}}+\bm{{\alpha}}+{extra}");
            let math = parse(&source).unwrap();
            let raw = mathml_to_mtef_bytes(&math).unwrap();
            let payload = mtef::build_mtef_with_source(&raw, notation, None);
            let body = mtef_to_mathml(&payload).unwrap();
            for (symbol, style) in [("F", "bold"), ("v", "bold-italic"), ("α", "bold-italic")] {
                assert!(
                    body.iter()
                        .into_iter()
                        .any(|node| node.text == symbol && node.attr("mathvariant") == Some(style)),
                    "{}",
                    body.to_xml()
                );
            }
        }
    }
}

#[test]
fn canonical_aliases_survive_direct_and_embedded_latex_export() {
    for (input, expected) in [
        (
            r"\va{F}\vdot\vu{i}",
            r"\overrightarrow{\mathbf{F}}\boldsymbol{\cdot}\widehat{\mathbf{i}}",
        ),
        (
            r"\va*{v}\cross\vu*{\alpha}",
            r"\overrightarrow{\boldsymbol{v}}\boldsymbol{\times}\widehat{\boldsymbol{\alpha}}",
        ),
        (r"\dv*[2]{x}{t}", r"\dv*[2]{x}{t}"),
        (r"\SIlist{1;2}{m}", r"\qtylist{1;2}{m}"),
        (r"\SIrange{1}{2}{m}", r"\qtyrange{1}{2}{m}"),
        (r"x\le y\to z", r"x\leq y\rightarrow z"),
        (r"\vb{F}=\qty{5}{\newton}", r"\mathbf{F}=\qty{5}{\newton}"),
        (r"\abs{\dv{x}{t}}", r"\left|\dv{x}{t}\right|"),
        (r"\SI{5}{\meter}", r"\qty{5}{\metre}"),
        (r"\si{\kilo\ohm}", r"\unit{\kilo\ohm}"),
        (r"\norm{\vb{v}}", r"\left\Vert \mathbf{v}\right\Vert"),
        (r"\curl\vb{B}", r"\nabla\times\mathbf{B}"),
        (
            r"\braket{\psi}{\phi}",
            r"\left\langle \psi|\phi\right\rangle",
        ),
        (r"\vec{a}+\grad V", r"\overrightarrow{a}+\nabla V"),
    ] {
        assert_eq!(convert_form("latex", "latex", input), expected);
        for format in ["flat_opc_mathtype", "emf_base64"] {
            let encoded = convert_form("latex", format, input);
            assert_eq!(
                convert_form(format, "latex", &encoded),
                expected,
                "{format}: {input}"
            );
        }
        let omml = convert_form("latex", "omml", input);
        let generated = convert_form("omml", "latex", &omml);
        assert!(
            equivalent(expected, &parse(&generated).unwrap()),
            "{input} -> {generated}"
        );
    }
}

fn collect_mtext_utf16(math: &MathNode) -> Vec<u16> {
    let mut joined = String::new();
    for node in math.iter() {
        if node.tag == "mtext" {
            joined.push_str(&node.text.replace('\u{00A0}', " "));
        }
    }
    joined.encode_utf16().collect()
}

fn check_png_not_clipped(math: &MathNode, size_pt: f32) {
    let preview = render_preview(math, size_pt).unwrap();
    assert!(preview.png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(preview.width_pt > 0.0 && preview.height_pt > 0.0);

    let (mask, _interactive) = render::render_interactive_alpha_scaled(math, size_pt, 1.0).unwrap();
    let width = mask.width as usize;
    let height = mask.height as usize;
    assert!(width > 4 && height > 4, "tiny raster {width}x{height}");
    assert!(
        mask.alpha.iter().any(|&coverage| coverage > 128),
        "empty raster for {}",
        math.to_latex()
    );
    for x in 0..width {
        assert_eq!(mask.alpha[x], 0, "top edge clipped at x={x}");
        assert_eq!(
            mask.alpha[(height - 1) * width + x],
            0,
            "bottom edge clipped at x={x}"
        );
    }
    for y in 0..height {
        assert_eq!(mask.alpha[y * width], 0, "left edge clipped at y={y}");
        assert_eq!(
            mask.alpha[y * width + (width - 1)],
            0,
            "right edge clipped at y={y}"
        );
    }
}

#[test]
fn cyrillic_text_and_siunitx_separators_roundtrip_and_render_without_clipping() {
    let cases = [
        (r"x\text{ Шаг 1}", r"x\text{ Шаг 1}", " Шаг 1"),
        (
            r"\numrange[range-phrase={\text{ до }}]{1}{2}",
            r"1\text{ до }2",
            " до ",
        ),
        (
            r"\numlist[list-pair-separator={\text{ и }}]{1;2}",
            r"1\text{ и }2",
            " и ",
        ),
    ];

    for (source, expected, expected_text) in cases {
        let math = parse(source).unwrap();
        assert!(equivalent(expected, &math), "{source}: {}", math.to_xml());

        let expected_utf16: Vec<u16> = expected_text.encode_utf16().collect();
        assert_eq!(collect_mtext_utf16(&math), expected_utf16, "{source}");

        // Non-ASCII equations must omit MTEF record 102 conservatively.
        assert_eq!(mtef::select_tex_source(Some(source), &math), None);
        assert_eq!(mtef::select_tex_source(None, &math), None);

        let raw = mathml_to_mtef_bytes(&math).unwrap();
        for ch in expected_text.chars().filter(|ch| !ch.is_ascii()) {
            let mut unit = [0_u16; 2];
            let encoded = ch.encode_utf16(&mut unit);
            assert_eq!(encoded.len(), 1, "expected BMP Cyrillic char {ch:?}");
            let le_bytes = encoded[0].to_le_bytes();
            assert!(
                raw.windows(5).any(|record| {
                    record[0] == 0x02 && record[3] == le_bytes[0] && record[4] == le_bytes[1]
                }),
                "{source} missing UTF-16LE MTCode CHAR record for {ch:?}"
            );
        }

        let payload = mtef::build_mtef_with_source(&raw, SymbolNotation::default(), Some(source));
        assert!(
            !payload
                .windows(mtef::TEX_INPUT_LANGUAGE_KEY.len())
                .any(|window| window == mtef::TEX_INPUT_LANGUAGE_KEY.as_bytes()),
            "{source} must not embed ASCII-only record 102"
        );

        let ole = make_ole(&mtef::wrap_equation_native(&payload)).unwrap();
        let ole_decoded = try_ole_to_decoded(&ole).unwrap().unwrap();
        assert!(ole_decoded.verified_source.is_none());
        assert!(equivalent(expected, &ole_decoded.math));
        assert_eq!(
            collect_mtext_utf16(&ole_decoded.math),
            expected_utf16,
            "{source} OLE UTF-16 mismatch"
        );

        let minimum = math
            .iter()
            .into_iter()
            .map(|node| node.text.chars().filter(|ch| !ch.is_whitespace()).count())
            .sum();
        for size in [10.0, 24.0] {
            let emf_preview =
                render_emf_with_source(&math, size, SymbolNotation::default(), Some(source))
                    .unwrap();
            check_drawing(&emf_preview.emf, minimum);
            let emf_mtef = extract_mtef_from_emf(&emf_preview.emf).unwrap();
            let emf_decoded = try_mtef_to_decoded(&emf_mtef).unwrap().unwrap();
            assert!(emf_decoded.verified_source.is_none());
            assert!(equivalent(expected, &emf_decoded.math));
            assert_eq!(
                collect_mtext_utf16(&emf_decoded.math),
                expected_utf16,
                "{source} EMF UTF-16 mismatch at {size}pt"
            );

            check_png_not_clipped(&math, size);
        }

        // Verify OMML <-> MathType OLE (Flat OPC) and OMML <-> EMF roundtrips preserve exact UTF-16 Cyrillic.
        let omml = convert_form("latex", "omml", source);
        let omml_math = decode_input_to_mathml(&omml, "omml").unwrap();
        assert_eq!(collect_mtext_utf16(&omml_math), expected_utf16);

        let flat_opc = mathml_to_flat_opc_with_source(
            &omml_math,
            FlatOpcMode::ModernMathtypeOleEmf,
            12.0,
            SymbolNotation::default(),
            Some(source),
        )
        .unwrap();
        let flat_decoded = flat_opc_to_decoded(&flat_opc.xml).unwrap();
        assert!(flat_decoded.verified_source.is_none());
        assert_eq!(collect_mtext_utf16(&flat_decoded.math), expected_utf16);

        for target in ["flat_opc_mathtype", "emf_base64"] {
            let encoded = convert_form("omml", target, &omml);
            let returned_omml = convert_form(target, "omml", &encoded);
            let returned_math = decode_input_to_mathml(&returned_omml, "omml").unwrap();
            assert!(
                equivalent(expected, &returned_math),
                "{source} via {target}"
            );
            assert_eq!(
                collect_mtext_utf16(&returned_math),
                expected_utf16,
                "{source} OMML <-> {target} UTF-16 mismatch"
            );
        }

        matrix(source, expected);
    }
}
