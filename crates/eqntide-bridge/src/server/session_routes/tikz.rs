//! Open TikZ editing sessions and publish completed diagrams.

use std::sync::Arc;

use eqntide::tikz::{
    compile_tikz_png, embed_tikz_metadata_in_png, encode_shape_tag, extract_tikz_metadata_from_png,
    read_png_dimensions, TikzCompileRequest, TikzEngine, TikzSourceMetadata,
};
use serde_json::{json, Value};

use super::super::http::{error_response, json_response, HttpResponse};
use super::super::tikz_routes::{
    decode_png_base64, default_source, extract_source, parse_background, ExtractedTikz,
};
use super::super::{
    spawn_desktop_action, DesktopWindowRequest, WindowRequestCallback, SESSION_MAX_AGE,
};
use crate::artifacts::publish_tikz_png;
use crate::protocol::{
    SessionActionResponse, SessionOpenRequest, SessionOpenResponse, SessionUpdateRequest,
};
use crate::session::{
    infer_session_operation, NewSessionRequest, SessionManager, SessionOutput, TikzSessionSource,
};

/// Initialize an editable diagram from raw source or an existing picture.
pub(super) fn handle_open(
    input: SessionOpenRequest,
    session_mgr: &SessionManager,
    window_cb: Option<&WindowRequestCallback>,
    origin: Option<&str>,
) -> HttpResponse {
    let ExtractedTikz { metadata, png } = match extract_source(&input.data, Some(&input.format)) {
        Ok(Some(source)) => source,
        Ok(None) => ExtractedTikz {
            metadata: default_source(String::new()),
            png: None,
        },
        Err(error) => return error_response(422, &error, origin),
    };
    let operation =
        infer_session_operation(input.operation.as_deref(), metadata.code.trim().is_empty());
    let source = Arc::new(TikzSessionSource {
        metadata,
        width_pt: input
            .width_pt
            .filter(|width| width.is_finite() && *width > 0.0),
        preview_png_base64: png.as_deref().map(eqntide::base64_encode),
    });
    let session_id = match session_mgr.try_create_tikz_session(
        NewSessionRequest {
            source_app: input.source_app,
            action_id: input.action_id,
            operation: Some(operation),
            ..NewSessionRequest::default()
        },
        Arc::clone(&source),
        SESSION_MAX_AGE,
    ) {
        Ok(session_id) => session_id,
        Err(error) => return error_response(503, error, origin),
    };
    if let Some(callback) = window_cb {
        callback(window_request(session_id.clone(), &source));
    } else {
        spawn_desktop_action(&session_id, Some("tikz"));
    }
    json_response(200, &open_response(session_id, &source), origin)
}

/// Project the original diagram into a desktop window activation.
pub(super) fn window_request(
    session_id: String,
    source: &TikzSessionSource,
) -> DesktopWindowRequest {
    let response = open_response(session_id, source);
    DesktopWindowRequest {
        session_id: response.session_id,
        tab: Some("tikz".into()),
        target_mode: Some("tikz".into()),
        session_kind: response.kind,
        tikz_code: response.tikz_code,
        tikz_template: response.tikz_template,
        tikz_engine: response.tikz_engine,
        tikz_dpi: response.tikz_dpi,
        tikz_background: response.tikz_background,
        tikz_preview_png_base64: response.tikz_preview_png_base64,
        ..DesktopWindowRequest::default()
    }
}

/// Add the editable diagram fields to a session status response.
pub(super) fn add_snapshot_source(response: &mut Value, source: &TikzSessionSource) {
    response["kind"] = json!("tikz");
    response["tikz_code"] = json!(source.metadata.code);
    response["tikz_template"] = json!(source.metadata.template);
    response["tikz_engine"] = json!(source.metadata.engine);
    response["tikz_dpi"] = json!(source.metadata.dpi);
    response["tikz_background"] = json!(source.metadata.background);
    if let Some(width) = source.width_pt {
        response["width_pt"] = json!(width);
    }
    if let Some(preview) = &source.preview_png_base64 {
        response["tikz_preview_png_base64"] = json!(preview);
    }
}

/// Render or accept an edited PNG and wake the waiting add-in.
pub(super) fn handle_update(
    session_id: &str,
    update: SessionUpdateRequest,
    initial: &TikzSessionSource,
    session_mgr: &SessionManager,
    origin: Option<&str>,
) -> HttpResponse {
    if update.kind.as_deref().is_some_and(|kind| kind != "tikz") {
        return error_response(422, "session requires TikZ output", origin);
    }
    for size in [update.width_pt, update.height_pt].into_iter().flatten() {
        if !size.is_finite() || size <= 0.0 {
            return error_response(
                400,
                "picture dimensions must be positive finite numbers",
                origin,
            );
        }
    }

    let picture = match prepare_picture(&update, &initial.metadata) {
        Ok(picture) => picture,
        Err(error) => {
            return json_response(
                422,
                &json!({
                    "status": "error", "error": error.summary, "log": error.log,
                }),
                origin,
            )
        }
    };
    let path = match publish_tikz_png(&picture.png) {
        Ok(path) => path,
        Err(error) => {
            return error_response(500, &format!("could not publish TikZ PNG: {error}"), origin)
        }
    };
    let tag = encode_shape_tag(&picture.metadata);
    let output = SessionOutput {
        target_mode: "tikz".into(),
        png_path: Some(path.clone()),
        width_pt: update.width_pt.or(Some(picture.width_pt)),
        height_pt: update.height_pt.or(Some(picture.height_pt)),
        depth_pt: Some(0.0),
        tikz_code: Some(picture.metadata.code),
        tikz_tag: (!tag.is_empty()).then_some(tag),
        ..SessionOutput::default()
    };
    if let Err(error) = session_mgr.update_session_output(session_id, output) {
        let _ = std::fs::remove_file(&path);
        let status = if error == "session cancelled" {
            409
        } else {
            404
        };
        return error_response(status, error, origin);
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

struct Picture {
    png: Vec<u8>,
    width_pt: f32,
    height_pt: f32,
    metadata: TikzSourceMetadata,
}

fn open_response(session_id: String, source: &TikzSessionSource) -> SessionOpenResponse {
    SessionOpenResponse {
        status: "opened".into(),
        session_id,
        kind: Some("tikz".into()),
        tikz_code: Some(source.metadata.code.clone()),
        tikz_template: Some(source.metadata.template.clone()),
        tikz_engine: Some(source.metadata.engine.as_str().into()),
        tikz_dpi: Some(source.metadata.dpi),
        tikz_background: Some(source.metadata.background.as_str().into()),
        tikz_preview_png_base64: source.preview_png_base64.clone(),
        ..SessionOpenResponse::default()
    }
}

fn prepare_picture(
    update: &SessionUpdateRequest,
    initial: &TikzSourceMetadata,
) -> Result<Picture, eqntide::TikzCompileError> {
    if let Some(data) = &update.tikz_png_base64 {
        let png = decode_png_base64(data).map_err(picture_error)?;
        let embedded = extract_tikz_metadata_from_png(&png).map_err(picture_error)?;
        let metadata = update_metadata(update, embedded.as_ref().unwrap_or(initial));
        let (width, height) = read_png_dimensions(&png).map_err(picture_error)?;
        let png = if embedded.as_ref() == Some(&metadata) {
            png
        } else {
            embed_tikz_metadata_in_png(&png, &metadata).map_err(picture_error)?
        };
        Ok(Picture {
            png,
            width_pt: width as f32 * 72.0 / metadata.dpi as f32,
            height_pt: height as f32 * 72.0 / metadata.dpi as f32,
            metadata,
        })
    } else {
        let metadata = update_metadata(update, initial);
        let output = compile_tikz_png(
            &TikzCompileRequest {
                code: metadata.code,
                template: (update.tikz_template.is_some() || !metadata.template.is_empty())
                    .then_some(metadata.template),
                engine: metadata.engine,
                dpi: metadata.dpi,
                background: metadata.background,
                ..TikzCompileRequest::default()
            },
            None,
        )?;
        Ok(Picture {
            png: output.png,
            width_pt: output.width_pt,
            height_pt: output.height_pt,
            metadata: output.metadata,
        })
    }
}

fn update_metadata(
    update: &SessionUpdateRequest,
    source: &TikzSourceMetadata,
) -> TikzSourceMetadata {
    TikzSourceMetadata {
        v: source.v,
        code: update.tikz_code.as_ref().unwrap_or(&source.code).clone(),
        template: update
            .tikz_template
            .as_ref()
            .unwrap_or(&source.template)
            .clone(),
        engine: update
            .tikz_engine
            .as_deref()
            .map(TikzEngine::from_str_lossy)
            .unwrap_or(source.engine),
        dpi: update.tikz_dpi.unwrap_or(source.dpi).clamp(72, 600),
        background: update
            .tikz_background
            .as_deref()
            .map(parse_background)
            .unwrap_or(source.background),
    }
}

fn picture_error(error: impl std::fmt::Display) -> eqntide::TikzCompileError {
    eqntide::TikzCompileError {
        summary: error.to_string(),
        ..Default::default()
    }
}
