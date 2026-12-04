use super::*;

mod omml;

#[test]
fn latex_text_preserves_plain_text_and_decodes_escapes() {
    for (latex, expected) in [
        (r"\text{hello world}", "hello world"),
        (r"\text{5 cm}", "5 cm"),
        (r"\text{m/s}", "m/s"),
        (r"\text{ }", " "),
        (r"\text{ với  {x} }", " với  {x} "),
        (
            r"\text{a\_b \& \{c\} \% \$ \# \textbackslash{} \\ \textbackslash}",
            "a_b & {c} % $ # \\ \\ \\",
        ),
        (r"\text{a\ b~c}", "a b\u{00A0}c"),
    ] {
        let math = parse_latex_to_mathml(latex).unwrap();
        assert_eq!(
            math.children,
            [MathNode::leaf("mtext", expected)],
            "{latex}"
        );
    }
    assert!(parse_latex_to_mathml(r"\text{unclosed {group}").is_err());
}

#[test]
fn latex_text_works_inside_math_structures() {
    let math = parse_latex_to_mathml(
        r"\begin{cases}\frac{\text{5 cm}}{2} & \text{ với }x \\ \overset{\text{m/s}}{x} & \text{ }_1\end{cases}",
    )
    .unwrap();
    let spans: Vec<_> = math
        .iter()
        .into_iter()
        .filter(|node| node.tag == "mtext")
        .map(|node| node.text.as_str())
        .collect();
    assert_eq!(spans, ["5 cm", " với ", "m/s", " "]);
    assert!(math.iter().iter().any(|node| node.tag == "msub"));
}

#[test]
fn dfrac_converts_through_both_office_toggle_targets() {
    for to in ["flat_opc_omml", "flat_opc_mathtype"] {
        let response = convert_snippet(&ConvertSnippetRequest {
            data: r"\dfrac{1}{2}".into(),
            from: "latex".into(),
            to: to.into(),
            font_pt: 12.0,
            ..Default::default()
        })
        .unwrap();
        let recovered = flat_opc_to_mathml(&response.result).unwrap();
        assert!(
            recovered.iter().iter().any(|node| node.tag == "mfrac"),
            "{to}"
        );
        if let Some(path) = response.emf_path {
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn unknown_latex_commands_are_errors_instead_of_equation_text() {
    assert!(parse_latex_to_mathml(r"x+\thiscommanddoesnotexist{a}").is_err());
}

#[test]
fn less_than_operator_parses_and_roundtrips() {
    let math = parse_latex_to_mathml(r"x < 0").unwrap();
    assert!(math
        .iter()
        .into_iter()
        .any(|node| node.tag == "mo" && node.text == "<"));
    let omml = mathml_to_omml_xml(&math).unwrap();
    assert!(omml.contains("&lt;"));
    let back = crate::omml::omml_to_mathml(&crate::xml::parse(omml.as_bytes()).unwrap()).unwrap();
    assert!(back
        .iter()
        .into_iter()
        .any(|node| node.tag == "mo" && node.text == "<"));
}

#[test]
fn aliases_preserve_delimiters_and_longer_control_words() {
    let math = parse_latex_to_mathml(r"\left(x\le0\right)\geq1").unwrap();
    let text: String = math.iter().iter().map(|node| node.text.as_str()).collect();
    assert!(text.contains('≤'));
    assert!(text.contains('≥'));
    assert!(!text.contains("PARSE ERROR"));
    assert!(parse_latex_to_mathml(r"\begin{cases}x & x\le0 \\ x^2 & x>0\end{cases}").is_ok());
}

#[test]
fn latex_integral_limits_use_the_editors_under_over_layout() {
    for (source, tag) in [
        (r"\int_a^b x dx", "munderover"),
        (r"\int_a x dx", "munder"),
        (r"\int^b x dx", "mover"),
        (r"\iint_a^b x dx", "munderover"),
        (r"\iiint_a^b x dx", "munderover"),
        (r"\oint_a^b x dx", "munderover"),
    ] {
        let math = parse_latex_to_mathml(source).unwrap();
        assert!(
            math.iter().iter().any(|node| node.tag == tag
                && node.children.first().is_some_and(|base| base.tag == "mo"
                    && base
                        .text
                        .chars()
                        .next()
                        .is_some_and(crate::symbols::is_integral))),
            "{source}"
        );
        let omml = mathml_to_omml_xml(&math).unwrap();
        assert!(omml.contains("undOvr"), "{source}");
    }
    for source in ["x_a", "x^b"] {
        let original =
            latex2mathml::latex_to_mathml(source, latex2mathml::DisplayStyle::Inline).unwrap();
        assert_eq!(
            parse_latex_to_mathml(source).unwrap(),
            MathNode::parse(&original).unwrap()
        );
    }
    for source in ["x_a^b", "x^b_a"] {
        let math = parse_latex_to_mathml(source).unwrap();
        let subsup = &math.children[0];
        assert_eq!(subsup.tag, "msubsup", "{source}: {}", math.to_xml());
        assert_eq!(subsup.children[0].text, "x");
        assert_eq!(subsup.children[1].text, "a");
        assert_eq!(subsup.children[2].text, "b");
    }
}

#[test]
fn mathml_import_keeps_explicit_side_limits() {
    let xml = r#"<math><munderover data-limloc="subSup"><mo>∫</mo><mi>a</mi><mi>b</mi></munderover></math>"#;
    let math = decode_input_to_mathml(xml, "mathml").unwrap();
    assert_eq!(math, MathNode::parse(xml).unwrap());
    assert!(mathml_to_omml_xml(&math).unwrap().contains("subSup"));
}

#[test]
fn prescript_empty_slot_renders_none_without_placeholder() {
    let math = parse_latex_to_mathml(r"\prescript{\prime}{}{x}").unwrap();
    let mult = math
        .iter()
        .into_iter()
        .find(|node| node.tag == "mmultiscripts")
        .unwrap();
    assert_eq!(mult.children.len(), 4, "{}", math.to_xml());
    assert_eq!(mult.children[1].tag, "mprescripts");
    assert_eq!(mult.children[2].tag, "none", "{}", math.to_xml());
    assert_eq!(mult.children[0].text, "x");
    assert_eq!(math.to_latex(), r"\prescript{\prime}{}{x}");
    let reparsed = parse_latex_to_mathml(&math.to_latex()).unwrap();
    assert!(
        reparsed
            .iter()
            .into_iter()
            .any(|node| node.tag == "mo" && node.text.trim() == "′"),
        "{}",
        reparsed.to_xml()
    );
}

#[test]
fn compound_bases_with_script_pairs_parse_to_msubsup_and_roundtrip() {
    for source in [
        r"f'_0^1",
        r"\sqrt{x_a^b}_0^1",
        r"\left. x \right|_{0}^{1}",
        r"\left. \frac{1}{2} \right|_{0}^{1}",
    ] {
        let math = parse_latex_to_mathml(source).unwrap();
        assert!(
            math.iter().into_iter().any(|node| node.tag == "msubsup"),
            "{source}: {}",
            math.to_xml()
        );
        let omml = mathml_to_omml_xml(&math).unwrap();
        assert!(!omml.is_empty(), "{source}");
        let mtef = mathml_to_mtef_bytes(&math).unwrap();
        assert!(!mtef.is_empty(), "{source}");
        let back = parse_latex_to_mathml(&math.to_latex()).unwrap();
        assert!(
            back.iter().into_iter().any(|node| node.tag == "msubsup"),
            "{source} roundtrip: {}",
            back.to_xml()
        );
    }
}

#[test]
fn convert_snippet_rejects_target_unsupported_constructs_with_422() {
    for source in [
        r"\enclose{longdiv}{144}",
        r"\enclose{roundedbox}{x+y}",
        r"\underddddot{x}",
        r"\enclose{verticalstrike}{x}",
        r"\enclose{circle}{x}",
        r"\enclose{phasorangle}{x}",
    ] {
        for to in ["omml", "flat_opc_omml"] {
            let err = convert_snippet(&ConvertSnippetRequest {
                data: source.into(),
                from: "latex".into(),
                to: to.into(),
                font_pt: 12.0,
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(err.status, 422, "{source} -> {to}: {}", err.message);
        }
    }

    // MathType rejects verticalstrike, circle, phasorangle.
    for source in [
        r"\enclose{verticalstrike}{x}",
        r"\enclose{circle}{x}",
        r"\enclose{phasorangle}{x}",
    ] {
        for to in ["mathtype", "flat_opc_mathtype"] {
            let err = convert_snippet(&ConvertSnippetRequest {
                data: source.into(),
                from: "latex".into(),
                to: to.into(),
                font_pt: 12.0,
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(err.status, 422, "{source} -> {to}: {}", err.message);
        }
    }

    // MathType accepts longdiv, roundedbox, underddddot.
    for source in [
        r"\enclose{longdiv}{144}",
        r"\enclose{roundedbox}{x+y}",
        r"\underddddot{x}",
    ] {
        let res = convert_snippet(&ConvertSnippetRequest {
            data: source.into(),
            from: "latex".into(),
            to: "flat_opc_mathtype".into(),
            font_pt: 12.0,
            ..Default::default()
        })
        .expect(source);
        assert!(res.result.contains("Equation.DSMT4"));
        if let Some(path) = res.emf_path {
            let _ = std::fs::remove_file(path);
        }
    }

    // Reverse conversion back to LaTeX remains allowed for any construct.
    let rev = convert_snippet(&ConvertSnippetRequest {
        data: "<math><menclose notation=\"longdiv\"><mn>144</mn></menclose></math>".into(),
        from: "mathml".into(),
        to: "latex".into(),
        font_pt: 12.0,
        ..Default::default()
    })
    .unwrap();
    assert!(rev.result.contains("longdiv"));
}

#[test]
fn degree_inputs_unify_across_mathml_omml_and_mtef() {
    let expected = parse_latex_to_mathml(r"90\degree").unwrap();
    for src in [
        r"90^\circ",
        r"90^{\circ}",
        r"90 ^ { \circ }",
        r"90\degree",
        "90°",
    ] {
        let math = parse_latex_to_mathml(src).unwrap();
        assert_eq!(math, expected, "MathML mismatch for {src}");
        assert_eq!(
            mathml_to_omml_xml(&math).unwrap(),
            mathml_to_omml_xml(&expected).unwrap(),
            "OMML mismatch for {src}"
        );
        assert_eq!(
            mathml_to_mtef_bytes(&math).unwrap(),
            mathml_to_mtef_bytes(&expected).unwrap(),
            "MTEF mismatch for {src}"
        );
    }
    let comp = parse_latex_to_mathml(r"f \circ g").unwrap();
    assert!(comp
        .iter()
        .into_iter()
        .any(|node| node.tag == "mo" && node.text == "∘"));
    assert!(!comp.iter().into_iter().any(|node| node.text == "°"));
}

#[test]
fn standard_short_and_explicit_aliases_parse_to_identical_mathml() {
    for (alias, canonical) in [
        (r"x \le y", r"x \leq y"),
        (r"x \ge y", r"x \geq y"),
        (r"x \ne y", r"x \neq y"),
        (r"x \to y", r"x \rightarrow y"),
        (r"x \gets y", r"x \leftarrow y"),
        (r"P \implies Q", r"P \Rightarrow Q"),
        (r"P \iff Q", r"P \Leftrightarrow Q"),
        (r"P \land Q", r"P \wedge Q"),
        (r"P \lor Q", r"P \vee Q"),
        (r"\lnot P", r"\neg P"),
        (r"a, \dots, b", r"a, \ldots, b"),
        (r"A \smallsetminus B", r"A \setminus B"),
        (r"A \backslash B", r"A \setminus B"),
        (r"\varnothing", r"\emptyset"),
        (r"\lvert x \rvert", r"\left| x \right|"),
        (r"\lVert x \rVert", r"\Vert x \Vert"),
    ] {
        let math_alias =
            parse_latex_to_mathml(alias).unwrap_or_else(|err| panic!("{alias}: {err}"));
        let math_canon =
            parse_latex_to_mathml(canonical).unwrap_or_else(|err| panic!("{canonical}: {err}"));
        if !alias.contains(r"\lvert") {
            assert_eq!(math_alias, math_canon, "{alias} vs {canonical}");
        } else {
            assert!(math_alias
                .iter()
                .into_iter()
                .any(|node| node.tag == "mo" && node.text == "|"));
            assert!(math_canon
                .iter()
                .into_iter()
                .any(|node| node.tag == "mo" && node.text == "|"));
        }
    }
}

#[test]
fn standard_structural_syntax_matches_legacy_forms() {
    assert_eq!(
        parse_latex_to_mathml(r"{\displaystyle \frac{1}{2}}").unwrap(),
        parse_latex_to_mathml(r"\displaystyle{\frac{1}{2}}").unwrap()
    );
    assert_eq!(
        parse_latex_to_mathml(r"{\textstyle x + y}").unwrap(),
        parse_latex_to_mathml(r"\textstyle{x + y}").unwrap()
    );
    assert_eq!(
        parse_latex_to_mathml(r"{n \atop k}").unwrap(),
        parse_latex_to_mathml(r"\atopfrac{n}{k}").unwrap()
    );
    assert_eq!(
        parse_latex_to_mathml(r"\genfrac{}{}{0pt}{}{n}{k}").unwrap(),
        parse_latex_to_mathml(r"\atopfrac{n}{k}").unwrap()
    );
    assert_eq!(
        parse_latex_to_mathml(r"\binom{n}{k}").unwrap(),
        parse_latex_to_mathml(r"\genfrac{(}{)}{0pt}{}{n}{k}").unwrap()
    );
    let dbinom = parse_latex_to_mathml(r"\dbinom{n}{k}").unwrap();
    assert!(dbinom
        .iter()
        .into_iter()
        .any(|node| node.tag == "mfrac" && node.attr("displaystyle") == Some("true")));
    let tbinom = parse_latex_to_mathml(r"\tbinom{n}{k}").unwrap();
    assert!(tbinom
        .iter()
        .into_iter()
        .any(|node| node.tag == "mfrac" && node.attr("displaystyle") == Some("false")));
}

#[test]
fn double_and_triple_primes_flatten_to_single_superscript_without_nesting() {
    for (src, glyph) in [(r"f''", "″"), (r"f'''", "‴")] {
        let math = parse_latex_to_mathml(src).unwrap();
        let msups: Vec<_> = math
            .iter()
            .into_iter()
            .filter(|node| node.tag == "msup")
            .collect();
        assert_eq!(msups.len(), 1, "{src}: {}", math.to_xml());
        assert_eq!(msups[0].children[1].text, glyph, "{src}: {}", math.to_xml());
        assert_eq!(math.to_latex(), src);
    }
    let sub_sup = parse_latex_to_mathml(r"f''_0^1").unwrap();
    assert_eq!(sub_sup.to_latex(), r"{f''}_{0}^{1}");
}

#[test]
fn convert_snippet_rejects_non_finite_or_out_of_range_font_pt() {
    for bad in [f32::NAN, f32::INFINITY, 0.0, -1.0, 10_000.0] {
        let err = convert_snippet(&ConvertSnippetRequest {
            data: "x+1".into(),
            from: "latex".into(),
            to: "emf".into(),
            font_pt: bad,
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(err.status, 400, "font_pt={bad}");
    }
}

#[test]
fn named_functions_roundtrip_across_latex_render_omml_and_mtef() {
    let functions = [
        (r"\sin x", "sin", r"\sin "),
        (r"\cos x", "cos", r"\cos "),
        (r"\tan x", "tan", r"\tan "),
        (r"\cot x", "cot", r"\cot "),
        (r"\sec x", "sec", r"\sec "),
        (r"\csc x", "csc", r"\csc "),
        (r"\arcsin x", "arcsin", r"\arcsin "),
        (r"\arccos x", "arccos", r"\arccos "),
        (r"\arctan x", "arctan", r"\arctan "),
        (
            r"\operatorname{arccot} x",
            "arccot",
            r"\operatorname{arccot}",
        ),
        (
            r"\operatorname{arcsec} x",
            "arcsec",
            r"\operatorname{arcsec}",
        ),
        (
            r"\operatorname{arccsc} x",
            "arccsc",
            r"\operatorname{arccsc}",
        ),
        (r"\sinh x", "sinh", r"\sinh "),
        (r"\cosh x", "cosh", r"\cosh "),
        (r"\tanh x", "tanh", r"\tanh "),
        (r"\coth x", "coth", r"\coth "),
        (r"\operatorname{sech} x", "sech", r"\operatorname{sech}"),
        (r"\operatorname{csch} x", "csch", r"\operatorname{csch}"),
        (
            r"\operatorname{arsinh} x",
            "arsinh",
            r"\operatorname{arsinh}",
        ),
        (
            r"\operatorname{arcosh} x",
            "arcosh",
            r"\operatorname{arcosh}",
        ),
        (
            r"\operatorname{artanh} x",
            "artanh",
            r"\operatorname{artanh}",
        ),
        (
            r"\operatorname{arcoth} x",
            "arcoth",
            r"\operatorname{arcoth}",
        ),
        (r"\operatorname{tg} x", "tg", r"\operatorname{tg}"),
        (r"\operatorname{ctg} x", "ctg", r"\operatorname{ctg}"),
        (r"\operatorname{cotg} x", "cotg", r"\operatorname{cotg}"),
        (r"\operatorname{cosec} x", "cosec", r"\operatorname{cosec}"),
        (r"\log x", "log", r"\log "),
        (r"\ln x", "ln", r"\ln "),
        (r"\lg x", "lg", r"\lg "),
        (r"\exp x", "exp", r"\exp "),
        (r"\limsup_{n} x", "lim sup", r"\limsup"),
        (r"\liminf_{n} x", "lim inf", r"\liminf"),
        (r"\sup S", "sup", r"\sup "),
        (r"\inf S", "inf", r"\inf "),
        (r"\det A", "det", r"\det "),
        (r"\dim V", "dim", r"\dim "),
        (r"\ker f", "ker", r"\ker "),
        (r"\hom(A,B)", "hom", r"\hom "),
        (r"\deg p", "deg", r"\deg "),
        (r"\arg z", "arg", r"\arg "),
        (r"\gcd(a,b)", "gcd", r"\gcd "),
        (r"\operatorname{lcm}(a,b)", "lcm", r"\operatorname{lcm}"),
        (r"\operatorname{sgn} x", "sgn", r"\operatorname{sgn}"),
        (r"\operatorname{mod} m", "mod", r"\operatorname{mod}"),
        (r"\Pr(A)", "Pr", r"\Pr "),
    ];
    for (src, expected_text, expected_latex) in functions {
        let math = parse_latex_to_mathml(src).unwrap_or_else(|err| panic!("{src}: {err}"));
        assert!(
            math.iter()
                .into_iter()
                .any(|node| node.text.trim() == expected_text
                    && crate::symbols::is_function(node.text.trim())),
            "{src}: expected upright function `{expected_text}` in {}",
            math.to_xml()
        );
        assert!(
            math.to_latex().contains(expected_latex),
            "{src}: expected `{expected_latex}` in `{}`",
            math.to_latex()
        );
        let omml = mathml_to_omml_xml(&math).unwrap_or_else(|err| panic!("omml {src}: {err}"));
        assert!(omml.contains("oMath"), "{src}");
        let mtef = mathml_to_mtef_bytes(&math).unwrap_or_else(|err| panic!("mtef {src}: {err}"));
        assert!(!mtef.is_empty(), "{src}");
        let decoded = crate::mtef::decode::mtef_to_mathml(&crate::mtef::build_mtef(&mtef))
            .expect("mtef decode");
        assert!(
            !decoded.to_xml().contains("<mn> </mn>"),
            "space decoded as mn for {src}: {}",
            decoded.to_xml()
        );
        assert!(
            crate::render::render_interactive(&math, 12.0).is_ok(),
            "render {src}"
        );
    }
}

#[test]
fn vmatrix_and_bmatrix_roundtrip_preserve_stretchy_delimiters() {
    for (source, expected_latex, delim) in [
        (
            r"\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}",
            r"\left\Vert \begin{matrix} a & b \\ c & d \end{matrix} \right\Vert",
            "‖",
        ),
        (
            r"\begin{Bmatrix} a & b \\ c & d \end{Bmatrix}",
            r"\left\{ \begin{matrix} a & b \\ c & d \end{matrix} \right\}",
            "{",
        ),
    ] {
        let math = parse_latex_to_mathml(source).unwrap();
        let exported = math.to_latex();
        assert_eq!(exported, expected_latex);

        let reparsed = parse_latex_to_mathml(&exported).unwrap();
        let delimiters: Vec<_> = reparsed
            .iter()
            .into_iter()
            .filter(|node| {
                let sym = node.text.trim();
                node.tag == "mo"
                    && (sym == delim
                        || (delim == "‖" && sym == "∥")
                        || (delim == "{" && sym == "}"))
            })
            .collect();
        assert_eq!(delimiters.len(), 2, "{source}: {}", reparsed.to_xml());
        assert!(
            delimiters
                .iter()
                .all(|node| node.attr("stretchy") == Some("true")),
            "{source}: {}",
            reparsed.to_xml()
        );
    }
}

#[test]
fn cases_and_systems_serialize_as_aligned_and_preserve_alignment_across_roundtrips() {
    let math = parse_latex_to_mathml(r"\begin{cases} a & b \\ c & d \end{cases}").unwrap();
    let table = math
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .expect("mtable");
    assert_eq!(table.attr("columnalign"), Some("left"));

    let exported = math.to_latex();
    assert_eq!(
        exported,
        r"\left\{ \begin{aligned} a & b \\ c & d \end{aligned}\right."
    );

    let single_col = parse_latex_to_mathml(r"\begin{cases} x \\ y \end{cases}").unwrap();
    assert_eq!(
        single_col.to_latex(),
        r"\left\{ \begin{aligned} x \\ y \end{aligned}\right."
    );

    let bracket_sys =
        parse_latex_to_mathml(r"\left[ \begin{aligned} x = 1 \\ y = 2 \end{aligned}\right.")
            .unwrap();
    assert_eq!(
        bracket_sys.to_latex(),
        r"\left[ \begin{aligned} x=1 \\ y=2 \end{aligned}\right."
    );

    let reparsed = parse_latex_to_mathml(&exported).unwrap();
    assert_eq!(reparsed.to_latex(), exported);

    let omml = mathml_to_omml_xml(&math).unwrap();
    assert!(omml.contains(r#"m:val="left""#), "{omml}");
    assert!(omml.contains(r#"m:begChr m:val="{""#), "{omml}");
    assert!(omml.contains(r#"m:endChr m:val="""#), "{omml}");

    let mtef = mathml_to_mtef_bytes(&math).unwrap();
    let decoded_mtef =
        crate::mtef::decode::mtef_to_mathml(&crate::mtef::build_mtef(&mtef)).expect("mtef decode");
    let mtef_table = decoded_mtef
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .expect("decoded mtable");
    assert_eq!(mtef_table.attr("columnalign"), Some("left"));
    assert!(
        decoded_mtef
            .iter()
            .into_iter()
            .any(|node| node.tag == "mo" && node.text.trim() == "{"),
        "{}",
        decoded_mtef.to_xml()
    );
    assert!(decoded_mtef.to_latex().contains(r"\begin{aligned}"));

    let decoded_omml =
        crate::omml::omml_to_mathml(&crate::xml::parse(omml.as_bytes()).unwrap()).unwrap();
    let omml_table = decoded_omml
        .iter()
        .into_iter()
        .find(|node| node.tag == "mtable")
        .expect("omml mtable");
    assert!(
        omml_table
            .attr("columnalign")
            .is_some_and(|align| align.split_whitespace().all(|col| col == "left")),
        "{}",
        decoded_omml.to_xml()
    );
    assert!(decoded_omml.to_latex().contains(r"\begin{aligned}"));

    assert!(crate::render::render_interactive(&math, 12.0).is_ok());
}

#[test]
fn extensible_arrow_aliases_parse_to_labeled_arrows_and_roundtrip() {
    for (alias_src, canonical_src) in [
        (r"\xrightarrow{k+1}", r"\overset{k+1}{\rightarrow}"),
        (r"\xrightarrow[n=0]{}", r"\underset{n=0}{\rightarrow}"),
        (
            r"\xrightarrow[x \to \infty]{f(x)}",
            r"\overset{f(x)}{\underset{x \rightarrow \infty}{\rightarrow}}",
        ),
        (r"\xleftarrow{a}", r"\overset{a}{\leftarrow}"),
        (r"\xleftarrow[b]{}", r"\underset{b}{\leftarrow}"),
        (
            r"\xleftarrow[b]{a}",
            r"\overset{a}{\underset{b}{\leftarrow}}",
        ),
    ] {
        let from_alias = parse_latex_to_mathml(alias_src).unwrap();
        let from_canonical = parse_latex_to_mathml(canonical_src).unwrap();
        assert_eq!(from_alias, from_canonical, "{alias_src}");
        assert_eq!(from_alias.to_latex(), from_canonical.to_latex());
        assert!(mathml_to_omml_xml(&from_alias).is_ok());
        assert!(mathml_to_mtef_bytes(&from_alias).is_ok());
        assert!(crate::render::render_interactive(&from_alias, 12.0).is_ok());
    }
}

#[test]
fn convert_snippet_picture_emits_emf_png_dimensions_and_metadata() {
    let response = convert_snippet(&ConvertSnippetRequest {
        data: r"\frac{a}{b}".into(),
        from: "latex".into(),
        to: "picture".into(),
        font_pt: 18.0,
        ..Default::default()
    })
    .expect("picture snippet conversion");

    assert_eq!(response.status, "ok");
    assert_eq!(response.target_mode.as_deref(), Some("mathtype"));
    assert!(response.pptx_path.is_none());
    assert!(response.omml.is_none());
    assert!(response.width_pt.is_some_and(|val| val > 0.0));
    assert!(response.height_pt.is_some_and(|val| val > 0.0));
    assert!(response.depth_pt.is_some());
    assert!(response
        .mathml
        .as_deref()
        .is_some_and(|xml| xml.contains("<mfrac>")));
    assert_eq!(response.latex.as_deref(), Some(r"\frac{a}{b}"));

    let emf_path = response.emf_path.expect("emf_path");
    let png_path = response.png_path.expect("png_path");
    let emf_bytes = std::fs::read(&emf_path).expect("read EMF");
    let png_bytes = std::fs::read(&png_path).expect("read PNG");
    let mtef = crate::extract_mtef_from_emf(&emf_bytes).expect("embedded MTEF");
    assert!(crate::mtef::decode::mtef_to_mathml(&mtef).is_some());
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let _ = std::fs::remove_file(emf_path);
    let _ = std::fs::remove_file(png_path);
}

#[test]
fn convert_snippet_pptx_omml_emits_valid_single_slide_package() {
    let response = convert_snippet(&ConvertSnippetRequest {
        data: r"x^2 + y^2 = z^2".into(),
        from: "latex".into(),
        to: "pptx_omml".into(),
        font_pt: 18.0,
        ..Default::default()
    })
    .expect("pptx_omml snippet conversion");

    assert_eq!(response.status, "ok");
    assert_eq!(response.target_mode.as_deref(), Some("omml"));
    assert!(response.emf_path.is_none());
    assert!(response.png_path.is_none());
    assert!(response
        .omml
        .as_deref()
        .is_some_and(|xml| xml.contains("<m:oMath")));
    assert!(response
        .mathml
        .as_deref()
        .is_some_and(|xml| xml.contains("<msup>")));
    assert!(response.latex.is_some());

    let pptx_path = response.pptx_path.expect("pptx_path");
    let file = std::fs::File::open(&pptx_path).expect("open pptx");
    let mut archive = zip::ZipArchive::new(file).expect("valid zip");
    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/slides/slide1.xml",
        "ppt/slides/_rels/slide1.xml.rels",
    ] {
        assert!(
            archive.by_name(required).is_ok(),
            "missing pptx part: {required}"
        );
    }

    let mut slide_xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("ppt/slides/slide1.xml").unwrap(),
        &mut slide_xml,
    )
    .unwrap();
    assert!(crate::xml::parse(slide_xml.as_bytes()).is_ok());
    assert!(slide_xml.contains("<p:sp>"));
    assert!(slide_xml.contains("<a14:m"));
    assert!(!slide_xml.contains("<m:oMathPara"));
    assert!(slide_xml.contains("<m:oMath"));
    assert!(slide_xml.contains(r#"sz="1800""#));

    let _ = std::fs::remove_file(pptx_path);
}

#[test]
fn convert_snippet_slide_targets_enforce_font_and_compatibility_validation() {
    for bad_font in [0.5, 201.0, f32::NAN] {
        for target in ["picture", "pptx_omml"] {
            let err = convert_snippet(&ConvertSnippetRequest {
                data: "x+1".into(),
                from: "latex".into(),
                to: target.into(),
                font_pt: bad_font,
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(err.status, 400, "target={target} font={bad_font}");
        }
    }

    for unsupported_omml in [r"\enclose{longdiv}{144}", r"\enclose{roundedbox}{x+y}"] {
        let err = convert_snippet(&ConvertSnippetRequest {
            data: unsupported_omml.into(),
            from: "latex".into(),
            to: "pptx_omml".into(),
            font_pt: 18.0,
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(err.status, 422, "{unsupported_omml}");
    }

    let err = convert_snippet(&ConvertSnippetRequest {
        data: r"\enclose{circle}{x}".into(),
        from: "latex".into(),
        to: "picture".into(),
        font_pt: 18.0,
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.status, 422);
}

#[test]
fn convert_snippets_parallel_preserves_order_and_isolates_errors() {
    use crate::bridge::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

    let req = ConvertSnippetsRequest {
        action_id: Some("act-batch-1".into()),
        source_app: Some("word".into()),
        operation: Some("toggle_tex".into()),
        items: vec![
            ConvertSnippetBatchItem {
                id: Some("first".into()),
                data: r"x^2 + 1".into(),
                from: "latex".into(),
                to: "omml".into(),
                font_pt: 12.0,
            },
            ConvertSnippetBatchItem {
                id: None,
                data: r"\enclose{longdiv}{144}".into(),
                from: "latex".into(),
                to: "omml".into(),
                font_pt: 12.0,
            },
            ConvertSnippetBatchItem {
                id: Some("bad-font".into()),
                data: r"y+1".into(),
                from: "latex".into(),
                to: "omml".into(),
                font_pt: 0.0,
            },
            ConvertSnippetBatchItem {
                id: Some("last".into()),
                data: "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>".into(),
                from: "mathml".into(),
                to: "latex".into(),
                font_pt: 12.0,
            },
        ],
    };

    let resp = convert_snippets(&req).expect("batch conversion succeeds");
    assert_eq!(resp.status, "ok");
    assert_eq!(resp.action_id.as_deref(), Some("act-batch-1"));
    assert_eq!(resp.summary.found, 4);
    assert_eq!(resp.summary.converted, 2);
    assert_eq!(resp.summary.skipped, 1);
    assert_eq!(resp.summary.errors, 1);
    assert_eq!(resp.results.len(), 4);

    assert_eq!(resp.results[0].id, "first");
    assert!(resp.results[0].ok);
    assert_eq!(resp.results[0].status, 200);
    assert!(resp.results[0]
        .result
        .as_deref()
        .is_some_and(|xml| xml.contains("oMath")));

    // Omitted `id` defaults to its 0-based index string.
    assert_eq!(resp.results[1].id, "1");
    assert!(!resp.results[1].ok);
    assert_eq!(resp.results[1].status, 422);
    assert!(resp.results[1].error.is_some());

    assert_eq!(resp.results[2].id, "bad-font");
    assert!(!resp.results[2].ok);
    assert_eq!(resp.results[2].status, 400);
    assert!(resp.results[2].error.is_some());

    assert_eq!(resp.results[3].id, "last");
    assert!(resp.results[3].ok);
    assert_eq!(resp.results[3].status, 200);
    assert_eq!(resp.results[3].result.as_deref(), Some(r"\frac{a}{b}"));
}

#[test]
fn convert_snippets_rejects_empty_and_oversized_batches() {
    use crate::bridge::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

    let empty_err = convert_snippets(&ConvertSnippetsRequest {
        action_id: None,
        source_app: None,
        operation: None,
        items: Vec::new(),
    })
    .unwrap_err();
    assert_eq!(empty_err.status, 400);

    let oversized_items = (0..=MAX_BATCH_SNIPPETS)
        .map(|idx| ConvertSnippetBatchItem {
            id: Some(idx.to_string()),
            data: "x+1".into(),
            from: "latex".into(),
            to: "picture".into(),
            font_pt: 18.0,
        })
        .collect();
    let oversized_err = convert_snippets(&ConvertSnippetsRequest {
        action_id: None,
        source_app: None,
        operation: None,
        items: oversized_items,
    })
    .unwrap_err();
    assert_eq!(oversized_err.status, 400);
}

#[test]
fn convert_snippets_picture_and_pptx_targets_populate_artifacts() {
    use crate::bridge::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

    let resp = convert_snippets(&ConvertSnippetsRequest {
        action_id: Some("act-slide-1".into()),
        source_app: Some("powerpoint".into()),
        operation: Some("toggle_tex".into()),
        items: vec![
            ConvertSnippetBatchItem {
                id: Some("pic".into()),
                data: r"\frac{1}{2}".into(),
                from: "latex".into(),
                to: "picture".into(),
                font_pt: 18.0,
            },
            ConvertSnippetBatchItem {
                id: Some("pptx".into()),
                data: r"x^2+y^2".into(),
                from: "latex".into(),
                to: "pptx_omml".into(),
                font_pt: 18.0,
            },
        ],
    })
    .expect("slide batch succeeds");
    assert_eq!(resp.summary.converted, 2);

    let pic = &resp.results[0];
    assert_eq!(pic.target_mode.as_deref(), Some("mathtype"));
    assert!(pic.width_pt.is_some_and(|val| val > 0.0));
    assert!(pic.height_pt.is_some_and(|val| val > 0.0));
    assert!(pic.depth_pt.is_some());
    let emf_path = pic.emf_path.as_deref().expect("emf_path");
    let png_path = pic.png_path.as_deref().expect("png_path");
    assert!(std::path::Path::new(emf_path).is_file());
    assert!(std::path::Path::new(png_path).is_file());
    let _ = std::fs::remove_file(emf_path);
    let _ = std::fs::remove_file(png_path);

    let pptx = &resp.results[1];
    assert_eq!(pptx.target_mode.as_deref(), Some("omml"));
    assert!(pptx
        .omml
        .as_deref()
        .is_some_and(|xml| xml.contains("m:oMath")));
    let pptx_path = pptx.pptx_path.as_deref().expect("pptx_path");
    assert!(std::path::Path::new(pptx_path).is_file());
    let _ = std::fs::remove_file(pptx_path);
}

fn slice_utf16(text: &str, start: usize, end: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16(&units[start..end]).expect("valid UTF-16 slice")
}

#[test]
fn vietnamese_and_escaped_dollar_offsets_match_utf16() {
    let text = r"Giá \$5, công thức $x+1$ và \[y^2\]";
    let matches = scan_delimited_latex(text, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].raw, "$x+1$");
    assert_eq!(matches[0].latex, "x+1");
    assert_eq!(matches[0].delimiter, "$");
    assert_eq!(matches[1].raw, r"\[y^2\]");
    assert_eq!(matches[1].latex, "y^2");
    assert_eq!(matches[1].delimiter, r"\[");

    for item in &matches {
        assert_eq!(
            slice_utf16(text, item.utf16_start, item.utf16_end),
            item.raw
        );
    }
}

#[test]
fn astral_symbols_and_diacritics_yield_exact_utf16_offsets() {
    let text = r"Biểu thức 😀 𝐀: $a+b$, $$c^2$$, \(d_1\), và \[\frac{1}{2}\]";
    let matches = scan_delimited_latex(text, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(matches.len(), 4);
    assert_eq!(matches[0].delimiter, "$");
    assert_eq!(matches[1].delimiter, "$$");
    assert_eq!(matches[2].delimiter, r"\(");
    assert_eq!(matches[3].delimiter, r"\[");

    // Emoji and mathematical bold A each consume 2 UTF-16 code units.
    let expected_first_start = "Biểu thức 😀 𝐀: ".encode_utf16().count();
    assert_eq!(matches[0].utf16_start, expected_first_start);
    assert_eq!(
        matches[0].utf16_end,
        expected_first_start + "$a+b$".encode_utf16().count()
    );
    for item in &matches {
        assert_eq!(
            slice_utf16(text, item.utf16_start, item.utf16_end),
            item.raw
        );
    }
}

#[test]
fn escaped_dollar_and_backslash_parity_rules() {
    // Odd backslash counts escape `$`; even backslash counts leave `$` active.
    let text = r"a \$5 b \\$x+1$ c \\\$9 d $p \$ q$ e $$r \$ s$$ f \[u \\] v \\\]";
    let matches = scan_delimited_latex(text, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(matches.len(), 4, "matches={matches:?}");
    assert_eq!(matches[0].raw, "$x+1$");
    assert_eq!(matches[1].raw, r"$p \$ q$");
    assert_eq!(matches[1].latex, r"p \$ q");
    assert_eq!(matches[2].raw, r"$$r \$ s$$");
    assert_eq!(matches[2].latex, r"r \$ s");
    assert_eq!(matches[3].raw, r"\[u \\] v \\\]");
    assert_eq!(matches[3].latex, r"u \\] v \\");
    for item in &matches {
        assert_eq!(
            slice_utf16(text, item.utf16_start, item.utf16_end),
            item.raw
        );
    }

    // Escaped opening bracket `\\[` is literal, not a delimiter.
    let escaped_bracket = r"\\[not math\] and \[real\]";
    let bracket_matches = scan_delimited_latex(escaped_bracket, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(bracket_matches.len(), 1);
    assert_eq!(bracket_matches[0].latex, "real");
}

#[test]
fn caret_lookup_selects_only_enclosing_formula_and_boundaries() {
    use crate::bridge::AnalyzeLatexRequest;

    let text = "Đầu tiên $x+1$ sau đó $$y^2 + z^2$$ kết thúc";
    let first_start = "Đầu tiên ".encode_utf16().count();
    let second_start = "Đầu tiên $x+1$ sau đó ".encode_utf16().count();
    let second_end = second_start + "$$y^2 + z^2$$".encode_utf16().count();

    let inside_second = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(second_start + 4),
        mode: Some("caret".into()),
        max_match_len: None,
    })
    .unwrap();
    assert_eq!(inside_second.matches.len(), 2);
    assert_eq!(inside_second.enclosing_index, Some(1));

    // Exact boundaries belong to the enclosing match.
    let at_start = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(second_start),
        mode: Some("caret".into()),
        max_match_len: None,
    })
    .unwrap();
    assert_eq!(at_start.enclosing_index, Some(1));

    let at_end = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(second_end),
        mode: Some("caret".into()),
        max_match_len: None,
    })
    .unwrap();
    assert_eq!(at_end.enclosing_index, Some(1));

    // Between formulas returns None.
    let between = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(first_start + "$x+1$".len() + 2),
        mode: Some("caret".into()),
        max_match_len: None,
    })
    .unwrap();
    assert_eq!(between.enclosing_index, None);

    // `bare_check` skips delimited scanning and caret enclosure.
    let bare = analyze_latex(&AnalyzeLatexRequest {
        text: r"\frac{1}{2}".into(),
        caret_utf16: Some(2),
        mode: Some("bare_check".into()),
        max_match_len: None,
    })
    .unwrap();
    assert!(bare.matches.is_empty());
    assert_eq!(bare.enclosing_index, None);
    assert!(bare.is_bare_latex);
}

#[test]
fn rejects_control_chars_double_breaks_inline_newlines_empty_and_overlong() {
    let cases = [
        "$\u{0001}x$",
        "$\u{FFFC}x$",
        "$\u{0007}x$",
        "$\u{000B}x$",
        "$x\ny$",
        "$x\ry$",
        "\\(x\ny\\)",
        "$$\u{0001}x$$",
        "$$\u{FFFC}x$$",
        "$$\u{0007}x$$",
        "$$x\n\ny$$",
        "$$x\r\ry$$",
        "$$x\r\n  \t \r\ny$$",
        "\\[x\n\ny\\]",
        "$$",
        "$$$$",
        "$   $",
        r"\[\]",
        r"\(  \)",
    ];
    for bad in cases {
        assert!(
            scan_delimited_latex(bad, DEFAULT_MAX_MATCH_LEN).is_empty(),
            "expected no matches for {bad:?}"
        );
    }

    // Single line break inside display math is allowed.
    let multiline_display = "$$a +\nb$$";
    let display_matches = scan_delimited_latex(multiline_display, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(display_matches.len(), 1);
    assert_eq!(display_matches[0].latex, "a +\nb");

    // Stray inline `$` across newline does not swallow a later valid formula.
    let stray_inline = "Price is $5\nNext line $x+1$";
    let recovered = scan_delimited_latex(stray_inline, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].latex, "x+1");

    // Enforce `max_match_len` and embedded anchors without corrupting following formulas.
    let overlong = format!("${}$ and $ok$", "x".repeat(30));
    let limited = scan_delimited_latex(&overlong, 10);
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0].latex, "ok");

    let anchored = "$\u{0001}x$ and $ok$";
    let anchored_matches = scan_delimited_latex(anchored, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(anchored_matches.len(), 1);
    assert_eq!(anchored_matches[0].latex, "ok");
}

#[test]
fn bare_latex_heuristic_classifies_formulas_and_rejects_prose() {
    for positive in [
        r"\frac{a}{b}",
        r"\sqrt{x+1}",
        r"\alpha + \beta",
        r"x^2 + 1 = 0",
        r"$x+1$",
        r"\[a+b\]",
        r"\(c+d\)",
        "\\begin{aligned}\nx &= 1 \\\\\ny &= 2\n\\end{aligned}",
    ] {
        assert!(is_bare_latex(positive), "expected bare LaTeX: {positive:?}");
    }

    for negative in [
        "",
        "   ",
        "$$",
        "Plain English sentence without math",
        "Giá trị biểu thức x + 1 = 2",
        "This sentence has x + 1 = 2",
        "x + 1 = 2\nsecond paragraph",
        "x + 1 = 2\twith tab",
        "\u{0001}x+1=2",
        "\u{FFFC}x+1=2",
        &format!("\\frac{{{}}}{{2}}", "x".repeat(1005)),
    ] {
        assert!(
            !is_bare_latex(negative),
            "expected non-bare text: {negative:?}"
        );
    }
}

#[test]
fn analyze_latex_rejects_unknown_mode_with_400() {
    use crate::bridge::AnalyzeLatexRequest;

    let err = analyze_latex(&AnalyzeLatexRequest {
        text: "$x$".into(),
        caret_utf16: None,
        mode: Some("invalid_mode".into()),
        max_match_len: None,
    })
    .unwrap_err();
    assert_eq!(err.status, 400);
}

#[test]
fn document_conversion_rejects_every_obsolete_alias_with_400() {
    for target in [
        "upgrade_omml",
        "upgrade_mathtype",
        "legacy_to_omml",
        "legacy_to_mathtype",
        "upgrade_modern_omml",
        "upgrade_modern_mathtype",
        "mathtype_to_omml",
        "omml_to_mathtype",
    ] {
        let request = ConvertDocumentRequest {
            input_path: "missing.docx".into(),
            output_path: None,
            target: target.into(),
            preview: "emf".into(),
            font_pt: Some(12.0),
        };
        let error = convert_document(&request).unwrap_err();
        assert_eq!(error.status, 400, "{target}");
        assert!(error.message.contains("unknown document target"), "{error}");
    }
}

#[test]
fn document_conversion_canonical_targets_normalize_mixed_documents() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("mixed.docx");
    std::fs::write(&source, crate::docx::test_support::mixed_document()).unwrap();
    for (target, expected) in [("omml", 2), ("mathtype", 3)] {
        let request = ConvertDocumentRequest {
            input_path: source.to_string_lossy().into_owned(),
            output_path: Some(
                temp.path()
                    .join(format!("{target}.docx"))
                    .to_string_lossy()
                    .into_owned(),
            ),
            target: target.into(),
            preview: "emf".into(),
            font_pt: None,
        };
        let (response, diagnostics) =
            convert_document_with_cancel_and_diagnostics(&request, None).unwrap();
        assert_eq!(response.found, expected);
        assert_eq!(response.converted, expected);
        assert_eq!(response.errors, 0);
        assert!(diagnostics.is_empty());
    }
}

#[test]
fn both_document_targets_return_legacy_binary_diagnostics() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("legacy.docx");
    std::fs::write(
        &source,
        crate::docx::test_support::corrupt_legacy_document(),
    )
    .unwrap();
    for target in ["omml", "mathtype"] {
        let request = ConvertDocumentRequest {
            input_path: source.to_string_lossy().into_owned(),
            output_path: Some(
                temp.path()
                    .join(format!("{target}.docx"))
                    .to_string_lossy()
                    .into_owned(),
            ),
            target: target.into(),
            preview: "emf".into(),
            font_pt: None,
        };
        let (response, diagnostics) =
            convert_document_with_cancel_and_diagnostics(&request, None).unwrap();
        assert_eq!(response.errors, 1);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].binary_payload.as_ref().unwrap().1,
            b"CORRUPT-LEGACY"
        );
    }
}

#[test]
fn document_font_size_protocol_and_validation() {
    let request: ConvertDocumentRequest = serde_json::from_value(
        serde_json::json!({"input_path": "missing.docx", "output_path": null}),
    )
    .unwrap();
    assert_eq!(request.font_pt, None);
    let fixed: ConvertDocumentRequest =
        serde_json::from_value(serde_json::json!({"input_path": "missing.docx", "font_pt": 14.0}))
            .unwrap();
    assert_eq!(fixed.font_pt, Some(14.0));
    for invalid in [0.0, f32::NAN, f32::INFINITY] {
        let error = convert_document(&ConvertDocumentRequest {
            font_pt: Some(invalid),
            ..request.clone()
        })
        .unwrap_err();
        assert_eq!(error.status, 400);
        assert!(error.message.contains("font_pt"));
    }
}
