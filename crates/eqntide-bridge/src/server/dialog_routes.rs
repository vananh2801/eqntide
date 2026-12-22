//! Authenticated notices and ownership of the single desktop dialog process.
//!
//! POST -> sanitize -> acknowledge -> callback or replace child -> piped JSON

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use tiny_http::Request;

use super::http::{body_error_response, error_response, json_response, read_body, respond};
use super::{verified_desktop_binary_candidates, DialogRequestCallback};
use crate::protocol::DialogNotifyRequest;

/// Owns the active dialog and serializes replacement with server shutdown.
#[derive(Default)]
pub(super) struct DialogDispatcher {
    child: Mutex<Option<Child>>,
    stopped: AtomicBool,
}

impl DialogDispatcher {
    /// Dispatch a sanitized notice without waiting for the dialog to close.
    pub(super) fn dispatch(&self, notice: DialogNotifyRequest) {
        // Library tests must never launch an installed GUI application.
        if cfg!(test) {
            return;
        }
        self.launch(&notice, desktop_dialog_candidates());
    }

    /// Prevent future launches and kill and reap the active dialog.
    pub(super) fn shutdown(&self) {
        let mut active = self.child.lock().unwrap_or_else(|error| error.into_inner());
        self.stopped.store(true, Ordering::SeqCst);
        stop_dialog_child(&mut active);
    }

    fn launch(&self, notice: &DialogNotifyRequest, candidates: Vec<PathBuf>) {
        let mut active = self.child.lock().unwrap_or_else(|error| error.into_inner());
        if self.stopped.load(Ordering::SeqCst) {
            return;
        }
        stop_dialog_child(&mut active);
        for path in candidates {
            match Command::new(&path)
                .arg("--dialog")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(mut child) => {
                    let stdin = child.stdin.take();
                    *active = Some(child);
                    if let Some(mut stdin) = stdin {
                        let notice = notice.clone();
                        // A stalled GUI reader must not block replacement or shutdown.
                        std::thread::spawn(move || {
                            let result = serde_json::to_writer(&mut stdin, &notice)
                                .map_err(std::io::Error::other)
                                .and_then(|()| stdin.flush());
                            if let Err(error) = result {
                                log::warn!("Failed to write dialog notice: {error}");
                            }
                            // Closing stdin signals the end of the JSON payload.
                            drop(stdin);
                        });
                    }
                    return;
                }
                Err(error) => log::debug!("Failed to spawn dialog {}: {error}", path.display()),
            }
        }
        log::warn!("Could not find or launch EqnTide dialog binary");
    }
}

impl Drop for DialogDispatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Validate and acknowledge a notice before dispatching it to the desktop.
pub(super) fn handle_dialog_notify(
    mut request: Request,
    dispatcher: &DialogDispatcher,
    callback: Option<&DialogRequestCallback>,
    origin: Option<&str>,
) {
    let body = match read_body(&mut request) {
        Ok(body) => body,
        Err(error) => {
            respond(request, body_error_response(error, origin));
            return;
        }
    };
    let notice = match serde_json::from_str::<DialogNotifyRequest>(&body) {
        Ok(notice) => notice.sanitize(),
        Err(error) => {
            respond(
                request,
                error_response(400, &format!("invalid JSON payload: {error}"), origin),
            );
            return;
        }
    };
    if notice.code.is_empty() && notice.message.is_empty() {
        respond(
            request,
            error_response(400, "code or message must not be empty", origin),
        );
        return;
    }
    respond(
        request,
        json_response(202, &serde_json::json!({"status": "accepted"}), origin),
    );
    if let Some(callback) = callback {
        callback(notice);
    } else {
        dispatcher.dispatch(notice);
    }
}

fn stop_dialog_child(active: &mut Option<Child>) {
    if let Some(mut child) = active.take() {
        if !matches!(child.try_wait(), Ok(Some(_))) {
            if let Err(error) = child.kill() {
                log::debug!("Failed to kill dialog process {}: {error}", child.id());
            }
        }
        if let Err(error) = child.wait() {
            log::warn!("Failed to reap dialog process {}: {error}", child.id());
        }
    }
}

fn desktop_dialog_candidates() -> Vec<PathBuf> {
    let current_exe = std::env::current_exe().ok();
    let env_bin = std::env::var_os("EQNTIDE_DESKTOP_BIN");
    let local_app_data = std::env::var_os("LOCALAPPDATA");
    let mut candidates = Vec::new();
    if let Some(path) = current_exe.as_ref().filter(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                name.eq_ignore_ascii_case("eqntide-desktop")
                    || name.eq_ignore_ascii_case("eqntide-desktop.exe")
            })
    }) {
        candidates.push(path.clone());
    }
    candidates.extend(verified_desktop_binary_candidates(
        env_bin.as_deref(),
        current_exe.as_deref(),
        local_app_data.as_deref(),
    ));
    candidates
}

#[cfg(test)]
mod tests;
