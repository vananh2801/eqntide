//! Launch/URI dispatch, Office add-in session lifecycle, save/cancel submission, and close draining.

mod events;
mod launch;
mod save_controls;
mod standalone_export;

pub(in crate::app) use standalone_export::write_export_atomically;

use super::{App, Intent};
use crate::i18n::TextKey;
use crate::settings::DocumentTarget;
use crate::status::StatusMessage;
use crate::{runtime, settings, settings::StandaloneSaveFormat, Event};
use eframe::egui;
use eqntide::MathNode;
use eqntide_editor::Editor;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

impl App {
    /// Attaches a saved report path to the status shown in the UI.
    pub(super) fn status_with_report(
        &self,
        base: impl Into<StatusMessage>,
        bundle_dir: Option<&Path>,
    ) -> StatusMessage {
        let base = base.into();
        match bundle_dir {
            Some(directory) => StatusMessage::with_messages(
                TextKey::SessionErrorReportSaved,
                [
                    ("base", base),
                    ("path", directory.display().to_string().into()),
                ],
            ),
            None => base,
        }
    }

    /// Returns the current document target, falling back to the saved preference.
    pub(super) fn target(&self) -> DocumentTarget {
        self.office
            .output_overrides
            .target
            .unwrap_or(self.persisted.target)
    }

    /// Returns the current document font size, falling back to the saved preference.
    pub(super) fn font_pt(&self) -> f32 {
        self.office
            .output_overrides
            .font_pt
            .unwrap_or(self.persisted.font_pt)
    }

    /// Applies a user-selected output size and supersedes any launch override.
    pub(super) fn set_output_font_size(&mut self, font_pt: f32) {
        self.office.output_overrides.font_pt = None;
        self.persisted.font_pt = font_pt;
        self.preferences.settings_dirty = true;
    }

    /// Loads MathML (or fallback LaTeX) and font size into `editor`, resetting dirty baselines.
    pub(super) fn load_math(&mut self, xml: &str, latex: Option<&str>, font: Option<f32>) -> bool {
        self.load_math_with_session(xml, latex, font, None)
    }

    /// Loads MathML (or fallback LaTeX) with optional Office session correlation for error export.
    pub(super) fn load_math_with_session(
        &mut self,
        xml: &str,
        latex: Option<&str>,
        font: Option<f32>,
        session_ctx: Option<(&str, Option<&str>, Option<&str>)>,
    ) -> bool {
        let (session_id, session_op, source_app) = match session_ctx {
            Some((id, op, app_name)) => (Some(id), op, app_name),
            None => (None, None, None),
        };
        let (payload_label, payload_text) = if !xml.trim().is_empty() {
            (Some("mathml"), Some(xml))
        } else if let Some(latex_src) = latex.filter(|src| !src.trim().is_empty()) {
            (Some("latex"), Some(latex_src))
        } else {
            (None, None)
        };
        let normalized = latex
            .filter(|src| !src.trim().is_empty())
            .map(eqntide::latex::normalize_source_lines);
        let clean_latex = normalized.as_deref();
        let result = if !xml.trim().is_empty() {
            MathNode::parse(xml)
        } else if let Some(latex_src) = clean_latex {
            eqntide::latex::parse_latex_to_mathml(latex_src)
        } else {
            Ok(MathNode::new("math"))
        };
        match result {
            Ok(math) => {
                match Editor::try_new_with_source(&math, clean_latex) {
                    Ok(editor) => {
                        self.document.editor = editor;
                        self.canvas_input.mode_popup.reset();
                        self.dismiss_save_format_menu();
                        self.matrix_dialog = None;
                        self.canvas_input.command_input = None;
                        self.canvas_input.latex_groups.clear();
                        self.canvas_input.expects_latex_group = false;
                        self.navigation.active_editor_focus = self.persisted.startup_focus;
                        self.navigation.pending_focus_restore = Some(self.persisted.startup_focus);
                    }
                    Err(err) => {
                        let saved = self.record_editor_error(
                            "load_math",
                            err,
                            session_id,
                            session_op,
                            source_app,
                            payload_label,
                            payload_text,
                        );
                        self.status = self.status_with_report(err, saved.as_deref());
                        return false;
                    }
                }
                self.office.output_overrides.font_pt =
                    font.filter(|pt| pt.is_finite() && *pt > 0.0);
                self.document.saved_font = self.font_pt();
                self.canvas_input.ime.clear();
                self.mark_canvas_changed();
                let loaded_math = self.document.editor.math();
                self.document.saved_xml = loaded_math.to_xml();
                self.document.saved_empty = loaded_math.children.is_empty();
                self.document.saved_mode = self.target();
                true
            }
            Err(err) => {
                let err_text = err.to_string();
                let saved = self.record_editor_error(
                    "load_math",
                    &err_text,
                    session_id,
                    session_op,
                    source_app,
                    payload_label,
                    payload_text,
                );
                let base =
                    StatusMessage::format(TextKey::SessionLoadError, &[("err_text", &err_text)]);
                self.status = self.status_with_report(base, saved.as_deref());
                false
            }
        }
    }

    /// Synchronizes the configured `error_report_dir` with desktop and hosted bridge recorders.
    pub(super) fn sync_error_report_dir(&self) {
        let custom_dir = self
            .persisted
            .error_report_dir
            .as_deref()
            .and_then(settings::sanitize_error_report_dir)
            .map(PathBuf::from);
        self.error_recorder.set_export_root(custom_dir.clone());
        if let Some(ref inst) = self._instance {
            self.error_recorder.register_secret(inst.ipc_secret());
        }
        if let Some(ref server) = self.office.bridge {
            if let Some(ref inst) = self._instance {
                server
                    .session_manager()
                    .error_report_recorder()
                    .register_secret(inst.ipc_secret());
            }
            server.session_manager().set_error_report_dir(custom_dir);
        }
    }

    /// Records a standalone or Office-session editor failure into `eqntide::diagnostics`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_editor_error(
        &self,
        stage: &str,
        message: &str,
        session_id_override: Option<&str>,
        operation_override: Option<&str>,
        source_app_override: Option<&str>,
        text_payload_label: Option<&str>,
        text_payload: Option<&str>,
    ) -> Option<PathBuf> {
        let custom_dir = self
            .persisted
            .error_report_dir
            .as_deref()
            .and_then(settings::sanitize_error_report_dir)
            .map(PathBuf::from);
        if cfg!(test) && custom_dir.is_none() {
            return None;
        }
        let active_session = session_id_override.or(self.office.session.as_deref());
        let correlation_key = eqntide::diagnostics::correlation_key_for(None, active_session);
        let operation = operation_override
            .filter(|op| !op.trim().is_empty())
            .or_else(|| {
                active_session.and_then(|_| {
                    self.office
                        .session_operation
                        .as_deref()
                        .filter(|op| !op.trim().is_empty())
                })
            })
            .unwrap_or_else(|| {
                if active_session.is_some() && self.document.saved_empty {
                    "insert"
                } else {
                    "edit"
                }
            });
        let runner = source_app_override
            .filter(|app_name| !app_name.trim().is_empty())
            .or_else(|| {
                self.office
                    .session_source_app
                    .as_deref()
                    .filter(|app_name| !app_name.trim().is_empty())
            })
            .unwrap_or("desktop");
        let context = eqntide::diagnostics::ReportContext {
            operation: operation.to_owned(),
            runner: Some(runner.to_owned()),
            target_mode: Some(self.target().as_str().to_owned()),
            font_pt: Some(self.font_pt()),
        };
        let entry = eqntide::diagnostics::ReportEntry {
            stage: stage.to_owned(),
            message: message.to_owned(),
            document_name: None,
            part_name: None,
            equation_index: None,
            status: None,
            source: Some("desktop".to_owned()),
            text_payload_label: text_payload_label.map(str::to_owned),
            text_payload: text_payload.map(str::to_owned),
            binary_payload: None,
        };
        let recorder = self
            .office
            .bridge
            .as_ref()
            .map(|server| server.session_manager().error_report_recorder())
            .unwrap_or(&self.error_recorder);
        if let Some(dir_path) = custom_dir {
            if recorder.resolve_export_root().as_ref() != Some(&dir_path) {
                recorder.set_export_root(Some(dir_path));
            }
        }
        recorder.record_correlated(correlation_key.as_deref(), context, entry)
    }

    /// Explain why OMML is unavailable for the active Office session, if restricted.
    pub(super) fn omml_disabled_reason(&self) -> Option<&'static str> {
        self.office.session.as_ref()?;
        self.office
            .session_source_app
            .as_deref()
            .and_then(|source| {
                let key = match source {
                    "wps_slides" => TextKey::SessionWpsOmmlUnsupported,
                    "powerpoint" => TextKey::SessionPowerpointOmmlUnsupported,
                    _ => return None,
                };
                Some(self.tr(key))
            })
    }

    /// Saves or cancels the active Office session, or exports a standalone equation.
    pub(super) fn finish_session(&mut self, save: bool) {
        if self.office.busy {
            return;
        }
        if self.office.is_tikz || (self.tikz.is_dirty() && !self.is_equation_dirty()) {
            if save {
                self.save_tikz();
                return;
            }
            self.tikz.cancel_compile();
            self.tikz.mark_clean();
        } else if !save {
            // An unfinished command keeps the equation dirty even after its XML is discarded.
            self.dismiss_command_input();
        } else if self.office.pending.is_some()
            && (self.canvas_input.command_input.is_some() || self.source.draft_dirty)
        {
            // Let the user finish the pending equation before asking about the figure.
            self.office.pending = None;
            self.return_to_editor();
        }
        self.finish_equation_or_cancel(save);
    }

    /// Saves an equation from the equation editor.
    pub(super) fn save_equation(&mut self) {
        self.finish_equation_or_cancel(true);
    }

    fn finish_equation_or_cancel(&mut self, save: bool) {
        self.finish_session_with_dialog(save, |filter, extension, filename| {
            rfd::FileDialog::new()
                .add_filter(filter, &[extension])
                .set_file_name(filename)
                .save_file()
        });
    }

    fn finish_session_with_dialog(
        &mut self,
        save: bool,
        save_file: impl FnOnce(&str, &str, &str) -> Option<PathBuf>,
    ) {
        if self.office.busy {
            return;
        }
        if save && self.target() != DocumentTarget::Mathtype {
            if let Some(reason) = self.omml_disabled_reason() {
                self.status = reason.into();
                return;
            }
        }
        if save && self.canvas_input.command_input.is_some() {
            self.status = TextKey::SessionCompleteCommand.into();
            return;
        }
        if save && self.source.draft_dirty {
            self.status = TextKey::SessionWaitValid.into();
            return;
        }
        if save && self.office.session.is_some() {
            let math = self.document.editor.math();
            if self.target() == DocumentTarget::Omml {
                if let Some(unsupported) = eqntide::check_omml_unsupported(&math) {
                    self.status = crate::status::StatusMessage::format(
                        TextKey::SessionOmmlUnsupported,
                        &[("unsupported", unsupported)],
                    );
                    return;
                }
            } else if self.target() == DocumentTarget::Mathtype {
                if let Some(unsupported) = eqntide::check_mathtype_unsupported(&math) {
                    self.status = crate::status::StatusMessage::format(
                        TextKey::SessionMathtypeUnsupported,
                        &[("unsupported", unsupported)],
                    );
                    return;
                }
            }
        }
        if self.office.session.is_none() && save {
            self.dismiss_save_format_menu();
            let format = self.persisted.save_format;
            let filter = self.tr(match format {
                StandaloneSaveFormat::Png => TextKey::SessionPngFilter,
                StandaloneSaveFormat::Emf => TextKey::SessionEmfFilter,
                StandaloneSaveFormat::Mathml => TextKey::SessionMathmlFilter,
            });
            let extension = format.extension();
            if let Some(path) = save_file(filter, extension, &format!("equation.{extension}")) {
                self.office.busy = true;
                let math = self.document.editor.math();
                let committed_source = self.document.editor.committed_source().map(str::to_owned);
                let font_pt = self.font_pt();
                let notation = self.persisted.symbol_notation;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let result = standalone_export::export_standalone(
                        path,
                        &math,
                        committed_source.as_deref(),
                        font_pt,
                        notation,
                        format,
                    );
                    let _ = tx.send(Event::Finished(result.map_err(StatusMessage::from)));
                });
            }
            return;
        }
        if save {
            self.flush_settings();
        }
        self.office.busy = true;
        let session = self.office.session.clone();
        let mathml = self.document.editor.math().to_xml();
        let committed_latex = self.document.editor.committed_source().map(str::to_owned);
        let font = self.font_pt();
        let mode = self.target();
        let symbol_notation = self.persisted.symbol_notation;
        let tx = self.tx.clone();
        let queued = self.queued_session_ids_on_close();
        std::thread::spawn(move || {
            let result = (|| {
                if let Some(id) = session {
                    if save {
                        let path = format!("/session/{id}/update");
                        let body = serde_json::json!({
                            "mathml": mathml,
                            "latex": committed_latex,
                            "target_mode": mode,
                            "font_pt": font,
                            "symbol_notation": symbol_notation,
                        });
                        runtime::post(&path, &body)?;
                    } else {
                        // Cancellation is best-effort so expired sessions or an offline bridge
                        // can never trap the user in an uncloseable window.
                        let _ =
                            runtime::post(&format!("/session/{id}/cancel"), &serde_json::json!({}));
                    }
                }
                for id in queued {
                    let _ = runtime::post(&format!("/session/{id}/cancel"), &serde_json::json!({}));
                }
                Ok(())
            })();
            let _ = tx.send(Event::Finished(result));
        });
    }

    /// Returns queued sessions to cancel when the window is closing.
    pub(super) fn queued_session_ids_on_close(&self) -> Vec<String> {
        if !matches!(self.office.pending, Some(Intent::Close)) {
            return Vec::new();
        }
        self.office
            .queue
            .iter()
            .filter(|request| !request.session_id.is_empty())
            .map(|request| request.session_id.clone())
            .collect()
    }

    /// Flush persisted settings and start the bounded close-drain timer before closing the window.
    pub(super) fn begin_close(&mut self, ctx: &egui::Context) {
        self.tikz.cancel_compile();
        self.flush_settings();
        self.office.close_deadline = Some(Instant::now() + Duration::from_secs(3));
        self.office.busy = true;
        self.status = TextKey::SessionReturning.into();
        ctx.request_repaint();
    }

    /// Close the native viewport once pending bridge HTTP responses finish or the deadline expires.
    pub(super) fn drain_before_close(&mut self, ctx: &egui::Context) {
        if let Some(deadline) = self.office.close_deadline {
            let now = Instant::now();
            // Give the client's next long-poll a brief chance to arrive, then
            // wait for active response writes, with a bounded shutdown timeout.
            let grace_elapsed = now >= deadline - Duration::from_millis(2500);
            if grace_elapsed
                && (self
                    .office
                    .bridge
                    .as_ref()
                    .is_none_or(|server| server.pending_requests() == 0)
                    || now >= deadline)
            {
                self.office.close_deadline = None;
                self.office.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(Duration::from_millis(20));
            }
        }
    }

    /// Returns `true` when saving is permitted (no in-flight session post, batch job, or modal).
    pub(super) fn can_save(&self) -> bool {
        !self.office.busy
            && !self.batch.batch_run.running
            && self.office.pending.is_none()
            && !self.office.allow_close
            && self.matrix_dialog.is_none()
            && self.shortcut_ui.shortcut_conflict.is_none()
            && self.batch.batch_details.is_none()
            && !self.tikz.template_missing_placeholder_warning
    }

    /// Extracts `Ctrl+S` before child widgets see it so saving runs after frame edits settle.
    pub(super) fn take_save_shortcut(ctx: &egui::Context) -> bool {
        // Consume before widgets see the events, but save after they apply this
        // frame's edits. Ctrl+Shift+S remains the canvas's sum shortcut.
        ctx.input_mut(|input| {
            let mut save = false;
            input.events.retain(|event| {
                let matches = matches!(event, egui::Event::Key {
                    key: egui::Key::S,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command && !modifiers.shift && !modifiers.alt);
                save |= matches;
                !matches
            });
            save
        })
    }

    /// Return the currently selected MathML subtree, or the full equation when no selection is active.
    pub(super) fn selected_equation(&self) -> MathNode {
        let math = self
            .document
            .editor
            .selected_math()
            .unwrap_or_else(|| self.document.editor.math());
        if math.tag == "math" {
            math
        } else {
            MathNode::with_children("math", vec![math])
        }
    }

    /// Copies the selected equation (or full equation if empty selection) to the clipboard as LaTeX.
    pub(super) fn copy_selection_latex(&self, ctx: &egui::Context) {
        let selected = self.selected_equation();
        let latex = self
            .document
            .editor
            .committed_source()
            .and_then(|source| eqntide::latex::verified_export_source(source, &selected))
            .unwrap_or_else(|| selected.to_latex());
        ctx.copy_text(latex);
    }

    /// Synchronizes the active output target mode (`omml` or `mathtype`) with the local bridge.
    pub(super) fn sync_bridge_target(&self) {
        if let Some(ref server) = self.office.bridge {
            let _ = server
                .session_manager()
                .set_target_mode(self.target().as_str());
            return;
        }
        if !self.office.bridge_ready || cfg!(test) {
            return;
        }
        let target = self.target();
        std::thread::spawn(move || {
            let _ = crate::runtime::post("/target", &serde_json::json!({ "target_mode": target }));
        });
    }

    /// Reports unsaved changes in the workspace or active Office session.
    pub(super) fn is_dirty(&self) -> bool {
        self.tikz.is_dirty() || (!self.office.is_tikz && self.is_equation_dirty())
    }

    /// Returns `true` when the active equation differs from the initial/saved baseline.
    ///
    /// Starting with an empty equation (`saved_empty`) and remaining empty (or returning to empty)
    /// does not count as dirty even if font size or target mode changed, whereas clearing a
    /// pre-existing equation does count as dirty.
    pub(super) fn is_equation_dirty(&self) -> bool {
        let current_empty = self.source.latex.trim().is_empty()
            && self.canvas_input.command_input.is_none()
            && (self.document.editor.math().children.is_empty() || self.source.draft_dirty);
        if self.document.saved_empty && current_empty {
            return false;
        }
        self.source.draft_dirty
            || self.canvas_input.command_input.is_some()
            || self.document.editor.math().to_xml() != self.document.saved_xml
            || self.font_pt() != self.document.saved_font
            || self.target() != self.document.saved_mode
    }
}

#[cfg(test)]
mod session_tests;
