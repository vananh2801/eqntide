use super::*;

#[test]
fn generated_object_ids_fit_the_office_signed_integer_constraint() {
    for _ in 0..1024 {
        let identifier = new_object_id();
        let value = identifier
            .strip_prefix('_')
            .unwrap()
            .parse::<i32>()
            .unwrap();
        assert!(value > 0);
    }
}

#[test]
fn object_runs_define_distinct_picture_types_and_resolve_their_references() {
    let mut document = Element::new(Some(NS_W), Some("w"), "document");
    for index in 1..=2 {
        document.push(make_object_run(
            &format!("rIdOle{index}"),
            &format!("rIdImg{index}"),
            &format!("_x0000_i{index}"),
            &new_object_id(),
            20.0,
            12.0,
            3.0,
        ));
    }
    let types: Vec<_> = document
        .iter()
        .into_iter()
        .filter(|element| element.is(NS_V, "shapetype"))
        .map(|element| element.attr(None, "id").unwrap())
        .collect();
    assert_eq!(types.len(), 2);
    assert_ne!(types[0], types[1]);
    for run in document.elements() {
        let object = run.find(NS_W, "object").unwrap();
        let definition = object.find(NS_V, "shapetype").unwrap();
        let reference = object
            .find(NS_V, "shape")
            .unwrap()
            .attr(None, "type")
            .unwrap();
        assert_eq!(reference.strip_prefix('#'), definition.attr(None, "id"));
    }
}

#[test]
fn fallback_objects_also_define_their_picture_type() {
    let fallback = crate::mathml_to_omml(&crate::MathNode::leaf("mi", "x")).unwrap();
    let alternate = make_ole_xml(
        "rIdOle1",
        "_x0000_i1",
        &new_object_id(),
        914_400,
        457_200,
        &fallback,
    );
    let object = alternate
        .find(NS_MC, "Choice")
        .unwrap()
        .find(NS_W, "r")
        .unwrap()
        .find(NS_W, "object")
        .unwrap();
    let definition = object.find(NS_V, "shapetype").unwrap();
    let shape = object.find(NS_V, "shape").unwrap();
    assert_eq!(
        shape.attr(None, "type").unwrap().strip_prefix('#'),
        definition.attr(None, "id")
    );
}
