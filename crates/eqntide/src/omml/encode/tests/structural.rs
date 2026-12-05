use super::*;

#[test]
fn matrix_dimension_boundaries_preserve_every_cell() {
    for (row_count, column_count) in [(256, 1), (1, 64)] {
        let math = matrix(row_count, column_count);
        let omml = mathml_to_omml(&math).unwrap();
        let rows = omml.find(NS_M, "m").unwrap().find_all(NS_M, "mr");
        assert_eq!(rows.len(), row_count);
        for (row_index, row) in rows.iter().enumerate() {
            let cells = row.find_all(NS_M, "e");
            assert_eq!(cells.len(), column_count);
            for (column_index, cell) in cells.iter().enumerate() {
                assert_eq!(cell_text(cell), format!("{row_index}:{column_index}"));
            }
        }
    }
}

#[test]
fn oversized_matrices_fail_at_top_level_and_when_nested() {
    for (row_count, column_count, dimension, limit) in
        [(257, 1, "rows", "256"), (1, 65, "columns", "64")]
    {
        for math in [
            matrix(row_count, column_count),
            MathNode::with_children(
                "mfrac",
                vec![matrix(row_count, column_count), MathNode::leaf("mn", "1")],
            ),
            MathNode::with_children(
                "mtable",
                vec![MathNode::with_children(
                    "mtr",
                    vec![MathNode::with_children(
                        "mtd",
                        vec![matrix(row_count, column_count)],
                    )],
                )],
            ),
        ] {
            let error = mathml_to_omml_xml(&math).unwrap_err();
            assert!(matches!(error, Error::Xml(_)));
            let message = error.to_string();
            assert!(message.contains(dimension), "{message}");
            assert!(message.contains(limit), "{message}");
        }
    }
    let mut ragged = matrix(1, 1);
    ragged.children.extend(matrix(1, 65).children);
    assert!(mathml_to_omml(&ragged)
        .unwrap_err()
        .to_string()
        .contains("65 columns"));
}

#[test]
fn matrix_guards_run_before_cell_encoding() {
    for mut math in [matrix(257, 1), matrix(1, 65)] {
        let mut nested = MathNode::leaf("mi", "x");
        for _ in 0..260 {
            nested = MathNode::with_children("msqrt", vec![nested]);
        }
        math.children[0].children[0].children = vec![nested];
        assert!(matches!(mathml_to_omml(&math), Err(Error::Xml(_))));
    }
}

#[test]
fn ragged_matrix_uses_widest_supported_row_and_preserves_alignment() {
    let math = MathNode::parse(
        r#"<mtable columnalign="left right">
        <mtr><mtd><mi>x</mi></mtd><mi>ignored cell</mi></mtr>
        <mi>ignored row</mi>
        <mtr><mtd><mi>y</mi></mtd><mtd/><mtd><mn>3</mn></mtd></mtr>
        <mtr/>
    </mtable>"#,
    )
    .unwrap();
    let omml = mathml_to_omml(&math).unwrap();
    let matrix = omml.find(NS_M, "m").unwrap();
    let rows = matrix.find_all(NS_M, "mr");
    assert_eq!(rows.len(), 3);
    for (row, expected) in rows
        .iter()
        .zip([["x", "", ""], ["y", "", "3"], ["", "", ""]])
    {
        let cells = row.find_all(NS_M, "e");
        assert_eq!(cells.len(), 3);
        for (cell, expected_text) in cells.iter().zip(expected) {
            assert_eq!(cell_text(cell), expected_text);
            if expected_text.is_empty() {
                assert!(cell.is_empty());
            }
        }
    }
    let columns = matrix
        .find(NS_M, "mPr")
        .unwrap()
        .find(NS_M, "mcs")
        .unwrap()
        .find_all(NS_M, "mc");
    assert_eq!(columns.len(), 3);
    for (column, alignment) in columns.iter().zip(["left", "right", "right"]) {
        let properties = column.find(NS_M, "mcPr").unwrap();
        assert_eq!(
            properties
                .find(NS_M, "count")
                .unwrap()
                .attr(Some(NS_M), "val"),
            Some("1")
        );
        assert_eq!(
            properties
                .find(NS_M, "mcJc")
                .unwrap()
                .attr(Some(NS_M), "val"),
            Some(alignment)
        );
    }
}

#[test]
fn matrix_dimensions_ignore_unsupported_rows_and_cells() {
    let mut math = matrix(256, 1);
    math.children.extend(vec![MathNode::new("mi"); 65]);
    math.children[0]
        .children
        .extend(vec![MathNode::new("mi"); 65]);
    let omml = mathml_to_omml(&math).unwrap();
    let rows = omml.find(NS_M, "m").unwrap().find_all(NS_M, "mr");
    assert_eq!(rows.len(), 256);
    assert!(rows.iter().all(|row| row.find_all(NS_M, "e").len() == 1));
}

fn matrix(row_count: usize, column_count: usize) -> MathNode {
    MathNode::with_children(
        "mtable",
        (0..row_count)
            .map(|row_index| {
                MathNode::with_children(
                    "mtr",
                    (0..column_count)
                        .map(|column_index| {
                            MathNode::with_children(
                                "mtd",
                                vec![MathNode::leaf(
                                    "mtext",
                                    &format!("{row_index}:{column_index}"),
                                )],
                            )
                        })
                        .collect(),
                )
            })
            .collect(),
    )
}

fn cell_text(cell: &Element) -> String {
    cell.iter()
        .into_iter()
        .filter(|element| element.is(NS_M, "t"))
        .map(Element::text)
        .collect()
}

#[test]
fn childless_limits_have_required_arguments_at_every_position() {
    for (tag, limit_tag) in [("mover", "limUpp"), ("munder", "limLow")] {
        for source in [
            format!("<math><{tag}/></math>"),
            format!("<math><mfrac><{tag}/><mn>2</mn></mfrac></math>"),
            format!("<math><mtable><mtr><mtd><{tag}/></mtd></mtr></mtable></math>"),
        ] {
            let math = MathNode::parse(&source).unwrap();
            let omml = mathml_to_omml(&math).unwrap();
            let limit = omml
                .iter()
                .into_iter()
                .find(|element| element.is(NS_M, limit_tag))
                .unwrap();
            let arguments: Vec<_> = limit.elements().collect();
            assert_eq!(arguments.len(), 2, "{source}");
            assert!(arguments[0].is(NS_M, "e"));
            assert!(arguments[1].is(NS_M, "lim"));
            assert!(arguments.iter().all(|argument| argument.is_empty()));
            if source.contains("mfrac") {
                let fraction = omml.find(NS_M, "f").unwrap();
                assert!(fraction
                    .find(NS_M, "num")
                    .unwrap()
                    .find(NS_M, limit_tag)
                    .is_some());
                assert_eq!(
                    fraction
                        .find(NS_M, "den")
                        .unwrap()
                        .find(NS_M, "r")
                        .unwrap()
                        .find(NS_M, "t")
                        .unwrap()
                        .text(),
                    "2"
                );
            } else if source.contains("mtable") {
                assert!(omml
                    .find(NS_M, "m")
                    .unwrap()
                    .find(NS_M, "mr")
                    .unwrap()
                    .find(NS_M, "e")
                    .unwrap()
                    .find(NS_M, limit_tag)
                    .is_some());
            }
        }
    }
}

#[test]
fn one_child_and_populated_limits_preserve_base_and_limit() {
    for (tag, limit_tag) in [("mover", "limUpp"), ("munder", "limLow")] {
        for (suffix, expected_limit) in [("", ""), ("<mi>n</mi>", "n")] {
            let math = MathNode::parse(&format!("<{tag}><mi>x</mi>{suffix}</{tag}>")).unwrap();
            let omml = mathml_to_omml(&math).unwrap();
            let limit = omml.find(NS_M, limit_tag).unwrap();
            let arguments: Vec<_> = limit.elements().collect();
            assert_eq!(arguments.len(), 2);
            assert!(arguments[0].is(NS_M, "e"));
            assert!(arguments[1].is(NS_M, "lim"));
            assert_eq!(
                arguments[0]
                    .find(NS_M, "r")
                    .unwrap()
                    .find(NS_M, "t")
                    .unwrap()
                    .text(),
                "x"
            );
            let limit_text: String = arguments[1]
                .iter()
                .into_iter()
                .filter(|element| element.is(NS_M, "t"))
                .map(Element::text)
                .collect();
            assert_eq!(limit_text, expected_limit);
        }
    }
}
