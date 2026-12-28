//! Blocking I/O adapters. All bridge requests run off the GUI thread.

use crate::i18n::TextKey;
use crate::status::StatusMessage;
use crate::Event;
use crate::EventSender as Sender;
use eqntide_bridge::{DesktopWindowRequest, HealthResponse, WindowRequestCallback};
use std::sync::Arc;
use std::time::Duration;

/// Creates an HTTP client agent configured for loopback bridge calls with a 15-second timeout.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .proxy(None)
        .build()
        .into()
}

/// Loads the per-user authentication token used to talk to the local bridge server.
fn bridge_token() -> Result<String, StatusMessage> {
    let path = eqntide_bridge::bridge_token_path().ok_or(TextKey::BridgeTokenPathError)?;
    let raw = std::fs::read_to_string(&path).map_err(|err| {
        StatusMessage::format(
            TextKey::BridgeTokenReadError,
            &[
                ("path", &path.display().to_string()),
                ("err", &err.to_string()),
            ],
        )
    })?;
    let token = raw.trim();
    if token.is_empty() {
        return Err(TextKey::BridgeEmptyToken.into());
    }
    Ok(token.to_owned())
}

/// Performs an authenticated GET request against `base_url` and parses JSON.
pub fn get_with_base(base_url: &str, path: &str, token: &str) -> Result<serde_json::Value, String> {
    agent()
        .get(format!("{base_url}{path}"))
        .header(eqntide_bridge::BRIDGE_TOKEN_HEADER, token)
        .call()
        .map_err(|err| err.to_string())?
        .body_mut()
        .read_json()
        .map_err(|err| err.to_string())
}

/// Performs an authenticated JSON POST request against `base_url` and parses the response JSON.
pub fn post_with_base(
    base_url: &str,
    path: &str,
    body: &impl serde::Serialize,
    token: &str,
) -> Result<serde_json::Value, String> {
    agent()
        .post(format!("{base_url}{path}"))
        .header(eqntide_bridge::BRIDGE_TOKEN_HEADER, token)
        .send_json(body)
        .map_err(|err| err.to_string())?
        .body_mut()
        .read_json()
        .map_err(|err| err.to_string())
}

/// Performs an authenticated GET request against the local EqnTide bridge.
pub(crate) fn get(path: &str) -> Result<serde_json::Value, StatusMessage> {
    let token = bridge_token()?;
    get_with_base("http://127.0.0.1:17890", path, &token).map_err(StatusMessage::from)
}

/// Performs an authenticated JSON POST request against the local EqnTide bridge.
pub(crate) fn post(
    path: &str,
    body: &impl serde::Serialize,
) -> Result<serde_json::Value, StatusMessage> {
    let token = bridge_token()?;
    post_with_base("http://127.0.0.1:17890", path, body, &token).map_err(StatusMessage::from)
}

/// Spawns or attaches to the local EqnTide bridge HTTP server on port 17890.
pub fn start_bridge(tx: Sender<Event>) {
    std::thread::spawn(move || {
        let events = tx.clone();
        let callback: WindowRequestCallback = Arc::new(move |req: DesktopWindowRequest| {
            let _ = events.send(Event::Window(req));
        });
        let result = match eqntide_bridge::start_bridge_server(eqntide_bridge::BridgeServerConfig {
            window_callback: Some(callback),
            ..eqntide_bridge::BridgeServerConfig::new("127.0.0.1:17890")
        }) {
            Ok(handle) => Ok(Some(handle)),
            Err(err) => healthy().map(|_| None).map_err(|reason| {
                StatusMessage::with_messages(
                    TextKey::BridgeUnavailable,
                    [("err", err.to_string().into()), ("reason", reason)],
                )
            }),
        };
        #[cfg(target_os = "macos")]
        let connected = result.is_ok();
        let _ = tx.send(Event::Bridge(result));
        #[cfg(target_os = "macos")]
        if connected {
            use eqntide_bridge::macos_wps::{configure, Action};
            match configure(Action::Startup) {
                Ok(0) => {}
                Ok(_) => {
                    let _ = tx.send(Event::WpsNotice(TextKey::BridgeWpsUpdated.into()));
                }
                Err(error) => {
                    let _ = tx.send(Event::WpsNotice(StatusMessage::with_detail(
                        TextKey::BridgeWpsSetupFailed,
                        "error",
                        error,
                    )));
                }
            }
        }
    });
}

/// Opens `path` (or its parent directory if `path` is a file) in the system file manager.
pub fn open_folder(path: &std::path::Path) -> Result<(), String> {
    let path = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn healthy() -> Result<(), StatusMessage> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .proxy(None)
        .build()
        .into();
    let health: HealthResponse = agent
        .get("http://127.0.0.1:17890/health")
        .call()
        .map_err(|err| err.to_string())?
        .body_mut()
        .read_json()
        .map_err(|err| err.to_string())?;
    if health.status == "ok" && health.server == "eqntide-bridge" {
        #[cfg(target_os = "macos")]
        {
            // Refuse a bridge owned by a different login before sending credentials.
            let owner = eqntide::config::effective_uid().to_string();
            let status = std::process::Command::new("/usr/sbin/lsof")
                .args([
                    "-nP",
                    "-a",
                    "-u",
                    &owner,
                    "-iTCP:17890",
                    "-sTCP:LISTEN",
                    "-t",
                ])
                .stdout(std::process::Stdio::null())
                .status()
                .map_err(|err| err.to_string())?;
            if !status.success() || get("/target")?["status"] != "ok" {
                return Err(TextKey::BridgeWrongLogin.into());
            }
        }
        Ok(())
    } else {
        Err(TextKey::BridgePortOccupied.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_client_authenticates_against_token_protected_bridge() {
        let token = "test-bridge-token-0123456789abcdef".to_string();
        let server = eqntide_bridge::start_bridge_server(eqntide_bridge::BridgeServerConfig {
            auth_token: Some(token.clone()),
            ..eqntide_bridge::BridgeServerConfig::new("127.0.0.1:0")
        })
        .unwrap();
        let base = format!("http://{}", server.addr());
        let sid = server
            .session_manager()
            .create_session(eqntide_bridge::NewSessionRequest {
                initial_mathml: "<math><mi>x</mi></math>".into(),
                initial_font_pt: Some(12.0),
                ..eqntide_bridge::NewSessionRequest::default()
            });

        assert!(get_with_base(&base, &format!("/session/{sid}"), "wrong-token").is_err());
        let fetched =
            get_with_base(&base, &format!("/session/{sid}"), server.auth_token()).unwrap();
        assert_eq!(fetched["session_id"], sid);

        let updated = post_with_base(
            &base,
            &format!("/session/{sid}/cancel"),
            &serde_json::json!({}),
            server.auth_token(),
        )
        .unwrap();
        assert_eq!(updated["status"], "cancelled");
    }
}
