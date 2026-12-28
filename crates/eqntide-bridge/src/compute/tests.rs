use super::*;
use crate::protocol::*;
use eqntide::*;

mod notation;
mod omml;

#[test]
fn semantic_failures_keep_the_existing_http_status_contract() {
    for (kind, expected) in [
        (ServiceErrorKind::InvalidInput, 400),
        (ServiceErrorKind::NotFound, 404),
        (ServiceErrorKind::Unsupported, 422),
        (ServiceErrorKind::Cancelled, 499),
        (ServiceErrorKind::Execution, 500),
    ] {
        let error = ServiceError::new(kind, "conversion failed");
        assert_eq!(service_error_status(&error), expected);
        assert_eq!(error.to_string(), "conversion failed");
    }
}

#[test]
fn dfrac_converts_through_both_office_toggle_targets() {
    for to in ["flat_opc_omml", "flat_opc_mathtype"] {
        let response = convert_snippet(&ConvertSnippetRequest {
            data: r"\dfrac{1}{2}".into(),
            from: "latex".into(),
            to: to.into(),
            font_pt: 12.0,
            ..Default::default()
        })
        .unwrap();
        let recovered = flat_opc_to_mathml(&response.result).unwrap();
        assert!(
            recovered.iter().iter().any(|node| node.tag == "mfrac"),
            "{to}"
        );
        if let Some(path) = response.output.emf_path {
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn convert_snippet_rejects_target_unsupported_constructs_with_422() {
    for source in [
        r"\enclose{longdiv}{144}",
        r"\enclose{roundedbox}{x+y}",
        r"\underddddot{x}",
        r"\enclose{verticalstrike}{x}",
        r"\enclose{circle}{x}",
        r"\enclose{phasorangle}{x}",
    ] {
        for to in ["omml", "flat_opc_omml"] {
            let err = convert_snippet(&ConvertSnippetRequest {
                data: source.into(),
                from: "latex".into(),
                to: to.into(),
                font_pt: 12.0,
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(
                err.kind,
                eqntide::service::ServiceErrorKind::Unsupported,
                "{source} -> {to}: {}",
                err.message
            );
        }
    }

    // MathType rejects verticalstrike, circle, phasorangle.
    for source in [
        r"\enclose{verticalstrike}{x}",
        r"\enclose{circle}{x}",
        r"\enclose{phasorangle}{x}",
    ] {
        for to in ["mathtype", "flat_opc_mathtype"] {
            let err = convert_snippet(&ConvertSnippetRequest {
                data: source.into(),
                from: "latex".into(),
                to: to.into(),
                font_pt: 12.0,
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(
                err.kind,
                eqntide::service::ServiceErrorKind::Unsupported,
                "{source} -> {to}: {}",
                err.message
            );
        }
    }

    // MathType accepts longdiv, roundedbox, underddddot.
    for source in [
        r"\enclose{longdiv}{144}",
        r"\enclose{roundedbox}{x+y}",
        r"\underddddot{x}",
    ] {
        let res = convert_snippet(&ConvertSnippetRequest {
            data: source.into(),
            from: "latex".into(),
            to: "flat_opc_mathtype".into(),
            font_pt: 12.0,
            ..Default::default()
        })
        .expect(source);
        assert!(res.result.contains("Equation.DSMT4"));
        if let Some(path) = res.output.emf_path {
            let _ = std::fs::remove_file(path);
        }
    }

    // Reverse conversion back to LaTeX remains allowed for any construct.
    let rev = convert_snippet(&ConvertSnippetRequest {
        data: "<math><menclose notation=\"longdiv\"><mn>144</mn></menclose></math>".into(),
        from: "mathml".into(),
        to: "latex".into(),
        font_pt: 12.0,
        ..Default::default()
    })
    .unwrap();
    assert!(rev.result.contains("longdiv"));
}

#[test]
fn convert_snippet_rejects_non_finite_or_out_of_range_font_pt() {
    for bad in [f32::NAN, f32::INFINITY, 0.0, -1.0, 10_000.0] {
        let err = convert_snippet(&ConvertSnippetRequest {
            data: "x+1".into(),
            from: "latex".into(),
            to: "emf".into(),
            font_pt: bad,
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(
            err.kind,
            eqntide::service::ServiceErrorKind::InvalidInput,
            "font_pt={bad}"
        );
    }
}

#[test]
fn convert_snippet_picture_emits_emf_png_dimensions_and_metadata() {
    let response = convert_snippet(&ConvertSnippetRequest {
        data: r"\frac{a}{b}".into(),
        from: "latex".into(),
        to: "picture".into(),
        font_pt: 18.0,
        ..Default::default()
    })
    .expect("picture snippet conversion");

    assert_eq!(response.status, "ok");
    assert_eq!(response.output.target_mode.as_deref(), Some("mathtype"));
    assert!(response.output.pptx_path.is_none());
    assert!(response.output.omml.is_none());
    assert!(response.output.width_pt.is_some_and(|val| val > 0.0));
    assert!(response.output.height_pt.is_some_and(|val| val > 0.0));
    assert!(response.output.depth_pt.is_some());
    assert!(response
        .output
        .mathml
        .as_deref()
        .is_some_and(|xml| xml.contains("<mfrac>")));
    assert_eq!(response.output.latex.as_deref(), Some(r"\frac{a}{b}"));

    let emf_path = response.output.emf_path.expect("emf_path");
    let png_path = response.output.png_path.expect("png_path");
    let emf_bytes = std::fs::read(&emf_path).expect("read EMF");
    let png_bytes = std::fs::read(&png_path).expect("read PNG");
    let mtef = eqntide::extract_mtef_from_emf(&emf_bytes).expect("embedded MTEF");
    assert!(eqntide::mtef::decode::mtef_to_mathml(&mtef).is_some());
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    let _ = std::fs::remove_file(emf_path);
    let _ = std::fs::remove_file(png_path);
}

#[test]
fn convert_snippet_pptx_omml_emits_valid_single_slide_package() {
    let response = convert_snippet(&ConvertSnippetRequest {
        data: r"x^2 + y^2 = z^2".into(),
        from: "latex".into(),
        to: "pptx_omml".into(),
        font_pt: 18.0,
        ..Default::default()
    })
    .expect("pptx_omml snippet conversion");

    assert_eq!(response.status, "ok");
    assert_eq!(response.output.target_mode.as_deref(), Some("omml"));
    assert!(response.output.emf_path.is_none());
    assert!(response.output.png_path.is_none());
    assert!(response
        .output
        .omml
        .as_deref()
        .is_some_and(|xml| xml.contains("<m:oMath")));
    assert!(response
        .output
        .mathml
        .as_deref()
        .is_some_and(|xml| xml.contains("<msup>")));
    assert!(response.output.latex.is_some());

    let pptx_path = response.output.pptx_path.expect("pptx_path");
    let file = std::fs::File::open(&pptx_path).expect("open pptx");
    let mut archive = zip::ZipArchive::new(file).expect("valid zip");
    for required in [
        "[Content_Types].xml",
        "_rels/.rels",
        "ppt/presentation.xml",
        "ppt/_rels/presentation.xml.rels",
        "ppt/slides/slide1.xml",
        "ppt/slides/_rels/slide1.xml.rels",
    ] {
        assert!(
            archive.by_name(required).is_ok(),
            "missing pptx part: {required}"
        );
    }

    let mut slide_xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("ppt/slides/slide1.xml").unwrap(),
        &mut slide_xml,
    )
    .unwrap();
    assert!(eqntide::xml::parse(slide_xml.as_bytes()).is_ok());
    assert!(slide_xml.contains("<p:sp>"));
    assert!(slide_xml.contains("<a14:m"));
    assert!(!slide_xml.contains("<m:oMathPara"));
    assert!(slide_xml.contains("<m:oMath"));
    assert!(slide_xml.contains(r#"sz="1800""#));

    let _ = std::fs::remove_file(pptx_path);
}

#[test]
fn convert_snippet_slide_targets_enforce_font_and_compatibility_validation() {
    for bad_font in [0.5, 201.0, f32::NAN] {
        for target in ["picture", "pptx_omml"] {
            let err = convert_snippet(&ConvertSnippetRequest {
                data: "x+1".into(),
                from: "latex".into(),
                to: target.into(),
                font_pt: bad_font,
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(
                err.kind,
                eqntide::service::ServiceErrorKind::InvalidInput,
                "target={target} font={bad_font}"
            );
        }
    }

    for unsupported_omml in [r"\enclose{longdiv}{144}", r"\enclose{roundedbox}{x+y}"] {
        let err = convert_snippet(&ConvertSnippetRequest {
            data: unsupported_omml.into(),
            from: "latex".into(),
            to: "pptx_omml".into(),
            font_pt: 18.0,
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(
            err.kind,
            eqntide::service::ServiceErrorKind::Unsupported,
            "{unsupported_omml}"
        );
    }

    let err = convert_snippet(&ConvertSnippetRequest {
        data: r"\enclose{circle}{x}".into(),
        from: "latex".into(),
        to: "picture".into(),
        font_pt: 18.0,
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.kind, eqntide::service::ServiceErrorKind::Unsupported);
}

#[test]
fn convert_snippets_parallel_preserves_order_and_isolates_errors() {
    use crate::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

    let req = ConvertSnippetsRequest {
        action_id: Some("act-batch-1".into()),
        source_app: Some("word".into()),
        operation: Some("toggle_tex".into()),
        items: vec![
            ConvertSnippetBatchItem {
                id: Some("first".into()),
                data: r"x^2 + 1".into(),
                from: "latex".into(),
                to: "omml".into(),
                font_pt: 12.0,
                symbol_notation: None,
            },
            ConvertSnippetBatchItem {
                id: None,
                data: r"\enclose{longdiv}{144}".into(),
                from: "latex".into(),
                to: "omml".into(),
                font_pt: 12.0,
                symbol_notation: None,
            },
            ConvertSnippetBatchItem {
                id: Some("bad-font".into()),
                data: r"y+1".into(),
                from: "latex".into(),
                to: "omml".into(),
                font_pt: 0.0,
                symbol_notation: None,
            },
            ConvertSnippetBatchItem {
                id: Some("last".into()),
                data: "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>".into(),
                from: "mathml".into(),
                to: "latex".into(),
                font_pt: 12.0,
                symbol_notation: None,
            },
        ],
    };

    let resp = convert_snippets(&req).expect("batch conversion succeeds");
    assert_eq!(resp.status, "ok");
    assert_eq!(resp.action_id.as_deref(), Some("act-batch-1"));
    assert_eq!(resp.summary.found, 4);
    assert_eq!(resp.summary.converted, 2);
    assert_eq!(resp.summary.skipped, 1);
    assert_eq!(resp.summary.errors, 1);
    assert_eq!(resp.results.len(), 4);

    assert_eq!(resp.results[0].id, "first");
    assert!(resp.results[0].ok);
    assert_eq!(resp.results[0].status, 200);
    assert!(resp.results[0]
        .result
        .as_deref()
        .is_some_and(|xml| xml.contains("oMath")));

    // Omitted `id` defaults to its 0-based index string.
    assert_eq!(resp.results[1].id, "1");
    assert!(!resp.results[1].ok);
    assert_eq!(resp.results[1].status, 422);
    assert!(resp.results[1].error.is_some());

    assert_eq!(resp.results[2].id, "bad-font");
    assert!(!resp.results[2].ok);
    assert_eq!(resp.results[2].status, 400);
    assert!(resp.results[2].error.is_some());

    assert_eq!(resp.results[3].id, "last");
    assert!(resp.results[3].ok);
    assert_eq!(resp.results[3].status, 200);
    assert_eq!(resp.results[3].result.as_deref(), Some(r"\frac{a}{b}"));
}

#[test]
fn convert_snippets_rejects_empty_and_oversized_batches() {
    use crate::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

    let empty_err = convert_snippets(&ConvertSnippetsRequest {
        action_id: None,
        source_app: None,
        operation: None,
        items: Vec::new(),
    })
    .unwrap_err();
    assert_eq!(
        empty_err.kind,
        eqntide::service::ServiceErrorKind::InvalidInput
    );

    let oversized_items = (0..=MAX_BATCH_SNIPPETS)
        .map(|idx| ConvertSnippetBatchItem {
            id: Some(idx.to_string()),
            data: "x+1".into(),
            from: "latex".into(),
            to: "picture".into(),
            font_pt: 18.0,
            symbol_notation: None,
        })
        .collect();
    let oversized_err = convert_snippets(&ConvertSnippetsRequest {
        action_id: None,
        source_app: None,
        operation: None,
        items: oversized_items,
    })
    .unwrap_err();
    assert_eq!(
        oversized_err.kind,
        eqntide::service::ServiceErrorKind::InvalidInput
    );
}

#[test]
fn convert_snippets_picture_and_pptx_targets_populate_artifacts() {
    use crate::{ConvertSnippetBatchItem, ConvertSnippetsRequest};

    let resp = convert_snippets(&ConvertSnippetsRequest {
        action_id: Some("act-slide-1".into()),
        source_app: Some("powerpoint".into()),
        operation: Some("toggle_tex".into()),
        items: vec![
            ConvertSnippetBatchItem {
                id: Some("pic".into()),
                data: r"\frac{1}{2}".into(),
                from: "latex".into(),
                to: "picture".into(),
                font_pt: 18.0,
                symbol_notation: None,
            },
            ConvertSnippetBatchItem {
                id: Some("pptx".into()),
                data: r"x^2+y^2".into(),
                from: "latex".into(),
                to: "pptx_omml".into(),
                font_pt: 18.0,
                symbol_notation: None,
            },
        ],
    })
    .expect("slide batch succeeds");
    assert_eq!(resp.summary.converted, 2);

    let pic = &resp.results[0];
    assert_eq!(pic.output.target_mode.as_deref(), Some("mathtype"));
    assert!(pic.output.width_pt.is_some_and(|val| val > 0.0));
    assert!(pic.output.height_pt.is_some_and(|val| val > 0.0));
    assert!(pic.output.depth_pt.is_some());
    let emf_path = pic.output.emf_path.as_deref().expect("emf_path");
    let png_path = pic.output.png_path.as_deref().expect("png_path");
    assert!(std::path::Path::new(emf_path).is_file());
    assert!(std::path::Path::new(png_path).is_file());
    let _ = std::fs::remove_file(emf_path);
    let _ = std::fs::remove_file(png_path);

    let pptx = &resp.results[1];
    assert_eq!(pptx.output.target_mode.as_deref(), Some("omml"));
    assert!(pptx
        .output
        .omml
        .as_deref()
        .is_some_and(|xml| xml.contains("m:oMath")));
    let pptx_path = pptx.output.pptx_path.as_deref().expect("pptx_path");
    assert!(std::path::Path::new(pptx_path).is_file());
    let _ = std::fs::remove_file(pptx_path);
}
