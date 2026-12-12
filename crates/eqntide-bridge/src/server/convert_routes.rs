//! Stateless LaTeX analysis, snippet/batch conversion, and client-error HTTP handlers.

use tiny_http::Request;

use eqntide::diagnostics::{ReportContext, ReportEntry};
use eqntide::service::DiagnosticPayload as FlatOpcDiagnosticPayload;

use super::super::protocol::{
    AnalyzeLatexRequest, ClientErrorRequest, ConvertFlatOpcBatchRequest, ConvertSnippetRequest,
    ConvertSnippetsRequest, StatusResponse,
};
use super::super::session::{
    decode_diagnostic_binary_payload, truncate_diagnostic_preview, DiagnosticEvent, SessionManager,
};
use super::http::{body_error_response, error_response, json_response, read_body};

const MAX_CLIENT_STAGE_CHARS: usize = 128;
const MAX_CLIENT_MESSAGE_CHARS: usize = 4096;

/// Scan text for delimited LaTeX spans, caret enclosure, and bare-formula cues via `POST /analyze/latex`.
pub(super) fn handle_analyze_latex(
    mut req: Request,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) {
    let body = match read_body(&mut req) {
        Ok(body) => body,
        Err(err) => {
            let _ = req.respond(body_error_response(err, origin));
            return;
        }
    };
    let response = match serde_json::from_str::<AnalyzeLatexRequest>(&body) {
        Ok(input) => match crate::compute::analyze_latex(&input) {
            Ok(output) => json_response(200, &output, origin),
            Err(err) => {
                let event = DiagnosticEvent {
                    source: "server".into(),
                    action_id: None,
                    session_id: None,
                    source_app: None,
                    operation: input.mode.clone(),
                    stage: "analyze_latex".into(),
                    status: Some(crate::compute::service_error_status(&err)),
                    message: err.message.clone(),
                    context_preview: Some(truncate_diagnostic_preview(&input.text)),
                };
                session_mgr.emit_diagnostic(event.clone());
                record_event_report(
                    session_mgr,
                    &event,
                    "toggle-tex",
                    None,
                    None,
                    None,
                    Some(("text", &input.text)),
                    None,
                );
                error_response(
                    crate::compute::service_error_status(&err),
                    &err.message,
                    origin,
                )
            }
        },
        Err(err) => error_response(400, &format!("invalid JSON payload: {err}"), origin),
    };
    let _ = req.respond(response);
}

/// Convert one equation snippet via `crate::compute::convert_snippet`.
pub(super) fn handle_snippet_conversion(
    mut req: Request,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) {
    crate::session::maybe_sweep_stale_snippets(super::SESSION_MAX_AGE);
    session_mgr.maybe_cleanup_stale(super::SESSION_MAX_AGE);
    let body = match read_body(&mut req) {
        Ok(body) => body,
        Err(err) => {
            let _ = req.respond(body_error_response(err, origin));
            return;
        }
    };
    let response = match serde_json::from_str::<ConvertSnippetRequest>(&body) {
        Ok(input) => match crate::compute::convert_snippet(&input) {
            Ok(output) => json_response(200, &output, origin),
            Err(err) => {
                let event = DiagnosticEvent {
                    source: "server".into(),
                    action_id: input.action_id.clone(),
                    session_id: None,
                    source_app: input.source_app.clone(),
                    operation: input.operation.clone(),
                    stage: "convert_snippet".into(),
                    status: Some(crate::compute::service_error_status(&err)),
                    message: err.message.clone(),
                    context_preview: Some(truncate_diagnostic_preview(&input.data)),
                };
                session_mgr.emit_diagnostic(event.clone());
                record_snippet_failure(
                    session_mgr,
                    &event,
                    &input.data,
                    &input.from,
                    Some(&input.to),
                    Some(input.font_pt),
                    None,
                );
                error_response(
                    crate::compute::service_error_status(&err),
                    &err.message,
                    origin,
                )
            }
        },
        Err(err) => {
            let msg = format!("invalid JSON payload: {err}");
            let event = DiagnosticEvent {
                source: "server".into(),
                action_id: None,
                session_id: None,
                source_app: None,
                operation: Some("toggle-tex".into()),
                stage: "convert_snippet".into(),
                status: Some(400),
                message: msg.clone(),
                context_preview: Some(truncate_diagnostic_preview(&body)),
            };
            record_event_report(
                session_mgr,
                &event,
                "toggle-tex",
                None,
                None,
                None,
                Some(("json", &body)),
                None,
            );
            error_response(400, &msg, origin)
        }
    };
    let _ = req.respond(response);
}

/// Convert a bounded batch of equation snippets in parallel via `POST /convert/snippets`.
pub(super) fn handle_snippets_conversion(
    mut req: Request,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) {
    crate::session::maybe_sweep_stale_snippets(super::SESSION_MAX_AGE);
    session_mgr.maybe_cleanup_stale(super::SESSION_MAX_AGE);
    let body = match read_body(&mut req) {
        Ok(body) => body,
        Err(err) => {
            let _ = req.respond(body_error_response(err, origin));
            return;
        }
    };
    let response = match serde_json::from_str::<ConvertSnippetsRequest>(&body) {
        Ok(input) => match crate::compute::convert_snippets(&input) {
            Ok(output) => {
                for (idx, (item_input, item_result)) in
                    input.items.iter().zip(output.results.iter()).enumerate()
                {
                    if !item_result.ok {
                        let event = DiagnosticEvent {
                            source: "server".into(),
                            action_id: input.action_id.clone(),
                            session_id: None,
                            source_app: input.source_app.clone(),
                            operation: input.operation.clone(),
                            stage: "convert_snippets".into(),
                            status: Some(item_result.status),
                            message: item_result
                                .error
                                .clone()
                                .unwrap_or_else(|| "snippet conversion failed".into()),
                            context_preview: Some(truncate_diagnostic_preview(&item_input.data)),
                        };
                        session_mgr.emit_diagnostic(event.clone());
                        record_snippet_failure(
                            session_mgr,
                            &event,
                            &item_input.data,
                            &item_input.from,
                            Some(&item_input.to),
                            Some(item_input.font_pt),
                            Some(idx + 1),
                        );
                    }
                }
                json_response(200, &output, origin)
            }
            Err(err) => {
                let event = DiagnosticEvent {
                    source: "server".into(),
                    action_id: input.action_id.clone(),
                    session_id: None,
                    source_app: input.source_app.clone(),
                    operation: input.operation.clone(),
                    stage: "convert_snippets".into(),
                    status: Some(crate::compute::service_error_status(&err)),
                    message: err.message.clone(),
                    context_preview: None,
                };
                session_mgr.emit_diagnostic(event.clone());
                record_event_report(
                    session_mgr,
                    &event,
                    "toggle-tex",
                    None,
                    None,
                    None,
                    None,
                    None,
                );
                error_response(
                    crate::compute::service_error_status(&err),
                    &err.message,
                    origin,
                )
            }
        },
        Err(err) => {
            let msg = format!("invalid JSON payload: {err}");
            let event = DiagnosticEvent {
                source: "server".into(),
                action_id: None,
                session_id: None,
                source_app: None,
                operation: Some("toggle-tex".into()),
                stage: "convert_snippets".into(),
                status: Some(400),
                message: msg.clone(),
                context_preview: Some(truncate_diagnostic_preview(&body)),
            };
            record_event_report(
                session_mgr,
                &event,
                "toggle-tex",
                None,
                None,
                None,
                Some(("json", &body)),
                None,
            );
            error_response(400, &msg, origin)
        }
    };
    let _ = req.respond(response);
}

/// Extract and decode equations in exact document order from a multi-equation
/// Flat OPC package via `POST /convert/flat-opc-batch`.
pub(super) fn handle_flat_opc_batch_conversion(
    mut req: Request,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) {
    crate::session::maybe_sweep_stale_snippets(super::SESSION_MAX_AGE);
    session_mgr.maybe_cleanup_stale(super::SESSION_MAX_AGE);
    let body = match read_body(&mut req) {
        Ok(body) => body,
        Err(err) => {
            let _ = req.respond(body_error_response(err, origin));
            return;
        }
    };
    let response = match serde_json::from_str::<ConvertFlatOpcBatchRequest>(&body) {
        Ok(input) => match crate::compute::convert_flat_opc_batch_with_diagnostics(&input) {
            Ok((output, failures)) => {
                for failure in failures {
                    let context_preview = match &failure.payload {
                        Some(FlatOpcDiagnosticPayload::Text(_, text)) => {
                            Some(truncate_diagnostic_preview(text))
                        }
                        _ => None,
                    };
                    let event = DiagnosticEvent {
                        source: "server".into(),
                        action_id: input.action_id.clone(),
                        session_id: None,
                        source_app: input.source_app.clone(),
                        operation: input.operation.clone(),
                        stage: "convert_flat_opc_batch".into(),
                        status: Some(422),
                        message: failure.message.clone(),
                        context_preview,
                    };
                    session_mgr.emit_diagnostic(event.clone());
                    let (text_payload, binary_payload) = match &failure.payload {
                        Some(FlatOpcDiagnosticPayload::Text(label, xml)) => {
                            (Some((label.as_str(), xml.as_str())), None)
                        }
                        Some(FlatOpcDiagnosticPayload::Binary(name, bytes)) => {
                            (None, Some((name.clone(), bytes.clone())))
                        }
                        None => (None, None),
                    };
                    record_event_report(
                        session_mgr,
                        &event,
                        "toggle-tex",
                        Some("latex"),
                        None,
                        Some(failure.equation_index),
                        text_payload,
                        binary_payload,
                    );
                }
                json_response(200, &output, origin)
            }
            Err(err) => {
                let event = DiagnosticEvent {
                    source: "server".into(),
                    action_id: input.action_id.clone(),
                    session_id: None,
                    source_app: input.source_app.clone(),
                    operation: input.operation.clone(),
                    stage: "convert_flat_opc_batch".into(),
                    status: Some(crate::compute::service_error_status(&err)),
                    message: err.message.clone(),
                    context_preview: Some(truncate_diagnostic_preview(&input.flat_opc)),
                };
                session_mgr.emit_diagnostic(event.clone());
                record_event_report(
                    session_mgr,
                    &event,
                    "toggle-tex",
                    Some("latex"),
                    None,
                    None,
                    Some(("flat_opc", &input.flat_opc)),
                    None,
                );
                error_response(
                    crate::compute::service_error_status(&err),
                    &err.message,
                    origin,
                )
            }
        },
        Err(err) => {
            let msg = format!("invalid JSON payload: {err}");
            let event = DiagnosticEvent {
                source: "server".into(),
                action_id: None,
                session_id: None,
                source_app: None,
                operation: Some("toggle-tex".into()),
                stage: "convert_flat_opc_batch".into(),
                status: Some(400),
                message: msg.clone(),
                context_preview: Some(truncate_diagnostic_preview(&body)),
            };
            record_event_report(
                session_mgr,
                &event,
                "toggle-tex",
                None,
                None,
                None,
                Some(("json", &body)),
                None,
            );
            error_response(400, &msg, origin)
        }
    };
    let _ = req.respond(response);
}

/// Record a structured host-side error submission via `POST /diagnostics/client-error`.
pub(super) fn handle_client_error(
    mut req: Request,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) {
    let body = match read_body(&mut req) {
        Ok(body) => body,
        Err(err) => {
            let _ = req.respond(body_error_response(err, origin));
            return;
        }
    };
    let input = match serde_json::from_str::<ClientErrorRequest>(&body) {
        Ok(parsed) => parsed,
        Err(err) => {
            let _ = req.respond(error_response(
                400,
                &format!("invalid JSON payload: {err}"),
                origin,
            ));
            return;
        }
    };
    let stage = input.stage.trim();
    let message = input.message.trim();
    if stage.is_empty() || message.is_empty() {
        let _ = req.respond(error_response(
            400,
            "stage and message must not be empty",
            origin,
        ));
        return;
    }

    let session_id = input
        .session_id
        .as_deref()
        .map(str::trim)
        .filter(|val| !val.is_empty())
        .map(str::to_owned);
    let action_id = clean_opt(input.action_id.as_deref()).or_else(|| {
        session_id
            .as_deref()
            .and_then(|id| session_mgr.action_id(id))
    });
    let source_app = clean_opt(input.source_app.as_deref()).or_else(|| {
        session_id
            .as_deref()
            .and_then(|id| session_mgr.source_app(id))
    });
    let operation = clean_opt(input.operation.as_deref()).or_else(|| {
        session_id
            .as_deref()
            .and_then(|id| session_mgr.operation(id))
    });

    let full_context = input
        .context_preview
        .as_deref()
        .map(str::trim)
        .filter(|val| !val.is_empty())
        .map(str::to_owned);

    let event = DiagnosticEvent {
        source: "client".into(),
        action_id,
        session_id: session_id.clone(),
        source_app,
        operation,
        stage: truncate_chars(stage, MAX_CLIENT_STAGE_CHARS),
        status: None,
        message: truncate_chars(message, MAX_CLIENT_MESSAGE_CHARS),
        context_preview: full_context.as_deref().map(truncate_diagnostic_preview),
    };
    session_mgr.emit_diagnostic(event.clone());

    let default_op = if session_id.is_some() {
        "insert"
    } else {
        "toggle-tex"
    };
    let target_mode = session_id
        .as_deref()
        .and_then(|id| session_mgr.session_target_mode(id));
    let font_pt = session_id
        .as_deref()
        .and_then(|id| session_mgr.session_font_pt(id));
    record_event_report(
        session_mgr,
        &event,
        default_op,
        target_mode.as_deref(),
        font_pt,
        None,
        full_context.as_deref().map(|text| ("context", text)),
        None,
    );

    let _ = req.respond(json_response(
        200,
        &StatusResponse {
            status: "ok".into(),
        },
        origin,
    ));
}

fn record_snippet_failure(
    session_mgr: &SessionManager,
    event: &DiagnosticEvent,
    data: &str,
    from: &str,
    target_mode: Option<&str>,
    font_pt: Option<f32>,
    equation_index: Option<usize>,
) {
    let binary = decode_diagnostic_binary_payload(data, from);
    let text = if binary.is_none() && !data.trim().is_empty() {
        Some((from, data))
    } else {
        None
    };
    record_event_report(
        session_mgr,
        event,
        "toggle-tex",
        target_mode,
        font_pt,
        equation_index,
        text,
        binary,
    );
}

#[allow(clippy::too_many_arguments)]
fn record_event_report(
    session_mgr: &SessionManager,
    event: &DiagnosticEvent,
    default_operation: &str,
    target_mode: Option<&str>,
    font_pt: Option<f32>,
    equation_index: Option<usize>,
    text_payload: Option<(&str, &str)>,
    binary_payload: Option<(String, Vec<u8>)>,
) {
    let operation = event
        .operation
        .clone()
        .filter(|op| !op.trim().is_empty())
        .unwrap_or_else(|| default_operation.to_owned());
    let runner = event
        .source_app
        .clone()
        .filter(|app| !app.trim().is_empty())
        .or_else(|| Some("bridge".to_owned()));
    let context = ReportContext {
        operation,
        runner,
        target_mode: target_mode.map(str::to_owned),
        font_pt,
    };
    let entry = ReportEntry {
        stage: event.stage.clone(),
        message: event.message.clone(),
        document_name: None,
        part_name: None,
        equation_index,
        status: event.status,
        source: Some(event.source.clone()),
        text_payload_label: text_payload.map(|(label, _)| label.to_owned()),
        text_payload: text_payload.map(|(_, content)| content.to_owned()),
        binary_payload,
    };
    session_mgr.record_diagnostic_report(event, context, entry);
}

fn clean_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|val| !val.is_empty())
        .map(str::to_owned)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}
