//! Authenticated compilation, source extraction, and text analysis for TikZ diagrams.

use eqntide::tikz::{
    analyze_tikz_spans, compile_tikz_png, decode_shape_tag, encode_shape_tag,
    extract_tikz_from_flat_opc, extract_tikz_metadata_from_png, load_tikz_template, TikzBackground,
    TikzCompileRequest, TikzEngine, TikzSourceMetadata, DEFAULT_TIKZ_DPI, TIKZ_METADATA_VERSION,
};
use serde::de::DeserializeOwned;
use serde_json::json;
use tiny_http::Request;

use super::http::{
    body_error_response, error_response, json_response, read_body, respond, HttpResponse,
};
use crate::artifacts::publish_tikz_png;
use crate::protocol::{TikzAnalyzeInput, TikzCompileInput, TikzExtractInput};
use crate::session::{maybe_sweep_stale_snippets, DiagnosticEvent, SessionManager};

/// Source and optional original PNG recovered from an input representation.
pub(super) struct ExtractedTikz {
    /// Editable diagram and render settings.
    pub metadata: TikzSourceMetadata,
    /// Original PNG bytes when the source was embedded in a picture.
    pub png: Option<Vec<u8>>,
}

/// Compile a standalone preview and publish it to the private preview directory.
pub(super) fn handle_compile(mut req: Request, session_mgr: &SessionManager, origin: Option<&str>) {
    let input: TikzCompileInput = match read_input(&mut req, origin) {
        Ok(input) => input,
        Err(response) => return respond(req, response),
    };
    maybe_sweep_stale_snippets(super::SESSION_MAX_AGE);
    session_mgr.maybe_cleanup_stale(super::SESSION_MAX_AGE);
    let compile_request = TikzCompileRequest {
        code: eqntide::latex::normalize_source_lines(&input.code),
        template: input.template,
        engine: input
            .engine
            .as_deref()
            .map(TikzEngine::from_str_lossy)
            .unwrap_or_default(),
        dpi: input.dpi.unwrap_or(DEFAULT_TIKZ_DPI),
        background: input
            .background
            .as_deref()
            .map(parse_background)
            .unwrap_or_default(),
        ..TikzCompileRequest::default()
    };
    let response = match compile_tikz_png(&compile_request, None) {
        Ok(output) => match publish_tikz_png(&output.png) {
            Ok(path) => json_response(
                200,
                &json!({
                    "status": "ok",
                    "png_path": path,
                    "width_pt": output.width_pt,
                    "height_pt": output.height_pt,
                    "code": output.metadata.code,
                    "tag": encode_shape_tag(&output.metadata),
                    "engine": output.metadata.engine,
                    "dpi": output.metadata.dpi,
                }),
                origin,
            ),
            Err(error) => {
                error_response(500, &format!("could not publish TikZ PNG: {error}"), origin)
            }
        },
        Err(error) => {
            session_mgr.emit_diagnostic(DiagnosticEvent {
                source: "server".into(),
                action_id: input.action_id,
                session_id: None,
                source_app: input.source_app,
                operation: input.operation,
                stage: "tikz_compile".into(),
                status: Some(422),
                message: error.summary.clone(),
                context_preview: None,
            });
            json_response(
                422,
                &json!({"status": "error", "error": error.summary, "log": error.log}),
                origin,
            )
        }
    };
    respond(req, response);
}

/// Recover source from a tagged image, shape tag, or recognizable TikZ text.
pub(super) fn handle_extract(mut req: Request, origin: Option<&str>) {
    let input: TikzExtractInput = match read_input(&mut req, origin) {
        Ok(input) => input,
        Err(response) => return respond(req, response),
    };
    let response = match extract_source(&input.data, input.format.as_deref()) {
        Ok(Some(ExtractedTikz { metadata, .. })) => json_response(
            200,
            &json!({
                "status": "ok",
                "is_tikz": true,
                "code": metadata.code,
                "template": metadata.template,
                "engine": metadata.engine,
                "dpi": metadata.dpi,
                "background": metadata.background,
                "tag": encode_shape_tag(&metadata),
            }),
            origin,
        ),
        Ok(None) => json_response(200, &json!({"status": "ok", "is_tikz": false}), origin),
        Err(error) => error_response(422, &error, origin),
    };
    respond(req, response);
}

/// Find TikZ spans and the span enclosing the supplied caret.
pub(super) fn handle_analyze(mut req: Request, origin: Option<&str>) {
    let input: TikzAnalyzeInput = match read_input(&mut req, origin) {
        Ok(input) => input,
        Err(response) => return respond(req, response),
    };
    let analysis = analyze_tikz_spans(&input.text, input.caret_utf16);
    respond(
        req,
        json_response(
            200,
            &json!({
                "status": "ok", "matches": analysis.matches, "enclosing_index": analysis.enclosing_index,
            }),
            origin,
        ),
    );
}

/// Decode TikZ source and the original PNG when supplied.
pub(super) fn extract_source(
    data: &str,
    format: Option<&str>,
) -> Result<Option<ExtractedTikz>, String> {
    let trimmed = data.trim().trim_start_matches('\u{feff}').trim_start();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let format = match format.unwrap_or("auto") {
        "auto" if trimmed.starts_with('<') => "flat_opc",
        "auto" if trimmed.starts_with(eqntide::tikz::TIKZ_SHAPE_TAG_PREFIX) => "tikz_tag",
        "auto"
            if trimmed.starts_with("iVBORw0K") || trimmed.starts_with("data:image/png;base64,") =>
        {
            "png_base64"
        }
        "auto" if !analyze_tikz_spans(data, None).matches.is_empty() => "tikz",
        "auto" => return Ok(None),
        explicit => explicit,
    };
    match format {
        "flat_opc" => extract_tikz_from_flat_opc(trimmed)
            .map(|result| {
                result.map(|(metadata, png)| ExtractedTikz {
                    metadata,
                    png: Some(png),
                })
            })
            .map_err(|error| error.to_string()),
        "png_base64" => {
            let png = decode_png_base64(trimmed)?;
            extract_tikz_metadata_from_png(&png)
                .map(|result| {
                    result.map(|metadata| ExtractedTikz {
                        metadata,
                        png: Some(png),
                    })
                })
                .map_err(|error| error.to_string())
        }
        "tikz_tag" => Ok(decode_shape_tag(trimmed).map(|metadata| ExtractedTikz {
            metadata,
            png: None,
        })),
        "tikz" => Ok(Some(ExtractedTikz {
            metadata: default_source(data.to_owned()),
            png: None,
        })),
        _ => Err(format!("unsupported TikZ input format: {format}")),
    }
}

/// Decode a plain base64 PNG or its data URL representation.
pub(super) fn decode_png_base64(data: &str) -> Result<Vec<u8>, String> {
    let data = data.trim();
    let data = data.strip_prefix("data:image/png;base64,").unwrap_or(data);
    eqntide::base64_decode(data).ok_or_else(|| "invalid TikZ PNG base64".into())
}

/// Build source metadata with the current template and default render options.
pub(super) fn default_source(code: String) -> TikzSourceMetadata {
    TikzSourceMetadata {
        v: TIKZ_METADATA_VERSION,
        code,
        template: load_tikz_template(),
        engine: TikzEngine::default(),
        dpi: DEFAULT_TIKZ_DPI,
        background: TikzBackground::default(),
    }
}

/// Parse a raster background hint, using transparency by default.
pub(super) fn parse_background(raw: &str) -> TikzBackground {
    if raw.trim().eq_ignore_ascii_case("white") {
        TikzBackground::White
    } else {
        TikzBackground::Transparent
    }
}

fn read_input<T: DeserializeOwned>(
    req: &mut Request,
    origin: Option<&str>,
) -> Result<T, HttpResponse> {
    let body = read_body(req).map_err(|error| body_error_response(error, origin))?;
    serde_json::from_str(&body)
        .map_err(|error| error_response(400, &format!("invalid JSON payload: {error}"), origin))
}
