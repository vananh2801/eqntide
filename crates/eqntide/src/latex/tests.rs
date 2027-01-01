use super::*;
use crate::service::decode_input_to_mathml;
use crate::{mathml_to_mtef_bytes, mathml_to_omml_xml, MathNode};

fn slice_utf16(text: &str, start: usize, end: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16(&units[start..end]).expect("valid UTF-16 slice")
}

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
fn multiscripts_keep_source_scopes_on_their_own_slots() {
    for source in [
        r"\prescript{\vec{a}}{\vec{b}}{\vec{X}}_{\vec{c}}^{\vec{d}}",
        r"\prescript{\vec{a}}{\vec{b}}{\vec{X}^{\vec{d}}_{\vec{c}}}",
    ] {
        let parsed = parse_latex_with_scopes(source).unwrap();
        let slots = &parsed.math.children[0].children;
        assert_eq!(slots[3].tag, "mprescripts");
        for (index, label) in [(0, "X"), (1, "c"), (2, "d"), (4, "b"), (5, "a")] {
            let scope = parsed
                .scopes
                .iter()
                .find(|scope| scope.path == [0, index])
                .unwrap();
            assert_eq!(
                &parsed.source[scope.start..scope.end],
                format!(r"\vec{{{label}}}")
            );
            assert_eq!(slots[index].children[0].text, label);
        }
    }
}

#[test]
fn multiscripts_preserve_missing_slots_and_nested_powers() {
    for source in [r"\prescript{a}{}{X}^{b}", r"\prescript{}{a}{X}_{b}"] {
        let math = parse_latex_to_mathml(source).unwrap();
        assert_eq!(math.children[0].children.len(), 6);
        assert_eq!(math.to_latex(), source);
    }
    let nested = parse_latex_to_mathml(r"{\prescript{a}{b}{X}^{c}}^{d}").unwrap();
    assert_eq!(nested.children[0].tag, "msup");
    assert_eq!(nested.children[0].children[0].tag, "mmultiscripts");
    let ordinary = parse_latex_to_mathml("x_i^2").unwrap();
    assert_eq!(ordinary.children[0].tag, "msubsup");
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
fn primes_respect_grouping_and_keep_other_script_roles() {
    let parse = |source: &str| parse_latex_to_mathml(source).unwrap();
    for marks in ["'", "''", "'''"] {
        let expected = parse(&format!("f{marks}_i"));
        assert_eq!(parse(&format!("f_i{marks}")), expected);
        assert_eq!(parse(&format!("f_{{i}}{marks}")), expected);
        assert_ne!(parse(&format!("f_{{i{marks}}}")), expected);
    }
    assert_eq!(parse("{f+g}'").to_latex(), "{f+g}'");
    assert_eq!(parse(r"f^{\prime+x}").find_all("msup").len(), 1);
    assert_eq!(parse(r"\ang{30;15;20}").find_all("msup").len(), 2);
    let left = parse(r"\prescript{\prime}{}{X}''");
    assert_eq!(left.to_latex(), r"\prescript{\prime}{}{X''}");
    assert_eq!(left.children[0].children[1].tag, "mprescripts");
    assert_eq!(left.children[0].children[3].text, "′");
}

#[test]
fn derivative_marks_are_baseline_operators() {
    for (src, glyph) in [("f'", "′"), ("f''", "″"), ("f'''", "‴")] {
        let math = parse_latex_to_mathml(src).unwrap();
        assert!(math.find_all("msup").is_empty(), "{src}: {}", math.to_xml());
        let marks = math.find_all("mo");
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].text, glyph);
        assert_eq!(math.to_latex(), src);
    }
    let sub_sup = parse_latex_to_mathml(r"f''_0^1").unwrap();
    assert_eq!(sub_sup.to_latex(), r"{f''}_{0}^{1}");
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
    use crate::latex::AnalyzeLatexRequest;

    let text = "Đầu tiên $x+1$ sau đó $$y^2 + z^2$$ kết thúc";
    let first_start = "Đầu tiên ".encode_utf16().count();
    let second_start = "Đầu tiên $x+1$ sau đó ".encode_utf16().count();
    let second_end = second_start + "$$y^2 + z^2$$".encode_utf16().count();

    let inside_second = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(second_start + 4),
        mode: Some("caret".into()),
        max_match_len: None,
        selection_start_utf16: None,
        selection_end_utf16: None,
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
        selection_start_utf16: None,
        selection_end_utf16: None,
    })
    .unwrap();
    assert_eq!(at_start.enclosing_index, Some(1));

    let at_end = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(second_end),
        mode: Some("caret".into()),
        max_match_len: None,
        selection_start_utf16: None,
        selection_end_utf16: None,
    })
    .unwrap();
    assert_eq!(at_end.enclosing_index, Some(1));

    // Between formulas returns None.
    let between = analyze_latex(&AnalyzeLatexRequest {
        text: text.into(),
        caret_utf16: Some(first_start + "$x+1$".len() + 2),
        mode: Some("caret".into()),
        max_match_len: None,
        selection_start_utf16: None,
        selection_end_utf16: None,
    })
    .unwrap();
    assert_eq!(between.enclosing_index, None);

    // `bare_check` skips delimited scanning and caret enclosure.
    let bare = analyze_latex(&AnalyzeLatexRequest {
        text: r"\frac{1}{2}".into(),
        caret_utf16: Some(2),
        mode: Some("bare_check".into()),
        max_match_len: None,
        selection_start_utf16: None,
        selection_end_utf16: None,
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
    use crate::latex::AnalyzeLatexRequest;

    let err = analyze_latex(&AnalyzeLatexRequest {
        text: "$x$".into(),
        caret_utf16: None,
        mode: Some("invalid_mode".into()),
        max_match_len: None,
        selection_start_utf16: None,
        selection_end_utf16: None,
    })
    .unwrap_err();
    assert_eq!(err.kind, crate::service::ServiceErrorKind::InvalidInput);
}

#[test]
fn scan_delimited_latex_excludes_complete_tikzpicture_blocks_and_uses_barrier() {
    // 1. Complete tikzpicture excludes all 4 delimiter kinds while preserving outer formulas.
    let text = concat!(
        "Before $a$ ",
        "\\begin{tikzpicture}[scale=1]\n",
        "  \\node at (0,0) {$x^2$};\n",
        "  \\node at (1,0) {$$y^2$$};\n",
        "  \\node at (2,0) {\\(z\\)};\n",
        "  \\node at (3,0) {\\[w\\]};\n",
        "\\end{tikzpicture} ",
        "After $b$",
    );
    let matches = scan_delimited_latex(text, DEFAULT_MAX_MATCH_LEN);
    let raws: Vec<&str> = matches.iter().map(|item| item.raw.as_str()).collect();
    assert_eq!(raws, ["$a$", "$b$"]);
    for item in &matches {
        assert_eq!(
            slice_utf16(text, item.utf16_start, item.utf16_end),
            item.raw
        );
    }

    // 2. Pasted full .tex document excludes only complete tikzpicture blocks.
    let full_tex = concat!(
        "\\documentclass{article}\n",
        "\\begin{document}\n",
        "Intro $p+q$.\n",
        "\\begin{tikzpicture}\n",
        "  \\node {$r^2$};\n",
        "\\end{tikzpicture}\n",
        "Outro $$s+t$$.\n",
        "\\end{document}",
    );
    let full_raws: Vec<String> = scan_delimited_latex(full_tex, DEFAULT_MAX_MATCH_LEN)
        .into_iter()
        .map(|item| item.raw)
        .collect();
    assert_eq!(full_raws, ["$p+q$", "$$s+t$$"]);

    // 3. Stray outer $ or $$ before tikzpicture cannot pair into or across the block.
    let stray_inline = r"Price $5 \begin{tikzpicture}\node {$x^2$};\end{tikzpicture} and $b$";
    let stray_inline_matches = scan_delimited_latex(stray_inline, DEFAULT_MAX_MATCH_LEN);
    assert_eq!(
        stray_inline_matches
            .iter()
            .map(|item| item.raw.as_str())
            .collect::<Vec<_>>(),
        ["$b$"]
    );
    assert_eq!(
        slice_utf16(
            stray_inline,
            stray_inline_matches[0].utf16_start,
            stray_inline_matches[0].utf16_end
        ),
        "$b$"
    );

    let stray_display = r"Stray $$5 \begin{tikzpicture}\node {$$x^2$$};\end{tikzpicture} and $$b$$";
    assert_eq!(
        scan_delimited_latex(stray_display, DEFAULT_MAX_MATCH_LEN)
            .into_iter()
            .map(|item| item.raw)
            .collect::<Vec<String>>(),
        ["$$b$$"]
    );

    // 4. Unclosed tikzpicture does not suppress delimited formulas.
    let unclosed = "\\begin{tikzpicture}\n  \\node {$a$};\nAfter $b$";
    assert_eq!(
        scan_delimited_latex(unclosed, DEFAULT_MAX_MATCH_LEN)
            .into_iter()
            .map(|item| item.raw)
            .collect::<Vec<String>>(),
        ["$a$", "$b$"]
    );

    // 5. Nested tikzpicture, comments, and escaped backslashes preserve boundaries.
    let nested_and_comments = concat!(
        "\\\\begin{tikzpicture} $before$ ",
        "\\begin{tikzpicture}\n",
        "  % \\end{tikzpicture}\n",
        "  \\node {$inside_outer$};\n",
        "  \\begin{tikzpicture}\n",
        "    \\node {$inside_inner$};\n",
        "  \\end{tikzpicture}\n",
        "  \\node {$still_inside$};\n",
        "\\end{tikzpicture} ",
        "$after$",
    );
    assert_eq!(
        scan_delimited_latex(nested_and_comments, DEFAULT_MAX_MATCH_LEN)
            .into_iter()
            .map(|item| item.raw)
            .collect::<Vec<String>>(),
        ["$before$", "$after$"]
    );
}

#[test]
fn bare_latex_rejects_tikzpicture_blocks_and_markers() {
    for negative in [
        r"\begin{tikzpicture}\draw (0,0) -- (1,1);\end{tikzpicture}",
        "\\begin{tikzpicture}\n  \\node {$x^2$};\n\\end{tikzpicture}",
        r"\begin{tikzpicture}",
        r"\end{tikzpicture}",
        r"$\begin{tikzpicture}\draw (0,0);\end{tikzpicture}$",
        r"\begin{tikzpicture}\node {\frac{1}{2}};\end{tikzpicture}",
    ] {
        assert!(!is_bare_latex(negative), "expected false for {negative:?}");
    }
}

#[test]
fn analyze_latex_supports_selection_window_and_rejects_invalid_bounds() {
    use crate::latex::AnalyzeLatexRequest;

    let story = concat!(
        "Before 😀 $a$\n",
        "\\begin{tikzpicture}\n",
        "\\node at (0,0) {$x^2$};\n",
        "\\node at (1,0) {\\frac{1}{2}};\n",
        "\\end{tikzpicture}\n",
        "After $b$",
    );

    // 1. Partial selection strictly inside tikzpicture: no matches and is_bare_latex == false.
    let inner_line = r"\node at (0,0) {$x^2$};";
    let inner_start = story[..story.find(inner_line).unwrap()]
        .encode_utf16()
        .count();
    let inner_end = inner_start + inner_line.encode_utf16().count();
    let inner_res = analyze_latex(&AnalyzeLatexRequest {
        text: story.into(),
        caret_utf16: None,
        mode: Some("delimited".into()),
        max_match_len: None,
        selection_start_utf16: Some(inner_start),
        selection_end_utf16: Some(inner_end),
    })
    .unwrap();
    assert!(inner_res.matches.is_empty());
    assert!(!inner_res.is_bare_latex);

    // 2. Pure bare-looking inner line inside tikzpicture is also rejected as bare LaTeX.
    let bare_inner = r"\frac{1}{2}";
    let bare_inner_start = story[..story.find(bare_inner).unwrap()]
        .encode_utf16()
        .count();
    let bare_inner_end = bare_inner_start + bare_inner.encode_utf16().count();
    let bare_inner_res = analyze_latex(&AnalyzeLatexRequest {
        text: story.into(),
        caret_utf16: None,
        mode: Some("bare_check".into()),
        max_match_len: None,
        selection_start_utf16: Some(bare_inner_start),
        selection_end_utf16: Some(bare_inner_end),
    })
    .unwrap();
    assert!(!bare_inner_res.is_bare_latex);

    // 3. Selection crossing from outer formula into tikzpicture returns only outer match with relative offsets.
    let crossing_end = inner_end;
    let crossing_start = "Before ".encode_utf16().count();
    let crossing_res = analyze_latex(&AnalyzeLatexRequest {
        text: story.into(),
        caret_utf16: None,
        mode: Some("delimited".into()),
        max_match_len: None,
        selection_start_utf16: Some(crossing_start),
        selection_end_utf16: Some(crossing_end),
    })
    .unwrap();
    assert_eq!(crossing_res.matches.len(), 1);
    assert_eq!(crossing_res.matches[0].raw, "$a$");
    let expected_rel_start = "😀 ".encode_utf16().count();
    assert_eq!(crossing_res.matches[0].utf16_start, expected_rel_start);
    assert_eq!(crossing_res.matches[0].utf16_end, expected_rel_start + 3);

    // 4. Caret inside scoped paragraph within tikzpicture returns empty matches and enclosing_index: None.
    let caret_res = analyze_latex(&AnalyzeLatexRequest {
        text: story.into(),
        caret_utf16: Some(r"\node at (0,0) {$x".encode_utf16().count()),
        mode: Some("caret".into()),
        max_match_len: None,
        selection_start_utf16: Some(inner_start),
        selection_end_utf16: Some(inner_end),
    })
    .unwrap();
    assert!(caret_res.matches.is_empty());
    assert_eq!(caret_res.enclosing_index, None);

    // 5. Caret in outer scoped paragraph works with relative offsets.
    let outer_after = "After $b$";
    let outer_start = story[..story.find(outer_after).unwrap()]
        .encode_utf16()
        .count();
    let outer_end = outer_start + outer_after.encode_utf16().count();
    let outer_caret = analyze_latex(&AnalyzeLatexRequest {
        text: story.into(),
        caret_utf16: Some("After $b".encode_utf16().count()),
        mode: Some("caret".into()),
        max_match_len: None,
        selection_start_utf16: Some(outer_start),
        selection_end_utf16: Some(outer_end),
    })
    .unwrap();
    assert_eq!(outer_caret.matches.len(), 1);
    assert_eq!(outer_caret.enclosing_index, Some(0));
    assert_eq!(outer_caret.matches[0].utf16_start, 6);
    assert_eq!(outer_caret.matches[0].utf16_end, 9);

    // 6. Outer bare formula window still classifies as bare LaTeX.
    let outer_bare_story = "\\begin{tikzpicture}\\draw (0,0);\\end{tikzpicture}\n\\frac{1}{2}";
    let frac_start = outer_bare_story[..outer_bare_story.find(r"\frac").unwrap()]
        .encode_utf16()
        .count();
    let frac_end = outer_bare_story.encode_utf16().count();
    let outer_bare_res = analyze_latex(&AnalyzeLatexRequest {
        text: outer_bare_story.into(),
        caret_utf16: None,
        mode: Some("bare_check".into()),
        max_match_len: None,
        selection_start_utf16: Some(frac_start),
        selection_end_utf16: Some(frac_end),
    })
    .unwrap();
    assert!(outer_bare_res.is_bare_latex);

    // 6b. Stray `$` before selection window on the same line does not steal `$a$` inside selection.
    let stray_before_story =
        "Price $5 then $a$ and $b$\n\\begin{tikzpicture}\\draw (0,0);\\end{tikzpicture}";
    let selected_sub = "then $a$ and $b$";
    let stray_win_start = stray_before_story[..stray_before_story.find(selected_sub).unwrap()]
        .encode_utf16()
        .count();
    let stray_win_end = stray_win_start + selected_sub.encode_utf16().count();
    let stray_win_res = analyze_latex(&AnalyzeLatexRequest {
        text: stray_before_story.into(),
        caret_utf16: None,
        mode: Some("delimited".into()),
        max_match_len: None,
        selection_start_utf16: Some(stray_win_start),
        selection_end_utf16: Some(stray_win_end),
    })
    .unwrap();
    assert_eq!(
        stray_win_res
            .matches
            .iter()
            .map(|item| item.raw.as_str())
            .collect::<Vec<_>>(),
        ["$a$", "$b$"]
    );
    assert_eq!(stray_win_res.matches[0].utf16_start, 5);
    assert_eq!(stray_win_res.matches[0].utf16_end, 8);
    assert_eq!(stray_win_res.matches[1].utf16_start, 13);
    assert_eq!(stray_win_res.matches[1].utf16_end, 16);

    // 7. Invalid bounds -> InvalidInput.
    let total_utf16 = story.encode_utf16().count();
    let surrogate_split = story[..story.find('😀').unwrap()].encode_utf16().count() + 1;
    for (start, end) in [
        (Some(0), None),
        (None, Some(1)),
        (Some(5), Some(3)),
        (Some(0), Some(total_utf16 + 1)),
        (Some(surrogate_split), Some(total_utf16)),
        (Some(0), Some(surrogate_split)),
    ] {
        let err = analyze_latex(&AnalyzeLatexRequest {
            text: story.into(),
            caret_utf16: None,
            mode: Some("delimited".into()),
            max_match_len: None,
            selection_start_utf16: start,
            selection_end_utf16: end,
        })
        .unwrap_err();
        assert_eq!(
            err.kind,
            crate::service::ServiceErrorKind::InvalidInput,
            "start={start:?}, end={end:?}"
        );
    }
}

#[test]
fn latex_extensions_enforce_max_depth_and_linear_rewriting() {
    let deep_braces = format!("{}x{}", "{".repeat(65), "}".repeat(65));
    assert!(parse_latex_to_mathml(&deep_braces).is_err());

    let deep_left = format!("{}x{}", r"\left(".repeat(65), r"\right)".repeat(65));
    assert!(parse_latex_to_mathml(&deep_left).is_err());

    let extreme_left = format!("{}x{}", r"\left(".repeat(500), r"\right)".repeat(500));
    assert!(parse_latex_to_mathml(&extreme_left).is_err());

    let deep_pmatrix = format!(
        "{}x{}",
        r"\begin{pmatrix}".repeat(65),
        r"\end{pmatrix}".repeat(65)
    );
    assert!(parse_latex_to_mathml(&deep_pmatrix).is_err());

    let extreme_pmatrix = format!(
        "{}x{}",
        r"\begin{pmatrix}".repeat(500),
        r"\end{pmatrix}".repeat(500)
    );
    assert!(parse_latex_to_mathml(&extreme_pmatrix).is_err());

    let deep_cases = format!(
        "{}x{}",
        r"\begin{cases}".repeat(65),
        r"\end{cases}".repeat(65)
    );
    assert!(parse_latex_to_mathml(&deep_cases).is_err());

    let deep_script_pairs = format!("x{}", "_1^2".repeat(65));
    assert!(parse_latex_to_mathml(&deep_script_pairs).is_err());

    let deep_chained_sup = format!("x{}", "^2".repeat(65));
    assert!(parse_latex_to_mathml(&deep_chained_sup).is_err());

    let deep_unbraced_sqrt = format!("{}x", r"\sqrt ".repeat(65));
    assert!(parse_latex_to_mathml(&deep_unbraced_sqrt).is_err());

    let mixed_script_braces = format!(
        "{}x{}",
        format!("x{}", "_1^2".repeat(20) + "_{").repeat(4),
        "}".repeat(4)
    );
    assert!(parse_latex_to_mathml(&mixed_script_braces).is_err());

    // Wide flat expressions with many terms remain valid.
    let wide_terms = (0..120)
        .map(|idx| format!("x_{idx}^2"))
        .collect::<Vec<_>>()
        .join("+");
    assert!(parse_latex_to_mathml(&wide_terms).is_ok());

    // Moderate nesting well within the 64-level cap continues to parse.
    let nested_left = format!("{}x{}", r"\left(".repeat(12), r"\right)".repeat(12));
    assert!(parse_latex_to_mathml(&nested_left).is_ok());
}

#[test]
fn parse_latex_with_scopes_preserves_explicit_boundaries_and_nested_styles() {
    let nested = parse_latex_with_scopes(r"\mathbf{a\mathit{b}c}").unwrap();
    let row = &nested.math.children[0];
    assert_eq!(row.children[0].attr("mathvariant"), Some("bold"));
    assert_eq!(row.children[1].attr("mathvariant"), Some("italic"));
    assert_eq!(row.children[2].attr("mathvariant"), Some("bold"));
    let snippets: Vec<_> = nested
        .scopes
        .iter()
        .filter(|scope| scope.self_contained)
        .map(|scope| &nested.source[scope.start..scope.end])
        .collect();
    assert_eq!(snippets, [r"\mathbf{a\mathit{b}c}", r"\mathit{b}"]);

    let adjacent = parse_latex_with_scopes(r"\mathbf{a}\mathbf{b}").unwrap();
    let adj_snippets: Vec<_> = adjacent
        .scopes
        .iter()
        .map(|scope| (&scope.path, &adjacent.source[scope.start..scope.end]))
        .collect();
    assert_eq!(
        adj_snippets,
        [(&vec![0], r"\mathbf{a}"), (&vec![1], r"\mathbf{b}")]
    );

    let braced = parse_latex_with_scopes(r"  $\mathbf{\frac{\mathit{AB}}{2}}$  ").unwrap();
    assert_eq!(braced.source, r"\mathbf{\frac{\mathit{AB}}{2}}");
    let braced_snippets: Vec<_> = braced
        .scopes
        .iter()
        .filter(|scope| scope.self_contained)
        .map(|scope| &braced.source[scope.start..scope.end])
        .collect();
    assert_eq!(
        braced_snippets,
        [r"\mathbf{\frac{\mathit{AB}}{2}}", r"\mathit{AB}"]
    );

    let cases_parsed =
        parse_latex_with_scopes(r"\begin{cases}\mathbf{a}\mathbf{b} & x>0\end{cases}").unwrap();
    assert!(cases_parsed
        .scopes
        .iter()
        .any(|scope| &cases_parsed.source[scope.start..scope.end] == r"\mathbf{a}"));
    assert!(cases_parsed
        .scopes
        .iter()
        .any(|scope| &cases_parsed.source[scope.start..scope.end] == r"\mathbf{b}"));
}

#[test]
fn align_scopes_to_math_matches_mtef_body_and_rejects_mismatch() {
    let source = r"\mathit{ABC}+\mathbf{x^2-2x+1=0}";
    let parsed = parse_latex_with_scopes(source).unwrap();
    let records = crate::mtef::encode::mathml_to_mtef_bytes(&parsed.math).unwrap();
    let mtef_bytes = crate::mtef::build_mtef(&records);
    let decoded = crate::mtef::mtef_to_mathml(&mtef_bytes).unwrap();

    let aligned = align_scopes_to_math(&parsed, &decoded).unwrap();
    let aligned_sources: Vec<_> = aligned.iter().map(|item| item.source.as_str()).collect();
    assert!(aligned_sources.contains(&r"\mathit{ABC}"));
    assert!(aligned_sources.contains(&r"\mathbf{x^2-2x+1=0}"));

    let mismatched = parse_latex_to_mathml(r"\mathit{ABD}+\mathbf{x^2-2x+1=0}").unwrap();
    assert_eq!(align_scopes_to_math(&parsed, &mismatched), None);
}

#[test]
fn unbraced_display_style_and_scriptless_nolimits_are_not_self_contained_scopes() {
    let unbraced_display = parse_latex_with_scopes(r"\displaystyle a+b").unwrap();
    assert!(unbraced_display
        .scopes
        .iter()
        .all(|scope| !scope.self_contained));

    let braced_display = parse_latex_with_scopes(r"{\displaystyle a+b}").unwrap();
    assert!(braced_display
        .scopes
        .iter()
        .any(|scope| scope.self_contained
            && &braced_display.source[scope.start..scope.end] == r"{\displaystyle a+b}"));

    let scriptless_nolimits = parse_latex_with_scopes(r"\sum\nolimits").unwrap();
    assert!(scriptless_nolimits
        .scopes
        .iter()
        .all(|scope| !scope.self_contained));
}

#[test]
fn braced_ordinary_operators_and_mathord_parse_without_hijacking_arguments() {
    for (latex, expected_glyph) in [
        ("3{,}14", ","),
        ("3{ , }14", ","),
        ("3{{,}}14", ","),
        (r"\alpha{,}x", ","),
        (r"\pi{,}14", ","),
        (r"\Delta{:}2", ":"),
        (r"\sin{+}x", "+"),
        (r"x\leq{,}1", ","),
        ("x^{3{,}14}", ","),
        ("1{.}000", "."),
        ("a{;}b", ";"),
        ("2{:}3", ":"),
        ("a{+}b", "+"),
        ("a{-}b", "-"),
        ("a{=}b", "="),
        (r"a{\times}b", "×"),
        (r"\mathord{,}", ","),
        (r"\mathord{.}", "."),
        (r"\mathord{\times}", "×"),
    ] {
        let math = parse_latex_to_mathml(latex).unwrap();
        let ordinary: Vec<_> = math
            .iter()
            .into_iter()
            .filter(|node| node.is_ordinary_mo())
            .collect();
        assert_eq!(
            ordinary,
            [&MathNode::ordinary_mo(expected_glyph)],
            "{latex}: {}",
            math.to_xml()
        );
    }

    let interval = parse_latex_to_mathml("{]}-1; 1{[}").unwrap();
    let interval_ordinary: Vec<_> = interval
        .iter()
        .into_iter()
        .filter(|node| node.is_ordinary_mo())
        .map(|node| node.text.as_str())
        .collect();
    assert_eq!(interval_ordinary, ["]", "["]);

    for argument_braced in [
        r"x_{+}",
        r"x_{,}",
        r"x^{,}",
        r"\frac{+}{2}",
        r"\sqrt{+}",
        r"\sqrt[3]{+}",
        r"\mathbf{+}",
        r"\text{,}",
    ] {
        let math = parse_latex_to_mathml(argument_braced).unwrap();
        assert!(
            !math.iter().into_iter().any(|node| node.is_ordinary_mo()),
            "{argument_braced} should not produce ordinary <mo>: {}",
            math.to_xml()
        );
    }

    for (nested_latex, expected_glyph) in [(r"x^{{+}}", "+"), (r"x_{{,}}", ",")] {
        let math = parse_latex_to_mathml(nested_latex).unwrap();
        let ordinary: Vec<_> = math
            .iter()
            .into_iter()
            .filter(|node| node.is_ordinary_mo())
            .collect();
        assert_eq!(
            ordinary,
            [&MathNode::ordinary_mo(expected_glyph)],
            "{nested_latex}: {}",
            math.to_xml()
        );
    }

    for already_ordinary in ["{a}", "{1}"] {
        let math = parse_latex_to_mathml(already_ordinary).unwrap();
        assert!(
            !math.iter().into_iter().any(|node| node.is_ordinary_mo()),
            "{already_ordinary} should not gain ordinary attributes: {}",
            math.to_xml()
        );
        assert!(
            math.iter()
                .into_iter()
                .all(|node| node.attr("lspace").is_none() && node.attr("rspace").is_none()),
            "{already_ordinary}: {}",
            math.to_xml()
        );
    }

    let grouped = parse_latex_to_mathml("{a+b}").unwrap();
    assert!(
        !grouped.iter().into_iter().any(|node| node.is_ordinary_mo()),
        "{{a+b}}: {}",
        grouped.to_xml()
    );

    let set_with_ordinary = parse_latex_to_mathml(r"\{ {,} \}").unwrap();
    assert!(set_with_ordinary
        .iter()
        .into_iter()
        .any(|node| *node == MathNode::ordinary_mo(",")));
}
