use super::*;

fn serialize(mathml: &str) -> String {
    let node = MathNode::parse(mathml).expect("test MathML is valid");
    mathml_to_latex(&node)
}

#[test]
fn test_fraction_to_latex() {
    let node = MathNode::with_children(
        "mfrac",
        vec![MathNode::leaf("mi", "x"), MathNode::leaf("mn", "2")],
    );
    assert_eq!(mathml_to_latex(&node), "\\frac{x}{2}");
}

#[test]
fn test_quadratic_formula_to_latex() {
    // x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
    let sqrt_content = MathNode::with_children(
        "mrow",
        vec![
            MathNode::with_children(
                "msup",
                vec![MathNode::leaf("mi", "b"), MathNode::leaf("mn", "2")],
            ),
            MathNode::leaf("mo", "-"),
            MathNode::leaf("mn", "4"),
            MathNode::leaf("mi", "a"),
            MathNode::leaf("mi", "c"),
        ],
    );

    let num = MathNode::with_children(
        "mrow",
        vec![
            MathNode::leaf("mo", "-"),
            MathNode::leaf("mi", "b"),
            MathNode::leaf("mo", "±"),
            MathNode::with_children("msqrt", vec![sqrt_content]),
        ],
    );

    let den = MathNode::with_children(
        "mrow",
        vec![MathNode::leaf("mn", "2"), MathNode::leaf("mi", "a")],
    );

    let frac = MathNode::with_children("mfrac", vec![num, den]);
    let eq = MathNode::with_children(
        "mrow",
        vec![MathNode::leaf("mi", "x"), MathNode::leaf("mo", "="), frac],
    );

    let tex = mathml_to_latex(&eq);
    assert_eq!(tex, "x=\\frac{-b \\pm \\sqrt{b^{2}-4ac}}{2a}");
}

#[test]
fn test_greek_and_sub_sup() {
    let node = MathNode::with_children(
        "msubsup",
        vec![
            MathNode::leaf("mi", "α"),
            MathNode::leaf("mn", "1"),
            MathNode::leaf("mn", "2"),
        ],
    );
    let tex = mathml_to_latex(&node);
    assert_eq!(tex, "\\alpha_{1}^{2}");
}

#[test]
fn serializes_named_functions_text_and_invisible_operators() {
    let latex = serialize(
        "<math><mi>sin</mi><mo>\u{2062}</mo><mi>x</mi><mtext>price_&amp;{tax}</mtext></math>",
    );

    assert_eq!(latex, "\\sin x\\text{price\\_\\&\\{tax\\}}");
}

#[test]
fn text_serialization_roundtrips_spaces_and_escapes() {
    for (text, expected_latex, expected_text) in [
        (" ", r"\text{ }", " "),
        ("\u{00A0}\u{00A0}", r"\text{  }", "  "),
        (" với  m\u{00A0}", r"\text{ với  m }", " với  m "),
        (
            r" \ {x}_$&%#~^ ",
            r"\text{ \textbackslash{} \{x\}\_\$\&\%\#\textasciitilde{}\textasciicircum{} }",
            r" \ {x}_$&%#~^ ",
        ),
    ] {
        let latex = MathNode::leaf("mtext", text).to_latex();
        assert_eq!(latex, expected_latex);
        let math = crate::latex::parse_latex_to_mathml(&latex).unwrap();
        assert_eq!(math.children, [MathNode::leaf("mtext", expected_text)]);
    }
}

#[test]
fn serializes_binomials_and_indexed_roots() {
    let bare_atop = serialize("<mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac>");
    let binom_mrow = serialize(
        "<math><mrow><mo stretchy=\"true\">(</mo><mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac><mo stretchy=\"true\">)</mo></mrow></math>",
    );
    let binom_fenced = serialize(
        "<mfenced open=\"(\" close=\")\"><mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac></mfenced>",
    );
    let indexed_root = serialize("<mroot><mi>x</mi><mn>3</mn></mroot>");

    assert_eq!(bare_atop, "{n \\atop k}");
    assert_eq!(binom_mrow, "\\binom{n}{k}");
    assert_eq!(binom_fenced, "\\binom{n}{k}");
    assert_eq!(indexed_root, "\\sqrt[3]{x}");
}

#[test]
fn serializes_fences_and_matrices_with_current_spacing() {
    let fenced = serialize("<mfenced open=\"{\" close=\"}\"><mi>x</mi><mi>y</mi></mfenced>");
    let matrix = serialize(
        "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>",
    );

    let multi_left_aligned = serialize(
        "<mtable columnalign=\"left left\"><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable>",
    );

    assert_eq!(fenced, "\\left\\{ x, y \\right\\}");
    assert_eq!(matrix, "\\begin{matrix} a & b \\\\ c & d \\end{matrix}");
    assert_eq!(multi_left_aligned, "\\begin{aligned} a & b \\end{aligned}");
}

#[test]
fn serializes_accents_large_operator_limits_and_enclosures() {
    let accent = serialize("<mover><mi>x</mi><mo>^</mo></mover>");
    let limits = serialize("<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover>");
    let enclosure =
        serialize("<menclose notation=\"box\"><mi>x</mi><mo>+</mo><mi>y</mi></menclose>");

    assert_eq!(accent, "\\widehat{x}");
    assert_eq!(limits, "\\sum_{i}^{n}");
    assert_eq!(enclosure, "\\boxed{x+y}");
}

#[test]
fn serializes_explicit_operators_setminus_degree_and_primes() {
    assert_eq!(
        serialize("<math><mi>A</mi><mo>∖</mo><mi>B</mi></math>"),
        "A \\setminus B"
    );
    assert_eq!(
        serialize("<math><mi mathvariant=\"double-struck\">R</mi><mo>\\</mo><mrow><mo>{</mo><mo>-</mo><mn>1</mn><mo>}</mo></mrow></math>"),
        "\\mathbb{R} \\setminus \\{-1\\}"
    );
    assert_eq!(
        serialize(
            "<math><mi>x</mi><mo>≤</mo><mi>y</mi><mo>≥</mo><mi>z</mi><mo>≠</mo><mn>0</mn></math>"
        ),
        "x \\leq y \\geq z \\neq 0"
    );
    assert_eq!(
        serialize("<math><mi>A</mi><mo>→</mo><mi>B</mi><mo>←</mo><mi>C</mi><mo>⇒</mo><mi>D</mi><mo>⇔</mo><mi>E</mi></math>"),
        "A \\rightarrow B \\leftarrow C \\Rightarrow D \\Leftrightarrow E"
    );
    assert_eq!(
        serialize("<math><mi>a</mi><mo>,</mo><mo>…</mo><mo>,</mo><mi>b</mi></math>"),
        "a,\\ldots ,b"
    );
    assert_eq!(serialize("<math><mn>90</mn><mo>°</mo></math>"), "90^\\circ");
    assert_eq!(serialize("<math><mi>f</mi><mo>⁗</mo></math>"), "f^{(4)}");
    assert_eq!(
        serialize("<math><mi>A</mi><mo>⊕</mo><mi>B</mi><mo>∉</mo><mi>S</mi></math>"),
        "A \\oplus B \\notin S"
    );
}

#[test]
fn serializes_spaces_styles_greek_variants_and_functions() {
    assert_eq!(
        serialize("<math><mi>x</mi><mspace width=\"0.166667em\"/><mi>y</mi><mspace width=\"0.222222em\"/><mi>z</mi><mspace width=\"0.277778em\"/><mi>w</mi><mspace width=\"-0.166667em\"/><mi>u</mi><mspace width=\"0.5em\"/><mi>v</mi><mspace width=\"1em\"/><mi>t</mi><mspace width=\"2em\"/><mi>s</mi><mspace width=\"0.083333em\"/><mi>q</mi></math>"),
        "x\\,y\\:z\\;w\\!u\\enspace v\\quad t\\qquad s\\hspace{0.083333em}q"
    );
    assert_eq!(
        serialize("<math><mstyle displaystyle=\"true\"><mfrac><mi>a</mi><mi>b</mi></mfrac></mstyle><mstyle displaystyle=\"false\"><mi>x</mi></mstyle></math>"),
        "{\\displaystyle \\frac{a}{b}}{\\textstyle x}"
    );
    assert_eq!(
        serialize("<math><mi>ϵ</mi><mi>ε</mi><mi>ϕ</mi><mi>φ</mi><mi>θ</mi><mi>ϑ</mi><mi>π</mi><mi>ϖ</mi><mi>ρ</mi><mi>ϱ</mi><mi>σ</mi><mi>ς</mi><mi>ϰ</mi><mi>x</mi></math>"),
        "\\epsilon\\varepsilon\\phi\\varphi\\theta\\vartheta\\pi\\varpi\\rho\\varrho\\sigma\\varsigma\\varkappa x"
    );
    assert_eq!(
        serialize("<math><mi>Α</mi><mi>Β</mi><mi>ο</mi></math>"),
        "ABo"
    );
    assert_eq!(
        serialize("<math><mi>limsup</mi><mi>x</mi><mi>lim inf</mi><mi>y</mi><mi>sgn</mi><mi>z</mi><mi mathvariant=\"normal\">lcm</mi><mo>(</mo><mi>a</mi><mo>,</mo><mi>b</mi><mo>)</mo></math>"),
        "\\limsup x\\liminf y\\operatorname{sgn} z\\operatorname{lcm} (a,b)"
    );
}

#[test]
fn groups_consecutive_and_subtree_style_runs_without_repeating_commands() {
    for (input, expected) in [
        (r"\mathbf{x^2 + 2x - 1 = 0}", r"\mathbf{x^{2}+2x-1=0}"),
        (
            r"\boldsymbol{x^2 + 2x - 1 = 0}",
            r"\boldsymbol{x^{2}+2x-1=0}",
        ),
        (r"\mathrm{H_2O + m/s^2}", r"\mathrm{H_{2}O+m/s^{2}}"),
        (r"\mathit{x^2 + 2x}", r"\mathit{x^{2}+2x}"),
        (r"\mathbb{RZ}", r"\mathbb{RZ}"),
        (r"\mathfrak{Ag}", r"\mathfrak{Ag}"),
        (r"\mathcal{AL}", r"\mathcal{AL}"),
        (r"\mathscr{Aa}", r"\mathscr{Aa}"),
        (r"\mathbf{\frac{a}{b}}^{2}", r"{\mathbf{\frac{a}{b}}}^{2}"),
        (r"\mathbf{\frac{a}{b}^{2}}", r"\mathbf{{\frac{a}{b}}^{2}}"),
        (r"\mathbf{x} + \mathbf{y}", r"\mathbf{x}+\mathbf{y}"),
        (r"\mathbb{R}^2", r"\mathbb{R}^{2}"),
        (
            r"\mathbf{x}\text{ and }\mathbf{y}",
            r"\mathbf{x}\text{ and }\mathbf{y}",
        ),
        (r"\operatorname{sgn} x", r"\operatorname{sgn} x"),
        (r"\operatorname{argmax} x", r"\mathrm{argmax}x"),
        (r"\mathbf{\alpha x + \sin y}", r"\mathbf{\alpha x+\sin y}"),
        (
            r"\mathbf{\sum_{i=1}^n x_i}",
            r"\mathbf{\sum_{i=1}^{n}x_{i}}",
        ),
        (r"\mathbf{\boxed{x+y}}", r"\boxed{\mathbf{x+y}}"),
        (r"\text{hello world}", r"\text{hello world}"),
        (r"\cancel{x+y}", r"\cancel{x+y}"),
        (r"\bcancel{x+y}", r"\bcancel{x+y}"),
        (r"\xcancel{x+y}", r"\xcancel{x+y}"),
        (r"\boxed{x+y}", r"\boxed{x+y}"),
        (r"\underset{a}{b}", r"\underset{a}{b}"),
        (r"\overset{a}{b}", r"\overset{a}{b}"),
        (r"\prescript{a}{b}{c}", r"\prescript{a}{b}{c}"),
        (r"\prescript{\prime}{}{x}", r"\prescript{\prime}{}{x}"),
        (r"f'", r"f'"),
        (r"f''", r"f''"),
        (r"f'''", r"f'''"),
        (r"\hat{x}", r"\widehat{x}"),
        (r"\widehat{x}", r"\widehat{x}"),
        (r"\tilde{x}", r"\widetilde{x}"),
        (r"\widetilde{x}", r"\widetilde{x}"),
        (r"\vec{x}", r"\overrightarrow{x}"),
        (r"\overrightarrow{x}", r"\overrightarrow{x}"),
        (r"\overparen{x}", r"\wideparen{x}"),
        (r"\overgroup{x}", r"\wideparen{x}"),
        (r"\wideparen{x}", r"\wideparen{x}"),
        (r"\textstyle{\frac{a}{b}}", r"{\textstyle \frac{a}{b}}"),
        (
            r"{\displaystyle \frac{a}{b}}",
            r"{\displaystyle \frac{a}{b}}",
        ),
        (r"\enclose{roundedbox}{x+y}", r"\enclose{roundedbox}{x+y}"),
        (r"\hspace{12pt}", r"\hspace{12pt}"),
        (
            r"\begin{cases} x & a \\ y & b \end{cases}",
            r"\left\{ \begin{aligned} x & a \\ y & b \end{aligned}\right.",
        ),
        (
            r"\left\{ \begin{aligned} x \\ y \end{aligned}\right.",
            r"\left\{ \begin{aligned} x \\ y \end{aligned}\right.",
        ),
        (
            r"\left[ \begin{aligned} x=1 \\ y=2 \end{aligned}\right.",
            r"\left[ \begin{aligned} x=1 \\ y=2 \end{aligned}\right.",
        ),
        (
            r"\begin{array}{lcr} a & b & c \end{array}",
            r"\begin{array}{lcr} a & b & c \end{array}",
        ),
        (r"\xrightarrow{a}", r"\overset{a}{ \rightarrow }"),
        (r"\xrightarrow[b]{}", r"\underset{b}{ \rightarrow }"),
        (
            r"\xrightarrow[b]{a}",
            r"\overset{a}{\underset{b}{ \rightarrow }}",
        ),
        (r"\xleftarrow{a}", r"\overset{a}{ \leftarrow }"),
        (r"\xleftarrow[b]{}", r"\underset{b}{ \leftarrow }"),
        (
            r"\xleftarrow[b]{a}",
            r"\overset{a}{\underset{b}{ \leftarrow }}",
        ),
    ] {
        let math = crate::latex::parse_latex_to_mathml(input)
            .unwrap_or_else(|err| panic!("{input}: {err}"));
        let actual = math.to_latex();
        assert_eq!(actual, expected, "input: {input}");
    }
}

#[test]
fn plain_styled_omml_operator_and_number_runs_omit_spurious_mathrm() {
    assert_eq!(
        serialize(
            r#"<math><mrow><mfrac><mn>1</mn><mn>2</mn></mfrac><mi>x</mi><mo mathvariant="normal">=</mo><mn mathvariant="normal">3</mn></mrow></math>"#
        ),
        r"\frac{1}{2}x=3"
    );
    assert_eq!(
        serialize(
            r#"<math><mrow><mo mathvariant="normal">=</mo><mi mathvariant="normal">sin</mi><mi>x</mi></mrow></math>"#
        ),
        r"=\sin x"
    );
    assert_eq!(
        serialize(
            r#"<math><mrow><mo>∫</mo><mi>x</mi><mspace width="0.166667em"/><mi mathvariant="normal">d</mi><mi>x</mi></mrow></math>"#
        ),
        r"\int x\,\mathrm{d}x"
    );

    let omml_xml = format!(
        r#"<m:oMath xmlns:m="{}"><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f><m:r><m:t>x</m:t></m:r><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>=3</m:t></m:r></m:oMath>"#,
        crate::omml::NS_M
    );
    let parsed = crate::xml::parse(omml_xml.as_bytes()).unwrap();
    let math = crate::omml::omml_to_mathml(&parsed).unwrap();
    let latex = mathml_to_latex(&math);
    assert_eq!(latex, r"\frac{1}{2}x=3");
    assert!(!latex.contains(r"\mathrm{=3}"));

    let plain_arith_xml = format!(
        r#"<m:oMath xmlns:m="{}"><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>1+2=3</m:t></m:r></m:oMath>"#,
        crate::omml::NS_M
    );
    let arith_math =
        crate::omml::omml_to_mathml(&crate::xml::parse(plain_arith_xml.as_bytes()).unwrap())
            .unwrap();
    assert_eq!(mathml_to_latex(&arith_math), "1+2=3");
}

#[test]
fn overrides_keep_adjacent_and_nested_scopes_separate_during_partial_regeneration() {
    let adjacent = MathNode::parse(
        r#"<math><mi mathvariant="bold">a</mi><mi mathvariant="bold">b</mi><mo>+</mo><mn>3</mn></math>"#,
    )
    .unwrap();
    let overrides = LatexOverrides {
        slices: vec![
            (vec![], 0, 1, r"\mathbf{a}".into()),
            (vec![], 1, 2, r"\mathbf{b}".into()),
        ],
    };
    assert_eq!(
        mathml_to_latex_with_overrides(&adjacent, &overrides),
        r"\mathbf{a}\mathbf{b}+3"
    );

    let frac = MathNode::parse(
        r#"<math><mfrac><mrow><mi mathvariant="bold">a</mi><mi mathvariant="bold">b</mi></mrow><mn mathvariant="bold">3</mn></mfrac></math>"#,
    )
    .unwrap();
    let frac_overrides = LatexOverrides {
        slices: vec![
            (vec![0, 0], 0, 1, r"\mathbf{a}".into()),
            (vec![0, 0], 1, 2, r"\mathbf{b}".into()),
        ],
    };
    assert_eq!(
        mathml_to_latex_with_overrides(&frac, &frac_overrides),
        r"\frac{\mathbf{a}\mathbf{b}}{\mathbf{3}}"
    );

    let mtef_slice = MathNode::parse(
        r#"<math><mrow><mi>A</mi><mi>B</mi><mi>C</mi><mo>+</mo><mn>3</mn></mrow></math>"#,
    )
    .unwrap();
    let slice_overrides = LatexOverrides {
        slices: vec![(vec![0], 0, 3, r"\mathit{ABC}".into())],
    };
    assert_eq!(
        mathml_to_latex_with_overrides(&mtef_slice, &slice_overrides),
        r"\mathit{ABC}+3"
    );

    let control_word =
        MathNode::parse(r#"<math><mo>≤</mo><mi mathvariant="normal">x</mi></math>"#).unwrap();
    let cw_overrides = LatexOverrides {
        slices: vec![(vec![], 0, 1, r"\le".into())],
    };
    assert_eq!(
        mathml_to_latex_with_overrides(&control_word, &cw_overrides),
        r"\le\mathrm{x}"
    );

    // Multi-child slice interior indices must also block uniform style merging across boundaries.
    let slice_and_bold = MathNode::parse(
        r#"<math><mrow><mi mathvariant="bold">a</mi><mi mathvariant="bold">b</mi><mi mathvariant="bold">c</mi></mrow></math>"#,
    )
    .unwrap();
    let multi_slice = LatexOverrides {
        slices: vec![(vec![0], 0, 2, r"\mathbf{a}\mathbf{b}".into())],
    };
    assert_eq!(
        mathml_to_latex_with_overrides(&slice_and_bold, &multi_slice),
        r"\mathbf{a}\mathbf{b}\mathbf{c}"
    );
}

#[test]
fn serializes_ordinary_operators_and_comma_bearing_numbers_compactly() {
    for (mathml, expected_latex) in [
        (
            r#"<math><mo lspace="0em" rspace="0em">,</mo></math>"#,
            "{,}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">;</mo></math>"#,
            "{;}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">:</mo></math>"#,
            "{:}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">+</mo></math>"#,
            "{+}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">-</mo></math>"#,
            "{-}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">−</mo></math>"#,
            "{-}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">=</mo></math>"#,
            "{=}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">×</mo></math>"#,
            r"{\times}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">]</mo></math>"#,
            "{]}",
        ),
        (
            r#"<math><mo lspace="0em" rspace="0em">[</mo></math>"#,
            "{[}",
        ),
        (
            r#"<math><mn>3</mn><mo lspace="0" rspace="0pt">,</mo><mn>14</mn></math>"#,
            "3{,}14",
        ),
        (r"<math><mn>3,14</mn></math>", "3{,}14"),
        (r"<math><mn>3.14</mn></math>", "3.14"),
        (r"<math><mn>1,234,567</mn></math>", "1{,}234{,}567"),
    ] {
        assert_eq!(serialize(mathml), expected_latex, "mathml: {mathml}");
    }

    for (latex, expected) in [
        ("3{,}14", "3{,}14"),
        ("a{;}b", "a{;}b"),
        ("2{:}3", "2{:}3"),
        ("a{+}b", "a{+}b"),
        ("a{-}b", "a{-}b"),
        ("a{=}b", "a{=}b"),
        (r"a{\times}b", r"a{\times}b"),
        ("x^{{+}}", "x^{{+}}"),
        ("x_{{,}}", "x_{{,}}"),
        ("{a}", "a"),
        ("{1}", "1"),
        ("{.}", "{.}"),
        ("1{.}000", "1{.}000"),
        (r"\mathord{.}", "{.}"),
    ] {
        let parsed = crate::latex::parse_latex_to_mathml(latex).unwrap();
        assert_eq!(parsed.to_latex(), expected, "roundtrip: {latex}");
    }
}

#[test]
fn limit_superior_and_inferior_keep_scripts_in_both_spellings() {
    for (name, command) in [
        ("limsup", r"\limsup"),
        ("lim sup", r"\limsup"),
        ("liminf", r"\liminf"),
        ("lim inf", r"\liminf"),
    ] {
        let base = MathNode::leaf("mi", name);
        assert!(super::is_large_operator(Some(&base)), "{name}");
        for (tag, suffix) in [("munder", "_{x}"), ("msub", r" \nolimits_{x}")] {
            let node = MathNode::with_children(tag, vec![base.clone(), MathNode::leaf("mi", "x")]);
            let latex = mathml_to_latex(&node);
            assert_eq!(latex, format!("{command}{suffix}"));
            let reparsed = crate::latex::parse_latex_to_mathml(&latex).unwrap();
            assert_eq!(reparsed.children[0].tag, tag);
        }
    }
}
