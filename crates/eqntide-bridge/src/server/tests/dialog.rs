use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::server::{start_bridge_server, BridgeServerConfig, BRIDGE_TOKEN_HEADER};

#[test]
fn notify_validates_auth_payload_and_delivers_sanitized_notices() {
    let (sender, receiver) = mpsc::channel();
    let callback: DialogRequestCallback = Arc::new(move |notice| {
        sender.send(notice).unwrap();
    });
    let server = start_bridge_server(BridgeServerConfig {
        dialog_callback: Some(callback),
        ..BridgeServerConfig::new("127.0.0.1:0")
    })
    .unwrap();
    let addr = server.addr();
    let preflight = send_raw_http(addr, &format!(
        "OPTIONS /dialog/notify HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://localhost:3000\r\nAccess-Control-Request-Method: POST\r\nConnection: close\r\n\r\n"
    ));
    assert_eq!(preflight.status, 204);
    for (body, host, origin, token, expected) in [
        (
            r#"{"message":"hello"}"#,
            addr.to_string(),
            "http://localhost:3000",
            "",
            401,
        ),
        (
            r#"{"message":"hello"}"#,
            addr.to_string(),
            "http://localhost:3000",
            "wrong",
            401,
        ),
        (
            r#"{"message":"hello"}"#,
            "evil.example".into(),
            "http://localhost:3000",
            server.auth_token(),
            403,
        ),
        (
            r#"{"message":"hello"}"#,
            addr.to_string(),
            "https://evil.example",
            server.auth_token(),
            403,
        ),
        (
            "{",
            addr.to_string(),
            "http://localhost:3000",
            server.auth_token(),
            400,
        ),
        (
            "{}",
            addr.to_string(),
            "http://localhost:3000",
            server.auth_token(),
            400,
        ),
        (
            r#"{"code":" \u001b[31m ","message":"\u0000\n\t"}"#,
            addr.to_string(),
            "http://localhost:3000",
            server.auth_token(),
            400,
        ),
        (
            r#"{"message":42}"#,
            addr.to_string(),
            "http://localhost:3000",
            server.auth_token(),
            400,
        ),
    ] {
        let response = send_raw_http(addr, &format!(
            "POST /dialog/notify HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n{BRIDGE_TOKEN_HEADER}: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()
        ));
        assert_eq!(response.status, expected, "{body}");
    }
    assert!(receiver.try_recv().is_err());
    for body in [
        r#"{"message":" \u001b[31mhello\u001b[0m\nworld "}"#,
        r#"{"code":" code-only "}"#,
    ] {
        let response = send_raw_http(addr, &format!(
            "POST /dialog/notify HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://localhost:3000\r\n{BRIDGE_TOKEN_HEADER}: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", server.auth_token(), body.len()
        ));
        assert_eq!(response.status, 202);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&response.body).unwrap(),
            serde_json::json!({"status":"accepted"})
        );
        assert_eq!(
            response.headers.get("access-control-allow-origin").unwrap(),
            "http://localhost:3000"
        );
        let notice = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(
            notice,
            serde_json::from_str::<DialogNotifyRequest>(body)
                .unwrap()
                .sanitize()
        );
    }
}

#[test]
fn notify_acknowledges_before_callback_finishes() {
    let (release_sender, release_receiver) = mpsc::channel();
    let release_receiver = Mutex::new(release_receiver);
    let (entered_sender, entered_receiver) = mpsc::channel();
    let callback: DialogRequestCallback = Arc::new(move |_| {
        entered_sender.send(()).unwrap();
        let _ = release_receiver
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(5));
    });
    let server = start_bridge_server(BridgeServerConfig {
        dialog_callback: Some(callback),
        ..BridgeServerConfig::new("127.0.0.1:0")
    })
    .unwrap();
    let addr = server.addr();
    let token = server.auth_token().to_owned();
    let (response_sender, response_receiver) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let body = r#"{"message":"hello"}"#;
        let response = send_raw_http(addr, &format!(
            "POST /dialog/notify HTTP/1.1\r\nHost: {addr}\r\n{BRIDGE_TOKEN_HEADER}: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()
        ));
        response_sender.send(response.status).unwrap();
    });
    entered_receiver
        .recv_timeout(Duration::from_secs(3))
        .unwrap();
    let response = response_receiver.recv_timeout(Duration::from_secs(2));
    release_sender.send(()).unwrap();
    worker.join().unwrap();
    assert_eq!(response.unwrap(), 202);
}
