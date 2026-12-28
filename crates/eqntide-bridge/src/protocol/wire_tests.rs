use super::*;

#[test]
fn session_wait_serializes_ready_and_terminal_states_with_the_same_keys() {
    let ready = r#"{"status":"ready","session_id":"test","target_mode":"mathtype","mathml":"<math/>","latex":"x","flat_opc":"package","omml":"equation","emf_path":"test.emf","png_path":"test.png","width_pt":16.0,"height_pt":12.0,"depth_pt":4.0,"font_pt":14.0}"#;
    let response: SessionWaitResponse = serde_json::from_str(ready).unwrap();
    assert!(response.output.as_ref().unwrap().pptx_path.is_none());
    assert_eq!(serde_json::to_string(&response).unwrap(), ready);

    for status in ["cancelled", "timeout"] {
        let expected = format!(r#"{{"status":"{status}","session_id":"test"}}"#);
        let response: SessionWaitResponse = serde_json::from_str(&expected).unwrap();
        assert!(response.output.is_none());
        assert_eq!(serde_json::to_string(&response).unwrap(), expected);
    }
}

#[test]
fn snippet_responses_keep_optional_equation_fields_flat() {
    let single = r#"{"status":"ok","result":"package","target_mode":"omml","pptx_path":"test.pptx","omml":"equation","mathml":"<math/>","latex":"x","width_pt":16.0}"#;
    let response: ConvertSnippetResponse = serde_json::from_str(single).unwrap();
    assert!(response.output.emf_path.is_none());
    assert_eq!(serde_json::to_string(&response).unwrap(), single);

    let batch = r#"{"id":"test","ok":true,"status":200,"result":"package","target_mode":"omml","pptx_path":"test.pptx","omml":"equation","mathml":"<math/>","latex":"x","width_pt":16.0}"#;
    let item: ConvertSnippetBatchResult = serde_json::from_str(batch).unwrap();
    assert_eq!(serde_json::to_string(&item).unwrap(), batch);

    let failed = r#"{"id":"test","ok":false,"status":422,"error":"invalid equation"}"#;
    let item: ConvertSnippetBatchResult = serde_json::from_str(failed).unwrap();
    assert_eq!(serde_json::to_string(&item).unwrap(), failed);
}
