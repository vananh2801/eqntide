//! Apply equation updates and publish the resulting session artifacts.

use eqntide::{
    apply_symbol_notation,
    latex::{is_verified_latex, parse_latex_with_scopes},
    mathml_to_flat_opc_with_source, mathml_to_omml_xml, render_preview, FlatOpcMode, MathNode,
};
use tiny_http::Request;

use super::super::http::{
    body_error_response, error_response, json_response, read_body, HttpResponse,
};
use super::record_session_error;
use crate::protocol::{SessionActionResponse, SessionUpdateRequest};
use crate::session::{SessionManager, SessionOutput};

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
    if uuid::Uuid::parse_str(session_id).is_err() || session_mgr.get_session(session_id).is_none() {
        record_session_error(
            session_mgr,
            "session_update",
            Some(session_id),
            None,
            None,
            None,
            None,
            None,
            404,
            "session not found",
            None,
            None,
        );
        return error_response(404, "session not found", origin);
    }
    let body = match read_body(req) {
        Ok(body) => body,
        Err(err) => return body_error_response(err, origin),
    };
    let update: SessionUpdateRequest = match serde_json::from_str(&body) {
        Ok(update) => update,
        Err(error) => {
            let msg = format!("invalid JSON payload: {error}");
            let action_id = session_mgr.action_id(session_id);
            let source_app = session_mgr.source_app(session_id);
            let operation = session_mgr.operation(session_id);
            let target_mode = session_mgr.session_target_mode(session_id);
            let font_pt = session_mgr.session_font_pt(session_id);
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                target_mode.as_deref(),
                font_pt,
                400,
                &msg,
                Some(("json", &body)),
                None,
            );
            return error_response(400, &msg, origin);
        }
    };
    session_mgr.update_session_metadata(
        session_id,
        update.action_id.as_deref(),
        update.operation.as_deref(),
    );
    let action_id = update
        .action_id
        .clone()
        .filter(|val| !val.trim().is_empty())
        .or_else(|| session_mgr.action_id(session_id));
    let source_app = update
        .source_app
        .clone()
        .filter(|val| !val.trim().is_empty())
        .or_else(|| session_mgr.source_app(session_id));
    let operation = update
        .operation
        .clone()
        .filter(|val| !val.trim().is_empty())
        .or_else(|| session_mgr.operation(session_id));

    if !update.font_pt.is_finite() || !(1.0..=200.0).contains(&update.font_pt) {
        let msg = "font_pt must be a finite number between 1.0 and 200.0";
        record_session_error(
            session_mgr,
            "session_update",
            Some(session_id),
            action_id.as_deref(),
            source_app.as_deref(),
            operation.as_deref(),
            Some(&update.target_mode),
            None,
            400,
            msg,
            Some(("mathml", &update.mathml)),
            None,
        );
        return error_response(400, msg, origin);
    }
    let is_presentation = matches!(
        session_mgr.source_app(session_id).as_deref(),
        Some("wps_slides" | "powerpoint")
    );
    if is_presentation && !update.target_mode.eq_ignore_ascii_case("mathtype") {
        let msg = "OMML insertion is not supported in presentation sessions.";
        record_session_error(
            session_mgr,
            "session_update",
            Some(session_id),
            action_id.as_deref(),
            source_app.as_deref(),
            operation.as_deref(),
            Some(&update.target_mode),
            Some(update.font_pt),
            422,
            msg,
            Some(("mathml", &update.mathml)),
            None,
        );
        return error_response(422, msg, origin);
    }
    let math = match MathNode::parse(&update.mathml) {
        Ok(math) => math,
        Err(error) => {
            let msg = format!("failed to parse MathML: {error}");
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                Some(&update.target_mode),
                Some(update.font_pt),
                422,
                &msg,
                Some(("mathml", &update.mathml)),
                None,
            );
            return error_response(422, &msg, origin);
        }
    };
    let is_mathtype = update.target_mode.eq_ignore_ascii_case("mathtype");
    if is_mathtype {
        if let Some(reason) = eqntide::mtef::check_mathtype_unsupported(&math) {
            let msg = format!("{reason} is not supported in MathType");
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                Some(&update.target_mode),
                Some(update.font_pt),
                422,
                &msg,
                Some(("mathml", &update.mathml)),
                None,
            );
            return error_response(422, &msg, origin);
        }
    } else if let Some(reason) = eqntide::omml::check_omml_unsupported(&math) {
        let msg = format!("{reason} is not supported in OMML");
        record_session_error(
            session_mgr,
            "session_update",
            Some(session_id),
            action_id.as_deref(),
            source_app.as_deref(),
            operation.as_deref(),
            Some(&update.target_mode),
            Some(update.font_pt),
            422,
            &msg,
            Some(("mathml", &update.mathml)),
            None,
        );
        return error_response(422, &msg, origin);
    }
    let notation = update
        .symbol_notation
        .unwrap_or_else(eqntide::config::load_active_symbol_notation);
    let display_math = apply_symbol_notation(&math, notation);
    let mode = if is_mathtype {
        FlatOpcMode::ModernMathtypeOleEmf
    } else {
        FlatOpcMode::ModernOmml
    };
    let committed_source = update
        .latex
        .as_deref()
        .map(str::trim)
        .filter(|source| !source.is_empty())
        .and_then(|source| parse_latex_with_scopes(source).ok())
        .map(|parsed| parsed.source)
        .filter(|source| !source.is_empty() && is_verified_latex(source, &math));
    let packaged = match mathml_to_flat_opc_with_source(
        &math,
        mode,
        update.font_pt,
        notation,
        committed_source.as_deref(),
    ) {
        Ok(packaged) => packaged,
        Err(error) => {
            let msg = format!("failed to package Flat OPC: {error}");
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                Some(&update.target_mode),
                Some(update.font_pt),
                500,
                &msg,
                Some(("mathml", &update.mathml)),
                None,
            );
            return error_response(500, &msg, origin);
        }
    };
    let flat_opc = packaged.xml;
    let omml = match mathml_to_omml_xml(&math) {
        Ok(omml) => omml,
        Err(error) => {
            let msg = format!("failed to generate OMML: {error}");
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                Some(&update.target_mode),
                Some(update.font_pt),
                500,
                &msg,
                Some(("mathml", &update.mathml)),
                None,
            );
            return error_response(500, &msg, origin);
        }
    };
    let latex = Some(committed_source.unwrap_or_else(|| math.to_latex()));
    let target_mode = if is_mathtype {
        "mathtype".to_owned()
    } else {
        "omml".to_owned()
    };

    let (emf_path, png_path, pptx_path, width_pt, height_pt, depth_pt) = if is_mathtype {
        let Some(emf_bytes) = packaged.emf else {
            let msg = "failed to render EMF: Flat OPC packager returned no EMF preview".to_owned();
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                Some(&target_mode),
                Some(update.font_pt),
                500,
                &msg,
                Some(("mathml", &update.mathml)),
                None,
            );
            return error_response(500, &msg, origin);
        };
        let png_preview = if is_presentation {
            match render_preview(&display_math, update.font_pt) {
                Ok(pic) => Some(pic),
                Err(error) => {
                    let msg = format!("failed to render PNG: {error}");
                    record_session_error(
                        session_mgr,
                        "session_update",
                        Some(session_id),
                        action_id.as_deref(),
                        source_app.as_deref(),
                        operation.as_deref(),
                        Some(&target_mode),
                        Some(update.font_pt),
                        500,
                        &msg,
                        Some(("mathml", &update.mathml)),
                        None,
                    );
                    return error_response(500, &msg, origin);
                }
            }
        } else {
            None
        };
        let preview_dir = match crate::artifacts::ensure_preview_dir() {
            Ok(dir) => dir,
            Err(error) => {
                let msg = format!("failed to prepare preview directory: {error}");
                record_session_error(
                    session_mgr,
                    "session_update",
                    Some(session_id),
                    action_id.as_deref(),
                    source_app.as_deref(),
                    operation.as_deref(),
                    Some(&target_mode),
                    Some(update.font_pt),
                    500,
                    &msg,
                    Some(("mathml", &update.mathml)),
                    None,
                );
                return error_response(500, &msg, origin);
            }
        };
        let emf_file = preview_dir.join(format!("eqntide_{session_id}.emf"));
        let png_file = preview_dir.join(format!("eqntide_{session_id}.png"));
        if let Err(error) = crate::artifacts::write_atomic(&emf_file, &emf_bytes) {
            let msg = format!("failed to write EMF: {error}");
            record_session_error(
                session_mgr,
                "session_update",
                Some(session_id),
                action_id.as_deref(),
                source_app.as_deref(),
                operation.as_deref(),
                Some(&target_mode),
                Some(update.font_pt),
                500,
                &msg,
                Some(("mathml", &update.mathml)),
                Some(("equation.emf".to_owned(), emf_bytes)),
            );
            return error_response(500, &msg, origin);
        }
        let png_path = if let Some(preview) = png_preview {
            if let Err(error) = crate::artifacts::write_atomic(&png_file, &preview.png) {
                let _ = std::fs::remove_file(&emf_file);
                let msg = format!("failed to write PNG: {error}");
                record_session_error(
                    session_mgr,
                    "session_update",
                    Some(session_id),
                    action_id.as_deref(),
                    source_app.as_deref(),
                    operation.as_deref(),
                    Some(&target_mode),
                    Some(update.font_pt),
                    500,
                    &msg,
                    Some(("mathml", &update.mathml)),
                    None,
                );
                return error_response(500, &msg, origin);
            }
            Some(png_file.to_string_lossy().into_owned())
        } else {
            None
        };
        (
            Some(emf_file.to_string_lossy().into_owned()),
            png_path,
            None,
            packaged.width_pt,
            packaged.height_pt,
            packaged.depth_pt,
        )
    } else {
        (None, None, None, None, None, None)
    };

    if let Err(error) = session_mgr.update_session_output(
        session_id,
        SessionOutput {
            target_mode: target_mode.clone(),
            mathml: update.mathml.clone(),
            latex,
            flat_opc,
            omml,
            emf_path: emf_path.clone(),
            png_path: png_path.clone(),
            pptx_path: pptx_path.clone(),
            width_pt,
            height_pt,
            depth_pt,
            font_pt: Some(update.font_pt),
        },
    ) {
        if let Some(path) = emf_path {
            let _ = std::fs::remove_file(path);
        }
        if let Some(path) = png_path {
            let _ = std::fs::remove_file(path);
        }
        if let Some(path) = pptx_path {
            let _ = std::fs::remove_file(path);
        }
        record_session_error(
            session_mgr,
            "session_update",
            Some(session_id),
            action_id.as_deref(),
            source_app.as_deref(),
            operation.as_deref(),
            Some(&target_mode),
            Some(update.font_pt),
            404,
            error,
            Some(("mathml", &update.mathml)),
            None,
        );
        return error_response(404, error, origin);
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
