use super::*;
use std::collections::{HashMap, HashSet};

fn fill_slots(n: &mut MathNode) {
    if matches!(n.tag.as_str(), "mrow" | "mtd") && n.children.is_empty() && n.text.is_empty() {
        n.children.push(MathNode::leaf("mi", "x"));
    }
    for child in &mut n.children {
        fill_slots(child);
    }
}

fn find_node<'a>(node: &'a MathNode, pred: &dyn Fn(&MathNode) -> bool) -> Option<&'a MathNode> {
    if pred(node) {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node(child, pred) {
            return Some(found);
        }
    }
    None
}

fn roundtrip_mtef(math: &MathNode) -> MathNode {
    let rec = crate::mathml_to_mtef_bytes(math).expect("mtef encode");
    crate::mtef::mtef_to_mathml(&crate::mtef::build_mtef(&rec))
        .expect("mtef decode should return Some")
}

fn roundtrip_omml(math: &MathNode) -> MathNode {
    let omml = crate::omml::mathml_to_omml(math).expect("omml encode");
    crate::omml::omml_to_mathml(&omml).expect("omml decode")
}

#[test]
fn catalog_has_unique_ids_and_twenty_one_nonempty_groups() {
    let ids: std::collections::HashSet<_> = ENTRIES.iter().map(|e| e.id).collect();
    assert_eq!(ids.len(), ENTRIES.len());
    assert_eq!(GROUPS.len(), 21);
    for (group, _) in GROUPS {
        assert!(ENTRIES.iter().any(|e| e.group == *group), "{group}");
    }
    for e in ENTRIES {
        assert!(GROUPS.iter().any(|(g, _)| *g == e.group), "{}", e.id);
    }
    let function_count = ENTRIES.iter().filter(|e| e.group == "Functions").count();
    assert_eq!(function_count, 39);
    assert!(!ENTRIES
        .iter()
        .any(|e| e.group == "Scripts"
            && matches!(e.id, "Scripts-lim" | "Scripts-min" | "Scripts-max")));
}

#[test]
fn every_catalog_recipe_is_insertable() {
    let errors: Vec<_> = ENTRIES
        .iter()
        .filter_map(|e| {
            template(e.source)
                .err()
                .map(|err| format!("{}: {}: {err}", e.id, e.source))
        })
        .collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn commands_catalog_includes_style_and_operator_commands() {
    for expected in [
        "mathscr",
        "mathrm",
        "mathbf",
        "mathit",
        "boldsymbol",
        "operatorname",
        "textstyle",
        "displaystyle",
        "vec",
        "lg",
        "operatorname{tg}",
        "operatorname{ctg}",
        "operatorname{cotg}",
        "operatorname{cosec}",
        "operatorname{arsinh}",
        "operatorname{arcosh}",
        "operatorname{artanh}",
        "operatorname{arcoth}",
        "operatorname{sech}",
        "operatorname{csch}",
        "operatorname{arccot}",
        "operatorname{arcsec}",
        "operatorname{arccsc}",
        "operatorname{sgn}",
        "operatorname{lcm}",
        r"overline{\overline{}}",
        r"underline{\underline{}}",
        "xrightarrow",
        "xleftarrow",
    ] {
        let entry = COMMANDS
            .iter()
            .find(|(name, _, _)| *name == expected)
            .unwrap_or_else(|| panic!("missing command \\{expected} from catalog::COMMANDS"));
        assert!(
            template(entry.2).is_ok(),
            "template for \\{expected} (`{}`) failed",
            entry.2
        );
    }
    assert!(!attaches_to_previous(r"\vec{#?}"));
    assert!(!attaches_to_previous(r"\widehat{#?}"));
    assert!(!attaches_to_previous(r"\boxed{#?}"));
    assert!(!attaches_to_previous(r"\prescript{#?}{}{#?}"));
    assert!(attaches_to_previous("^{#?}"));
    assert!(attaches_to_previous("_{#?}"));
    assert!(attaches_to_previous(r"\frac{#?}{#?}"));
    let vec_math = crate::latex::parse_latex_to_mathml(r"\vec{x}").unwrap();
    assert_eq!(vec_math.to_latex(), r"\overrightarrow{x}");
    assert!(!roundtrip_mtef(&vec_math).children.is_empty());
    assert!(!roundtrip_omml(&vec_math).children.is_empty());
}

#[test]
fn literal_square_is_not_an_insertion_slot() {
    assert_eq!(template(r"\square").unwrap().text, "□");
    assert!(template(r"\frac{#?}{#?}")
        .unwrap()
        .children
        .iter()
        .all(|n| n.tag == "mrow" && n.children.is_empty()));
}

#[test]
fn custom_matrix_bounds_and_fences() {
    let mut node = matrix(0, 30, "brackets");
    assert_eq!(node.children[0].text, "[");
    let table = &node.children[1];
    assert_eq!(table.children.len(), 1);
    assert_eq!(table.children[0].children.len(), 20);
    assert_eq!(table.attr("columnalign"), None);
    fill_slots(&mut node);
    let fenced_latex = MathNode::with_children("math", vec![node]).to_latex();
    assert!(
        fenced_latex.contains(r"\begin{matrix}") && !fenced_latex.contains(r"\begin{array}"),
        "unexpected fenced matrix latex: {fenced_latex}"
    );

    let mut plain = matrix(2, 3, "none");
    assert_eq!(plain.tag, "mtable");
    assert_eq!(plain.children.len(), 2);
    assert_eq!(plain.children[0].children.len(), 3);
    assert_eq!(plain.attr("columnalign"), None);
    fill_slots(&mut plain);
    let plain_latex = MathNode::with_children("math", vec![plain]).to_latex();
    assert!(
        plain_latex.starts_with(r"\begin{matrix}") && plain_latex.ends_with(r"\end{matrix}"),
        "unexpected plain matrix latex: {plain_latex}"
    );

    for (fence_key, expected_open) in [("left-brace", "{"), ("left-bracket", "[")] {
        let mut sys = matrix(3, 1, fence_key);
        assert_eq!(sys.children[0].text, expected_open);
        assert_eq!(sys.children[0].attr("form"), Some("prefix"));
        assert_eq!(sys.children[2].text, "");
        assert_eq!(sys.children[2].attr("form"), Some("postfix"));
        assert_eq!(sys.children[1].tag, "mtable");
        assert_eq!(sys.children[1].children.len(), 3);
        assert_eq!(sys.children[1].children[0].children.len(), 1);
        assert_eq!(sys.children[1].attr("columnalign"), Some("left"));

        fill_slots(&mut sys);
        let math = MathNode::with_children("math", vec![sys]);
        let latex = math.to_latex();
        assert!(
            latex.contains(r"\begin{aligned}") && latex.ends_with(r"\right."),
            "unexpected latex for {fence_key}: {latex}"
        );
        let re_latex = crate::latex::parse_latex_to_mathml(&latex).unwrap();
        assert!(find_node(&re_latex, &|n| n.tag == "mtable").is_some());

        let omml_back = roundtrip_omml(&math);
        assert!(
            find_node(&omml_back, &|n| n.tag == "mo"
                && n.text.trim() == expected_open)
            .is_some(),
            "omml lost {expected_open}: {}",
            omml_back.to_xml()
        );
        assert!(find_node(&omml_back, &|n| n.tag == "mtable").is_some());

        let mtef_back = roundtrip_mtef(&math);
        assert!(
            find_node(&mtef_back, &|n| n.tag == "mo"
                && n.text.trim() == expected_open)
            .is_some(),
            "mtef lost {expected_open}: {}",
            mtef_back.to_xml()
        );
        assert!(find_node(&mtef_back, &|n| n.tag == "mtable").is_some());

        let preview = crate::render::render_interactive(&math, 12.0).unwrap();
        assert!(!preview.preview.png.is_empty());

        let mut multi_sys = matrix(2, 2, fence_key);
        assert_eq!(multi_sys.children[1].attr("columnalign"), Some("left"));
        fill_slots(&mut multi_sys);
        let multi_latex = MathNode::with_children("math", vec![multi_sys]).to_latex();
        assert!(
            multi_latex.contains(r"\begin{aligned}")
                && multi_latex.contains(" & ")
                && multi_latex.ends_with(r"\right."),
            "unexpected multi-col latex for {fence_key}: {multi_latex}"
        );
    }
}

#[test]
fn every_catalog_entry_roundtrips_through_latex_mtef_omml_and_render() {
    for ch in "⟦⟧⊄≙ƛ⤢⤡↵∍◊∖".chars() {
        assert!(
            crate::render::font::fonts().has_glyph(ch),
            "missing font glyph for {ch} (U+{:04X})",
            ch as u32
        );
    }
    for e in ENTRIES {
        let mut node = template(e.source).expect("parse template");
        fill_slots(&mut node);
        let math = MathNode::with_children("math", vec![node]);

        let latex = math.to_latex();
        crate::latex::parse_latex_to_mathml(&latex)
            .unwrap_or_else(|err| panic!("{}: latex roundtrip `{latex}` failed: {err}", e.id));

        let mtef_back = roundtrip_mtef(&math);
        assert!(
            !mtef_back.children.is_empty(),
            "{}: mtef decode produced empty math",
            e.id
        );

        let omml_back = roundtrip_omml(&math);
        assert!(
            !omml_back.children.is_empty(),
            "{}: omml decode produced empty math",
            e.id
        );

        let preview = crate::render::render_interactive(&math, 12.0)
            .unwrap_or_else(|err| panic!("{}: render_interactive failed: {err}", e.id));
        assert!(!preview.preview.png.is_empty(), "{}: empty PNG", e.id);
    }
}

#[test]
fn catalog_semantic_attributes_survive_roundtrips() {
    // 1. Integral / sum / big-operator limit placement (\limits vs \nolimits).
    for (stack_src, side_src, op_glyph) in [
        (r"\int\limits_{a}^{b} x", r"\int\nolimits_{a}^{b} x", "∫"),
        (r"\sum\limits_{a}^{b} x", r"\sum\nolimits_{a}^{b} x", "∑"),
        (r"\prod\limits_{a}^{b} x", r"\prod\nolimits_{a}^{b} x", "∏"),
    ] {
        let stack_math = crate::latex::parse_latex_to_mathml(stack_src).unwrap();
        let side_math = crate::latex::parse_latex_to_mathml(side_src).unwrap();
        assert!(
            find_node(&stack_math, &|n| n.tag == "munderover").is_some(),
            "{stack_src}"
        );
        assert!(
            find_node(&side_math, &|n| n.tag == "msubsup").is_some(),
            "{side_src}"
        );

        for decoded in [
            crate::latex::parse_latex_to_mathml(&stack_math.to_latex()).unwrap(),
            roundtrip_mtef(&stack_math),
            roundtrip_omml(&stack_math),
        ] {
            assert!(
                find_node(&decoded, &|n| {
                    n.tag == "munderover"
                        && n.attr("data-limloc") != Some("subSup")
                        && find_node(n, &|c| c.text.trim() == op_glyph).is_some()
                })
                .is_some(),
                "stacked limits lost for {stack_src}: {}",
                decoded.to_xml()
            );
        }
        for decoded in [
            crate::latex::parse_latex_to_mathml(&side_math.to_latex()).unwrap(),
            roundtrip_mtef(&side_math),
            roundtrip_omml(&side_math),
        ] {
            assert!(
                find_node(&decoded, &|n| {
                    (n.tag == "msubsup"
                        || (n.tag == "munderover" && n.attr("data-limloc") == Some("subSup")))
                        && find_node(n, &|c| c.text.trim() == op_glyph).is_some()
                })
                .is_some(),
                "side limits lost for {side_src}: {}",
                decoded.to_xml()
            );
        }
    }

    // 2. Fraction variants (\dfrac, \tfrac, \sfrac, \tsfrac, \atopfrac).
    for (src, expected_cmd, attr_k, attr_v, preserved_in_omml, is_mtef_pile) in [
        (
            r"\dfrac{a}{b}",
            r"\dfrac",
            "displaystyle",
            "true",
            false,
            false,
        ),
        (
            r"\tfrac{a}{b}",
            r"\tfrac",
            "displaystyle",
            "false",
            false,
            false,
        ),
        (r"\sfrac{a}{b}", r"\sfrac", "bevelled", "true", true, false),
        (
            r"\tsfrac{a}{b}",
            r"\tsfrac",
            "bevelled",
            "true",
            true,
            false,
        ),
        (
            r"\atopfrac{a}{b}",
            r"\atop",
            "linethickness",
            "0",
            true,
            true,
        ),
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        assert!(
            find_node(&math, &|n| n.tag == "mfrac"
                && n.attr(attr_k) == Some(attr_v))
            .is_some(),
            "{src}: {}",
            math.to_xml()
        );
        let latex_out = math.to_latex();
        assert!(latex_out.contains(expected_cmd), "{src} -> {latex_out}");
        let re_latex = crate::latex::parse_latex_to_mathml(&latex_out).unwrap();
        assert!(
            find_node(&re_latex, &|n| n.tag == "mfrac"
                && n.attr(attr_k) == Some(attr_v))
            .is_some(),
            "latex roundtrip lost {attr_k}={attr_v} for {src}: {}",
            re_latex.to_xml()
        );
        let omml_back = roundtrip_omml(&math);
        assert!(
            find_node(&omml_back, &|n| n.tag == "mfrac").is_some(),
            "omml lost mfrac for {src}: {}",
            omml_back.to_xml()
        );
        if preserved_in_omml {
            assert!(
                find_node(&omml_back, &|n| n.tag == "mfrac"
                    && n.attr(attr_k) == Some(attr_v))
                .is_some(),
                "omml lost {attr_k}={attr_v} for {src}: {}",
                omml_back.to_xml()
            );
        }
        let mtef_back = roundtrip_mtef(&math);
        if is_mtef_pile {
            assert!(
                find_node(&mtef_back, &|n| n.tag == "mtable" && n.children.len() == 2).is_some(),
                "mtef lost 2-row pile for {src}: {}",
                mtef_back.to_xml()
            );
        } else {
            assert!(
                find_node(&mtef_back, &|n| n.tag == "mfrac").is_some(),
                "mtef lost mfrac for {src}: {}",
                mtef_back.to_xml()
            );
            if expected_cmd != r"\dfrac" {
                assert!(
                    find_node(&mtef_back, &|n| n.tag == "mfrac"
                        && n.attr(attr_k) == Some(attr_v))
                    .is_some(),
                    "mtef lost {attr_k}={attr_v} for {src}: {}",
                    mtef_back.to_xml()
                );
            }
        }
    }

    // 3. Prescripts (\prescript{a}{b}{c}).
    let pre = crate::latex::parse_latex_to_mathml(r"\prescript{a}{b}{c}").unwrap();
    assert!(pre.to_latex().contains(r"\prescript"));
    for decoded in [roundtrip_mtef(&pre), roundtrip_omml(&pre)] {
        assert!(
            find_node(&decoded, &|n| n.tag == "mprescripts").is_some(),
            "mprescripts lost: {}",
            decoded.to_xml()
        );
    }

    // 4. Font styles (mathvariant).
    for (src, variant) in [
        (r"\mathbb{R}", "double-struck"),
        (r"\mathfrak{A}", "fraktur"),
        (r"\mathcal{A}", "script"),
        (r"\mathbf{x}", "bold"),
        (r"\boldsymbol{\alpha}", "bold-italic"),
        (r"\mathrm{d}", "normal"),
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        assert!(
            find_node(&math, &|n| n.attr("mathvariant") == Some(variant)).is_some(),
            "{src}"
        );
        let re_latex = crate::latex::parse_latex_to_mathml(&math.to_latex()).unwrap();
        assert!(
            find_node(&re_latex, &|n| n.attr("mathvariant") == Some(variant)).is_some(),
            "latex roundtrip lost {variant} for {src}: {}",
            math.to_latex()
        );
        let omml_back = roundtrip_omml(&math);
        assert!(
            find_node(&omml_back, &|n| n.attr("mathvariant") == Some(variant)).is_some(),
            "omml roundtrip lost {variant} for {src}: {}",
            omml_back.to_xml()
        );
        let mtef_back = roundtrip_mtef(&math);
        assert!(
            !mtef_back.children.is_empty(),
            "mtef roundtrip failed for {src}"
        );
    }

    // 5. Enclosures, strikes, double bars, accents.
    for (src, notation_token) in [
        (r"\boxed{x}", "box"),
        (r"\cancel{x}", "updiagonalstrike"),
        (r"\bcancel{x}", "downdiagonalstrike"),
        (r"\xcancel{x}", "updiagonalstrike"),
        (r"\enclose{top left}{x}", "top"),
        (r"\enclose{top bottom left}{x}", "bottom"),
        (r"\enclose{horizontalstrike}{x}", "horizontalstrike"),
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        for decoded in [
            crate::latex::parse_latex_to_mathml(&math.to_latex()).unwrap(),
            roundtrip_mtef(&math),
            roundtrip_omml(&math),
        ] {
            assert!(
                find_node(&decoded, &|n| {
                    n.tag == "menclose"
                        && n.attr("notation")
                            .is_some_and(|v| v.split_whitespace().any(|t| t == notation_token))
                })
                .is_some(),
                "menclose({notation_token}) lost for {src}: {}",
                decoded.to_xml()
            );
        }
    }
    for src in [
        r"\doubleoverline{x}",
        r"\doubleunderline{x}",
        r"\overaccent{↔}{x}",
        r"\underaccent{↔}{x}",
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        assert!(!math.to_latex().is_empty());
        let _ = roundtrip_mtef(&math);
        let _ = roundtrip_omml(&math);
    }

    // 6. Matrices (array alignment, Bmatrix, Vmatrix, 4x4).
    let arr =
        crate::latex::parse_latex_to_mathml(r"\begin{array}{lcr} a & b & c \end{array}").unwrap();
    assert_eq!(
        find_node(&arr, &|n| n.tag == "mtable").and_then(|t| t.attr("columnalign")),
        Some("left center right")
    );
    for decoded in [
        crate::latex::parse_latex_to_mathml(&arr.to_latex()).unwrap(),
        roundtrip_omml(&arr),
    ] {
        assert_eq!(
            find_node(&decoded, &|n| n.tag == "mtable").and_then(|t| t.attr("columnalign")),
            Some("left center right"),
            "columnalign lost: {}",
            decoded.to_xml()
        );
    }
    for (src, delim) in [
        (r"\begin{Bmatrix} a & b \\ c & d \end{Bmatrix}", "{"),
        (r"\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}", "‖"),
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        assert!(find_node(&math, &|n| n.tag == "mo" && n.text.trim() == delim).is_some());
        assert!(find_node(&roundtrip_mtef(&math), &|n| n.tag == "mtable").is_some());
        assert!(find_node(&roundtrip_omml(&math), &|n| n.tag == "mtable").is_some());
    }
    let mut custom = matrix(4, 4, "brackets");
    fill_slots(&mut custom);
    let custom_math = MathNode::with_children("math", vec![custom]);
    assert_eq!(
        find_node(&roundtrip_omml(&custom_math), &|n| n.tag == "mtable").map(|t| t.children.len()),
        Some(4)
    );

    // 7. Labeled arrows.
    for (src, arrow_glyph) in [
        (r"\overset{a}{\rightarrow}", "→"),
        (r"\underset{b}{\leftarrow}", "←"),
        (r"\overset{a}{\underset{b}{\leftrightarrow}}", "↔"),
        (r"\overset{a}{\rightleftharpoons}", "⇌"),
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        for decoded in [
            crate::latex::parse_latex_to_mathml(&math.to_latex()).unwrap(),
            roundtrip_mtef(&math),
            roundtrip_omml(&math),
        ] {
            assert!(
                find_node(&decoded, &|n| n.tag == "mo" && n.text.trim() == arrow_glyph).is_some(),
                "arrow `{arrow_glyph}` lost for {src}: {}",
                decoded.to_xml()
            );
        }
    }

    // 8. Explicit spaces.
    for width in [
        "0.083333em",
        "0.166667em",
        "0.222222em",
        "0.277778em",
        "1em",
        "2em",
    ] {
        let src = format!(r"x\hspace{{{width}}}y");
        let math = crate::latex::parse_latex_to_mathml(&src).unwrap();
        assert!(
            find_node(&math, &|n| n.tag == "mspace"
                && n.attr("width") == Some(width))
            .is_some(),
            "{src}"
        );
        assert!(find_node(&roundtrip_mtef(&math), &|n| n.tag == "mspace").is_some());
        assert!(find_node(&roundtrip_omml(&math), &|n| n.tag == "mspace").is_some());
    }

    // 9. Half-open, Dirac, and double-bracket fences.
    for (src, open_ch, close_ch) in [
        (r"\left[ x \right)", Some("["), Some(")")),
        (r"\left( x \right]", Some("("), Some("]")),
        (r"\left| x \right\rangle", Some("|"), Some("⟩")),
        (r"\left\langle x \right|", Some("⟨"), Some("|")),
        (r"\left[ x \right[", Some("["), Some("[")),
        (r"\left] x \right]", Some("]"), Some("]")),
        (r"\left] x \right[", Some("]"), Some("[")),
        (r"\left\llbracket x \right\rrbracket", Some("⟦"), Some("⟧")),
        (r"\left\llbracket x \right.", Some("⟦"), None),
        (r"\left. x \right\rrbracket", None, Some("⟧")),
    ] {
        let math = crate::latex::parse_latex_to_mathml(src).unwrap();
        for decoded in [
            crate::latex::parse_latex_to_mathml(&math.to_latex()).unwrap(),
            roundtrip_mtef(&math),
            roundtrip_omml(&math),
        ] {
            if let Some(open) = open_ch {
                assert!(
                    find_node(&decoded, &|n| {
                        n.tag == "mo"
                            && (n.text.trim() == open
                                || (open == "⟦" && n.text.trim() == "〚")
                                || (open == "⟨" && n.text.trim() == "〈"))
                    })
                    .is_some(),
                    "open `{open}` lost for {src}: {}",
                    decoded.to_xml()
                );
            }
            if let Some(close) = close_ch {
                assert!(
                    find_node(&decoded, &|n| {
                        n.tag == "mo"
                            && (n.text.trim() == close
                                || (close == "⟧" && n.text.trim() == "〛")
                                || (close == "⟩" && n.text.trim() == "〉"))
                    })
                    .is_some(),
                    "close `{close}` lost for {src}: {}",
                    decoded.to_xml()
                );
            }
        }
    }
}

#[test]
fn every_catalog_entry_tooltip_matches_canonical_to_latex() {
    fn strip_ws(value: &str) -> String {
        value.chars().filter(|ch| !ch.is_whitespace()).collect()
    }

    assert_eq!(tooltip_source(r"\bot"), r"\bot");

    let mut mismatches = Vec::new();
    for entry in ENTRIES {
        if entry.id == "symbol-bot" {
            continue;
        }
        let tip = tooltip_source(entry.source);
        let tip_empty = strip_ws(&tip.replace("#?", ""));
        let parsed = template(entry.source).unwrap_or_else(|err| panic!("{}: {err}", entry.id));
        let math = MathNode::with_children("math", vec![parsed]);
        let exported_empty = strip_ws(&math.to_latex());

        // Structural templates whose slot/base grouping differs solely due to empty-slot or
        // script-wrapping braces (`Scripts-*`, `Fractions-linear`, `Fences-evaluation`, primes).
        let has_documented_brace_diff = entry.group == "Scripts"
            || matches!(
                entry.id,
                "Fractions-linear"
                    | "Fences-evaluation"
                    | "Embellishments-prime"
                    | "Embellishments-double-prime"
                    | "Embellishments-triple-prime"
                    | "Embellishments-left-prime"
                    | "Embellishments-back-prime"
            );

        if !has_documented_brace_diff && tip_empty != exported_empty {
            mismatches.push(format!(
                "empty {}: `{}` -> `{}` vs `{}`",
                entry.id,
                entry.source,
                tip,
                math.to_latex()
            ));
        }

        if !has_documented_brace_diff || entry.id == "Embellishments-left-prime" {
            let filled_src = entry.source.replace("#?", "x");
            let filled_tip = strip_ws(&tip.replace("#?", "x"));
            let filled_math = crate::latex::parse_latex_to_mathml(&filled_src)
                .unwrap_or_else(|err| panic!("filled {}: {err}", entry.id));
            let filled_exported = strip_ws(&filled_math.to_latex());
            if filled_tip != filled_exported {
                mismatches.push(format!(
                    "filled {}: `{}` -> `{}` vs `{}`",
                    entry.id,
                    entry.source,
                    tip,
                    filled_math.to_latex()
                ));
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "mismatches:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn backsim_catalog_entry_round_trips_distinctly_from_sim() {
    let entry = ENTRIES
        .iter()
        .find(|entry| entry.source == r"\backsim")
        .unwrap();
    assert_eq!(entry.group, "Relations");
    for (command, symbol) in [(r"\backsim", "∽"), (r"\sim", "∼")] {
        let math = template(command).unwrap();
        assert_eq!(math.tag, "mo");
        assert_eq!(math.text, symbol);
        assert_eq!(math.to_latex(), command);
        assert_eq!(roundtrip_omml(&math).to_latex(), command);
    }
}

#[test]
fn every_command_recipe_is_unique_and_insertable() {
    let mut seen = std::collections::HashSet::new();
    for &(name, label, source) in COMMANDS {
        assert!(!name.is_empty(), "empty command name");
        assert!(!label.trim().is_empty(), "empty label for `{name}`");
        assert!(!source.is_empty(), "empty source for `{name}`");
        assert!(
            seen.insert(name),
            "duplicate command `{name}` in catalog::COMMANDS"
        );
        template(source)
            .unwrap_or_else(|err| panic!("template for `{name}` (`{source}`) failed: {err}"));
    }
}

#[test]
fn commands_catalog_includes_expanded_standalone_templates() {
    let by_name: std::collections::HashMap<&str, &str> = COMMANDS
        .iter()
        .map(|&(name, _, source)| (name, source))
        .collect();

    for (name, expected_source) in [
        ("sqrt[]{}", r"\sqrt[#?]{#?}"),
        ("lim_{ \\rightarrow }", r"\lim_{#? \rightarrow #?}"),
        ("min_{}", r"\min_{#?}"),
        ("max_{}", r"\max_{#?}"),
        ("matrix", r"\begin{matrix} #? & #? \\ #? & #? \end{matrix}"),
        (
            "vmatrix",
            r"\begin{vmatrix} #? & #? \\ #? & #? \end{vmatrix}",
        ),
        (
            "Vmatrix",
            r"\begin{Vmatrix} #? & #? \\ #? & #? \end{Vmatrix}",
        ),
        (
            "Bmatrix",
            r"\begin{Bmatrix} #? & #? \\ #? & #? \end{Bmatrix}",
        ),
        (
            "aligned",
            r"\begin{aligned} #? & #? \\ #? & #? \end{aligned}",
        ),
        (
            "begin{matrix}",
            r"\begin{matrix} #? & #? \\ #? & #? \end{matrix}",
        ),
        (
            "begin{pmatrix}",
            r"\begin{pmatrix} #? & #? \\ #? & #? \end{pmatrix}",
        ),
        (
            "begin{bmatrix}",
            r"\begin{bmatrix} #? & #? \\ #? & #? \end{bmatrix}",
        ),
        (
            "begin{vmatrix}",
            r"\begin{vmatrix} #? & #? \\ #? & #? \end{vmatrix}",
        ),
        (
            "begin{Vmatrix}",
            r"\begin{Vmatrix} #? & #? \\ #? & #? \end{Vmatrix}",
        ),
        (
            "begin{Bmatrix}",
            r"\begin{Bmatrix} #? & #? \\ #? & #? \end{Bmatrix}",
        ),
        (
            "begin{cases}",
            r"\begin{cases} #? & #? \\ #? & #? \end{cases}",
        ),
        (
            "begin{aligned}",
            r"\begin{aligned} #? & #? \\ #? & #? \end{aligned}",
        ),
        ("begin{array}{l}", r"\begin{array}{l} #? \\ #? \end{array}"),
        (
            "begin{gathered}",
            r"\begin{gathered} #? \\ #? \end{gathered}",
        ),
        ("mathbb{R}", r"\mathbb{R}"),
        ("mathbb{Z}", r"\mathbb{Z}"),
        ("mathbb{N}", r"\mathbb{N}"),
        ("mathbb{Q}", r"\mathbb{Q}"),
        ("mathbb{C}", r"\mathbb{C}"),
        ("overbrace{}^{}", r"\overbrace{#?}^{#?}"),
        ("underbrace{}_{}", r"\underbrace{#?}_{#?}"),
        ("overbracket{}^{}", r"\overbracket{#?}^{#?}"),
        ("underbracket{}_{}", r"\underbracket{#?}_{#?}"),
        ("xrightarrow[]{}", r"\xrightarrow[#?]{#?}"),
        ("xleftarrow[]{}", r"\xleftarrow[#?]{#?}"),
        (
            r"overset{}{\underset{}{}}",
            r"\overset{#?}{\underset{#?}{#?}}",
        ),
        (r"overset{}{\overline{}}", r"\overset{#?}{\overline{#?}}"),
        (
            r"underset{}{\underline{}}",
            r"\underset{#?}{\underline{#?}}",
        ),
        ("mathord", r"\mathord{#?}"),
        ("enclose{longdiv}{}", r"\enclose{longdiv}{#?}"),
        ("enclose{roundedbox}{}", r"\enclose{roundedbox}{#?}"),
        (
            "enclose{horizontalstrike}{}",
            r"\enclose{horizontalstrike}{#?}",
        ),
        ("operatorname", r"\operatorname{#?}"),
        ("hspace", r"\hspace{#?}"),
        ("textstyle", r"{\textstyle #?}"),
        ("displaystyle", r"{\displaystyle #?}"),
    ] {
        assert_eq!(
            by_name.get(name).copied(),
            Some(expected_source),
            "unexpected recipe for `{name}`"
        );
    }

    for operator in [
        "int",
        "iint",
        "iiint",
        "oint",
        "oiint",
        "oiiint",
        "varointclockwise",
        "ointctrclockwise",
        "sum",
        "prod",
        "coprod",
        "bigcup",
        "bigcap",
        "bigwedge",
        "bigvee",
        "bigotimes",
        "bigoplus",
        "bigodot",
    ] {
        for (suffix, expected_tag) in [
            ("_{}", "munder"),
            ("_{}^{}", "munderover"),
            (r"\nolimits_{}", "msub"),
            (r"\nolimits_{}^{}", "msubsup"),
        ] {
            let name = format!("{operator}{suffix}");
            let expected_source = match suffix {
                "_{}" => format!("\\{operator}_{{#?}}"),
                "_{}^{}" => format!("\\{operator}_{{#?}}^{{#?}}"),
                r"\nolimits_{}" => format!("\\{operator}\\nolimits_{{#?}}"),
                _ => format!("\\{operator}\\nolimits_{{#?}}^{{#?}}"),
            };
            let source = by_name
                .get(name.as_str())
                .copied()
                .unwrap_or_else(|| panic!("missing `{name}` from catalog::COMMANDS"));
            assert_eq!(source, expected_source);
            let parsed = template(source)
                .unwrap_or_else(|err| panic!("template for `{name}` failed: {err}"));
            assert_eq!(parsed.tag, expected_tag, "`{name}`");
        }
    }
}

#[test]
fn contextual_commands_are_exported_and_disjoint_from_standalone_commands() {
    let standalone: std::collections::HashSet<&str> =
        COMMANDS.iter().map(|&(name, _, _)| name).collect();
    let expected = [
        ("limits", r"\limits"),
        ("nolimits", r"\nolimits"),
        ("right", r"\right"),
        ("middle", r"\middle"),
    ];
    assert_eq!(CONTEXTUAL_COMMANDS.len(), expected.len());
    for (expected_name, expected_source) in expected {
        let entry = CONTEXTUAL_COMMANDS
            .iter()
            .find(|&&(name, _, _)| name == expected_name)
            .unwrap_or_else(|| panic!("missing contextual command `{expected_name}`"));
        assert!(
            !entry.1.trim().is_empty(),
            "empty label for `{expected_name}`"
        );
        assert_eq!(entry.2, expected_source);
        assert!(
            !standalone.contains(expected_name),
            "contextual command `{expected_name}` must not appear in standalone COMMANDS"
        );
    }
}

#[test]
fn standardized_recipes_parse_and_preserve_template_structure() {
    let (full_box, &(_, _, full_box_artwork_key)) = ENTRIES
        .iter()
        .zip(PALETTE)
        .find(|(entry, _)| entry.id == "Boxes-box")
        .unwrap();
    assert_eq!(full_box.source, r"\boxed{#?}");
    assert_eq!(full_box_artwork_key, r"\enclose{box}{#?}");
    assert_eq!(tooltip_source(full_box_artwork_key), full_box.source);
    for (source, legacy_source) in [
        (full_box.source, full_box_artwork_key),
        (r"{\textstyle #?}", r"\textstyle{#?}"),
        (r"{\displaystyle #?}", r"\displaystyle{#?}"),
    ] {
        assert_eq!(template(source).unwrap(), template(legacy_source).unwrap());
        let preview = preview_template(source).unwrap();
        assert!(find_node(&preview, &|node| node.text == "□").is_some());
    }

    let operator = template(r"\operatorname{#?}").unwrap();
    assert_eq!(operator.tag, "mi");
    assert!(operator.text.is_empty());
    let space = template(r"\hspace{#?}").unwrap();
    assert_eq!(space.tag, "mspace");
    assert_eq!(space.attr("width"), Some("1em"));
}

#[test]
fn tikz_math_catalog_has_verified_provenance_and_arity_in_inventory_order() {
    use LatexOrigin::{Ams, CompatMacro, Core, CtanPackage};

    let compile_only = "Alpha Beta Chi Epsilon Eta Iota Kappa Mu Nu Omicron Rho Tau Zeta omicron";
    let shortcuts = "matrix pmatrix bmatrix vmatrix Vmatrix Bmatrix cases aligned system \
        systembracket";
    let non_core = [
        (
            Ams,
            "Box backepsilon backprime backsim because binom boldsymbol boxed curvearrowleft \
            curvearrowright dbinom ddddot dddot dfrac digamma fallingdotseq genfrac iff iiint \
            iint implies leftrightarrows leftrightharpoons leqslant lVert lvert lozenge mathbb \
            mathfrak measuredangle medspace mho mod negthinspace nexists ngeq nleq nsubseteq \
            nsupseteq operatorname overleftrightarrow overset rightleftarrows risingdotseq \
            rVert rvert smallsetminus sphericalangle square subsetneq supsetneq tbinom text \
            tfrac therefore thickspace thinspace triangle triangleq underleftarrow \
            underleftrightarrow underrightarrow underset varTheta varUpsilon varkappa \
            varnothing xleftarrow xrightarrow",
        ),
        (
            CompatMacro,
            "Digamma atopfrac carriagereturn dprime enclose estimates lambdabar neswarrow \
            notni nsubset nwsearrow oiiint overaccent overgroup overleftharpoon overparen \
            overrightharpoon parallelogram rectangle smallcirc trprime tsfrac underbreve \
            undercheck underddddot underdddot underddot underdot undergroup underhat \
            underleftharpoon underparen underring underrightharpoon",
        ),
        (CtanPackage("cancel"), "cancel bcancel xcancel"),
        (
            CtanPackage("mathtools"),
            "prescript overbracket underbracket",
        ),
        (CtanPackage("xfrac"), "sfrac"),
        (CtanPackage("mathrsfs"), "mathscr"),
        (CtanPackage("stmaryrd"), "llbracket rrbracket"),
        (
            CtanPackage("esint"),
            "oiint ointclockwise ointctrclockwise varointclockwise",
        ),
        (CtanPackage("yhmath"), "wideparen"),
        (CtanPackage("mathdots"), "iddots"),
        (CtanPackage("accents"), "underaccent undertilde"),
        (CtanPackage("gensymb"), "degree"),
    ];
    let mut expected_non_core: HashMap<_, _> = non_core
        .into_iter()
        .flat_map(|(origin, names)| {
            names
                .split_ascii_whitespace()
                .map(move |name| (name, origin))
        })
        .collect();
    let mut compile_only: HashSet<_> = compile_only.split_ascii_whitespace().collect();
    let mut shortcuts: HashSet<_> = shortcuts.split_ascii_whitespace().collect();
    let mut seen = HashSet::new();
    let mut actual = tikz_math_commands().iter();
    let inventory = SYMBOLS.iter().map(|symbol| (symbol.name, "")).chain(
        COMMANDS
            .iter()
            .chain(CONTEXTUAL_COMMANDS)
            .map(|&(name, _, source)| (name, source)),
    );
    for (name, source) in inventory.filter(|&(name, _)| seen.insert(name)) {
        if !name.bytes().all(|byte| byte.is_ascii_alphabetic()) || shortcuts.remove(name) {
            assert_eq!(command_origin(name), None, "{name}");
            continue;
        }
        if let Some(&(package, _)) = package_signatures(name).first() {
            assert_eq!(command_origin(name), Some(CtanPackage(package)), "{name}");
            continue;
        }
        if compile_only.remove(name) {
            assert_eq!(command_origin(name), Some(CompatMacro), "{name}");
            continue;
        }
        let origin = expected_non_core.remove(name).unwrap_or(Core);
        let arg_suffix = match name {
            "displaystyle" | "textstyle" | "genfrac" => None,
            "mod" => Some("{}"),
            "enclose" => Some("{}{}"),
            _ => match source.matches("#?").count() {
                0 => None,
                1 => Some("{}"),
                2 => Some("{}{}"),
                3 => Some("{}{}{}"),
                count => panic!("unexpected slot count {count} for {name}"),
            },
        };
        assert_eq!(command_origin(name), Some(origin), "{name}");
        assert_eq!(
            actual.next(),
            Some(&TikzMathCommand {
                name,
                origin,
                arg_suffix
            }),
            "{name}"
        );
    }
    assert_eq!(actual.next(), None);
    assert!(compile_only.is_empty(), "{compile_only:?}");
    assert!(shortcuts.is_empty(), "{shortcuts:?}");
    assert!(expected_non_core.is_empty(), "{expected_non_core:?}");
    for name in ["", r"\frac", "unknown", "α"] {
        assert_eq!(command_origin(name), None, "{name}");
    }
}

#[test]
fn shared_package_metadata_keeps_origins_and_distinct_frames() {
    for (name, source) in [
        ("frac", r"\frac{#?}{#?}"),
        ("qty", r"\qty{#?}{#?}"),
        ("SI", r"\SI{#?}{#?}"),
        ("vb*", r"\vb*{#?}"),
        ("pdv{}{}{}", r"\pdv{#?}{#?}{#?}"),
        ("braket{}", r"\braket{#?|#?}"),
    ] {
        assert!(
            COMMANDS
                .iter()
                .any(|entry| (entry.0, entry.2) == (name, source)),
            "{name}"
        );
    }
    assert!(UNIT_COMMANDS
        .iter()
        .all(|unit| unit.0 == "bar" || !COMMANDS.iter().any(|entry| entry.0 == unit.0)));

    for (name, provider) in [
        ("qty", "siunitx"),
        ("dv", "physics"),
        ("metre", "siunitx"),
        ("ce", "mhchem"),
    ] {
        assert_eq!(
            command_origin(name),
            Some(LatexOrigin::CtanPackage(provider))
        );
    }
    for (packages, expected) in [
        (vec!["braket".to_owned()], Some("{}")),
        (vec!["physics".to_owned()], Some("{}{}")),
        (vec!["braket".to_owned(), "physics".to_owned()], None),
    ] {
        let entries = package_math_commands(&packages);
        let frames: Vec<_> = entries
            .iter()
            .filter(|item| item.name == "braket")
            .map(|item| item.arg_suffix)
            .collect();
        assert_eq!(frames, [expected]);
    }
}
