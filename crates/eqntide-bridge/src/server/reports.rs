//! Record bridge diagnostics using a common report context and entry.

use eqntide::diagnostics::{ReportContext, ReportEntry};

use crate::session::{DiagnosticEvent, SessionManager};

/// Report metadata and optional source payload for a bridge diagnostic.
pub(super) struct ReportDetails<'a> {
    pub(super) default_operation: &'a str,
    pub(super) trim_metadata: bool,
    pub(super) target_mode: Option<&'a str>,
    pub(super) font_pt: Option<f32>,
    pub(super) equation_index: Option<usize>,
    pub(super) text_payload: Option<(&'a str, &'a str)>,
    pub(super) binary_payload: Option<(String, Vec<u8>)>,
}

impl Default for ReportDetails<'_> {
    fn default() -> Self {
        Self {
            default_operation: "toggle-tex",
            trim_metadata: false,
            target_mode: None,
            font_pt: None,
            equation_index: None,
            text_payload: None,
            binary_payload: None,
        }
    }
}

/// Record one report entry with the event's existing correlation keys.
pub(super) fn record_event_report(
    session_mgr: &SessionManager,
    event: &DiagnosticEvent,
    details: ReportDetails<'_>,
) {
    let operation = report_label(event.operation.as_deref(), details.trim_metadata)
        .unwrap_or(details.default_operation)
        .to_owned();
    let runner = report_label(event.source_app.as_deref(), details.trim_metadata)
        .unwrap_or("bridge")
        .to_owned();
    let context = ReportContext {
        operation,
        runner: Some(runner),
        target_mode: details.target_mode.map(str::to_owned),
        font_pt: details.font_pt,
    };
    let entry = ReportEntry {
        stage: event.stage.clone(),
        message: event.message.clone(),
        document_name: None,
        part_name: None,
        equation_index: details.equation_index,
        status: event.status,
        source: Some(event.source.clone()),
        text_payload_label: details.text_payload.map(|(label, _)| label.to_owned()),
        text_payload: details.text_payload.map(|(_, content)| content.to_owned()),
        binary_payload: details.binary_payload,
    };
    session_mgr.record_diagnostic_report(event, context, entry);
}

fn report_label(value: Option<&str>, trim: bool) -> Option<&str> {
    let value = value?;
    if value.trim().is_empty() {
        None
    } else if trim {
        Some(value.trim())
    } else {
        Some(value)
    }
}
