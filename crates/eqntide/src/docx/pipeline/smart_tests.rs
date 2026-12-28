use super::*;
use crate::docx::package::add_relationship;
use crate::docx::test_support::*;
use crate::docx::to_omml::{collect_referenced_rids, find_mathtype_ole_in_subtree};
use crate::omml::decode::NS_M;

#[test]
fn generated_shape_ids_do_not_collide_with_retained_drawings() {
    let drawings = r#"<w:r><w:pict><v:shape id="_x0000_i1025"/><v:shape id="picture" o:spid="_x0000_i1026"/></w:pict></w:r>"#;
    let source = source_package(&format!("{NATIVE}{NATIVE}{drawings}"));
    for mode in [EmbedMode::Preview, EmbedMode::OmmlFallback] {
        let (bytes, summary) = convert_bytes_with(
            &source,
            &Options {
                mode,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(summary.converted, 2);
        let package = Package::read(&bytes).unwrap();
        let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
        let shapes: Vec<_> = root
            .iter()
            .into_iter()
            .filter(|element| element.is(NS_V, "shape"))
            .collect();
        let ids: Vec<_> = shapes
            .iter()
            .filter_map(|shape| shape.attr(None, "id"))
            .collect();
        assert_eq!(ids.iter().copied().collect::<HashSet<_>>().len(), ids.len());
        assert!(ids.contains(&"_x0000_i1025"));
        assert!(ids.contains(&"picture"));
        assert_eq!(
            shapes
                .iter()
                .find(|shape| shape.attr(None, "id") == Some("picture"))
                .unwrap()
                .attr(Some(NS_O), "spid"),
            Some("_x0000_i1026")
        );
        let equations = find_mathtype_ole_in_subtree(&root);
        assert_eq!(equations.len(), 2);
        for equation in equations {
            let object_id = equation.attr(None, "ObjectID").unwrap();
            assert!(object_id.strip_prefix('_').unwrap().parse::<i32>().is_ok());
            let shape_id = equation.attr(None, "ShapeID").unwrap();
            assert!(!["_x0000_i1025", "_x0000_i1026", "picture"].contains(&shape_id));
            assert!(ids.contains(&shape_id));
        }
        let type_ids: Vec<_> = root
            .iter()
            .into_iter()
            .filter(|element| element.is(NS_V, "shapetype"))
            .filter_map(|element| element.attr(None, "id"))
            .collect();
        assert_eq!(
            type_ids.iter().copied().collect::<HashSet<_>>().len(),
            type_ids.len()
        );
    }
}

#[test]
fn mixed_three_formats_convert_in_order_and_retire_old_parts() {
    let source = mixed_document();
    let (bytes, summary, diagnostics) =
        convert_bytes_with_diagnostics(&source, &Options::default(), None).unwrap();
    assert_eq!(
        summary,
        ConversionSummary {
            found: 3,
            converted: 3,
            ..Default::default()
        }
    );
    assert!(diagnostics.is_empty());
    let package = Package::read(&bytes).unwrap();
    for name in [
        "word/embeddings/oleObject1.bin",
        "word/embeddings/oleObject3.bin",
        "word/media/equation2.emf",
    ] {
        assert!(!package.contains(name), "{name}");
    }
    let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
    assert_eq!(find_mathtype_ole_in_subtree(&root).len(), 3);
    for (index, expected) in [(4, "native"), (5, "z"), (6, "modern")] {
        let ole = package
            .get(&format!("word/embeddings/oleObject{index}.bin"))
            .unwrap();
        let mathml = crate::ole_to_mathml(ole).unwrap();
        let text: String = mathml
            .iter()
            .into_iter()
            .map(|node| node.text.as_str())
            .collect();
        assert_eq!(text, expected);
    }
    let ct = xml::parse(package.get(CT_PATH).unwrap()).unwrap();
    assert!(!collect_override_part_names(&ct).contains("/word/embeddings/oleObject3.bin"));
}

#[test]
fn modern_policy_skips_dsmt_family_but_converts_legacy_omml_and_metafiles() {
    for prog_id in ["Equation.DSMT4", "Equation.DSMT5"] {
        let source = source_package(&format!(
            "{NATIVE}{LEGACY}{METAFILE}{}",
            MODERN.replace("Equation.DSMT4", prog_id)
        ));
        let original = Package::read(&source).unwrap();
        let (bytes, summary) = convert_bytes_with(
            &source,
            &Options {
                retypeset_modern: false,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            summary,
            ConversionSummary {
                found: 3,
                converted: 3,
                ..Default::default()
            }
        );
        let package = Package::read(&bytes).unwrap();
        assert_eq!(
            package.get("word/embeddings/oleObject1.bin"),
            original.get("word/embeddings/oleObject1.bin")
        );
        assert_eq!(
            package.get("word/media/equation2.emf"),
            original.get("word/media/equation2.emf")
        );
        let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
        assert!(collect_referenced_rids(&root).contains("modern"));
        assert!(xml::to_string(&root).contains(prog_id));
    }
}

#[test]
fn alternate_content_fallback_is_counted_once_and_preserved_when_requested() {
    let wrapper = format!(
        r#"<mc:AlternateContent><mc:Choice Requires="mtype">{LEGACY}</mc:Choice><mc:Fallback>{NATIVE}</mc:Fallback></mc:AlternateContent>"#
    );
    for mode in [EmbedMode::Preview, EmbedMode::OmmlFallback] {
        let (bytes, summary) = convert_bytes_with(
            &source_package(&wrapper),
            &Options {
                mode,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(summary.found, 1);
        assert_eq!(summary.converted, 1);
        let package = Package::read(&bytes).unwrap();
        let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
        assert_eq!(find_mathtype_ole_in_subtree(&root).len(), 1);
        assert_eq!(
            root.iter()
                .into_iter()
                .filter(|node| node.is(NS_M, "oMath"))
                .count(),
            usize::from(mode == EmbedMode::OmmlFallback)
        );
        if mode == EmbedMode::OmmlFallback {
            let omath = root
                .iter()
                .into_iter()
                .find(|node| node.is(NS_M, "oMath"))
                .unwrap();
            let original = xml::parse(document(NATIVE).as_bytes()).unwrap();
            let expected = original
                .iter()
                .into_iter()
                .find(|node| node.is(NS_M, "oMath"))
                .unwrap();
            assert_eq!(omath, expected);
        }
    }
}

#[test]
fn legacy_equation2_and_standalone_wmf_honor_png_font_and_fallback_options() {
    for body in [
        LEGACY.replace("Equation.3", "Equation.2"),
        METAFILE.to_owned(),
    ] {
        for mode in [EmbedMode::Preview, EmbedMode::OmmlFallback] {
            let (bytes, summary) = convert_bytes_with(
                &source_package(&body),
                &Options {
                    mode,
                    preview: PreviewFormat::Png,
                    font_pt: Some(18.0),
                    ..Options::default()
                },
            )
            .unwrap();
            assert_eq!(summary.converted, 1);
            let package = Package::read(&bytes).unwrap();
            assert_eq!(
                package.contains("word/media/equation3.png"),
                mode == EmbedMode::Preview
            );
            let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
            assert_eq!(
                root.iter()
                    .into_iter()
                    .filter(|node| node.is(NS_M, "oMath"))
                    .count(),
                usize::from(mode == EmbedMode::OmmlFallback)
            );
        }
    }
}

#[test]
fn ordinary_wmf_and_emf_and_mixed_text_runs_stay_untouched_and_uncounted() {
    for extension in ["wmf", "emf"] {
        let mut package = Package::read(&source_package(
            &METAFILE.replace("<w:pict>", "<w:t>before</w:t><w:pict>"),
        ))
        .unwrap();
        package.set("word/media/legacy.wmf", b"regular illustration".to_vec());
        let rels = String::from_utf8(
            package
                .get("word/_rels/document.xml.rels")
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        if extension == "emf" {
            package.set("word/media/ordinary.emf", b"regular illustration".to_vec());
            package.set(
                "word/_rels/document.xml.rels",
                rels.replace("media/legacy.wmf", "media/ordinary.emf")
                    .into_bytes(),
            );
        }
        let original = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
        let (bytes, summary) = convert_bytes(&package.write().unwrap()).unwrap();
        assert_eq!(summary, ConversionSummary::default());
        let output = Package::read(&bytes).unwrap();
        assert_eq!(
            xml::parse(output.get(DOC_XML_PATH).unwrap()).unwrap(),
            original
        );
        assert_eq!(
            output.get("word/media/legacy.wmf"),
            Some(b"regular illustration".as_slice())
        );
    }
}

#[test]
fn failures_preserve_only_the_failing_equations_and_include_binary_and_xml_payloads() {
    let wide_omml = format!(
        "<m:oMath><m:r><m:t>{}</m:t></m:r></m:oMath>",
        "W".repeat(300)
    );
    let source = source_package(&format!("{LEGACY}{NATIVE}{METAFILE}{MODERN}{wide_omml}"));
    let mut package = Package::read(&source).unwrap();
    package.set(
        "word/embeddings/oleObject3.bin",
        b"corrupt legacy OLE".to_vec(),
    );
    let corrupt_wmf = wmf(&[3, 1, 1, 3, 10, 255]);
    package.set("word/media/legacy.wmf", corrupt_wmf.clone());
    package.set(
        "word/embeddings/oleObject1.bin",
        b"corrupt modern OLE".to_vec(),
    );
    package.set("word/media/equation2.emf", b"no usable preview".to_vec());
    let (bytes, summary, diagnostics) = convert_bytes_with_diagnostics(
        &package.write().unwrap(),
        &Options {
            preview: PreviewFormat::Png,
            ..Options::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(
        summary,
        ConversionSummary {
            found: 5,
            converted: 1,
            errors: 4,
            skipped: 0
        }
    );
    assert_eq!(
        diagnostics
            .iter()
            .map(|entry| entry.equation_index)
            .collect::<Vec<_>>(),
        [1, 3, 4, 5]
    );
    assert_eq!(diagnostics[0].stage, "ole_decode");
    assert_eq!(
        diagnostics[0].binary_payload.as_ref().unwrap().1,
        b"corrupt legacy OLE"
    );
    assert_eq!(diagnostics[1].stage, "metafile_decode");
    assert_eq!(
        diagnostics[1].binary_payload.as_ref().unwrap().1,
        corrupt_wmf
    );
    assert_eq!(
        diagnostics[2].binary_payload.as_ref().unwrap().1,
        b"corrupt modern OLE"
    );
    assert_eq!(diagnostics[3].payload_kind.as_deref(), Some("omml"));
    assert!(diagnostics[3]
        .text_payload
        .as_ref()
        .unwrap()
        .contains("WWWW"));
    assert!(diagnostics
        .iter()
        .all(|entry| entry.part_name == DOC_XML_PATH));
    let output = Package::read(&bytes).unwrap();
    for name in [
        "word/embeddings/oleObject1.bin",
        "word/embeddings/oleObject3.bin",
        "word/media/equation2.emf",
        "word/media/legacy.wmf",
    ] {
        assert!(output.contains(name));
    }
    let root = xml::parse(output.get(DOC_XML_PATH).unwrap()).unwrap();
    let rids = collect_referenced_rids(&root);
    for rid in ["legacy", "modern", "preview", "metafile"] {
        assert!(rids.contains(rid));
    }
}

#[test]
fn mixed_run_preserves_text_other_objects_and_failed_equations() {
    let body = r#"<w:r><w:rPr><w:b/></w:rPr><w:t>before</w:t><w:object><o:OLEObject ProgID="Equation.3" r:id="legacy"/></w:object><w:t>between</w:t><w:object><o:OLEObject ProgID="Equation.2" r:id="missing"/></w:object><w:t>after</w:t></w:r>"#;
    let (bytes, summary) = convert_bytes(&source_package(body)).unwrap();
    assert_eq!(summary.converted, 1);
    assert_eq!(summary.errors, 1);
    let output = Package::read(&bytes).unwrap();
    let root = xml::parse(output.get(DOC_XML_PATH).unwrap()).unwrap();
    let text = xml::to_string(&root);
    for expected in ["before", "between", "after", "missing", "Equation.2"] {
        assert!(text.contains(expected));
    }
    assert!(!root
        .iter()
        .into_iter()
        .filter(|node| node.is(NS_W, "r"))
        .any(|run| run.elements().any(|child| child.is(NS_W, "r"))));
}

#[test]
fn occupied_relationship_ids_and_sparse_part_indices_are_not_reused() {
    let mut source = Package::read(&source_package(&format!("{NATIVE}{LEGACY}"))).unwrap();
    let mut rels = xml::parse(source.get("word/_rels/document.xml.rels").unwrap()).unwrap();
    add_relationship(
        &mut rels,
        "rIdOle1",
        REL_OLEOBJECT,
        "embeddings/oleObject1.bin",
    );
    add_relationship(
        &mut rels,
        "rIdOle3",
        REL_OLEOBJECT,
        "embeddings/oleObject3.bin",
    );
    source.set("word/_rels/document.xml.rels", xml::to_bytes(&rels));
    source.set(
        "word/media/equation50.jpg",
        b"preserved illustration".to_vec(),
    );
    let (bytes, summary) = convert_bytes(&source.write().unwrap()).unwrap();
    assert_eq!(summary.converted, 2);
    let output = Package::read(&bytes).unwrap();
    let root = xml::parse(output.get(DOC_XML_PATH).unwrap()).unwrap();
    let oles = find_mathtype_ole_in_subtree(&root);
    assert_eq!(oles[0].attr(Some(NS_R), "id"), Some("rIdOle2"));
    assert_eq!(oles[1].attr(Some(NS_R), "id"), Some("rIdOle4"));
    assert!(output.contains("word/embeddings/oleObject4.bin"));
    assert!(output.contains("word/media/equation51.emf"));
    assert!(output.contains("word/media/equation52.emf"));
    assert_eq!(
        output.get("word/media/equation50.jpg"),
        Some(b"preserved illustration".as_slice())
    );
}

#[test]
fn mixed_chunks_match_single_worker_and_file_conversion_and_support_cancellation() {
    // Place two equations in the same run across the 128-item boundary.
    let body = format!("{}{}<w:r><w:t>before</w:t><w:object><o:OLEObject ProgID=\"Equation.3\" r:id=\"legacy\"/></w:object><w:object><o:OLEObject ProgID=\"Equation.DSMT4\" r:id=\"modern\"/></w:object><w:t>after</w:t></w:r>{}",
        NATIVE.repeat(126), METAFILE, NATIVE.repeat(130));
    let source = source_package(&body);
    let run = |workers| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(|| convert_bytes(&source).unwrap())
    };
    let (single, summary) = run(1);
    let (parallel, parallel_summary) = run(4);
    assert_eq!(summary, parallel_summary);
    assert_eq!(summary.found, 259);
    assert_eq!(summary.converted, 259);
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("mixed.docx");
    let output = temp.path().join("converted.docx");
    std::fs::write(&input, &source).unwrap();
    assert_eq!(convert(&input, &output).unwrap(), summary);
    let single = Package::read(&single).unwrap();
    for bytes in [parallel, std::fs::read(&output).unwrap()] {
        let package = Package::read(&bytes).unwrap();
        assert_eq!(single.part_names(), package.part_names());
        for name in single
            .part_names()
            .into_iter()
            .filter(|name| name.ends_with(".bin") || name.ends_with(".emf"))
        {
            assert_eq!(single.get(&name), package.get(&name), "{name}");
        }
    }
    let flag = AtomicBool::new(true);
    assert!(matches!(
        convert_bytes_with_cancel(&source, &Options::default(), Some(&flag)),
        Err(Error::Cancelled)
    ));
    std::fs::write(&output, b"existing destination").unwrap();
    assert!(matches!(
        convert_with_cancel(&input, &output, &Options::default(), Some(&flag)),
        Err(Error::Cancelled)
    ));
    assert_eq!(std::fs::read(&output).unwrap(), b"existing destination");
}

#[test]
fn shared_source_relationships_and_other_story_references_keep_their_parts() {
    let mut source = Package::read(&source_package(&format!(
        "{LEGACY}{}",
        MODERN.replace("modern", "legacy")
    )))
    .unwrap();
    // The skipped modern object still references the legacy relationship.
    source.set("word/header1.xml", document(METAFILE).into_bytes());
    source.set("word/_rels/header1.xml.rels",
        br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="metafile" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/equation2.emf"/></Relationships>"#.to_vec());
    let (bytes, summary) = convert_bytes_with(
        &source.write().unwrap(),
        &Options {
            retypeset_modern: false,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(summary.found, 2);
    assert_eq!(summary.converted, 2);
    let output = Package::read(&bytes).unwrap();
    assert!(output.contains("word/embeddings/oleObject3.bin"));
    let rels = xml::parse(output.get("word/_rels/document.xml.rels").unwrap()).unwrap();
    assert!(rels
        .elements()
        .any(|element| element.attr(None, "Id") == Some("legacy")));
    let header = xml::parse(output.get("word/header1.xml").unwrap()).unwrap();
    assert_eq!(find_mathtype_ole_in_subtree(&header).len(), 1);
}

#[test]
fn skipped_modern_wrapper_in_a_mixed_run_keeps_its_original_structure() {
    let wrapper = format!(
        r#"<mc:AlternateContent><mc:Choice Requires="mtype"><w:object><o:OLEObject ProgID="Equation.DSMT4" r:id="modern"/></w:object></mc:Choice><mc:Fallback>{NATIVE}</mc:Fallback></mc:AlternateContent>"#
    );
    let source = source_package(&format!("<w:r><w:t>keep</w:t>{wrapper}</w:r>"));
    let original = Package::read(&source).unwrap();
    let (bytes, summary) = convert_bytes_with(
        &source,
        &Options {
            retypeset_modern: false,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(summary, ConversionSummary::default());
    let output = Package::read(&bytes).unwrap();
    assert_eq!(
        xml::parse(output.get(DOC_XML_PATH).unwrap()).unwrap(),
        xml::parse(original.get(DOC_XML_PATH).unwrap()).unwrap()
    );
}

#[test]
fn direct_legacy_ole_and_metafile_children_of_runs_are_supported() {
    for body in [
        r#"<w:r><o:OLEObject ProgID="Equation.3" r:id="legacy"/></w:r>"#,
        r#"<w:r><v:shape><v:imagedata r:id="metafile"/></v:shape></w:r>"#,
    ] {
        let (bytes, summary) = convert_bytes(&source_package(body)).unwrap();
        assert_eq!(summary.found, 1);
        assert_eq!(summary.converted, 1);
        let output = Package::read(&bytes).unwrap();
        let root = xml::parse(output.get(DOC_XML_PATH).unwrap()).unwrap();
        assert_eq!(find_mathtype_ole_in_subtree(&root).len(), 1);
    }
}

#[test]
fn auto_heading_body_sizes_and_fixed_override_change_preview_dimensions() {
    let mut package = Package::read(&source_package(NATIVE)).unwrap();
    let body = format!(
        r#"<w:pPr><w:pStyle w:val="Heading"/></w:pPr>{NATIVE}</w:p><w:p><w:pPr><w:pStyle w:val="Body"/></w:pPr>{NATIVE}"#
    );
    package.set(DOC_XML_PATH, document(&body).into_bytes());
    package.set("word/styles.xml", br#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:style w:type="paragraph" w:styleId="Heading"><w:rPr><w:sz w:val="32"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Body"><w:rPr><w:sz w:val="26"/></w:rPr></w:style></w:styles>"#.to_vec());
    let source = package.write().unwrap();
    let dimensions = |source: &[u8], font_pt| {
        let (bytes, summary) = convert_bytes_with(
            source,
            &Options {
                font_pt,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(summary.errors, 0);
        let package = Package::read(&bytes).unwrap();
        let root = xml::parse(package.get(DOC_XML_PATH).unwrap()).unwrap();
        fn shapes(element: &xml::Element, result: &mut Vec<String>) {
            if element.local == "shape" {
                result.push(element.attr(None, "style").unwrap().to_owned());
            }
            for child in element.elements() {
                shapes(child, result);
            }
        }
        let mut result = Vec::new();
        shapes(&root, &mut result);
        result
    };
    let auto = dimensions(&source, None);
    let fixed = dimensions(&source, Some(11.0));
    assert_eq!(auto.len(), 2);
    assert_ne!(auto[0], auto[1]);
    assert_eq!(fixed[0], fixed[1]);
    for (index, size) in [16.0, 13.0].into_iter().enumerate() {
        let reference = dimensions(&source, Some(size));
        assert_eq!(auto[index], reference[index]);
    }
    let minimal = source_package(NATIVE);
    assert_eq!(dimensions(&minimal, None), dimensions(&minimal, Some(12.0)));
}
