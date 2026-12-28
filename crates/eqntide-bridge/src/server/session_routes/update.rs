//! Apply equation updates and publish the resulting session artifacts.
//!
//! request -> validate against session -> encode equation -> publish previews -> mark ready

use eqntide::{
    apply_symbol_notation,
    latex::{is_verified_latex, parse_latex_with_scopes},
    mathml_to_flat_opc_with_source, mathml_to_omml_xml, render_preview, FlatOpcMode, MathNode,
};
use tiny_http::Request;

use super::super::http::{
    body_error_response, error_response, json_response, read_body, HttpResponse,
};
use super::super::reports::ReportDetails;
use super::SessionErrorContext;
use crate::artifacts::{ensure_preview_dir, write_atomic};
use crate::protocol::{SessionActionResponse, SessionUpdateRequest};
use crate::session::{SessionManager, SessionOutput};

const STAGE: &str = "session_update";

/// Convert and publish the updated equation for an open session.
pub(super) fn handle_session_update(
    req: &mut Request,
    path: &str,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) -> HttpResponse {
    let session_id = path
        .strip_prefix("/session/")
        .and_then(|rest| {
            rest.strip_suffix("/update")
                .or_else(|| rest.strip_suffix("/submit"))
        })
        .unwrap_or("");
    if session_id.is_empty() {
        return error_response(400, "missing session id in path", origin);
    }
    let snapshot = uuid::Uuid::parse_str(session_id)
        .ok()
        .and_then(|_| session_mgr.snapshot_with_tikz(session_id));
    let Some((snapshot, tikz_source)) = snapshot else {
        return report_update_error(
            session_mgr,
            &SessionErrorContext {
                session_id: Some(session_id),
                ..SessionErrorContext::default()
            },
            UpdateError::new(404, "session not found"),
            None,
            origin,
        );
    };
    let body = match read_body(req) {
        Ok(body) => body,
        Err(err) => return body_error_response(err, origin),
    };
    let update: SessionUpdateRequest = match serde_json::from_str(&body) {
        Ok(update) => update,
        Err(error) => {
            return report_update_error(
                session_mgr,
                &SessionErrorContext::from_snapshot(session_id, &snapshot),
                UpdateError::new(400, format!("invalid JSON payload: {error}")),
                Some(("json", &body)),
                origin,
            );
        }
    };
    session_mgr.update_session_metadata(
        session_id,
        update.action_id.as_deref(),
        update.operation.as_deref(),
    );
    if let Some(source) = tikz_source {
        if snapshot.state == "cancelled" {
            return error_response(409, "session cancelled", origin);
        }
        return super::tikz::handle_update(session_id, update, &source, session_mgr, origin);
    }
    if update.kind.as_deref() == Some("tikz") {
        return error_response(422, "session requires equation output", origin);
    }
    if update.mathml.is_empty()
        && serde_json::from_str::<serde_json::Value>(&body)
            .is_ok_and(|payload| payload.get("mathml").is_none())
    {
        return report_update_error(
            session_mgr,
            &SessionErrorContext::from_snapshot(session_id, &snapshot),
            UpdateError::new(400, "invalid JSON payload: missing field mathml"),
            Some(("json", &body)),
            origin,
        );
    }
    let valid_font = update.font_pt.is_finite() && (1.0..=200.0).contains(&update.font_pt);
    let context = SessionErrorContext {
        action_id: nonblank(update.action_id.as_deref()).or(snapshot.action_id.as_deref()),
        source_app: nonblank(update.source_app.as_deref()).or(snapshot.source_app.as_deref()),
        operation: nonblank(update.operation.as_deref()).or(Some(&snapshot.operation)),
        target_mode: Some(&update.target_mode),
        font_pt: valid_font.then_some(update.font_pt),
        ..SessionErrorContext::from_snapshot(session_id, &snapshot)
    };
    let is_presentation = matches!(
        snapshot.source_app.as_deref(),
        Some("wps_slides" | "powerpoint")
    );
    let result = if valid_font {
        prepare_output(&update, is_presentation)
            .and_then(|(output, preview)| save_output(session_mgr, session_id, output, preview))
    } else {
        Err(UpdateError::new(
            400,
            "font_pt must be a finite number between 1.0 and 200.0",
        ))
    };
    if let Err(error) = result {
        return report_update_error(
            session_mgr,
            &context,
            error,
            Some(("mathml", &update.mathml)),
            origin,
        );
    }
    json_response(
        200,
        &SessionActionResponse {
            status: "ok".into(),
            session_id: session_id.into(),
        },
        origin,
    )
}

struct UpdateError {
    status: u16,
    message: String,
    target_mode: Option<&'static str>,
    binary_payload: Option<(String, Vec<u8>)>,
}

impl UpdateError {
    fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            target_mode: None,
            binary_payload: None,
        }
    }
}

struct PreviewBytes {
    emf: Vec<u8>,
    png: Option<Vec<u8>>,
}

fn prepare_output(
    update: &SessionUpdateRequest,
    is_presentation: bool,
) -> Result<(SessionOutput, Option<PreviewBytes>), UpdateError> {
    let is_mathtype = update.target_mode.eq_ignore_ascii_case("mathtype");
    if is_presentation && !is_mathtype {
        return Err(UpdateError::new(
            422,
            "OMML insertion is not supported in presentation sessions.",
        ));
    }
    let math = MathNode::parse(&update.mathml)
        .map_err(|error| UpdateError::new(422, format!("failed to parse MathML: {error}")))?;
    let (mode, target_mode, unsupported, target_name) = if is_mathtype {
        (
            FlatOpcMode::ModernMathtypeOleEmf,
            "mathtype",
            eqntide::mtef::check_mathtype_unsupported(&math),
            "MathType",
        )
    } else {
        (
            FlatOpcMode::ModernOmml,
            "omml",
            eqntide::omml::check_omml_unsupported(&math),
            "OMML",
        )
    };
    if let Some(reason) = unsupported {
        return Err(UpdateError::new(
            422,
            format!("{reason} is not supported in {target_name}"),
        ));
    }
    let notation = update
        .symbol_notation
        .unwrap_or_else(eqntide::config::load_active_symbol_notation);
    let committed_source = update
        .latex
        .as_deref()
        .map(str::trim)
        .filter(|source| !source.is_empty())
        .and_then(|source| parse_latex_with_scopes(source).ok())
        .map(|parsed| parsed.source)
        .filter(|source| !source.is_empty() && is_verified_latex(source, &math));
    let packaged = mathml_to_flat_opc_with_source(
        &math,
        mode,
        update.font_pt,
        notation,
        committed_source.as_deref(),
    )
    .map_err(|error| UpdateError::new(500, format!("failed to package Flat OPC: {error}")))?;
    let omml = mathml_to_omml_xml(&math)
        .map_err(|error| UpdateError::new(500, format!("failed to generate OMML: {error}")))?;
    let preview = if is_mathtype {
        let emf = packaged.emf.ok_or_else(|| UpdateError {
            target_mode: Some("mathtype"),
            ..UpdateError::new(
                500,
                "failed to render EMF: Flat OPC packager returned no EMF preview",
            )
        })?;
        let png = if is_presentation {
            let display_math = apply_symbol_notation(&math, notation);
            let preview =
                render_preview(&display_math, update.font_pt).map_err(|error| UpdateError {
                    target_mode: Some("mathtype"),
                    ..UpdateError::new(500, format!("failed to render PNG: {error}"))
                })?;
            Some(preview.png)
        } else {
            None
        };
        Some(PreviewBytes { emf, png })
    } else {
        None
    };
    Ok((
        SessionOutput {
            target_mode: target_mode.into(),
            mathml: update.mathml.clone(),
            latex: Some(committed_source.unwrap_or_else(|| math.to_latex())),
            flat_opc: packaged.xml,
            omml,
            emf_path: None,
            png_path: None,
            pptx_path: None,
            width_pt: packaged.width_pt.filter(|_| is_mathtype),
            height_pt: packaged.height_pt.filter(|_| is_mathtype),
            depth_pt: packaged.depth_pt.filter(|_| is_mathtype),
            font_pt: Some(update.font_pt),
            ..SessionOutput::default()
        },
        preview,
    ))
}

fn save_output(
    session_mgr: &SessionManager,
    session_id: &str,
    mut output: SessionOutput,
    preview: Option<PreviewBytes>,
) -> Result<(), UpdateError> {
    if let Some(preview) = preview {
        let (emf_path, png_path) = publish_previews(session_id, preview).map_err(|mut error| {
            error.target_mode = Some("mathtype");
            error
        })?;
        output.emf_path = Some(emf_path);
        output.png_path = png_path;
    }
    let mode = if output.emf_path.is_some() {
        "mathtype"
    } else {
        "omml"
    };
    let paths = [output.emf_path.clone(), output.png_path.clone()];
    if let Err(message) = session_mgr.update_session_output(session_id, output) {
        for path in paths.into_iter().flatten() {
            let _ = std::fs::remove_file(path);
        }
        return Err(UpdateError {
            target_mode: Some(mode),
            ..UpdateError::new(404, message)
        });
    }
    Ok(())
}

fn publish_previews(
    session_id: &str,
    preview: PreviewBytes,
) -> Result<(String, Option<String>), UpdateError> {
    let directory = ensure_preview_dir().map_err(|error| {
        UpdateError::new(500, format!("failed to prepare preview directory: {error}"))
    })?;
    let emf_file = directory.join(format!("eqntide_{session_id}.emf"));
    if let Err(error) = write_atomic(&emf_file, &preview.emf) {
        return Err(UpdateError {
            binary_payload: Some(("equation.emf".into(), preview.emf)),
            ..UpdateError::new(500, format!("failed to write EMF: {error}"))
        });
    }
    let png_path = if let Some(png) = preview.png {
        let png_file = directory.join(format!("eqntide_{session_id}.png"));
        if let Err(error) = write_atomic(&png_file, &png) {
            let _ = std::fs::remove_file(&emf_file);
            return Err(UpdateError::new(
                500,
                format!("failed to write PNG: {error}"),
            ));
        }
        Some(png_file.to_string_lossy().into_owned())
    } else {
        None
    };
    Ok((emf_file.to_string_lossy().into_owned(), png_path))
}

fn report_update_error(
    session_mgr: &SessionManager,
    context: &SessionErrorContext<'_>,
    error: UpdateError,
    text_payload: Option<(&str, &str)>,
    origin: Option<&str>,
) -> HttpResponse {
    let context = SessionErrorContext {
        target_mode: error.target_mode.or(context.target_mode),
        ..*context
    };
    context.record(
        session_mgr,
        context.event(STAGE, error.status, &error.message),
        ReportDetails {
            text_payload,
            binary_payload: error.binary_payload,
            ..ReportDetails::default()
        },
    );
    error_response(error.status, &error.message, origin)
}

fn nonblank(value: Option<&str>) -> Option<&str> {
    value.filter(|text| !text.trim().is_empty())
}
