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
            COMMANDS.iter().map(|(name, _, _)| name).collect();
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
