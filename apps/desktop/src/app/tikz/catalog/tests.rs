use super::*;

fn resolve_completion_at(source: &str, cursor_char: usize) -> Option<TikzCompletionContext> {
    resolve_scanned_completion(source, &super::super::scanner::scan(source), cursor_char)
}

fn at_marker(marked: &str) -> (String, Option<TikzCompletionContext>) {
    let (before, after) = marked.split_once('|').expect("caret marker");
    let source = format!("{before}{after}");
    let context = resolve_completion_at(&source, before.chars().count());
    (source, context)
}

fn complete(marked: &str, name: &str) -> (String, TikzCompletionEdit) {
    let (mut source, context) = at_marker(marked);
    let context = context.expect(marked);
    let item = context
        .candidates
        .iter()
        .find(|item| item.match_text == name)
        .expect(name);
    let edit = build_completion_edit(&source, &context, item);
    source.replace_range(edit.replace_byte_range.clone(), &edit.replacement);
    (source, edit)
}

#[test]
fn matching_is_case_sensitive_exact_first_and_unlimited() {
    let (_, exact) = at_marker(r"\fill|");
    let exact = exact.unwrap();
    let names: Vec<_> = exact
        .candidates
        .iter()
        .map(|item| item.match_text.as_ref())
        .collect();
    assert_eq!(names, [r"\fill", r"\filldraw"]);
    let (_, upper) = at_marker(r"\Ga|");
    assert_eq!(upper.unwrap().candidates[0].match_text, r"\Gamma");
    let (_, lower) = at_marker(r"\ga|");
    assert_eq!(lower.unwrap().candidates[0].match_text, r"\gamma");
    let (_, all) = at_marker("\\|");
    let all = all.unwrap().candidates;
    let expected_names: HashSet<_> = COMMANDS
        .iter()
        .map(|item| item.match_text.as_ref().trim_start_matches('\\'))
        .chain(tikz_math_commands().iter().map(|command| command.name))
        .collect();
    let names: HashSet<_> = all
        .iter()
        .map(|item| item.match_text.as_ref().trim_start_matches('\\'))
        .collect();
    assert_eq!(names, expected_names);
    assert_eq!(all.len(), names.len());
    assert_eq!(all[0].match_text, r"\draw");
    for (marked, first) in [
        (r"\d|", r"\draw"),
        (r"\be|", r"\begin"),
        (r"\draw[|", "thick"),
        (r"\draw[fill|", "fill"),
    ] {
        assert_eq!(at_marker(marked).1.unwrap().candidates[0].match_text, first);
    }
    assert!(all[COMMON_COMMANDS.len()..].windows(2).all(|pair| {
        let [first, next] = pair else { unreachable!() };
        let rank = |item: &TikzCompletionItem| {
            let name = item.match_text.as_ref().trim_start_matches('\\');
            let fallback = matches!(
                eqntide::catalog::command_origin(name),
                Some(LatexOrigin::CompatMacro | LatexOrigin::CtanPackage(_))
            );
            (fallback, name.len())
        };
        (rank(first), &first.match_text) < (rank(next), &next.match_text)
    }));
    assert!(resolve_completion_at("ế", 2).is_none());
}

#[test]
fn vocabulary_excludes_equation_templates_pin_recall_points_and_values() {
    for name in [r"\doubleoverline", r"\system", r"\Alpha", r"\pin"] {
        let context = resolve_completion_at(name, name.chars().count()).unwrap();
        assert!(context.candidates.is_empty(), "{name}");
    }
    for slot in 0..=9 {
        let source = format!("\\pin{slot}");
        assert!(resolve_completion_at(&source, source.chars().count()).is_none());
        assert!(COMMANDS.iter().all(|item| item.match_text != source));
    }
    assert_eq!(complete(r"\begin{gath|", "gathered").0, r"\begin{gathered}");
    assert_eq!(complete(r"\node[pi|]", "pin").0, r"\node[pin=]");
    for name in ["A", "B", "red", "blue", "Stealth", "north east"] {
        assert!(OPTION_KEYS.iter().all(|item| item.match_text != name));
    }
}

#[test]
fn shared_math_completion_preserves_literal_names_and_tikz_matrix() {
    for (marked, name, title) in [
        (r"\leqs|", r"\leqslant", r"\leqslant"),
        (r"\imp|", r"\implies", r"\implies"),
        (r"\le|", r"\le", r"\le"),
        (r"\varn|", r"\varnothing", r"\varnothing"),
        (r"\bar|", r"\bar", r"\bar{}"),
        (r"\to|", r"\to", r"\to"),
        (r"\canc|", r"\cancel", r"\cancel{}"),
        (r"\underh|", r"\underhat", r"\underhat{}"),
        (r"\mat|", r"\matrix", r"\matrix"),
    ] {
        let (_, context) = at_marker(marked);
        let context = context.unwrap();
        let candidate = context
            .candidates
            .iter()
            .find(|item| item.match_text == name)
            .unwrap_or_else(|| panic!("missing {name} for {marked}"));
        assert_eq!(candidate.display_title, title);
        assert_eq!(complete(marked, name).0, title);
    }
}

#[test]
fn standard_math_prefix_matches_rank_before_fallbacks() {
    let (_, context) = at_marker(r"\under|");
    let context = context.unwrap();
    let position = |title| {
        context
            .candidates
            .iter()
            .position(|item| item.display_title == title)
            .unwrap_or_else(|| panic!("missing {title}"))
    };
    for standard in [r"\underline{}", r"\underbrace{}", r"\underset{}{}"] {
        for fallback in [r"\underhat{}", r"\underdot{}", r"\underbracket{}"] {
            assert!(
                position(standard) < position(fallback),
                "{standard} vs {fallback}"
            );
        }
    }
}

#[test]
fn completion_titles_show_argument_frames_and_required_equals() {
    for (marked, name, title) in [
        (r"\node at (0,0) {$\fr|", r"\frac", r"\frac{}{}"),
        (r"\draw[thick, da|", "dashed", "dashed"),
        (r"\node[ab|", "above", "above"),
        (r"\draw[line wi|", "line width", "line width="),
    ] {
        let (source, context) = at_marker(marked);
        let context = context.expect(marked);
        let item = context
            .candidates
            .iter()
            .find(|item| item.match_text == name)
            .expect(name);
        assert_eq!(item.display_title, title);
        assert_eq!(
            build_completion_edit(&source, &context, item).replacement,
            title
        );
    }
}

#[test]
fn option_flags_complete_without_an_equals_sign() {
    for name in [
        "above",
        "below",
        "left",
        "right",
        "above left",
        "above right",
        "below left",
        "below right",
        "draw",
        "fill",
        "bend left",
        "bend right",
    ] {
        let marked = format!("\\node[{name}|]");
        assert_eq!(complete(&marked, name).1.replacement, name);
    }
    assert_eq!(
        complete(r"\node[ab|ove=2pt]", "above").0,
        r"\node[above=2pt]"
    );
}

#[test]
fn option_keys_preserve_nesting_multiword_prefixes_and_existing_values() {
    assert_eq!(
        complete(r"\draw[fill={rgb:red,1;green,2}, da|]", "dashed").0,
        r"\draw[fill={rgb:red,1;green,2}, dashed]"
    );
    assert_eq!(
        complete(r"\draw[shift=(3,4), font=\small, line wi|]", "line width").0,
        r"\draw[shift=(3,4), font=\small, line width=]"
    );
    let (source, edit) = complete(
        "\u{1ebf} \\draw[ line\twi|dth  =  2pt, thick]",
        "line width",
    );
    assert_eq!(source, "ế \\draw[ line width  =  2pt, thick]");
    assert_eq!(edit.caret_char, "ế \\draw[ line width".chars().count());
    assert_eq!(edit.replacement, "line width");
    let (_, prefix) = at_marker("\\draw[fill\n  op|");
    assert_eq!(prefix.unwrap().prefix, "fill op");
    assert_eq!(
        complete(r"\tikzset{every node/.style={inner se|}}", "inner sep").0,
        r"\tikzset{every node/.style={inner sep=}}"
    );
}

#[test]
fn unsupported_contexts_suppress_completion() {
    for source in [
        r"\draw[color=|]",
        r"\draw[color=bl|ue]",
        r"\draw[fill={rgb:red, th|}]",
        r"\draw[shift=(0, da|)]",
        r"\draw[font=\te|]",
        r"% \dr|",
        "% \\dr|\n\\draw",
        r"\draw (A|) -- (0,0);",
        r"\draw (0,|0);",
        r"\draw (\fr|);",
        r"\sqrt[3|]{x}",
        r"\sqrt[\fr|]{x}",
        r"\documentclass[th|]{article}",
        r"\newcommand{\test}[line wi|]{}",
    ] {
        assert!(at_marker(source).1.is_none(), "{source}");
    }
}

#[test]
fn commands_preserve_adjacent_arguments_or_place_caret_in_new_slots() {
    let (source, edit) = complete(r"\node at (0,0) {Tiếng Việt 50\% $\fr|", r"\frac");
    assert_eq!(source, r"\node at (0,0) {Tiếng Việt 50\% $\frac{}{}");
    assert_eq!(source.chars().nth(edit.caret_char), Some('}'));
    assert_eq!(
        edit.caret_char,
        r"\node at (0,0) {Tiếng Việt 50\% $\frac{".chars().count()
    );
    assert_eq!(
        complete(r"\node {$ (\fr|) $}", r"\frac").0,
        r"\node {$ (\frac{}{}) $}"
    );
    assert_eq!(
        complete(r"\node {$\left[\fr|\right]$}", r"\frac").0,
        r"\node {$\left[\frac{}{}\right]$}"
    );
    let (source, edit) = complete(r"ế \fr|ac{1}{2}", r"\frac");
    assert_eq!(source, r"ế \frac{1}{2}");
    assert_eq!(edit.replacement, r"\frac");
    assert_eq!(edit.replace_byte_range, 4..9);
    assert_eq!(edit.caret_char, 7);
    assert_eq!(complete(r"\sq|rt[3]{x}", r"\sqrt").0, r"\sqrt[3]{x}");
    assert_eq!(
        complete("\\fr|ac % note\n  {1}{2}", r"\frac").0,
        "\\frac % note\n  {1}{2}"
    );
}

#[test]
fn existing_empty_slots_skip_nonempty_arguments_and_commented_delimiters() {
    let marked = "\\sq|rt[{[3]}] % ]\n{}";
    let (source, edit) = complete(marked, r"\sqrt");
    assert_eq!(source, "\\sqrt[{[3]}] % ]\n{}");
    assert_eq!(edit.caret_char, source.chars().count() - 1);
    let (source, edit) = complete(r"\fr|ac{\{x\}}{}", r"\frac");
    assert_eq!(source, r"\frac{\{x\}}{}");
    assert_eq!(edit.caret_char, source.chars().count() - 1);
    let (_, edit) = complete(r"\sq|rt{1}{}", r"\sqrt");
    assert_eq!(edit.caret_char, r"\sqrt".len());
}

#[test]
fn environment_completion_preserves_braces_and_following_options() {
    let (source, edit) = complete(r"\be|", r"\begin");
    assert_eq!(source, r"\begin{}");
    assert_eq!(edit.caret_char, 7);
    let (source, edit) = complete(r"\begin{tik|zpicture}[thick]", "tikzpicture");
    assert_eq!(source, r"\begin{tikzpicture}[thick]");
    assert_eq!(edit.replace_byte_range, 7..18);
    assert_eq!(complete(r"\end{sc|}", "scope").0, r"\end{scope}");
    assert_eq!(
        complete("\\end{sc| % note\n}", "scope").0,
        "\\end{scope % note\n}"
    );
}
