//! Authenticated TikZ API and session integration.

use std::path::Path;

use eqntide::tikz::{
    decode_shape_tag, extract_tikz_metadata_from_png, TikzEngine, DEFAULT_TIKZ_TEMPLATE,
};
use serde_json::{json, Value};

use super::{
    send_raw_http, start_bridge_server, BridgeServerConfig, ServerHandle, BRIDGE_TOKEN_HEADER,
};

const PICTURE: &str = r"\begin{tikzpicture}\draw (0,0) rectangle (2,1);\end{tikzpicture}";
const PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAX+XDSwAAAABJRU5ErkJggg==";

#[test]
fn routes_require_auth_and_analyze_utf16_text() {
    let server = start_bridge_server(BridgeServerConfig::new("127.0.0.1:0")).unwrap();
    let addr = server.addr();
    for route in ["/tikz/compile", "/tikz/extract", "/analyze/tikz"] {
        let result = send_raw_http(addr, &format!(
            "POST {route} HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
        ));
        assert_eq!(result.status, 401, "{}", result.body);
    }
    let result = request(
        &server,
        "POST",
        "/analyze/tikz",
        json!({
            "text": format!("😀 {PICTURE}"), "caret_utf16": 5,
        }),
        200,
    );
    assert_eq!(result["matches"][0]["utf16_start"], 3);
    assert_eq!(result["matches"][0]["code"], PICTURE);
    assert_eq!(result["enclosing_index"], 0);

    let result = request(
        &server,
        "POST",
        "/tikz/extract",
        json!({"data": PNG_BASE64}),
        200,
    );
    assert_eq!(result, json!({"status": "ok", "is_tikz": false}));
}

#[test]
fn tikz_session_preserves_preview_metadata_and_cleans_up_saved_picture() {
    let (send, receive) = std::sync::mpsc::channel();
    let mut config = BridgeServerConfig::new("127.0.0.1:0");
    config.window_callback = Some(std::sync::Arc::new(move |request| {
        send.send(request).unwrap()
    }));
    let server = start_bridge_server(config).unwrap();
    let opened = request(
        &server,
        "POST",
        "/session/open",
        json!({
            "kind": "tikz", "format": "tikz", "data": PICTURE, "source_app": "powerpoint",
            "width_pt": 125.25,
        }),
        200,
    );
    let id = opened["session_id"].as_str().unwrap();
    let snapshot = request(&server, "GET", &format!("/session/{id}"), Value::Null, 200);
    assert_eq!(snapshot["width_pt"], 125.25);
    assert_eq!(opened["kind"], "tikz");
    assert_eq!(opened["tikz_code"], PICTURE);
    let window = receive
        .recv_timeout(std::time::Duration::from_secs(1))
        .unwrap();
    assert_eq!(window.session_id, id);
    assert_eq!(window.tab.as_deref(), Some("tikz"));
    assert_eq!(window.session_kind.as_deref(), Some("tikz"));
    assert_eq!(window.tikz_code.as_deref(), Some(PICTURE));
    assert_eq!(window.target_mode.as_deref(), Some("tikz"));

    let updated = PICTURE.replace("rectangle", "--");
    request(
        &server,
        "POST",
        &format!("/session/{id}/update"),
        json!({
            "tikz_code": updated, "tikz_png_base64": PNG_BASE64, "tikz_dpi": 144, "width_pt": 12.0,
        }),
        200,
    );
    let result = request(
        &server,
        "GET",
        &format!("/session/{id}/wait?timeout=1"),
        Value::Null,
        200,
    );
    assert_eq!(result["status"], "ready");
    assert_eq!(result["target_mode"], "tikz");
    assert_eq!(result["tikz_code"], updated);
    assert_eq!(result["width_pt"], 12.0);
    assert_eq!(result["height_pt"], 0.5);
    assert_eq!(result["depth_pt"], 0.0);
    let path = Path::new(result["png_path"].as_str().unwrap());
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("eqntide_snippet_"));
    assert_eq!(
        path.parent(),
        Some(crate::artifacts::preview_dir_path().as_path())
    );
    let png = std::fs::read(path).unwrap();
    let embedded = extract_tikz_metadata_from_png(&png).unwrap().unwrap();
    assert_eq!(embedded.code, updated);
    assert_eq!(
        decode_shape_tag(result["tikz_tag"].as_str().unwrap()),
        Some(embedded)
    );
    let encoded = eqntide::base64_encode(&png);

    let package = format!(
        r#"<pkg:package xmlns:pkg="http://schemas.microsoft.com/office/2006/xmlPackage">
        <pkg:part pkg:name="/word/media/image.png" pkg:contentType="image/png">
        <pkg:binaryData>{encoded}</pkg:binaryData></pkg:part></pkg:package>"#
    );
    let extracted = request(
        &server,
        "POST",
        "/tikz/extract",
        json!({"data": package}),
        200,
    );
    assert_eq!(extracted["dpi"], 144);
    assert_eq!(extracted["code"], updated);
    let reopened = request(
        &server,
        "POST",
        "/session/open",
        json!({"kind": "tikz", "data": package}),
        200,
    );
    assert_eq!(reopened["tikz_preview_png_base64"], encoded);
    assert_eq!(reopened["tikz_code"], updated);
    let window = receive
        .recv_timeout(std::time::Duration::from_secs(1))
        .unwrap();
    assert_eq!(
        window.tikz_preview_png_base64.as_deref(),
        Some(encoded.as_str())
    );
    let reopened_id = reopened["session_id"].as_str().unwrap();
    let snapshot = request(
        &server,
        "GET",
        &format!("/session/{reopened_id}"),
        Value::Null,
        200,
    );
    assert_eq!(snapshot["tikz_preview_png_base64"], encoded);
    assert_eq!(snapshot["target_mode"], "tikz");

    request(
        &server,
        "POST",
        &format!("/session/{id}/ack"),
        json!({}),
        200,
    );
    assert!(!path.exists());
    server.session_manager().remove_session(reopened_id);
}

#[test]
fn real_pdflatex_compiles_standalone_and_session_outputs() {
    if !eqntide::tikz::detect_available_tex_engines().contains(&TikzEngine::Pdflatex) {
        eprintln!("skipping TikZ bridge toolchain test: pdflatex is unavailable");
        return;
    }
    let server = start_bridge_server(BridgeServerConfig::new("127.0.0.1:0")).unwrap();
    let result = request(
        &server,
        "POST",
        "/tikz/compile",
        json!({
            "code": PICTURE, "template": DEFAULT_TIKZ_TEMPLATE, "dpi": 800, "background": "white",
        }),
        200,
    );
    assert_eq!(result["engine"], "pdflatex");
    assert_eq!(result["dpi"], 600);
    assert_eq!(result["code"], PICTURE);
    let path = Path::new(result["png_path"].as_str().unwrap());
    let png = std::fs::read(path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(
        extract_tikz_metadata_from_png(&png).unwrap().unwrap().dpi,
        600
    );

    let result = request(
        &server,
        "POST",
        "/tikz/compile",
        json!({
            "code": PICTURE.replace(r"\draw", r"\EqnTideUndefinedCommand"), "template": DEFAULT_TIKZ_TEMPLATE,
        }),
        422,
    );
    assert!(result["error"]
        .as_str()
        .unwrap()
        .contains("Undefined control sequence"));
    assert!(result["log"]
        .as_str()
        .unwrap()
        .contains("EqnTideUndefinedCommand"));

    let opened = request(
        &server,
        "POST",
        "/session/open",
        json!({"kind": "tikz"}),
        200,
    );
    let id = opened["session_id"].as_str().unwrap();
    request(
        &server,
        "POST",
        &format!("/session/{id}/submit"),
        json!({
            "tikz_code": PICTURE, "tikz_template": DEFAULT_TIKZ_TEMPLATE,
        }),
        200,
    );
    let output = request(
        &server,
        "GET",
        &format!("/session/{id}/wait?timeout=1"),
        Value::Null,
        200,
    );
    assert_eq!(output["tikz_code"], PICTURE);
    let path = Path::new(output["png_path"].as_str().unwrap());
    assert!(path.is_file());
    request(
        &server,
        "POST",
        &format!("/session/{id}/ack"),
        json!({}),
        200,
    );
    assert!(!path.exists());
}

fn request(server: &ServerHandle, method: &str, route: &str, body: Value, expected: u16) -> Value {
    let addr = server.addr();
    let token = server.auth_token();
    let body = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let result = send_raw_http(addr, &format!(
        "{method} {route} HTTP/1.1\r\nHost: {addr}\r\n{BRIDGE_TOKEN_HEADER}: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ));
    assert_eq!(result.status, expected, "{method} {route}: {}", result.body);
    serde_json::from_str(&result.body).unwrap()
}
