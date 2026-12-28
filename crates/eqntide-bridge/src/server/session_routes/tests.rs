use std::io::Read;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tiny_http::TestRequest;

use super::*;

#[test]
fn session_routes_report_a_coherent_snapshot_through_update_and_wait() {
    let manager = SessionManager::new();
    let initial_mathml = "<math><mi>x</mi></math>";
    let id = manager.create_session(NewSessionRequest {
        initial_mathml: initial_mathml.into(),
        initial_latex: Some("x".into()),
        initial_font_pt: Some(14.0),
        target_mode: Some("mathtype".into()),
        source_app: Some("word".into()),
        action_id: Some("start".into()),
        ..NewSessionRequest::default()
    });
    let path = format!("/session/{id}");
    let (status, waiting) = route(&manager, Method::Get, &path, "");
    assert_eq!(status, 200);
    assert_eq!(
        waiting,
        json!({
            "status": "ok", "session_id": id, "mathml": initial_mathml,
            "latex": "x", "font_pt": 14.0, "target_mode": "mathtype",
            "state": "waiting", "source_app": "word", "operation": "edit",
            "action_id": "start",
        })
    );

    let updated = r#"{"mathml":"<math><mi>y</mi></math>","target_mode":"omml","action_id":"save","operation":"replace","font_pt":20}"#;
    let (status, _) = route(&manager, Method::Post, &format!("{path}/update"), updated);
    assert_eq!(status, 200);

    let (status, ready) = route(&manager, Method::Get, &path, "");
    assert_eq!(status, 200);
    assert_eq!(
        ready,
        json!({
            "status": "ok", "session_id": id, "mathml": initial_mathml,
            "latex": "x", "font_pt": 14.0, "target_mode": "omml",
            "state": "ready", "source_app": "word", "operation": "replace",
            "action_id": "save",
        })
    );

    let (status, result) = route(&manager, Method::Get, &format!("{path}/wait"), "");
    assert_eq!(status, 200);
    assert_eq!(result["status"], "ready");
    assert_eq!(result["latex"], "y");
    assert_eq!(result["font_pt"], 20.0);
    assert!(result.get("emf_path").is_none());
}

#[test]
fn update_failure_uses_session_diagnostics_and_records_source_payload() {
    let directory = tempfile::tempdir().unwrap();
    let manager = SessionManager::new();
    manager.set_error_report_dir(Some(directory.path().to_owned()));
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&events);
    manager.set_diagnostic_hook(Some(Arc::new(move |event| {
        recorded.lock().unwrap().push(event.clone());
    })));
    let id = manager.create_session(NewSessionRequest {
        source_app: Some("word".into()),
        action_id: Some("start".into()),
        ..NewSessionRequest::default()
    });
    let path = format!("/session/{id}/submit");
    let (status, body) = route(&manager, Method::Post, &path, "{invalid");
    assert_eq!(status, 400);
    assert!(body["error"]
        .as_str()
        .unwrap()
        .starts_with("invalid JSON payload: "));
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].stage, "session_update");
    assert_eq!(events[0].status, Some(400));
    assert_eq!(events[0].session_id.as_deref(), Some(id.as_str()));
    assert_eq!(events[0].action_id.as_deref(), Some("start"));
    assert_eq!(events[0].source_app.as_deref(), Some("word"));
    assert_eq!(events[0].operation.as_deref(), Some("insert"));
    assert_eq!(events[0].context_preview.as_deref(), Some("{invalid"));
    assert_eq!(manager.snapshot(&id).unwrap().state, "waiting");
    let mut bundles = std::fs::read_dir(directory.path()).unwrap();
    let bundle = bundles.next().unwrap().unwrap();
    assert!(bundles.next().is_none());
    let report =
        std::fs::read_to_string(bundle.path().join(bundle.file_name()).with_extension("md"))
            .unwrap();
    assert!(report.contains("Payload (`json`)"));
    assert!(report.contains("{invalid"));
}

fn route(manager: &SessionManager, method: Method, path: &str, body: &'static str) -> (u16, Value) {
    let mut request = TestRequest::new()
        .with_method(method.clone())
        .with_path(path)
        .with_body(body)
        .into();
    let response = handle_session_route(&mut request, &method, path, None, manager, None, None)
        .expect("session route matched");
    let status = response.status_code().0;
    let mut body = Vec::new();
    response.into_reader().read_to_end(&mut body).unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}
