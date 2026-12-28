//! Office launch, bridge startup, and session result handling.

use crate::{
    app::{App, Intent},
    i18n::TextKey,
    settings::DocumentTarget,
    status::StatusMessage,
};
use eframe::egui;
use eqntide_bridge::{DesktopWindowRequest, ServerHandle};
use serde_json::Value;

impl App {
    /// Routes a launch request or buffers it until the bridge is ready.
    pub(in crate::app) fn handle_launch_event(&mut self, args: Vec<String>, ctx: &egui::Context) {
        if args == ["--idle-report"] && crate::perf::diagnostics::enabled() {
            crate::perf::diagnostics::finish();
            return;
        }
        if args.is_empty() || self.office.bridge_ready {
            self.handle_launch_args(args, ctx);
        } else {
            self.office.startup.extend(args);
        }
    }

    /// Focuses the main window before opening an Office request.
    pub(in crate::app) fn handle_window_event(
        &mut self,
        request: DesktopWindowRequest,
        ctx: &egui::Context,
    ) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.handle_window_request(request, ctx);
    }

    /// Applies bridge startup results and replays buffered requests.
    pub(in crate::app) fn handle_bridge_event(
        &mut self,
        result: Result<Option<ServerHandle>, StatusMessage>,
        ctx: &egui::Context,
    ) {
        match result {
            Ok(handle) => {
                self.office.bridge_status = if handle.is_some() {
                    TextKey::SessionBridgeHosted
                } else {
                    TextKey::SessionBridgeExternal
                }
                .into();
                self.office.bridge = handle;
                self.sync_error_report_dir();
                self.office.bridge_ready = true;
                self.sync_bridge_target();
                let args = std::mem::take(&mut self.office.startup);
                if !args.is_empty() {
                    self.handle_launch_args(args, ctx);
                }
            }
            Err(err) => {
                self.office.bridge_status = err;
                self.status = TextKey::SessionBridgeUnavailable.into();
            }
        }
    }

    /// Loads the fetched Office session if the request is still current.
    pub(in crate::app) fn handle_session_event(
        &mut self,
        id: String,
        result: Result<Value, StatusMessage>,
        ctx: &egui::Context,
    ) {
        if self.office.loading_session.as_ref() != Some(&id) {
            return;
        }
        self.office.loading_session = None;
        self.office.busy = false;
        match result {
            Ok(value) => {
                if value["state"].as_str() != Some("waiting") {
                    self.report_session_load_status(StatusMessage::format(
                        TextKey::SessionNoLongerWaiting,
                        &[("id", &id)],
                    ));
                    return;
                }
                let session_op = value["operation"].as_str();
                let source_app = value["source_app"].as_str();
                if value["kind"].as_str() == Some("tikz") {
                    self.load_tikz_source(ctx, &value);
                    self.office.is_tikz = true;
                    self.office.session = Some(id);
                    self.office.session_operation = session_op.map(str::to_owned);
                    self.office.session_source_app = source_app.map(str::to_owned);
                    if !self.office.queue.is_empty() && self.office.pending.is_none() {
                        self.request_next_session();
                    }
                    return;
                }
                if self.load_math_with_session(
                    value["mathml"].as_str().unwrap_or(""),
                    value["latex"].as_str(),
                    value["font_pt"].as_f64().map(|font| font as f32),
                    Some((&id, session_op, source_app)),
                ) {
                    if let Some(mode) = value["target_mode"]
                        .as_str()
                        .and_then(DocumentTarget::from_code)
                    {
                        self.office.output_overrides.target = Some(mode);
                        self.document.saved_mode = self.target();
                    }
                    self.office.session = Some(id);
                    self.office.session_operation = session_op.map(str::to_owned);
                    self.office.session_source_app = source_app.map(str::to_owned);
                    if self.omml_disabled_reason().is_some() {
                        self.office.output_overrides.target = Some(DocumentTarget::Mathtype);
                        self.document.saved_mode = self.target();
                    }
                    if !self.office.queue.is_empty() && self.office.pending.is_none() {
                        self.office.pending = Some(Intent::Next);
                    }
                    self.status = TextKey::SessionOfficeStatus.into();
                }
            }
            Err(err) => {
                let saved = self.record_editor_error(
                    "session_fetch",
                    &err.to_string(),
                    Some(&id),
                    None,
                    None,
                    None,
                    None,
                );
                self.report_session_load_status(self.status_with_report(
                    StatusMessage::with_messages(
                        TextKey::SessionUnavailable,
                        [("id", id.into()), ("err", err)],
                    ),
                    saved.as_deref(),
                ));
            }
        }
    }

    /// Shows session activation feedback in the selected workspace.
    pub(super) fn report_session_load_status(&mut self, status: StatusMessage) {
        if self.navigation.tab == crate::app::AppTab::Tikz {
            self.tikz.set_notice(status);
        } else {
            self.status = status;
        }
    }

    /// Completes save or cancel and advances any pending transition.
    pub(in crate::app) fn handle_finish_event(
        &mut self,
        result: Result<(), StatusMessage>,
        ctx: &egui::Context,
    ) {
        self.office.busy = false;
        match result {
            Ok(()) => {
                self.flush_settings();
                if std::mem::take(&mut self.office.is_tikz) {
                    self.tikz.mark_clean();
                } else {
                    let math = self.document.editor.math();
                    self.document.saved_xml = math.to_xml();
                    self.document.saved_empty = math.children.is_empty();
                    self.document.saved_font = self.font_pt();
                    self.document.saved_mode = self.target();
                    self.source.draft_dirty = false;
                }
                let had_session = self.office.session.take().is_some();
                self.office.session_operation = None;
                self.office.session_source_app = None;
                if had_session {
                    self.office.output_overrides = Default::default();
                    self.document.saved_font = self.font_pt();
                    self.document.saved_mode = self.target();
                }
                let has_queue = !self.office.queue.is_empty();
                if self.is_dirty() && (had_session || has_queue || self.office.pending.is_some()) {
                    self.office.pending.get_or_insert(if has_queue {
                        Intent::Next
                    } else {
                        Intent::Close
                    });
                } else if matches!(self.office.pending, Some(Intent::Close)) {
                    self.begin_close(ctx);
                } else if !self.office.queue.is_empty() {
                    self.load_next(ctx);
                } else if had_session {
                    self.begin_close(ctx);
                } else {
                    self.office.pending = None;
                    self.status = TextKey::SessionSaved.into();
                }
            }
            Err(err) => {
                if self.office.is_tikz {
                    self.tikz.set_notice(StatusMessage::with_messages(
                        TextKey::TikzReturnError,
                        [("error", err)],
                    ));
                    self.office.pending = None;
                    return;
                }
                let xml = self.document.editor.math().to_xml();
                let saved = self.record_editor_error(
                    "session_finish",
                    &err.to_string(),
                    None,
                    None,
                    None,
                    Some("mathml"),
                    Some(&xml),
                );
                self.status = self.status_with_report(err, saved.as_deref());
                self.office.pending = None;
            }
        }
    }
}
