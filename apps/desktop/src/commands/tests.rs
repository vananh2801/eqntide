use super::*;

#[test]
fn completion_keeps_all_prefix_matches_and_supported_control_symbols() {
    let shorter = suggestions("lef");
    assert!(shorter.len() > 8);
    for command in suggestions("left") {
        assert!(shorter
            .iter()
            .any(|candidate| candidate.name == command.name));
    }
    assert_eq!(suggestions("").len(), {
        let names: std::collections::HashSet<_> =
            COMMANDS.iter().copied().map(|(name, _, _)| name).collect();
        names.len()
    });
    for name in [
        ",",
        ":",
        ";",
        "!",
        "thinspace",
        "medspace",
        "thickspace",
        "negthinspace",
        "digamma",
        "clubsuit",
        "Vert",
        "underhat",
        "bigsqcup",
    ] {
        let mut input = Input::opened();
        input.set_name_end(name);
        assert!(input.is_command_prefix(), "{name}");
        assert_eq!(suggestions(name)[0].name, name);
        assert!(palette::template(exact(name).unwrap().source).is_ok());
    }
    for expression in ["frac{1}{2}", r"left(x+1\right)"] {
        let mut input = Input::opened();
        input.set_name_end(expression);
        assert!(!input.is_command_prefix());
    }
    assert_eq!(suggestions("Alpha")[0].name, "Alpha");
    assert_eq!(suggestions("alpha")[0].name, "alpha");
}

#[test]
fn every_completion_is_an_insertable_template() {
    for &(name, _, source) in COMMANDS {
        assert!(palette::template(source).is_ok(), "{name}");
    }
    for prefix in [
        "lim",
        "infty",
        "rightarrow",
        "alpha",
        "frac",
        "dfrac",
        "mathscr",
        "mathrm",
        "mathbf",
        "mathit",
        "boldsymbol",
        "operatorname",
        "textstyle",
        "displaystyle",
    ] {
        assert_eq!(suggestions(prefix)[0].name, prefix);
        assert!(exact(prefix).is_some());
    }
    assert_eq!(suggestions("math")[0].name, "mathbb");
    assert!(suggestions("nosuchcommand").is_empty());

    let left_suggestions = suggestions("left");
    assert_eq!(left_suggestions[0].name, r"left( \right)");
    for expected in [
        r"left( \right)",
        r"left[ \right]",
        r"left\{ \right\}",
        r"left| \right|",
        r"left\Vert \right\Vert",
        r"left\langle \right\rangle",
        r"left\lfloor \right\rfloor",
        r"left\lceil \right\rceil",
        r"left\llbracket \right\rrbracket",
        "leftarrow",
    ] {
        assert!(
            left_suggestions.iter().any(|cmd| cmd.name == expected),
            "missing `{expected}` from \\left suggestions"
        );
    }
    assert_eq!(suggestions("left(")[0].name, r"left( \right)");
}

#[test]
fn text_completion_inserts_an_editable_text_token() {
    let command = suggestions("text")[0];
    assert_eq!(command.name, "text");
    assert_eq!(command.source, r"\text{#?}");

    let template = palette::template(command.source).unwrap();
    let mut editor = eqntide_editor::Editor::default();
    editor.insert_template(&template);
    editor.insert_text("5 cm");
    assert_eq!(editor.root().to_math_node().to_latex(), r"\text{5 cm}");
}

#[test]
fn input_cursor_edits_and_navigates_utf8_safely() {
    let mut input = Input::opened();
    assert!(input.needs_focus);
    assert!(input.needs_scroll);
    assert!(!input.backspace());

    for ch in "text{à}".chars() {
        input.insert_char(ch);
    }
    assert_eq!(input.name, "text{à}");
    assert_eq!(input.cursor, 7);

    input.move_left();
    input.insert_char('b');
    assert_eq!(input.name, "text{àb}");
    assert_eq!(input.cursor, 7);

    input.move_left();
    assert!(input.backspace());
    assert_eq!(input.name, "text{b}");
    assert_eq!(input.cursor, 5);

    input.move_home();
    assert_eq!(input.cursor, 0);
    assert!(input.backspace());
    assert_eq!(input.name, "text{b}");

    input.move_right();
    assert_eq!(input.cursor, 1);
    input.move_home();
    input.delete();
    assert_eq!(input.name, "ext{b}");
    input.move_end();
    assert_eq!(input.cursor, 6);
    input.delete();
    assert_eq!(input.name, "ext{b}");

    input.set_name_end("mathbb");
    assert_eq!(input.name, "mathbb");
    assert_eq!(input.cursor, 6);
    assert!(input.sync_cursor);
    assert!(input.needs_scroll);
}

#[test]
fn input_scroll_flag_tracks_open_and_edits_but_not_cursor_moves() {
    let mut input = Input::opened();
    assert!(input.needs_scroll);
    input.needs_scroll = false;

    input.insert_char('a');
    assert!(input.needs_scroll);
    input.needs_scroll = false;

    input.insert_char('b');
    assert!(input.needs_scroll);
    input.needs_scroll = false;

    input.move_left();
    assert!(!input.needs_scroll);
    input.move_right();
    assert!(!input.needs_scroll);
    input.move_home();
    assert!(!input.needs_scroll);
    input.move_end();
    assert!(!input.needs_scroll);

    // No-op backspace at cursor 0 or delete at end leaves needs_scroll false.
    input.move_home();
    assert!(input.backspace());
    assert!(!input.needs_scroll);
    input.move_end();
    input.delete();
    assert!(!input.needs_scroll);

    // Removing a character sets needs_scroll.
    assert!(input.backspace());
    assert!(input.needs_scroll);
    input.needs_scroll = false;

    input.move_home();
    input.delete();
    assert!(input.needs_scroll);
    input.needs_scroll = false;

    input.set_name_end("left");
    assert!(input.needs_scroll);
}

#[test]
fn desktop_validation_rejects_bare_incomplete_and_empty_argument_commands() {
    for invalid in [
        r"\text",
        r"\text ",
        r"\text{",
        r"\text{}",
        r"\text+",
        r"\mathbb",
        r"\mathbb{}",
        r"\mathbb{ }",
        r"\mathbb{R",
        r"\mathfrak",
        r"\mathfrak{}",
        r"\mathfrak{ }",
        r"\mathcal",
        r"\mathcal{}",
        r"\mathcal{ }",
        r"\mathscr",
        r"\mathscr{}",
        r"\mathscr{ }",
        r"\mathrm",
        r"\mathrm{}",
        r"\mathrm{ }",
        r"\mathbf",
        r"\mathbf{}",
        r"\mathbf{ }",
        r"\mathit",
        r"\mathit{}",
        r"\mathit{ }",
        r"\boldsymbol",
        r"\boldsymbol{}",
        r"\boldsymbol{ }",
        r"\operatorname",
        r"\operatorname{}",
        r"\operatorname{ }",
        r"\mathord",
        r"\mathord{}",
        r"\mathord{ }",
        r"\hspace",
        r"\hspace{}",
        r"\hspace{ }",
        r"\textstyle",
        r"\textstyle{}",
        r"\textstyle{ }",
        r"{\textstyle}",
        r"{\textstyle }",
        r"{\textstyle",
        r"\textstyle x",
        r"\displaystyle",
        r"\displaystyle{}",
        r"\displaystyle{ }",
        r"{\displaystyle}",
        r"{\displaystyle }",
        r"\enclose",
        r"\enclose{}",
        r"\enclose{box}",
        r"\enclose{box}{",
        r"\enclose{box}{}",
        r"\enclose{box}{ }",
        r"\enclose{}{x}",
        r"\frac{\mathbb{}}{2}",
        r"\left",
        r"\left(",
        r"\left( x",
        r"\left( \frac{1}{2}",
        r"\left( x \right",
        r"x \right)",
        r"{\left( x}",
    ] {
        let err =
            validate_desktop_latex(invalid).expect_err(&format!("expected error for `{invalid}`"));
        assert!(
            err.contains("Invalid LaTeX command"),
            "unexpected error for `{invalid}`: {err}"
        );
    }
}

#[test]
fn desktop_validation_allows_space_only_text_style_groups_and_complete_arguments() {
    for valid in [
        r"\text{ }",
        r"\text{5 cm }",
        r"\text{\alpha \{x\} }",
        r"\mathbb{R}",
        r"\mathbb{Z}",
        r"\mathbb{k}",
        r"\mathbb{R}^2",
        r"\mathcal{A}",
        r"\mathcal{L}",
        r"\mathcal{l}",
        r"\mathscr{A}",
        r"\mathscr{a}",
        r"\mathfrak{Ag}",
        r"\mathrm{H_2O}",
        r"\mathrm{m/s^2}",
        r"\mathbf{x^2}",
        r"\mathit{AB}",
        r"\boldsymbol{\alpha}",
        r"\operatorname{sgn}",
        r"\mathord{,}",
        r"\mathord{\times}",
        r"\hspace{1em}",
        r"\textstyle{x}",
        r"{\textstyle \frac{1}{2}}",
        r"{\displaystyle \sum_{i=1}^n i}",
        r"\enclose{box}{x+y}",
        r"\frac{1}{\sqrt{2}}",
    ] {
        assert!(
            validate_desktop_latex(valid).is_ok(),
            "expected `{valid}` to be valid, got {:?}",
            validate_desktop_latex(valid)
        );
    }
}

#[test]
fn desktop_validation_checks_specialized_math_font_alphabets() {
    for invalid in [
        r"\mathbb{1^2}",
        r"\mathbb{1}",
        r"\mathbb{a}",
        r"\mathbb{R^2}",
        r"\mathbb{R_0}",
        r"\mathbb{R Z}",
        r"\mathbb{R+1}",
        r"\mathbb{\alpha}",
        r"\mathcal{1}",
        r"\mathcal{a}",
        r"\mathcal{A^2}",
        r"\mathscr{1}",
        r"\mathscr{A^2}",
        r"\mathfrak{1+2}",
        r"\mathfrak{1}",
        r"\mathfrak{g_1}",
        r"\frac{\mathbb{1^2}}{2}",
        r"\mathbf{\mathbb{1^2}}",
    ] {
        let err = validate_desktop_latex(invalid)
            .expect_err(&format!("expected alphabet error for `{invalid}`"));
        assert!(
            err.contains("Invalid LaTeX command"),
            "unexpected message for `{invalid}`: {err}"
        );
    }
}

#[test]
fn desktop_validation_enforces_max_nesting_depth() {
    let valid_braces = format!("{}x{}", "{".repeat(MAX_DEPTH), "}".repeat(MAX_DEPTH));
    assert!(validate_desktop_latex(&valid_braces).is_ok());

    let deep_braces = format!(
        "{}x{}",
        "{".repeat(MAX_DEPTH + 1),
        "}".repeat(MAX_DEPTH + 1)
    );
    let brace_err = validate_desktop_latex(&deep_braces).unwrap_err();
    assert!(brace_err.contains("nesting depth"), "got: {brace_err}");

    let extreme_braces = format!("{}x{}", "{".repeat(4_096), "}".repeat(4_096));
    assert!(validate_desktop_latex(&extreme_braces).is_err());

    let deep_left = format!(
        "{}x{}",
        r"\left(".repeat(MAX_DEPTH + 1),
        r"\right)".repeat(MAX_DEPTH + 1)
    );
    let left_err = validate_desktop_latex(&deep_left).unwrap_err();
    assert!(left_err.contains("nesting depth"), "got: {left_err}");

    let deep_env = format!(
        "{}x{}",
        r"\begin{pmatrix}".repeat(MAX_DEPTH + 1),
        r"\end{pmatrix}".repeat(MAX_DEPTH + 1)
    );
    let env_err = validate_desktop_latex(&deep_env).unwrap_err();
    assert!(env_err.contains("nesting depth"), "got: {env_err}");
}

#[test]
fn standalone_validation_bounds_independent_script_chains() {
    for operators in ["^", "_", "^_"] {
        let mut chain = String::from("x");
        for operator in operators.chars().cycle().take(MAX_DEPTH) {
            chain.push(operator);
            chain.push_str("12.5");
        }
        assert!(validate_desktop_latex(&format!("{chain} + {chain}")).is_ok());
        assert!(validate_desktop_latex(&format!("{chain}^2")).is_err());
    }

    // Nested braced scripts (`x^{x^{...}}`) at depth 64 vs 65.
    let braced_64 = format!(
        "{}{}",
        "x^{".repeat(MAX_DEPTH),
        "x".to_owned() + &"}".repeat(MAX_DEPTH)
    );
    assert!(validate_desktop_latex(&braced_64).is_ok());
    let braced_65 = format!(
        "{}{}",
        "x^{".repeat(MAX_DEPTH + 1),
        "x".to_owned() + &"}".repeat(MAX_DEPTH + 1)
    );
    assert!(validate_desktop_latex(&braced_65).is_err());

    // Mixed unbraced + braced script chains accumulate total depth rather than resetting at `{`.
    let outer_prefix = format!("x{}", "^2".repeat(32));
    let inner_ok = format!("x{}", "_1".repeat(31));
    let mixed_64 = format!("{outer_prefix}^{{{inner_ok}}}");
    assert!(validate_desktop_latex(&mixed_64).is_ok());

    let inner_overflow = format!("x{}", "_1".repeat(32));
    let mixed_65 = format!("{outer_prefix}^{{{inner_overflow}}}");
    assert!(validate_desktop_latex(&mixed_65).is_err());

    // Chained command-argument scripts (`x^\frac{1}{2}^\frac{1}{2}...`) also respect MAX_DEPTH.
    let frac_64 = format!("x{}", r"^\frac{1}{2}".repeat(MAX_DEPTH));
    assert!(validate_desktop_latex(&frac_64).is_ok());
    let frac_65 = format!("x{}", r"^\frac{1}{2}".repeat(MAX_DEPTH + 1));
    assert!(validate_desktop_latex(&frac_65).is_err());
}

#[test]
fn active_command_token_extracts_leading_nested_and_source_tokens() {
    assert_eq!(
        active_command_token("", 0, true),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 0,
            replace_end_byte: 0,
            prefix: String::new(),
            is_leading: true,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(active_command_token("", 0, false), None);
    assert_eq!(active_command_token("fra", 3, false), None);

    assert_eq!(
        active_command_token("fra", 3, true),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 3,
            replace_end_byte: 3,
            prefix: "fra".into(),
            is_leading: true,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"x + \fra", 8, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 4,
            end_byte: 8,
            replace_end_byte: 8,
            prefix: "fra".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"x + \", 5, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 4,
            end_byte: 5,
            replace_end_byte: 5,
            prefix: String::new(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );

    // Nested tokens inside Canvas buffers and LaTeX source are non-leading.
    assert_eq!(
        active_command_token(r"lim_{x \t", 9, true),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 7,
            end_byte: 9,
            replace_end_byte: 9,
            prefix: "t".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\frac{\al", 9, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 6,
            end_byte: 9,
            replace_end_byte: 9,
            prefix: "al".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );

    // Double-backslash row breaks are skipped while trailing single backslashes match.
    assert_eq!(active_command_token(r"\\", 2, false), None);
    assert_eq!(active_command_token(r"\\alpha", 7, false), None);
    assert_eq!(active_command_token(r"a \\", 4, false), None);
    assert_eq!(
        active_command_token(r"a \\ \al", 8, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 5,
            end_byte: 8,
            replace_end_byte: 8,
            prefix: "al".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"a \\\", 5, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 4,
            end_byte: 5,
            replace_end_byte: 5,
            prefix: String::new(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );

    // Supported control symbols and punctuation/brace command prefixes match.
    for symbol in [",", ":", ";", "!"] {
        assert_eq!(
            active_command_token(symbol, 1, true),
            Some(ActiveToken {
                in_unit: false,
                start_byte: 0,
                end_byte: 1,
                replace_end_byte: 1,
                prefix: symbol.into(),
                is_leading: true,
                trailing_context: TrailingContext::None,
            })
        );
        let source = format!(r"x \{symbol}");
        assert_eq!(
            active_command_token(&source, 4, false),
            Some(ActiveToken {
                in_unit: false,
                start_byte: 2,
                end_byte: 4,
                replace_end_byte: 4,
                prefix: symbol.into(),
                is_leading: false,
                trailing_context: TrailingContext::None,
            })
        );
    }

    assert_eq!(
        active_command_token(r"\left(", 6, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 6,
            replace_end_byte: 6,
            prefix: "left(".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\left\{", 7, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 7,
            replace_end_byte: 7,
            prefix: r"left\{".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\left\V", 7, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 7,
            replace_end_byte: 7,
            prefix: r"left\V".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    for (input_text, expected_prefix) in [
        (r"\sqrt[", "sqrt["),
        (r"\begin{pm", "begin{pm"),
        (r"\mathbb{R", "mathbb{R"),
        (r"\int_{", "int_{"),
    ] {
        assert_eq!(
            active_command_token(input_text, input_text.chars().count(), false),
            Some(ActiveToken {
                in_unit: false,
                start_byte: 0,
                end_byte: input_text.len(),
                replace_end_byte: input_text.len(),
                prefix: expected_prefix.into(),
                is_leading: false,
                trailing_context: TrailingContext::None,
            })
        );
    }

    // Non-token positions and invalid prefixes return None.
    assert_eq!(active_command_token(r"frac{1}{2}", 6, true), None);
    assert_eq!(active_command_token(r"frac{1}{2}", 10, true), None);
    assert_eq!(active_command_token(r"\frac{1}{2}", 6, false), None);
    assert_eq!(active_command_token(r"\frac{1}{2}", 7, false), None);
    assert_eq!(active_command_token(r"\alpha1", 7, false), None);
    assert_eq!(active_command_token(" ", 1, true), None);

    // UTF-8 char offset converts cleanly to byte offsets.
    assert_eq!(
        active_command_token(r"α + \fra", 8, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 5,
            end_byte: 9,
            replace_end_byte: 9,
            prefix: "fra".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
}

#[test]
fn active_command_token_extends_replace_end_byte_only_for_alphabetic_control_words() {
    assert_eq!(
        active_command_token(r"\tok", 3, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 3,
            replace_end_byte: 4,
            prefix: "to".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token("tok", 2, true),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 2,
            replace_end_byte: 3,
            prefix: "to".into(),
            is_leading: true,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\frac", 1, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 1,
            replace_end_byte: 5,
            prefix: String::new(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\int_0^1", 3, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 3,
            replace_end_byte: 4,
            prefix: "in".into(),
            is_leading: false,
            trailing_context: TrailingContext::NonEmptyScripts,
        })
    );
    assert_eq!(
        active_command_token(r"\frac{1}{2}", 4, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 4,
            replace_end_byte: 5,
            prefix: "fra".into(),
            is_leading: false,
            trailing_context: TrailingContext::NonEmptyDelimiters,
        })
    );
    // Non-alphabetic prefixes keep replace_end_byte == end_byte so argument chars stay intact.
    assert_eq!(
        active_command_token(r"\left(x", 6, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 6,
            replace_end_byte: 6,
            prefix: "left(".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\,x", 2, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 2,
            replace_end_byte: 2,
            prefix: ",".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\int_{x", 6, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 6,
            replace_end_byte: 6,
            prefix: "int_{".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
}

#[test]
fn expand_snippet_strips_markers_collapses_empty_wrappers_and_places_caret() {
    assert_eq!(
        expand_snippet(r"\frac{#?}{#?}", false),
        SnippetExpansion {
            text: r"\frac{}{}".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet(r"\frac{#?}{#?}", true),
        SnippetExpansion {
            text: "frac{}{}".into(),
            cursor_char_offset: 5,
        }
    );
    assert_eq!(
        expand_snippet(r"\frac{ #? }{ #? }", false),
        SnippetExpansion {
            text: r"\frac{}{}".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet(r"\sqrt[ #? ]{ #? }", true),
        SnippetExpansion {
            text: "sqrt[]{}".into(),
            cursor_char_offset: 5,
        }
    );
    assert_eq!(
        expand_snippet(r"\left( #? \right)", false),
        SnippetExpansion {
            text: r"\left(  \right)".into(),
            cursor_char_offset: 7,
        }
    );
    assert_eq!(
        expand_snippet(r"\left( #? \right)", true),
        SnippetExpansion {
            text: r"left(  \right)".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet(r"\left\{ #? \right\}", false),
        SnippetExpansion {
            text: r"\left\{  \right\}".into(),
            cursor_char_offset: 8,
        }
    );
    assert_eq!(
        expand_snippet(r"\lim_{#? \rightarrow #?}", false),
        SnippetExpansion {
            text: r"\lim_{ \rightarrow }".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet(r"\begin{pmatrix} #? & #? \\ #? & #? \end{pmatrix}", false),
        SnippetExpansion {
            text: r"\begin{pmatrix}  &  \\  &  \end{pmatrix}".into(),
            cursor_char_offset: 16,
        }
    );
    assert_eq!(
        expand_snippet(r"\alpha", false),
        SnippetExpansion {
            text: r"\alpha".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet(r"\alpha", true),
        SnippetExpansion {
            text: "alpha".into(),
            cursor_char_offset: 5,
        }
    );
    assert_eq!(
        expand_snippet(r"\,", true),
        SnippetExpansion {
            text: ",".into(),
            cursor_char_offset: 1,
        }
    );

    // Input::apply_snippet replaces leading and nested tokens accurately.
    let mut input = Input::opened();
    input.set_name_end("fra");
    let leading = input.active_token().unwrap();
    input.apply_snippet(&leading, exact("frac").unwrap());
    assert_eq!(input.name, "frac{}{}");
    assert_eq!(input.cursor, 5);
    assert!(!input.suggestions_open);

    input.set_name_end(r"lim_{x \t");
    let nested = input.active_token().unwrap();
    assert!(!nested.is_leading);
    input.apply_snippet(&nested, exact("to").unwrap());
    assert_eq!(input.name, r"lim_{x \rightarrow");
    assert_eq!(input.cursor, 18);
    assert!(!input.suggestions_open);

    // Mid-word Input::apply_snippet replaces trailing ASCII letters and preserves `{1}{2}`.
    input.set_name_end("tok");
    input.cursor = 2;
    let mid_word = input.active_token().unwrap();
    input.apply_snippet(&mid_word, exact("top").unwrap());
    assert_eq!(input.name, "top");
    assert_eq!(input.cursor, 3);

    input.set_name_end("frac{1}{2}");
    input.cursor = 0;
    let leading_with_args = input.active_token().unwrap();
    input.apply_snippet(&leading_with_args, exact("dfrac").unwrap());
    assert_eq!(input.name, "dfrac{1}{2}");
    assert_eq!(input.cursor, 5);
}

#[test]
fn expand_snippet_for_replace_preserves_existing_braces_and_brackets() {
    assert_eq!(
        expand_snippet_for_replace(r"\dfrac{#?}{#?}", false, "{1}{2}"),
        SnippetExpansion {
            text: r"\dfrac".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet_for_replace(r"\dfrac{#?}{#?}", true, "{1}{2}"),
        SnippetExpansion {
            text: "dfrac".into(),
            cursor_char_offset: 5,
        }
    );
    assert_eq!(
        expand_snippet_for_replace(r"\sqrt[#?]{#?}", false, "[3]{x}"),
        SnippetExpansion {
            text: r"\sqrt".into(),
            cursor_char_offset: 5,
        }
    );
    // Without a matching trailing `{` or `[`, the full snippet is preserved.
    assert_eq!(
        expand_snippet_for_replace(r"\dfrac{#?}{#?}", false, ""),
        SnippetExpansion {
            text: r"\dfrac{}{}".into(),
            cursor_char_offset: 7,
        }
    );
    assert_eq!(
        expand_snippet_for_replace(r"\dfrac{#?}{#?}", false, " + x"),
        SnippetExpansion {
            text: r"\dfrac{}{}".into(),
            cursor_char_offset: 7,
        }
    );
    assert_eq!(
        expand_snippet_for_replace(r"\sqrt[#?]{#?}", false, "{x}"),
        SnippetExpansion {
            text: r"\sqrt[]{}".into(),
            cursor_char_offset: 6,
        }
    );
    assert_eq!(
        expand_snippet_for_replace(r"\left( #? \right)", false, "{x}"),
        SnippetExpansion {
            text: r"\left(  \right)".into(),
            cursor_char_offset: 7,
        }
    );
}

#[test]
fn match_empty_structural_template_handles_structural_vs_argument_requiring_commands() {
    for structural in [
        "frac",
        "frac{}{}",
        "sqrt",
        "sqrt{}",
        "sqrt[]{}",
        "widehat",
        "widehat{}",
        "vec",
        "vec{}",
        "boxed",
        "boxed{}",
        "overset",
        "overset{}{}",
        "overset{}{\\underset{}{}}",
        "overset{}{\\overline{}}",
        "underset{}{\\underline{}}",
        "overbrace{}^{}",
        "underbrace{}_{}",
        "xrightarrow[]{}",
        "xleftarrow[]{}",
        "pmatrix",
        "cases",
        "begin{pmatrix}",
        "begin{aligned}",
        "begin{cases}",
        "begin{array}{l}",
        r"begin{pmatrix}  &  \\  &  \end{pmatrix}",
        r"begin{cases}  &  \\  &  \end{cases}",
        r"begin{array}{l}  \\  \end{array}",
        "int_{}",
        "int_{}^{}",
        r"int\nolimits_{}",
        r"int\nolimits_{}^{}",
        "sum_{}^{}",
        r"lim_{ \rightarrow }",
        "min_{}",
        "max_{}",
        r"left( \right)",
        r"left(  \right)",
        r"left\{  \right\}",
    ] {
        assert!(
            match_empty_structural_template(structural).is_some(),
            "expected structural match for `{structural}`"
        );
    }

    for non_structural in [
        "",
        "alpha",
        "int",
        "frac{1}{2}",
        "sqrt{x}",
        "text",
        "text{}",
        "mathbb",
        "mathbb{}",
        "mathfrak",
        "mathfrak{}",
        "mathcal",
        "mathcal{}",
        "mathscr",
        "mathscr{}",
        "mathrm",
        "mathrm{}",
        "mathbf",
        "mathbf{}",
        "mathit",
        "mathit{}",
        "boldsymbol",
        "boldsymbol{}",
        "operatorname",
        "operatorname{}",
        "mathord",
        "mathord{}",
        "hspace",
        "hspace{}",
        "textstyle",
        "textstyle{}",
        "displaystyle",
        "displaystyle{}",
        "enclose",
        "enclose{box}{}",
        "enclose{longdiv}{}",
        "enclose{roundedbox}{}",
        "enclose{horizontalstrike}{}",
        "mathbb{R}",
        "mathbb{C}",
    ] {
        assert!(
            match_empty_structural_template(non_structural).is_none(),
            "unexpected structural match for `{non_structural}`"
        );
    }
}

#[test]
fn empty_placeholder_slot_navigation_wraps_and_skips_escaped_or_non_empty() {
    let source = r"\sqrt[]{} + \frac{1}{}";
    assert_eq!(find_empty_placeholder_slots(source), vec![6, 8, 21]);
    assert_eq!(next_empty_placeholder(source, 0), Some(6));
    assert_eq!(next_empty_placeholder(source, 6), Some(8));
    assert_eq!(next_empty_placeholder(source, 8), Some(21));
    assert_eq!(next_empty_placeholder(source, 21), Some(6));

    assert_eq!(previous_empty_placeholder(source, 0), Some(21));
    assert_eq!(previous_empty_placeholder(source, 6), Some(21));
    assert_eq!(previous_empty_placeholder(source, 21), Some(8));
    assert_eq!(previous_empty_placeholder(source, 8), Some(6));

    // Escaped delimiters and non-empty groups (including `\text{ }`) are ignored.
    let no_slots = r"\{\} + \[\] + \{} + [\] + {\} + \text{ } + \frac{1}{2}";
    assert!(find_empty_placeholder_slots(no_slots).is_empty());
    assert_eq!(next_empty_placeholder(no_slots, 3), None);
    assert_eq!(previous_empty_placeholder(no_slots, 3), None);

    // A `\\` row break before `{}` leaves `{}` unescaped, and UTF-8 indices are char-based.
    assert_eq!(find_empty_placeholder_slots(r"\\{}"), vec![3]);
    assert_eq!(find_empty_placeholder_slots("α + [] + {}"), vec![5, 10]);
}

#[test]
fn suggestions_for_context_gates_contextual_commands_and_preserves_ranking() {
    for (prefix, contextual_name) in [
        ("lim", "limits"),
        ("nol", "nolimits"),
        ("rig", "right"),
        ("mid", "middle"),
    ] {
        let standalone = suggestions_for_context(prefix, false);
        assert_eq!(
            standalone,
            suggestions(prefix),
            "suggestions({prefix}) should match standalone suggestions_for_context"
        );
        assert!(
            !standalone.iter().any(|cmd| cmd.name == contextual_name),
            "standalone suggestions for `{prefix}` must exclude `{contextual_name}`"
        );

        let contextual = suggestions_for_context(prefix, true);
        assert!(
            contextual.iter().any(|cmd| cmd.name == contextual_name),
            "contextual suggestions for `{prefix}` must include `{contextual_name}`"
        );
    }

    assert_eq!(suggestions_for_context("lim", true)[0].name, "lim");
    assert_eq!(suggestions_for_context("limits", true)[0].name, "limits");
    assert_eq!(suggestions_for_context("right", true)[0].name, "right");
    assert_eq!(
        suggestions_for_context("left", true)[0].name,
        r"left( \right)"
    );

    let all_contextual = suggestions_for_context("", true);
    for expected in ["limits", "nolimits", "right", "middle"] {
        assert!(
            all_contextual.iter().any(|cmd| cmd.name == expected),
            "missing `{expected}` in contextual empty-prefix suggestions"
        );
    }
}

#[test]
fn empty_trailing_template_frames_replace_entire_frame() {
    let apply_source_replace = |text: &str, cursor: usize, command_name: &str| -> (String, usize) {
        let token = active_command_token(text, cursor, false).expect("expected active token");
        let cmd = exact(command_name).expect("expected command");
        let expansion =
            expand_snippet_for_replace(cmd.source, false, &text[token.replace_end_byte..]);
        let mut updated = text.to_owned();
        let prefix_chars = updated[..token.start_byte].chars().count();
        updated.replace_range(token.start_byte..token.replace_end_byte, &expansion.text);
        (updated, prefix_chars + expansion.cursor_char_offset)
    };

    // Longest empty frame wins and resets trailing_context to None.
    assert_eq!(
        active_command_token(r"\int_{}^{}", 4, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 4,
            replace_end_byte: 10,
            prefix: "int".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\sqrt[]{}", 6, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 6,
            replace_end_byte: 9,
            prefix: "sqrt[".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\int\nolimits_{}^{}", 4, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 4,
            replace_end_byte: 19,
            prefix: "int".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\left(  \right)", 4, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 4,
            replace_end_byte: 15,
            prefix: "lef".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\lim_{ \rightarrow }", 4, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 4,
            replace_end_byte: 20,
            prefix: "lim".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    assert_eq!(
        active_command_token(r"\begin{pmatrix}  &  \\  &  \end{pmatrix}", 4, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 4,
            replace_end_byte: 40,
            prefix: "beg".into(),
            is_leading: false,
            trailing_context: TrailingContext::None,
        })
    );
    // Partial empty script prefix in `\int_{}^{2}` must not match `\int_{}` as an empty frame.
    assert_eq!(
        active_command_token(r"\int_{}^{2}", 3, false),
        Some(ActiveToken {
            in_unit: false,
            start_byte: 0,
            end_byte: 3,
            replace_end_byte: 4,
            prefix: "in".into(),
            is_leading: false,
            trailing_context: TrailingContext::NonEmptyScripts,
        })
    );

    assert_eq!(
        apply_source_replace(r"\int_{}^{}", 4, "int_{}"),
        (r"\int_{}".into(), 6)
    );
    assert_eq!(
        apply_source_replace(r"\int_{}^{}", 6, "int_{}"),
        (r"\int_{}".into(), 6)
    );
    assert_eq!(
        apply_source_replace(r"\int_{}^{}", 4, "int"),
        (r"\int".into(), 4)
    );
    assert_eq!(
        apply_source_replace(r"\int_{}^{}", 4, r"int\nolimits_{}^{}"),
        (r"\int\nolimits_{}^{}".into(), 15)
    );
    assert_eq!(
        apply_source_replace(r"\sqrt[]{}", 6, "sqrt"),
        (r"\sqrt{}".into(), 6)
    );
    assert_eq!(
        apply_source_replace(r"\frac{}{}", 4, "sqrt"),
        (r"\sqrt{}".into(), 6)
    );

    // Canvas leading implicit-backslash empty frames also replace cleanly via Input::apply_snippet.
    let mut input = Input::opened();
    input.set_name_end("int_{}^{}");
    input.cursor = 5;
    let canvas_tok = input.active_token().unwrap();
    assert_eq!(canvas_tok.replace_end_byte, 9);
    assert_eq!(canvas_tok.trailing_context, TrailingContext::None);
    input.apply_snippet(&canvas_tok, exact("int_{}").unwrap());
    assert_eq!(input.name, "int_{}");
    assert_eq!(input.cursor, 5);
}

#[test]
fn suggestions_for_token_filters_non_empty_scripts_and_delimiters() {
    // Non-empty bounds (`\i|nt_{1}^{2}`, `\in|t_{1}^{2}`, `\int|_{1}^{2}`, `\su|m_{i=1}^{n}`): hide bound templates.
    for (text, cursor, kept, hidden) in [
        (
            r"\int_{1}^{2}",
            2,
            &["int", "iint", "iiint", "infty"][..],
            &[
                "int_{}",
                "int_{}^{}",
                r"int\nolimits_{}",
                r"int\nolimits_{}^{}",
            ][..],
        ),
        (
            r"\int_{1}^{2}",
            3,
            &["int", "infty"][..],
            &[
                "int_{}",
                "int_{}^{}",
                r"int\nolimits_{}",
                r"int\nolimits_{}^{}",
            ][..],
        ),
        (
            r"\int_{1}^{2}",
            4,
            &["int"][..],
            &[
                "int_{}",
                "int_{}^{}",
                r"int\nolimits_{}",
                r"int\nolimits_{}^{}",
            ][..],
        ),
        (
            r"\sum_{i=1}^{n}",
            3,
            &["sum", "sup"][..],
            &[
                "sum_{}",
                "sum_{}^{}",
                r"sum\nolimits_{}",
                r"sum\nolimits_{}^{}",
            ][..],
        ),
        (
            r"\lim_{x \to 0}",
            3,
            &["lim", "limsup", "liminf"][..],
            &[r"lim_{ \rightarrow }"][..],
        ),
        (r"\min_{x}", 3, &["min"][..], &["min_{}"][..]),
        (
            r"\overbrace^{x}",
            5,
            &["overbrace"][..],
            &["overbrace{}^{}", "overbracket{}^{}"][..],
        ),
    ] {
        let token = active_command_token(text, cursor, false).unwrap();
        assert_eq!(
            token.trailing_context,
            TrailingContext::NonEmptyScripts,
            "{text}"
        );
        let cmds = suggestions_for_token(&token, false);
        for name in kept {
            assert!(
                cmds.iter().any(|cmd| cmd.name == *name),
                "expected `{name}` to remain for `{text}`"
            );
        }
        for name in hidden {
            assert!(
                !cmds.iter().any(|cmd| cmd.name == *name),
                "expected `{name}` to be hidden for `{text}`"
            );
        }
    }

    // Caret inside filled subscript `\int_{1|}^{2}` returns None.
    assert_eq!(active_command_token(r"\int_{1}^{2}", 7, false), None);

    // Replacing `\in|t_{1}^{2}` with `\iint` keeps `_{1}^{2}` intact, and defense-in-depth omits duplicate scripts.
    let int_tok = active_command_token(r"\int_{1}^{2}", 3, false).unwrap();
    let iint_exp = expand_snippet_for_replace(
        exact("iint").unwrap().source,
        false,
        &r"\int_{1}^{2}"[int_tok.replace_end_byte..],
    );
    assert_eq!(iint_exp.text, r"\iint");
    assert_eq!(
        expand_snippet_for_replace(r"\int_{#?}^{#?}", false, "_{1}^{2}"),
        SnippetExpansion {
            text: r"\int".into(),
            cursor_char_offset: 4,
        }
    );

    // Non-empty delimiters (`\fra|c{a}{b}`, `\sq|rt[3]{x}`, `\mathb|f{x}`): hide baked-in/multi-slot forms.
    for (text, cursor, kept, hidden) in [
        (r"\frac{a}{b}", 4, &["frac"][..], &[][..]),
        (
            r"\sqrt[3]{x}",
            3,
            &["sqrt", "square"][..],
            &["sqrt[]{}"][..],
        ),
        (
            r"\mathbf{x}",
            5,
            &["mathbb", "mathbf", "mathcal"][..],
            &[
                "mathbb{R}",
                "mathbb{Z}",
                "mathbb{N}",
                "mathbb{Q}",
                "mathbb{C}",
            ][..],
        ),
        (
            r"\mathbf{x}",
            6,
            &["mathbb", "mathbf"][..],
            &[
                "mathbb{R}",
                "mathbb{Z}",
                "mathbb{N}",
                "mathbb{Q}",
                "mathbb{C}",
            ][..],
        ),
        (
            r"\overbrace{x}",
            5,
            &["overbrace", "overline"][..],
            &["overbrace{}^{}", "overbracket{}^{}"][..],
        ),
        (
            r"\enclose{box}{x}",
            5,
            &["enclose"][..],
            &["enclose{longdiv}{}", "enclose{roundedbox}{}"][..],
        ),
    ] {
        let token = active_command_token(text, cursor, false).unwrap();
        assert_eq!(
            token.trailing_context,
            TrailingContext::NonEmptyDelimiters,
            "{text}"
        );
        let cmds = suggestions_for_token(&token, false);
        for name in kept {
            assert!(
                cmds.iter().any(|cmd| cmd.name == *name),
                "expected `{name}` to remain for `{text}`"
            );
        }
        for name in hidden {
            assert!(
                !cmds.iter().any(|cmd| cmd.name == *name),
                "expected `{name}` to be hidden for `{text}`"
            );
        }
    }

    // Replacing command word preserves existing `{a}{b}`, `[3]{x}`, and `{x}` (including `\sqrt` + `[3]{x}`).
    for (text, cursor, replacement, expected) in [
        (r"\frac{a}{b}", 4, "dfrac", r"\dfrac{a}{b}"),
        (r"\sqrt[3]{x}", 3, "sqrt", r"\sqrt[3]{x}"),
        (r"\mathbf{x}", 6, "mathbb", r"\mathbb{x}"),
    ] {
        let token = active_command_token(text, cursor, false).unwrap();
        let cmd = exact(replacement).unwrap();
        let exp = expand_snippet_for_replace(cmd.source, false, &text[token.replace_end_byte..]);
        let mut updated = text.to_owned();
        updated.replace_range(token.start_byte..token.replace_end_byte, &exp.text);
        assert_eq!(updated, expected);
    }
}

#[test]
fn multi_token_prefixes_do_not_hijack_nested_contextual_commands() {
    for (text, expected_prefix, expected_cmd) in [
        (r"\int\nol", "nol", "nolimits"),
        (r"\sum\nol", "nol", "nolimits"),
        (r"\left( \rig", "rig", "right"),
        (r"\left\langle \mid", "mid", "middle"),
        (r"\lim_{ \ri", "ri", "right"),
        (r"\overset{}{\ove", "ove", "overline"),
    ] {
        let token = active_command_token(text, text.chars().count(), false).unwrap();
        assert_eq!(token.prefix, expected_prefix, "{text}");
        assert!(!token.is_leading, "{text}");
        let cmds = suggestions_for_token(&token, true);
        assert!(
            cmds.iter().any(|cmd| cmd.name == expected_cmd),
            "expected `{expected_cmd}` for `{text}`"
        );
    }

    // `\int\noli|mits_{1}^{2}` replaces only `\nolimits`, preserving `\int` and `_{1}^{2}`.
    let noli_text = r"\int\nolimits_{1}^{2}";
    let noli_tok = active_command_token(noli_text, 9, false).unwrap();
    assert_eq!(noli_tok.prefix, "noli");
    assert_eq!(noli_tok.start_byte, 4);
    assert_eq!(noli_tok.replace_end_byte, 13);

    // Empty `\int\nolimits_{}^{}` frame still matches as a full frame from `0`.
    let empty_noli = r"\int\nolimits_{}^{}";
    for cursor in [4, 9] {
        let tok = active_command_token(empty_noli, cursor, false).unwrap();
        assert_eq!(tok.start_byte, 0, "cursor {cursor}");
        assert_eq!(tok.replace_end_byte, empty_noli.len(), "cursor {cursor}");
    }
}

#[test]
fn trailing_nolimits_and_limits_classify_as_non_empty_scripts_without_duplication() {
    for (text, cursor) in [
        (r"\int\nolimits_{1}^{2}", 3),
        (r"\int\nolimits_{1}^{2}", 4),
        (r"\int\limits_{1}^{2}", 4),
        (r"\int\nolimits", 4),
    ] {
        let token = active_command_token(text, cursor, false).unwrap();
        assert_eq!(
            token.trailing_context,
            TrailingContext::NonEmptyScripts,
            "{text}@{cursor}"
        );
        let cmds = suggestions_for_token(&token, true);
        assert!(cmds.iter().any(|cmd| cmd.name == "int"));
        assert!(!cmds.iter().any(|cmd| cmd.name == "int_{}"));
        assert!(!cmds.iter().any(|cmd| cmd.name == "int_{}^{}"));
        assert!(!cmds.iter().any(|cmd| cmd.name == r"int\nolimits_{}"));
        assert!(!cmds.iter().any(|cmd| cmd.name == r"int\nolimits_{}^{}"));

        let exp = expand_command_for_replace(
            exact("int").unwrap(),
            false,
            &text[token.replace_end_byte..],
        );
        assert_eq!(exp.text, r"\int");
    }

    assert_eq!(
        expand_snippet_for_replace(r"\int_{#?}^{#?}", false, r"\nolimits_{1}^{2}"),
        SnippetExpansion {
            text: r"\int".into(),
            cursor_char_offset: 4,
        }
    );
    assert_eq!(
        expand_snippet_for_replace(r"\int\nolimits_{#?}^{#?}", false, r"\limits_{1}^{2}"),
        SnippetExpansion {
            text: r"\int".into(),
            cursor_char_offset: 4,
        }
    );
}

#[test]
fn partially_filled_and_closed_frames_do_not_match_non_alphabetic_prefixes() {
    for (text, cursor) in [
        (r"\sqrt[]{x}", 6),
        (r"\sqrt[]{x}", 7),
        (r"\sqrt[]{x}", 8),
        (r"\int_{}^{2}", 5),
        (r"\int_{}^{2}", 6),
        (r"\int_{}^{2}", 7),
        (r"\int_{}^{2}", 9),
        (r"\int_{1}^{2}", 5),
        (r"\left( x \right)", 7),
        (r"\left(x\right)", 6),
        (r"\int_{x}", 6),
        (r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", 11),
        (r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", 15),
        (r"\mathbb{R}", 9),
    ] {
        assert_eq!(
            active_command_token(text, cursor, false),
            None,
            "expected None for `{text}` at {cursor}"
        );
    }

    // Incomplete `\sqrt[` inside `\frac{...}{2}` still triggers completion.
    let nested = r"\frac{\sqrt[}{2}";
    let nested_tok = active_command_token(nested, 12, false).unwrap();
    assert_eq!(nested_tok.prefix, "sqrt[");

    // Caret on `\le|ft( x \right)` hides fence templates that include spaces.
    let filled_fence = r"\left( x \right)";
    let left_tok = active_command_token(filled_fence, 3, false).unwrap();
    assert_eq!(
        left_tok.trailing_context,
        TrailingContext::NonEmptyDelimiters
    );
    let left_cmds = suggestions_for_token(&left_tok, false);
    assert!(!left_cmds.iter().any(|cmd| cmd.name == r"left( \right)"));
    assert!(left_cmds.iter().any(|cmd| cmd.name == "leftarrow"));
}

#[test]
fn argument_snippets_open_an_empty_slot_and_preserve_existing_arguments() {
    for (name, argument) in [("operatorname", "sgn"), ("hspace", "1em")] {
        let command = exact(name).unwrap();
        assert_eq!(command.source, format!(r"\{name}{{#?}}"));
        let trailing = format!("{{{argument}}}");
        for (implicit, prefix) in [(false, r"\"), (true, "")] {
            let word = format!("{prefix}{name}");
            assert_eq!(
                expand_command_for_replace(command, implicit, ""),
                SnippetExpansion {
                    text: format!("{word}{{}}"),
                    cursor_char_offset: word.len() + 1,
                }
            );
            assert_eq!(
                expand_command_for_replace(command, implicit, &trailing),
                SnippetExpansion {
                    text: word.clone(),
                    cursor_char_offset: word.len(),
                }
            );
        }

        let mut input = Input::opened();
        let existing = format!("{name}{trailing}");
        input.set_name_end(&existing);
        input.cursor = 3;
        let token = input.active_token().unwrap();
        input.apply_snippet(&token, command);
        assert_eq!(input.name, existing);
        assert_eq!(input.cursor, name.len());
    }

    // `\operatorname{sgn}` keeps `{sgn}` when followed by `{x}`.
    let sgn = exact("operatorname{sgn}").unwrap();
    assert_eq!(
        expand_command_for_replace(sgn, false, "{x}"),
        SnippetExpansion {
            text: r"\operatorname{sgn}".into(),
            cursor_char_offset: 18,
        }
    );
    for (name, expected_source) in [
        ("operatorname{sech}", r"\operatorname{sech}"),
        ("operatorname{lcm}", r"\operatorname{lcm}"),
        (r"overline{\overline{}}", r"\overline{\overline{#?}}"),
        (r"underline{\underline{}}", r"\underline{\underline{#?}}"),
    ] {
        let command = exact(name).unwrap();
        assert_eq!(command.source, expected_source);
    }
}

#[test]
fn scoped_style_snippets_expand_and_expose_only_empty_bodies_as_slots() {
    for name in ["textstyle", "displaystyle"] {
        let command = exact(name).unwrap();
        assert_eq!(command.source, format!(r"{{\{name} #?}}"));
        for implicit in [false, true] {
            let expanded = expand_command_for_replace(command, implicit, "");
            assert_eq!(expanded.text, format!(r"{{\{name} }}"));
            assert_eq!(expanded.cursor_char_offset, expanded.text.len() - 1);
            assert!(validate_desktop_latex(&expanded.text).is_err());
        }

        let source = format!(r"λ{{\{name} }}+\frac{{}}{{}}");
        let style_slot = name.len() + 4;
        let numerator_slot = style_slot + 8;
        let denominator_slot = numerator_slot + 2;
        assert_eq!(
            find_empty_placeholder_slots(&source),
            [style_slot, numerator_slot, denominator_slot]
        );
        assert!(find_empty_placeholder_slots(&format!(r"\{{\{name} }}")).is_empty());
        let filled = format!(r"{{\{name} x}}");
        assert!(find_empty_placeholder_slots(&filled).is_empty());
        assert!(validate_desktop_latex(&filled).is_ok());
    }
}

#[test]
fn inline_completion_uses_an_explicit_prefix_only_for_the_outer_style_group() {
    let style = exact("textstyle").unwrap();
    let mut input = Input::opened();
    input.set_name_end("tex");
    input.apply_snippet(&input.active_token().unwrap(), style);
    assert_eq!(input.name, r"{\textstyle }");
    assert!(!input.has_implicit_backslash());
    input.move_home();
    assert!(input.active_token().is_none());
    input.set_name_end(r"{\textstyle \fr}");
    input.move_left();
    let token = input.active_token().unwrap();
    assert!(!token.is_leading);
    input.apply_snippet(&token, exact("frac").unwrap());
    assert_eq!(input.name, r"{\textstyle \frac{}{}}");
    assert!(!input.has_implicit_backslash());

    let mut nested = Input::opened();
    nested.set_name_end(r"sqrt{\tex}");
    nested.move_left();
    nested.apply_snippet(&nested.active_token().unwrap(), style);
    assert_eq!(nested.name, r"sqrt{{\textstyle }}");
    assert!(nested.has_implicit_backslash());

    let mut escaped_brace = Input::opened();
    escaped_brace.set_name_end(r"{\}");
    assert!(escaped_brace.has_implicit_backslash());
}

#[test]
fn structural_template_matching_handles_whitespace_edits_and_preserves_exclusions() {
    for structural in [
        r"left(\right)",
        r"left(   \right)",
        r"left\langle\middle|\right\rangle",
        r"begin{pmatrix} & \\ & \end{pmatrix}",
        r"begin{pmatrix}&\\&\end{pmatrix}",
        r"frac{ }{ }",
        r"sqrt[ ]{ }",
        r"lim_{\rightarrow}",
    ] {
        assert!(
            match_empty_structural_template(structural).is_some(),
            "expected structural match for `{structural}`"
        );
    }

    for non_structural in ["f r a c", r"left(x\right)", "frac{1}{}", "text{ }"] {
        assert!(
            match_empty_structural_template(non_structural).is_none(),
            "unexpected structural match for `{non_structural}`"
        );
    }

    // Whitespace-edited empty frames still match for full-frame replacement.
    let single_space_fence = r"\left( \right)";
    let fence_tok = active_command_token(single_space_fence, 4, false).unwrap();
    assert_eq!(fence_tok.replace_end_byte, single_space_fence.len());
    let compact_matrix = r"\begin{pmatrix} & \\ & \end{pmatrix}";
    let matrix_tok = active_command_token(compact_matrix, 4, false).unwrap();
    assert_eq!(matrix_tok.replace_end_byte, compact_matrix.len());
}

#[test]
fn stacked_limit_variants_sort_before_nolimits_variants() {
    let int_names: Vec<_> = suggestions("int").into_iter().map(|cmd| cmd.name).collect();
    assert_eq!(
        int_names,
        vec![
            "int",
            "int_{}",
            "int_{}^{}",
            r"int\nolimits_{}",
            r"int\nolimits_{}^{}",
        ]
    );

    let sum_names: Vec<_> = suggestions("sum").into_iter().map(|cmd| cmd.name).collect();
    assert_eq!(
        sum_names,
        vec![
            "sum",
            "sum_{}",
            "sum_{}^{}",
            r"sum\nolimits_{}",
            r"sum\nolimits_{}^{}",
        ]
    );

    let prod_names: Vec<_> = suggestions("prod")
        .into_iter()
        .map(|cmd| cmd.name)
        .collect();
    assert_eq!(
        prod_names,
        vec![
            "prod",
            "prod_{}",
            "prod_{}^{}",
            r"prod\nolimits_{}",
            r"prod\nolimits_{}^{}",
        ]
    );

    let big_names: Vec<_> = suggestions("big").into_iter().map(|cmd| cmd.name).collect();
    for operator in [
        "bigcap",
        "bigcup",
        "bigwedge",
        "bigvee",
        "bigotimes",
        "bigoplus",
        "bigodot",
    ] {
        let base_pos = big_names
            .iter()
            .position(|&name| name == operator)
            .expect("missing base big operator");
        let expected_group = [
            operator.to_string(),
            format!("{operator}_{{}}"),
            format!("{operator}_{{}}^{{}}"),
            format!(r"{operator}\nolimits_{{}}"),
            format!(r"{operator}\nolimits_{{}}^{{}}"),
        ];
        let actual_group: Vec<_> = big_names[base_pos..base_pos + expected_group.len()]
            .iter()
            .map(|&name| name.to_string())
            .collect();
        assert_eq!(actual_group, expected_group);
    }

    let in_names: Vec<_> = suggestions("in").into_iter().map(|cmd| cmd.name).collect();
    assert_eq!(in_names[0], "in");
    let int_pos = in_names
        .iter()
        .position(|&name| name == "int")
        .expect("missing int in `in` suggestions");
    assert_eq!(
        &in_names[int_pos..int_pos + 5],
        &[
            "int",
            "int_{}",
            "int_{}^{}",
            r"int\nolimits_{}",
            r"int\nolimits_{}^{}",
        ]
    );
}

#[test]
fn has_any_suggestion_for_token_matches_suggestions_and_preserves_catalog_order() {
    let cases = [
        ("", 0, true),
        (r"\", 1, false),
        (r"\frac{\}{}", 7, false),
        (r"\int", 4, false),
        (r"\left", 5, false),
        (r"\alpha", 6, false),
        (r"\Alpha", 6, false),
        (r"\big", 4, false),
        (r"\limits", 7, false),
        (r"\nol", 4, false),
        (r"\nosuchcommand", 14, false),
        (r"\,", 2, false),
        (r"\begin{p", 8, false),
        (r"\int_{1}^{2}", 3, false),
        (r"\sqrt[3]{x}", 3, false),
        (r"\left( x \right)", 3, false),
    ];
    for (text, cursor, implicit_leading) in cases {
        let token = active_command_token(text, cursor, implicit_leading)
            .expect("expected active command token");
        for allow_contextual in [false, true] {
            let expected = !suggestions_for_token(&token, allow_contextual).is_empty();
            assert_eq!(
                has_any_suggestion_for_token(&token, allow_contextual),
                expected,
                "mismatch for `{text}` (allow_contextual={allow_contextual})"
            );
        }
    }

    assert_eq!(suggestions("alpha")[0].name, "alpha");
    assert_eq!(suggestions("Alpha")[0].name, "Alpha");
    assert_eq!(suggestions("left")[0].name, r"left( \right)");
    assert_eq!(suggestions("int")[0].name, "int");
    assert_eq!(suggestions("big")[0].name, "bigcap");
    assert_eq!(suggestions_for_context("alpha", true)[0].name, "alpha");
    assert_eq!(suggestions_for_context("Alpha", true)[0].name, "Alpha");
    assert_eq!(
        suggestions_for_context("left", true)[0].name,
        r"left( \right)"
    );
    assert_eq!(suggestions_for_context("int", true)[0].name, "int");
    assert_eq!(suggestions_for_context("big", true)[0].name, "bigcap");
}

#[test]
fn validation_metadata_preserves_completion_and_diagnostic_boundaries() {
    use eqntide::latex::validation::command_arguments;

    for (name, arity) in [("text", 1), ("mathbb", 1), ("enclose", 2), ("frac", 0)] {
        assert_eq!(command_arguments(name).required_arity(), arity);
        assert_eq!(is_argument_requiring_command(name), arity > 0);
    }
    for tail in [r"( x \right)", r"\{x \right\}", r"\langle x \right\rangle"] {
        assert!(has_fence_delimiter_tail(tail), "{tail}");
    }
    assert!(!has_fence_delimiter_tail(r"\langlex \right\rangle"));
    assert!(validate_desktop_latex(r"\left⟨ x \middle| y \right⟩").is_ok());
    assert!(validate_desktop_latex(r"\text{ } \mathbb{Rk} \mathcal{Al}").is_ok());
    assert_eq!(
        validate_desktop_latex(r"\enclose{box}{}").unwrap_err(),
        r"Invalid LaTeX command. Use \enclose{notation}{...} with non-empty notation and body arguments.",
    );
    assert_eq!(
        validate_desktop_latex(r"\left(x\middle a\right)").unwrap_err(),
        r"Invalid LaTeX command. \middle requires a delimiter token.",
    );
}

#[test]
fn physics_argument_completion_is_local_and_preserves_arguments() {
    for (prefix, name) in [
        ("fem", "femto"),
        ("hec", "hecto"),
        ("ter", "tera"),
        ("bec", "becquerel"),
        ("sie", "sievert"),
        ("gra", "gray"),
        ("lux", "lux"),
        ("lum", "lumen"),
        ("ton", "tonne"),
        ("day", "day"),
    ] {
        for (context, expected) in [(r"\qty{1}{", true), ("", false)] {
            let before = format!(r"{context}\{prefix}");
            let token = active_command_token(&before, before.chars().count(), false).unwrap();
            assert_eq!(
                suggestions_for_token(&token, true)
                    .iter()
                    .any(|cmd| cmd.name == name),
                expected,
                "{before}"
            );
        }
    }
    for (before, implicit) in [
        (r"\qtyrange[output-decimal-marker={,}]{1}{2}{\ki", false),
        (r"SIrange{1}{2}{\ki", true),
        (r"\qtylist{1;2}{\ki", false),
        (r"SIlist{1;2}{\ki", true),
        (r"\qty{5}{\ki", false),
        (r"SI{5}{\ki", true),
        (r"x+\unit[per-mode=symbol]{\ki", false),
        (r"\qty[output-decimal-marker={,}]{2}{\metre\per\ki", false),
    ] {
        let token = active_command_token(before, before.chars().count(), implicit).unwrap();
        assert!(has_any_suggestion_for_token(&token, true));
        assert!(suggestions_for_token(&token, true)
            .iter()
            .any(|cmd| cmd.source == r"\kilo"));
    }
    for before in [
        r"\qtyrange{1}{\ki",
        r"\numlist{\ki",
        r"\qtylist{\ki",
        r"\ki",
        r"\qty{\ki",
        r"\qty{5}{m}+\ki",
        r"\si{\Ki",
    ] {
        let token = active_command_token(before, before.chars().count(), false).unwrap();
        assert!(!suggestions_for_token(&token, true)
            .iter()
            .any(|cmd| cmd.name == "kilo"));
    }
    for (name, expected) in [
        ("qty", r"\qty{}{}"),
        ("pdv[]{}{}", r"\pdv[]{}{}"),
        ("mathbf", r"\mathbf{}"),
        ("boldsymbol", r"\boldsymbol{}"),
        ("unit", r"\unit{}"),
    ] {
        let cmd = exact(name).unwrap();
        assert_eq!(expand_command_for_replace(cmd, false, "").text, expected);
    }
    let mut input = Input::opened();
    input.set_name_end("pdv[2]{f}{x}");
    input.cursor = 3;
    input.apply_snippet(&input.active_token().unwrap(), exact("pdv").unwrap());
    assert_eq!(input.name, "pdv[2]{f}{x}");
    assert!(match_empty_structural_template("qty{}{}").is_none());
}

#[test]
fn physics_alias_suggestions_keep_spelling_and_unit_context() {
    for (input, expected) in [
        (r"\unit{\bar", r"\bar"),
        (r"\bar", r"\overline{}"),
        (r"\qty{5}{\percent", r"\percent"),
    ] {
        let token = active_command_token(input, input.len(), false).unwrap();
        let matches = suggestions_for_token(&token, true);
        assert_eq!(
            expand_command_for_replace(matches[0], false, "").text,
            expected
        );
    }
    for (name, frame) in [
        ("vb", r"\vb{}"),
        ("vb*", r"\vb*{}"),
        ("bm", r"\bm{}"),
        ("SI", r"\SI{}{}"),
        ("si", r"\si{}"),
    ] {
        for implicit in [false, true] {
            let text = if implicit {
                name.to_owned()
            } else {
                format!(r"\{name}")
            };
            let token = active_command_token(&text, text.len(), implicit).unwrap();
            assert!(has_any_suggestion_for_token(&token, true));
            let matches = suggestions_for_token(&token, true);
            assert_eq!(matches[0].name, name);
            assert_eq!(matches.iter().filter(|item| item.name == name).count(), 1);
            assert_eq!(
                expand_command_for_replace(matches[0], false, "").text,
                frame
            );
        }
    }
    for (prefix, alias, primary) in [("met", "meter", "metre"), ("lit", "liter", "litre")] {
        assert!(exact(alias).is_none());
        for head in [r"\qty{5}{", r"\SI{5}{", r"\unit{", r"\si{"] {
            let text = format!(r"{head}\{prefix}");
            let token = active_command_token(&text, text.len(), false).unwrap();
            let names: Vec<_> = suggestions_for_token(&token, true)
                .iter()
                .map(|cmd| cmd.name)
                .collect();
            assert_eq!(&names[..2], &[primary, alias]);
        }
    }
}
