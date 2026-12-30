//! Desktop activation and queueing for Office, URI, and file requests.

use super::{App, Intent, TextKey};
use crate::{
    app::{
        tikz::{is_tikz_request, merge_tikz_window_payload},
        AppTab,
    },
    runtime,
    settings::DocumentTarget,
    Event,
};
use eframe::egui;
use eqntide_bridge::DesktopWindowRequest;
use std::path::PathBuf;

impl App {
    /// Handles CLI file arguments or `eqntide:` custom URIs once the bridge is ready.
    pub(in crate::app) fn handle_launch_args(&mut self, args: Vec<String>, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        for arg in args {
            if arg.starts_with("eqntide:") {
                match eqntide_bridge::parse_custom_uri(&arg) {
                    Ok(action) if action.command == "open" => {
                        if action.tab.as_deref() == Some("batch") {
                            self.navigation.tab = AppTab::Batch;
                        }
                        if let Some(id) = action.session_id {
                            if eqntide_bridge::is_valid_session_id(&id)
                                && self.office.session.as_ref() != Some(&id)
                                && !self
                                    .office
                                    .queue
                                    .iter()
                                    .any(|queued| queued.session_id == id)
                            {
                                self.handle_window_request(
                                    DesktopWindowRequest {
                                        session_id: id,
                                        tab: action.tab,
                                        target_mode: action.target_mode,
                                        ..Default::default()
                                    },
                                    ctx,
                                );
                            }
                        } else if let Some(data) = action.data {
                            match eqntide::service::decode_input_with_source(
                                &data,
                                action.format.as_deref().unwrap_or("auto"),
                            ) {
                                Ok(decoded) => {
                                    self.handle_window_request(
                                        DesktopWindowRequest {
                                            session_id: String::new(),
                                            mathml: Some(decoded.math.to_xml()),
                                            latex: decoded.verified_source,
                                            tab: action.tab,
                                            target_mode: action.target_mode,
                                            ..Default::default()
                                        },
                                        ctx,
                                    );
                                }
                                Err(err) => {
                                    let msg = err.to_string();
                                    let saved = self.record_editor_error(
                                        "uri_decode",
                                        &msg,
                                        action.session_id.as_deref(),
                                        None,
                                        None,
                                        Some("uri"),
                                        Some(&arg),
                                    );
                                    self.status = self.status_with_report(msg, saved.as_deref());
                                }
                            }
                        } else {
                            self.handle_window_request(
                                DesktopWindowRequest {
                                    tab: action.tab,
                                    ..Default::default()
                                },
                                ctx,
                            );
                        }
                    }
                    Ok(_) => self.status = TextKey::SessionUnsupportedUri.into(),
                    Err(err) => {
                        let saved = self.record_editor_error(
                            "uri_parse",
                            err,
                            None,
                            None,
                            None,
                            Some("uri"),
                            Some(&arg),
                        );
                        self.status = self.status_with_report(err, saved.as_deref());
                    }
                }
            } else {
                let path = PathBuf::from(arg);
                if path.exists() {
                    self.navigation.tab = AppTab::Batch;
                    self.add_files(vec![path]);
                }
            }
        }
    }

    /// Enqueues an incoming Office bridge window request and opens it or prompts if dirty.
    pub(in crate::app) fn handle_window_request(
        &mut self,
        request: DesktopWindowRequest,
        ctx: &egui::Context,
    ) {
        if request.session_id.is_empty() && request.mathml.is_none() {
            if request.tab.as_deref() == Some("batch") {
                self.navigation.tab = AppTab::Batch;
                return;
            }
            if !is_tikz_request(&request) {
                return;
            }
            if request.tikz_code.is_none()
                && request.tikz_template.is_none()
                && request.tikz_engine.is_none()
                && request.tikz_dpi.is_none()
                && request.tikz_background.is_none()
                && request.tikz_preview_png_base64.is_none()
            {
                self.activate_tikz_tab();
                return;
            }
        }
        if !request.session_id.is_empty()
            && (self.office.session.as_ref() == Some(&request.session_id)
                || self.office.loading_session.as_ref() == Some(&request.session_id)
                || self
                    .office
                    .queue
                    .iter()
                    .any(|queued| queued.session_id == request.session_id))
        {
            return;
        }
        self.office.queue.push_back(request);
        self.advance_session_queue(ctx);
    }

    /// Opens queued work or prompts once the current modal and session operation allow it.
    pub(in crate::app) fn advance_session_queue(&mut self, ctx: &egui::Context) {
        if self.office.queue.is_empty()
            || self.office.busy
            || self.office.pending.is_some()
            || self.tikz.template_missing_placeholder_warning
        {
            return;
        }
        if self.is_dirty() || self.office.session.is_some() {
            self.request_next_session();
        } else {
            self.load_next(ctx);
        }
    }

    /// Requests a queued session transition and stops an outstanding preview.
    pub(in crate::app) fn request_next_session(&mut self) {
        self.office.pending = Some(Intent::Next);
        if !self.is_tikz_saving() {
            self.tikz.cancel_compile();
        }
    }

    /// Pops the next queued window/session request and loads it into the editor.
    pub(super) fn load_next(&mut self, ctx: &egui::Context) {
        self.office.pending = None;
        if let Some(request) = self.office.queue.pop_front() {
            if is_tikz_request(&request) {
                self.activate_tikz_tab();
                if request.session_id.is_empty() {
                    let mut value = serde_json::json!({});
                    merge_tikz_window_payload(&mut value, request);
                    self.load_tikz_source(ctx, &value);
                    return;
                }
            } else {
                self.navigation.tab = AppTab::Editor;
            }
            self.navigation.active_editor_focus = self.persisted.startup_focus;
            self.navigation.pending_focus_restore = Some(self.persisted.startup_focus);
            if request.session_id.is_empty() {
                self.office.session_operation = None;
                self.office.session_source_app = None;
                if self.load_math(
                    request.mathml.as_deref().unwrap_or(""),
                    request.latex.as_deref(),
                    request.font_pt,
                ) {
                    if let Some(mode) = request
                        .target_mode
                        .as_deref()
                        .and_then(DocumentTarget::from_code)
                    {
                        self.office.output_overrides.target = Some(mode);
                        self.document.saved_mode = self.target();
                    }
                }
            } else if !eqntide_bridge::is_valid_session_id(&request.session_id) {
                self.report_session_load_status(TextKey::SessionInvalidId.into());
            } else {
                self.office.busy = true;
                let id = request.session_id.clone();
                self.office.loading_session = Some(id.clone());
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let result = runtime::get(&format!("/session/{id}")).map(|mut value| {
                        merge_tikz_window_payload(&mut value, request);
                        value
                    });
                    let _ = tx.send(Event::Session(id, result));
                });
            }
        }
    }
}
