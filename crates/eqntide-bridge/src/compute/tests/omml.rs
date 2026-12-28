use super::*;
use crate::{ConvertSnippetBatchItem, ConvertSnippetsRequest};
use eqntide::omml::{omml_to_mathml, NS_M};

#[test]
fn snippet_omml_targets_keep_required_empty_limit_arguments() {
    for target in ["omml", "flat_opc_omml"] {
        let response = convert_snippet(&ConvertSnippetRequest {
            data: "<math><mover/><mfrac><munder/><mn>2</mn></mfrac></math>".into(),
            from: "mathml".into(),
            to: target.into(),
            font_pt: 12.0,
            ..Default::default()
        })
        .unwrap();
        let root = eqntide::xml::parse(response.result.as_bytes()).unwrap();
        for tag in ["limUpp", "limLow"] {
            let limit = root
                .iter()
                .into_iter()
                .find(|element| element.is(NS_M, tag))
                .unwrap();
            let children: Vec<_> = limit.elements().collect();
            assert_eq!(children.len(), 2);
            assert!(children[0].is(NS_M, "e"));
            assert!(children[1].is(NS_M, "lim"));
            assert!(children.iter().all(|child| child.is_empty()));
        }
    }
}

#[test]
fn snippet_omml_targets_roundtrip_styled_vietnamese_text_and_spaces() {
    for target in ["omml", "flat_opc_omml"] {
        for variant in ["normal", "bold", "italic", "bold-italic"] {
            let mut text = MathNode::leaf("mtext", " với x ");
            text.set_attr("mathvariant", variant);
            let response = convert_snippet(&ConvertSnippetRequest {
                data: text.to_xml(),
                from: "mathml".into(),
                to: target.into(),
                font_pt: 14.0,
                ..Default::default()
            })
            .unwrap();
            let recovered = if target == "omml" {
                omml_to_mathml(&eqntide::xml::parse(response.result.as_bytes()).unwrap()).unwrap()
            } else {
                flat_opc_to_mathml(&response.result).unwrap()
            };
            assert_eq!(recovered.find_all("mtext"), [&text]);
        }
    }
}

#[test]
fn oversized_matrix_errors_are_isolated_without_successful_output() {
    let oversized = format!(
        "<math><mtable><mtr>{}</mtr></mtable></math>",
        "<mtd><mi>x</mi></mtd>".repeat(65)
    );
    for target in ["omml", "flat_opc_omml"] {
        let error = convert_snippet(&ConvertSnippetRequest {
            data: oversized.clone(),
            from: "mathml".into(),
            to: target.into(),
            font_pt: 12.0,
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(error.kind, eqntide::service::ServiceErrorKind::Execution);
        assert!(error.message.contains("65 columns"));
        assert!(error.message.contains("64"));
        let request = ConvertSnippetsRequest {
            action_id: None,
            source_app: None,
            operation: None,
            items: [
                "<math><mover/></math>",
                oversized.as_str(),
                "<math><mi>y</mi></math>",
            ]
            .into_iter()
            .map(|data| ConvertSnippetBatchItem {
                id: None,
                data: data.into(),
                from: "mathml".into(),
                to: target.into(),
                font_pt: 12.0,
                symbol_notation: None,
            })
            .collect(),
        };
        let response = convert_snippets(&request).unwrap();
        assert_eq!(response.summary.converted, 2);
        assert_eq!(response.summary.errors, 1);
        assert!(response.results[0].ok);
        assert!(!response.results[1].ok);
        assert!(response.results[1].result.is_none());
        assert!(response.results[1].output.omml.is_none());
        assert!(response.results[1]
            .error
            .as_ref()
            .unwrap()
            .contains("65 columns"));
        assert!(response.results[2].ok);
    }
}
