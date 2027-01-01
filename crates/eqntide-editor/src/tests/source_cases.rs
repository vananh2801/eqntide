use eqntide::mtef::{build_mtef, encode::mathml_to_mtef_bytes, mtef_to_mathml, select_tex_source};

use super::*;

#[test]
fn explicit_command_boundaries_survive_parser_editor_and_serializer() {
    for source in [
        r"\mathit{ABC}",
        r"\mathrm{kg/m}",
        r"\mathbf{(c.g.c)}",
        r"\mathbf{x^2-2x+1=0}",
        r"\mathbf{a}\mathbf{b}",
        r"\mathbf{a+b}",
        r"\mathbf{a}+\mathbf{b}",
        r"\mathbf{a\mathit{b}c}",
    ] {
        let editor = Editor::try_from_latex(source).expect(source);
        assert_eq!(editor.committed_source(), Some(source), "{source}");
        assert_eq!(editor.to_latex(), source, "{source}");
    }
}

#[test]
fn partial_edits_outside_explicit_groups_preserve_boundaries_and_undo() {
    for (initial, expected_after_edit) in [
        (r"\qty{4.7}{\kilo\ohm}+1", r"\qty{4.7}{\kilo\ohm}+3"),
        (r"\mathit{ABC}+1", r"\mathit{ABC}+3"),
        (r"\mathrm{kg/m}+1", r"\mathrm{kg/m}+3"),
        (r"\mathbf{(c.g.c)}+1", r"\mathbf{(c.g.c)}+3"),
        (r"\mathbf{x^2-2x+1=0}+1", r"\mathbf{x^2-2x+1=0}+3"),
        (r"\mathbf{a}\mathbf{b}+1", r"\mathbf{a}\mathbf{b}+3"),
        (r"\mathbf{a+b}+1", r"\mathbf{a+b}+3"),
        (r"\mathbf{a}+\mathbf{b}+1", r"\mathbf{a}+\mathbf{b}+3"),
    ] {
        let mut editor = Editor::try_from_latex(initial).expect(initial);
        editor.move_caret(Move::End, false);
        editor.delete(true);
        editor.insert_text("3");
        assert_eq!(
            editor.committed_source(),
            Some(expected_after_edit),
            "{initial}"
        );
        assert_eq!(editor.to_latex(), expected_after_edit, "{initial}");

        editor.undo();
        editor.undo();
        assert_eq!(editor.committed_source(), Some(initial), "undo {initial}");
        assert_eq!(editor.to_latex(), initial, "undo {initial}");

        editor.redo();
        editor.redo();
        assert_eq!(
            editor.committed_source(),
            Some(expected_after_edit),
            "redo {initial}"
        );
    }
}

#[test]
fn appending_outside_standalone_explicit_group_keeps_command_intact() {
    for (initial, expected_after_append) in [
        (r"\mathit{ABC}", r"\mathit{ABC}+3"),
        (r"\mathrm{kg/m}", r"\mathrm{kg/m}+3"),
        (r"\mathbf{(c.g.c)}", r"\mathbf{(c.g.c)}+3"),
        (r"\mathbf{x^2-2x+1=0}", r"\mathbf{x^2-2x+1=0}+3"),
        (r"\mathbf{a}\mathbf{b}", r"\mathbf{a}\mathbf{b}+3"),
        (r"\mathbf{a+b}", r"\mathbf{a+b}+3"),
        (r"\mathbf{a}+\mathbf{b}", r"\mathbf{a}+\mathbf{b}+3"),
    ] {
        let mut editor = Editor::try_from_latex(initial).expect(initial);
        editor.move_caret(Move::End, false);
        editor.insert_text("+3");
        assert_eq!(
            editor.committed_source(),
            Some(expected_after_append),
            "{initial}"
        );
        editor.undo();
        assert_eq!(editor.committed_source(), Some(initial), "undo {initial}");
    }
}

#[test]
fn nested_and_adjacent_partial_edits_regenerate_only_changed_subtrees() {
    // Editing the denominator of `\frac{\mathbf{a}\mathbf{b}}{2}` preserves `\mathbf{a}\mathbf{b}`.
    let mut frac_editor = Editor::try_from_latex(r"\frac{\mathbf{a}\mathbf{b}}{2}").unwrap();
    let den_id = frac_editor.root().children[0].children[1].id;
    frac_editor.set_caret(
        Caret {
            node: den_id,
            offset: 1,
        },
        false,
    );
    frac_editor.delete(true);
    frac_editor.insert_text("3");
    assert_eq!(
        frac_editor.committed_source(),
        Some(r"\frac{\mathbf{a}\mathbf{b}}{3}")
    );
    frac_editor.undo();
    frac_editor.undo();
    assert_eq!(
        frac_editor.committed_source(),
        Some(r"\frac{\mathbf{a}\mathbf{b}}{2}")
    );

    // Editing inside an outer `\mathbf{...}` keeps an untouched inner `\mathit{BC}` intact.
    let mut nested = Editor::try_from_latex(r"\mathbf{a+\mathit{BC}+d}").unwrap();
    nested.move_caret(Move::End, false);
    nested.delete(true);
    nested.insert_text("e");
    assert_eq!(
        nested.committed_source(),
        Some(r"\mathbf{a+}\mathit{BC}\mathbf{+}e")
    );
    nested.undo();
    nested.undo();
    assert_eq!(nested.committed_source(), Some(r"\mathbf{a+\mathit{BC}+d}"));

    // Editing `\mathbf{a}` in `\mathbf{a}+\mathbf{b}` leaves `\mathbf{b}` intact.
    let mut split = Editor::try_from_latex(r"\mathbf{a}+\mathbf{b}").unwrap();
    split.move_caret(Move::Home, false);
    split.delete(false);
    split.insert_text("c");
    assert_eq!(split.committed_source(), Some(r"c+\mathbf{b}"));
    split.undo();
    split.undo();
    assert_eq!(split.committed_source(), Some(r"\mathbf{a}+\mathbf{b}"));
}

#[test]
fn reopened_mtef_bodies_keep_verified_explicit_scopes_across_edits_and_reject_stale_source() {
    for (initial, expected_after_edit) in [
        (r"\mathit{ABC}+1", r"\mathit{ABC}+3"),
        (r"\mathrm{kg/m}+1", r"\mathrm{kg/m}+3"),
        (r"\mathbf{(c.g.c)}+1", r"\mathbf{(c.g.c)}+3"),
        (r"\mathbf{x^2-2x+1=0}+1", r"\mathbf{x^2-2x+1=0}+3"),
        (r"\mathbf{a}\mathbf{b}+1", r"\mathbf{a}\mathbf{b}+3"),
        (r"\mathbf{a+b}+1", r"\mathbf{a+b}+3"),
        (r"\mathbf{a}+\mathbf{b}+1", r"\mathbf{a}+\mathbf{b}+3"),
        (r"\mathbf{a\mathit{b}c}+1", r"\mathbf{a\mathit{b}c}+3"),
        (r"\text{(c.g.c)}+1", r"\text{(c.g.c)}+3"),
    ] {
        let parsed = eqntide::latex::parse_latex_to_mathml(initial).unwrap();
        let mtef = build_mtef(&mathml_to_mtef_bytes(&parsed).unwrap());
        let body = mtef_to_mathml(&mtef).unwrap();

        let mut editor = Editor::try_new_with_source(&body, Some(initial)).unwrap();
        assert_eq!(editor.committed_source(), Some(initial), "{initial}");
        editor.move_caret(Move::End, false);
        editor.delete(true);
        editor.insert_text("3");
        assert_eq!(
            editor.committed_source(),
            Some(expected_after_edit),
            "{initial}"
        );
        editor.undo();
        editor.undo();
        assert_eq!(editor.committed_source(), Some(initial), "{initial}");
    }

    // Stale source comment is rejected while keeping the decoded body usable.
    let body = eqntide::latex::parse_latex_to_mathml(r"\mathbf{B}+3").unwrap();
    let stale = Editor::try_new_with_source(&body, Some(r"\mathbf{B}+1")).unwrap();
    assert_eq!(stale.committed_source(), None);
    assert_eq!(stale.to_latex(), r"\mathbf{B}+3");
}

#[test]
fn invalid_and_pending_drafts_are_excluded_and_revision_bound() {
    let mut editor = Editor::try_from_latex(r"\mathit{ABC}+1").unwrap();
    let rev0 = editor.revision();

    // Pending draft does not pollute committed_source or to_latex.
    editor.set_draft(r"\mathit{ABC}+99");
    assert!(editor.has_pending_draft());
    assert_eq!(editor.draft(), Some(r"\mathit{ABC}+99"));
    assert_eq!(editor.committed_source(), Some(r"\mathit{ABC}+1"));
    assert_eq!(editor.to_latex(), r"\mathit{ABC}+1");
    assert_eq!(editor.revision(), rev0);

    // Invalid draft fails to commit and preserves previous committed tree, revision, and source.
    editor.set_draft(r"\frac{1}{");
    assert!(editor.commit_draft().is_err());
    assert!(editor.draft_error().is_some());
    assert_eq!(editor.revision(), rev0);
    assert_eq!(editor.committed_source(), Some(r"\mathit{ABC}+1"));
    assert_eq!(editor.to_latex(), r"\mathit{ABC}+1");

    // Replacing directly with invalid LaTeX also preserves committed state.
    assert!(editor.replace_from_latex(r"\unknowncmd{x}").is_err());
    assert_eq!(editor.revision(), rev0);
    assert_eq!(editor.committed_source(), Some(r"\mathit{ABC}+1"));

    // Committing a valid draft updates revision and committed source.
    editor.set_draft(r"\mathbf{a}\mathbf{b}");
    editor.commit_draft().unwrap();
    assert!(!editor.has_pending_draft());
    assert!(editor.revision() > rev0);
    assert_eq!(editor.committed_source(), Some(r"\mathbf{a}\mathbf{b}"));

    // Undo restores the earlier revision's committed source.
    editor.undo();
    assert_eq!(editor.committed_source(), Some(r"\mathit{ABC}+1"));

    // Replacing with raw MathML clears previous committed source so no stale source leaks.
    editor.replace(&MathNode::parse("<math><mi>z</mi></math>").unwrap());
    assert_eq!(editor.committed_source(), None);
    assert_eq!(editor.to_latex(), "z");
    assert!(editor.try_commit_source(r"\mathit{ABC}+1").is_err());
    assert_eq!(editor.committed_source(), None);
}

#[test]
fn unreliable_committed_equation_omits_misleading_source_while_preserving_unaffected_scopes() {
    let mut editor = Editor::try_from_latex(r"\mathit{ABC}+1").unwrap();
    editor.set_invalid_draft(r"\frac{1}{", "unclosed group");
    assert_eq!(editor.committed_source(), Some(r"\mathit{ABC}+1"));

    // An opaque node inside the tree prevents reliable roundtrip serialization,
    // so committed_source becomes None and MTEF source selection emits no misleading comment
    // for the unverified equation, while the unaffected `\mathit{ABC}` scope stays alive.
    let opaque = MathNode::parse("<math><unknown foo=\"bar\"/></math>").unwrap();
    editor.move_caret(Move::End, false);
    editor.insert_math(&opaque);
    assert_eq!(editor.committed_source(), None);

    // Removing the opaque node restores reliable serialization with `\mathit{ABC}` intact.
    editor.delete(true);
    assert_eq!(editor.committed_source(), Some(r"\mathit{ABC}+1"));
    assert_eq!(
        select_tex_source(editor.committed_source(), &editor.math()).as_deref(),
        Some(r"\mathit{ABC}+1")
    );
}

#[test]
fn unbraced_display_style_scriptless_nolimits_and_unverified_parsed_do_not_leak_scopes() {
    // Unbraced `\displaystyle a+b` must never emit bare `\displaystyle` across edits.
    let mut display_editor = Editor::try_from_latex(r"\displaystyle a+b").unwrap();
    let root_id = display_editor.root().id;
    let child_count = display_editor.root().children.len();
    display_editor.set_caret(
        Caret {
            node: root_id,
            offset: child_count,
        },
        false,
    );
    display_editor.insert_text("+3");
    assert_eq!(display_editor.to_latex(), r"{\displaystyle a+b}+3");
    assert_eq!(
        display_editor.committed_source(),
        Some(r"{\displaystyle a+b}+3")
    );

    display_editor.undo();
    display_editor.move_caret(Move::End, false);
    display_editor.insert_text("+3");
    assert_eq!(display_editor.to_latex(), r"{\displaystyle a+b+3}");
    assert_eq!(
        display_editor.committed_source(),
        Some(r"{\displaystyle a+b+3}")
    );

    // Scriptless `\sum\nolimits` wrapped in a subscript must not emit `\sum\nolimits\nolimits_{1}`.
    let mut sum_editor = Editor::try_from_latex(r"\sum\nolimits").unwrap();
    sum_editor.move_caret(Move::End, false);
    let msub = MathNode::with_children("msub", vec![MathNode::new("mrow"), MathNode::new("mrow")]);
    sum_editor.insert_template_wrapping_previous(&msub);
    sum_editor.insert_text("1");
    assert_eq!(sum_editor.to_latex(), r"\sum \nolimits_{1}");
    assert_eq!(sum_editor.committed_source(), Some(r"\sum \nolimits_{1}"));

    // Unverified ParsedLatex (e.g. source exceeding limits or mismatched from math) attaches no scopes.
    let mut unverified = eqntide::latex::parse_latex_with_scopes(r"\mathit{ABC}").unwrap();
    unverified.source = r"\mathit{XYZ}".into();
    let editor = Editor::try_from_parsed(&unverified).unwrap();
    assert_eq!(editor.committed_source(), None);
    assert_eq!(editor.to_latex(), "ABC");
}

#[test]
fn alias_export_preserves_measurements_after_edit_and_undo() {
    let mut editor = Editor::try_from_latex(r"\vb{F}=\qty{5}{\newton}+1").unwrap();
    let canonical = r"\mathbf{F}=\qty{5}{\newton}+1";
    assert_eq!(editor.to_latex(), canonical);
    editor.move_caret(Move::End, false);
    editor.delete(true);
    editor.insert_text("3");
    assert_eq!(editor.to_latex(), r"\mathbf{F}=\qty{5}{\newton}+3");
    editor.undo();
    editor.undo();
    assert_eq!(editor.to_latex(), canonical);
    editor.set_draft(r"\abs{");
    assert_eq!(editor.to_latex(), canonical);
}

#[test]
fn inserted_measurement_keeps_both_neighbor_scopes_across_undo() {
    let mut editor = Editor::try_from_latex(r"\mathbf{x}+").unwrap();
    editor.move_caret(Move::End, false);
    let parsed = eqntide::latex::parse_latex_with_scopes(r"\SI{5}{\meter}").unwrap();
    editor.insert_parsed(&parsed).unwrap();
    let expected = r"\mathbf{x}+\qty{5}{\metre}";
    assert_eq!(editor.to_latex(), expected);
    editor.insert_text("+3");
    assert_eq!(editor.to_latex(), format!("{expected}+3"));
    editor.undo();
    assert_eq!(editor.to_latex(), expected);
    editor.undo();
    assert_eq!(editor.to_latex(), r"\mathbf{x}+");
    editor.redo();
    assert_eq!(editor.to_latex(), expected);
}

#[test]
fn canvas_derivative_is_verified_after_insert_and_reopen() {
    let parsed = eqntide::latex::parse_latex_with_scopes(r"\dv{\vb{v}}{t}").unwrap();
    let mut editor = Editor::try_new(&MathNode::new("math")).unwrap();
    editor.insert_parsed(&parsed).unwrap();
    let expected = r"\dv{\mathbf{v}}{t}";
    assert_eq!(editor.committed_source(), Some(expected));
    assert_eq!(
        select_tex_source(editor.committed_source(), &editor.math()).as_deref(),
        Some(expected)
    );
    editor.try_commit_source(&parsed.source).unwrap();
    assert_eq!(editor.to_latex(), expected);
}

#[test]
fn canvas_insertion_combines_canonical_nodes_and_preserved_expansions() {
    let mut editor = Editor::try_new(&MathNode::new("math")).unwrap();
    let parsed =
        eqntide::latex::parse_latex_with_scopes(r"\mathbf{x^2 + y}+\SI{5}{\meter}+\mathord{,}")
            .unwrap();
    editor.insert_parsed(&parsed).unwrap();
    let expected = r"\mathbf{x^{2}+y}+\qty{5}{\metre}+{,}";
    assert_eq!(editor.to_latex(), expected);
    editor.undo();
    assert!(editor.math().children.is_empty());
    editor.redo();
    assert_eq!(editor.to_latex(), expected);
}
