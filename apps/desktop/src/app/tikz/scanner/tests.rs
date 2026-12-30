use super::*;

fn tokens(source: &str, kind: TikzTokenKind) -> Vec<&str> {
    scan(source)
        .spans
        .into_iter()
        .filter(|span| span.kind == kind)
        .map(|span| &source[span.byte_range])
        .collect()
}

#[test]
fn checked_offsets_and_logical_lines_cover_unicode_and_final_empty_line() {
    let source = "ế🦀\n\nx\n";
    assert_eq!(char_range_to_byte(source, 1..3), Some(3..8));
    assert_eq!(byte_range_to_char(source, 3..8), Some(1..3));
    assert_eq!(byte_to_char(source, 1), None);
    assert_eq!(char_to_byte(source, 7), None);
    assert_eq!(char_range_to_byte(source, Range { start: 3, end: 2 }), None);
    assert_eq!(byte_range_to_char(source, Range { start: 8, end: 3 }), None);
    assert_eq!(byte_range_to_char(source, 3..5), None);
    assert_eq!(byte_range_to_char(source, 3..12), None);
    assert_eq!(char_to_byte(source, 6), Some(source.len()));
    assert_eq!(scan(source).line_starts, [0, 8, 9, 11]);
    assert_eq!(scan("").line_starts, [0]);
}

#[test]
fn backslash_parity_and_logical_line_ends_control_comments() {
    let source = concat!(
        r"\node {Tiếng Việt 50\% and 60\\\%}; \\% even",
        "\r\n",
        r"% zero \draw[thick]",
        "\n",
        r"\\\\% four",
        "\n",
        r"\draw"
    );
    assert_eq!(
        tokens(source, TikzTokenKind::Comment),
        ["% even\r", r"% zero \draw[thick]", "% four"]
    );
    assert_eq!(tokens(source, TikzTokenKind::Command), [r"\node", r"\draw"]);
    assert_eq!(tokens(source, TikzTokenKind::Number), ["50", "60"]);
    let scanned = scan(source);
    let mut offset = 0;
    for span in &scanned.spans {
        assert_eq!(span.byte_range.start, offset);
        assert!(!source[span.byte_range.clone()].is_empty());
        offset = span.byte_range.end;
    }
    assert_eq!(offset, source.len());
}

#[test]
fn multiline_options_ignore_nested_delimiters_and_value_text() {
    let source = concat!(
        r"\begin{tikzpicture}",
        "\n",
        r"\draw[",
        "\n",
        r"  line width=2pt, fill={rgb:red,1;green,2}, shift=(0.5,-1.5cm),",
        "\n",
        r"  label={text [ with \[ escaped}, arrow tip=foo2, ultra thick]",
        "\n",
        r"  (0,0) node[text width=1cm] {$\alpha$}; \end{tikzpicture}"
    );
    assert_eq!(
        tokens(source, TikzTokenKind::OptionKey),
        [
            "line width",
            "fill",
            "shift",
            "label",
            "arrow tip",
            "ultra thick",
            "text width",
        ]
    );
    assert_eq!(
        tokens(source, TikzTokenKind::Number),
        ["2pt", "1", "2", "0.5", "-1.5cm", "0", "0", "1cm"]
    );
    assert_eq!(
        tokens(source, TikzTokenKind::Environment),
        ["tikzpicture", "tikzpicture"]
    );
}

#[test]
fn numbers_do_not_split_identifiers_or_unknown_units() {
    let source = "P2 Å2 point-1 5widgets a1.5 2ptVar _3 .5em +2sp -1.5cm 0.5";
    assert_eq!(
        tokens(source, TikzTokenKind::Number),
        [".5em", "+2sp", "-1.5cm", "0.5"]
    );
}

#[test]
fn supported_tikz_forms_have_options_and_generic_tex_forms_do_not() {
    for command in PATH_COMMANDS.iter().chain(BRACKET_COMMANDS) {
        let source = format!("\\{command}[line width=2pt]");
        assert_eq!(
            tokens(&source, TikzTokenKind::OptionKey),
            ["line width"],
            "{source}"
        );
    }
    for source in [
        r"\begin{axis}[thick]",
        r"\begin{scope} % explanation
[thick]",
        r"\addplot+[thick]",
        r"\addplot3+[thick]",
        r"\draw (0,0)[thick];",
    ] {
        assert_eq!(
            tokens(source, TikzTokenKind::OptionKey),
            ["thick"],
            "{source}"
        );
    }
    for source in [
        r"\sqrt[3]{x}",
        r"\documentclass[thick]{article}",
        r"\newcommand{\test}[thick]{x}",
        r"\begin{aligned}[thick]",
        r"\end{axis}[thick]",
    ] {
        assert!(
            tokens(source, TikzTokenKind::OptionKey).is_empty(),
            "{source}"
        );
    }
    assert_eq!(
        tokens(
            r"\tikzset{every node/.style={inner sep=2pt, draw}, fill=blue}",
            TikzTokenKind::OptionKey
        ),
        ["every node/.style", "inner sep", "draw", "fill"]
    );
}

#[test]
fn unfinished_tokens_have_completion_sites() {
    for (source, kind, token) in [
        ("\\", TikzTokenKind::Command, "\\"),
        (r"\begin{", TikzTokenKind::Environment, ""),
        (r"\end{sc", TikzTokenKind::Environment, "sc"),
        (r"\draw[", TikzTokenKind::OptionKey, ""),
        (
            r"\draw[  minimum he",
            TikzTokenKind::OptionKey,
            "minimum he",
        ),
    ] {
        let scanned = scan(source);
        let site = scanned.completion_site_at(source.len()).expect(source);
        assert_eq!(site.kind, kind);
        assert_eq!(&source[site.byte_range.clone()], token);
    }
}

#[test]
fn comma_and_unclosed_outer_bracket_still_expose_option_completion_sites() {
    let cases = [
        (
            "\\begin{tikzpicture}[\n\\draw[thick,|] (0,0) -- (1,1);\n\\end{tikzpicture}",
            "",
        ),
        (r"\draw[thick,|] (0,0) -- (1,1);", ""),
        (r"\draw[thick,| ] (0,0) -- (1,1);", ""),
        (r"\draw[thick, |] (0,0) -- (1,1);", ""),
        (r"\draw[| ] (0,0) -- (1,1);", ""),
        (r"\draw[| (0,0) -- (1,0);", ""),
        (r"\draw[|(0,0) -- (1,0);", ""),
        (r"\draw[da| (0,0) -- (1,0);", "da"),
        (r"\draw[da|(0,0) -- (1,0);", "da"),
        (r"\draw[thick, da| (0,0) -- (1,0);", "da"),
        (r"\node[ab| {text};", "ab"),
    ];
    for (marked, expected) in cases {
        let (before, after) = marked.split_once('|').expect("marker");
        let source = format!("{before}{after}");
        let scanned = scan(&source);
        let site = scanned
            .completion_site_at(before.len())
            .unwrap_or_else(|| panic!("expected option site for {marked}"));
        assert_eq!(site.kind, TikzTokenKind::OptionKey, "{marked}");
        assert_eq!(&source[site.byte_range.clone()], expected, "{marked}");
    }
}
