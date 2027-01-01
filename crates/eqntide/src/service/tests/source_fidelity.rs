use super::*;
use crate::mtef::decode::{try_mtef_to_decoded, try_ole_to_decoded};
use crate::{
    base64_decode, base64_encode, extract_mtef_from_emf, mathml_to_mtef_bytes, SymbolNotation,
};

fn extract_flat_opc_binary_part(flat_opc: &str, content_type: &str) -> Vec<u8> {
    const NS_PKG: &str = "http://schemas.microsoft.com/office/2006/xmlPackage";
    let root = crate::xml::parse(flat_opc.as_bytes()).unwrap();
    let part = root
        .iter()
        .into_iter()
        .find(|el| el.local == "part" && el.attr(Some(NS_PKG), "contentType") == Some(content_type))
        .unwrap_or_else(|| panic!("missing Flat OPC part with contentType={content_type}"));
    let data = part
        .iter()
        .into_iter()
        .find(|el| el.local == "binaryData")
        .unwrap();
    base64_decode(&data.text().split_whitespace().collect::<String>()).unwrap()
}

#[test]
fn convert_snippet_and_batch_toggle_preserve_explicit_scopes_and_embed_matching_mtef() {
    for source in [
        r"\qty{4.7}{\kilo\ohm}",
        r"\qty{1.602e-19}{\coulomb}",
        r"\mathit{ABC}",
        r"\mathrm{kg/m}",
        r"\mathbf{(c.g.c)}",
        r"\mathbf{x^2-2x+1=0}",
        r"\mathbf{a}\mathbf{b}",
    ] {
        let mt_response = convert_snippet(&ConvertSnippetRequest {
            data: source.into(),
            from: "latex".into(),
            to: "mathtype".into(),
            font_pt: 12.0,
            symbol_notation: SymbolNotation::Textbook,
        })
        .unwrap();

        let ole_bin = extract_flat_opc_binary_part(
            &mt_response.result,
            "application/vnd.openxmlformats-officedocument.oleObject",
        );
        let embedded_emf = extract_flat_opc_binary_part(&mt_response.result, "image/x-emf");
        let artifact_emf = mt_response
            .artifacts
            .iter()
            .find(|artifact| artifact.kind == ArtifactKind::Emf)
            .expect("EMF artifact")
            .bytes
            .clone();
        assert_eq!(embedded_emf, artifact_emf, "{source}");

        let ole_mtef = crate::extract_mtef_from_ole(&ole_bin).unwrap();
        let emf_mtef = extract_mtef_from_emf(&embedded_emf).unwrap();
        assert_eq!(ole_mtef, emf_mtef, "{source}");
        assert_eq!(
            try_ole_to_decoded(&ole_bin)
                .unwrap()
                .unwrap()
                .verified_source
                .as_deref(),
            Some(source),
            "{source}"
        );
        assert_eq!(
            try_mtef_to_decoded(&emf_mtef)
                .unwrap()
                .unwrap()
                .verified_source
                .as_deref(),
            Some(source),
            "{source}"
        );

        for (from_hint, payload) in [
            ("flat_opc_mathtype", mt_response.result.clone()),
            ("ole_base64", base64_encode(&ole_bin)),
            ("emf_base64", base64_encode(&embedded_emf)),
        ] {
            let decoded = decode_input_with_source(&payload, from_hint).unwrap();
            assert_eq!(
                decoded.verified_source.as_deref(),
                Some(source),
                "{from_hint}: {source}"
            );

            let toggled = convert_snippet(&ConvertSnippetRequest {
                data: payload.into(),
                from: from_hint.into(),
                to: "latex".into(),
                font_pt: 12.0,
                symbol_notation: SymbolNotation::Textbook,
            })
            .unwrap();
            assert_eq!(toggled.result, source, "toggle {from_hint}: {source}");
        }

        let batch = convert_flat_opc_batch(&ConvertFlatOpcBatchRequest {
            flat_opc: mt_response.result.into(),
            target_kind: FlatOpcSelection::InlineShapes,
            expected_count: Some(1),
        })
        .unwrap();
        assert_eq!(batch.extracted_count, 1);
        assert_eq!(batch.items[0].latex.as_deref(), Some(source), "{source}");
    }
}

#[test]
fn comment_free_mtef_reopens_without_verified_source_and_writes_comment_on_resave() {
    let original_math = crate::latex::parse_latex_to_mathml(r"x+1").unwrap();
    let records = mathml_to_mtef_bytes(&original_math).unwrap();
    let comment_free_mtef = crate::mtef::build_mtef(&records);
    let comment_free_ole =
        crate::ole::make_ole(&crate::mtef::wrap_equation_native(&comment_free_mtef)).unwrap();
    let ole_b64 = base64_encode(&comment_free_ole);

    let decoded = decode_input_with_source(&ole_b64, "ole_base64").unwrap();
    assert_eq!(decoded.verified_source, None);

    let resaved = convert_snippet(&ConvertSnippetRequest {
        data: ole_b64.into(),
        from: "ole_base64".into(),
        to: "mathtype".into(),
        font_pt: 12.0,
        symbol_notation: SymbolNotation::Textbook,
    })
    .unwrap();
    let resaved_decoded = decode_input_with_source(&resaved.result, "flat_opc_mathtype").unwrap();
    assert_eq!(
        resaved_decoded.verified_source.as_deref(),
        Some(original_math.to_latex().as_str())
    );
}

#[test]
fn display_toggle_keeps_delimiters_on_separate_lines() {
    for body in [
        "\r\\begin{matrix}\r  x \\\\\r  y\r\\end{matrix}\r",
        "\u{000b}\\begin{matrix}\u{000b}  x \\\\\u{000b}  y\u{000b}\\end{matrix}\u{000b}",
    ] {
        let text = format!("$${body}$$");
        let matches = crate::latex::scan_delimited_latex(&text, 4096);
        assert_eq!(matches[0].latex, body);
        let output = convert_snippet(&ConvertSnippetRequest {
            data: matches[0].latex.as_str().into(),
            from: "latex".into(),
            to: "flat_opc_mathtype".into(),
            font_pt: 12.0,
            symbol_notation: SymbolNotation::Textbook,
        })
        .unwrap();
        let decoded = decode_input_with_source(&output.result, "flat_opc_mathtype").unwrap();
        assert_eq!(decoded.verified_source.as_deref(), Some(body));
    }
}
