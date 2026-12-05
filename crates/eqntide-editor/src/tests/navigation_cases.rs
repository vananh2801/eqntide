use super::*;

#[test]
fn template_wraps_selection_and_undo_restores_caret() {
    let mut editor = Editor::default();
    editor.insert_text("x+1");
    editor.select_all();
    let before = editor.state.clone();
    editor.insert_template(&MathNode::with_children(
        "mfrac",
        vec![MathNode::new("mrow"), MathNode::new("mrow")],
    ));
    assert_eq!(editor.math().children[0].children[0].children.len(), 3);
    assert!(editor
        .node(editor.caret().node)
        .unwrap()
        .children
        .is_empty());
    editor.undo();
    assert_eq!(editor.state, before);
    editor.redo();
    assert_eq!(editor.math().children[0].tag, "mfrac");
}
