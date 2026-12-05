use super::*;

#[test]
fn insert_structure_splits_token_without_losing_style() {
    let mut styled_node = MathNode::leaf("mi", "ab");
    styled_node.set_attr("mathvariant", "bold");
    let mut editor = Editor::new(&MathNode::with_children("math", vec![styled_node]));
    let id = editor.root().children[0].id;
    editor.set_caret(
        Caret {
            node: id,
            offset: 1,
        },
        false,
    );
    editor.insert_template(&MathNode::with_children(
        "msqrt",
        vec![MathNode::new("mrow")],
    ));
    let math = editor.math();
    let parts = &math.children;
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].text, "a");
    assert_eq!(parts[0].attr("mathvariant"), Some("bold"));
    assert_eq!(parts[1].tag, "msqrt");
    assert_eq!(parts[2].text, "b");
    assert_eq!(parts[2].attr("mathvariant"), Some("bold"));

    // Splitting a direct child token of a fixed-arity container wraps in `<mrow>` to preserve arity.
    let mut frac_editor =
        Editor::new(&MathNode::parse("<math><mfrac><mi>ab</mi><mn>2</mn></mfrac></math>").unwrap());
    let num_id = frac_editor.root().children[0].children[0].id;
    frac_editor.set_caret(
        Caret {
            node: num_id,
            offset: 1,
        },
        false,
    );
    frac_editor.insert_text("(");
    let frac_math = frac_editor.math();
    assert_eq!(frac_math.children[0].children.len(), 2);
    assert_eq!(frac_math.children[0].children[0].tag, "mrow");
    assert_eq!(
        frac_math.children[0].children[0]
            .children
            .iter()
            .map(|child| child.text.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "(", "b"]
    );
}

#[test]
fn matrix_grows_and_redo_is_cleared_after_edit() {
    let math = MathNode::parse("<math><mtable><mtr><mtd/></mtr></mtable></math>").unwrap();
    let mut editor = Editor::new(&math);
    let id = editor.root().children[0].children[0].children[0].id;
    editor.set_caret(
        Caret {
            node: id,
            offset: 0,
        },
        false,
    );
    assert!(editor.grow_matrix(true));
    assert!(editor.grow_matrix(false));
    assert_eq!(editor.math().children[0].children.len(), 2);
    editor.undo();
    editor.insert_text("z");
    let styled_node = editor.math();
    editor.redo();
    assert_eq!(editor.math(), styled_node);
}
