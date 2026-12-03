//! Conversion services shared by the CLI, HTTP bridge, and desktop UI.
//!
//! ```text
//!                         ┌──▶ latex_extensions::parse (markers + ScriptRewriter)
//!                         │           │
//!   parse_latex_to_mathml ┤           ▼
//!                         │    parse_standard (latex2mathml + XML fixups)
//!                         │           │
//!                         └──▶ normalize_latex_integrals ──▶ MathNode tree
//!
//!   latex_scan::analyze_latex ──▶ delimited UTF-16 spans / caret enclosure / bare cues
//!
//!   decode_input_to_mathml (latex / flat_opc / omml / mathml / ole / emf / wmf)
//!          │
//!          ├──▶ convert_snippet / convert_snippets  ──▶ flat_opc_* / omml / mathml / latex / emf / png / pptx
//!          ├──▶ convert_flat_opc_batch              ──▶ docx::flat_opc (streaming + Rayon decode)
//!          └──▶ convert_document(_with_cancel)      ──▶ docx::{to_omml, pipeline, upgrade}
//! ```

use rayon::prelude::*;

use crate::bridge::{
    ConvertDocumentRequest, ConvertDocumentResponse, ConvertFlatOpcBatchRequest,
    ConvertFlatOpcBatchResponse, ConvertSnippetBatchResult, ConvertSnippetRequest,
    ConvertSnippetResponse, ConvertSnippetsRequest, ConvertSnippetsResponse,
    ConvertSnippetsSummary, FlatOpcBatchItem,
};
use crate::mtef::decode::{mtef_to_mathml, ole_to_mathml};
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf};
use crate::{docx::*, MathNode};
use crate::{
    mathml_to_mtef_bytes, mathml_to_omml_xml, render_emf, render_emf_with_mtef, render_preview,
};

mod latex_extensions;
pub mod latex_scan;
mod pptx_omml;

/// Maximum number of snippet items allowed in a single `POST /convert/snippets` batch.
pub const MAX_BATCH_SNIPPETS: usize = 256;

pub use latex_scan::{analyze_latex, is_bare_latex, scan_delimited_latex, DEFAULT_MAX_MATCH_LEN};

/// Per-item failure diagnostic produced during bulk Flat OPC equation extraction.
#[derive(Debug, Clone)]
pub(crate) struct FlatOpcBatchFailure {
    pub equation_index: usize,
    pub message: String,
    pub payload: Option<FlatOpcDiagnosticPayload>,
}

/// Error returned by document and snippet conversion services, paired with an
/// HTTP-compatible status code (`400`, `404`, `422`, `499`, `500`).
#[derive(Debug)]
pub struct ServiceError {
    /// HTTP-style status code describing the failure class.
    pub status: u16,
    /// Human-readable diagnostic message.
    pub message: String,
}

impl ServiceError {
    fn new(status: u16, message: impl ToString) -> Self {
        Self {
            status,
            message: message.to_string(),
        }
    }
}

impl std::fmt::Display for ServiceError {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_str(&self.message)
    }
}

impl std::error::Error for ServiceError {}

/// Parse a LaTeX math string into a [`MathNode`] via `latex_extensions` and `latex2mathml`.
pub fn parse_latex_to_mathml(latex_str: &str) -> crate::error::Result<MathNode> {
    let mut clean = latex_str.trim();
    if clean.starts_with("$$") && clean.ends_with("$$") && clean.len() >= 4 {
        clean = clean[2..clean.len() - 2].trim();
    } else if clean.starts_with('$') && clean.ends_with('$') && clean.len() >= 2 {
        clean = clean[1..clean.len() - 1].trim();
    } else if (clean.starts_with(r"\[") && clean.ends_with(r"\]")
        || clean.starts_with(r"\(") && clean.ends_with(r"\)"))
        && clean.len() >= 4
    {
        clean = clean[2..clean.len() - 2].trim();
    }
    let mut math = latex_extensions::parse(clean)?;
    normalize_latex_integrals(&mut math);
    Ok(math)
}

/// Decode any supported equation input representation into a [`MathNode`].
pub fn decode_input_to_mathml(data: &str, format: &str) -> crate::error::Result<MathNode> {
    let trimmed = data.trim();

    if format == "latex"
        || trimmed.starts_with('$')
        || trimmed.starts_with(r"\[")
        || trimmed.starts_with(r"\(")
    {
        return parse_latex_to_mathml(trimmed);
    }

    if format == "flat_opc_omml" {
        return flat_opc_to_mathml_with_kind(trimmed, FlatOpcInputKind::Omml);
    }

    if format == "flat_opc_mathtype" {
        return flat_opc_to_mathml_with_kind(trimmed, FlatOpcInputKind::Mathtype);
    }

    if format == "flat_opc" || trimmed.contains("<pkg:package") || trimmed.starts_with("<?xml") {
        return flat_opc_to_mathml(trimmed);
    }

    if format == "omml"
        || trimmed.contains("<m:oMath")
        || trimmed.contains("<w:p")
        || trimmed.contains("<w:wordDocument")
        || trimmed.contains("<m:oMathPara")
    {
        return flat_opc_to_mathml(trimmed);
    }

    if format == "mathml" || trimmed.starts_with("<math") {
        return MathNode::parse(trimmed);
    }

    if format == "ole_base64" {
        let bin = base64_decode(trimmed).ok_or_else(|| {
            crate::error::Error::Xml("invalid base64 encoding for OLE data".into())
        })?;
        return ole_to_mathml(&bin).ok_or_else(|| {
            crate::error::Error::InvalidMtef("failed to decode MTEF from OLE data".into())
        });
    }

    if format == "emf_base64" {
        let bin = base64_decode(trimmed).ok_or_else(|| {
            crate::error::Error::Xml("invalid base64 encoding for EMF data".into())
        })?;
        let mtef = extract_mtef_from_emf(&bin).ok_or_else(|| {
            crate::error::Error::InvalidMtef("no embedded MTEF comment found in EMF".into())
        })?;
        return mtef_to_mathml(&mtef).ok_or_else(|| {
            crate::error::Error::InvalidMtef("failed to decode MTEF from EMF comment".into())
        });
    }

    if format == "wmf_base64" {
        let bin = base64_decode(trimmed).ok_or_else(|| {
            crate::error::Error::Xml("invalid base64 encoding for WMF data".into())
        })?;
        let mtef = extract_mtef_from_wmf(&bin).ok_or_else(|| {
            crate::error::Error::InvalidMtef("no embedded MTEF found in WMF".into())
        })?;
        return mtef_to_mathml(&mtef).ok_or_else(|| {
            crate::error::Error::InvalidMtef("failed to decode MTEF from WMF".into())
        });
    }

    // Fallback: attempt Flat OPC / XML parse, then MathNode parse.
    if let Ok(math) = flat_opc_to_mathml(trimmed) {
        return Ok(math);
    }
    if let Ok(math) = MathNode::parse(trimmed) {
        return Ok(math);
    }

    Err(crate::error::Error::Xml(format!(
        "unrecognized equation input format: '{format}'"
    )))
}

/// Convert a `.docx` document using the bridge-compatible request and target aliases.
///
/// An omitted `output_path` modifies the input file in place; interactive callers
/// should supply a distinct output path.
pub fn convert_document(
    req: &ConvertDocumentRequest,
) -> std::result::Result<ConvertDocumentResponse, ServiceError> {
    convert_document_with_cancel(req, None)
}

/// Like [`convert_document`], supporting cooperative cancellation via `cancel`.
pub fn convert_document_with_cancel(
    req: &ConvertDocumentRequest,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> std::result::Result<ConvertDocumentResponse, ServiceError> {
    convert_document_with_cancel_and_diagnostics(req, cancel).map(|(response, _)| response)
}

/// Like [`convert_document_with_cancel`], also returning structured per-equation failure
/// diagnostics for `OMML <-> MathType` targets (empty for legacy `upgrade` targets).
pub fn convert_document_with_cancel_and_diagnostics(
    req: &ConvertDocumentRequest,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> std::result::Result<(ConvertDocumentResponse, Vec<EquationDiagnostic>), ServiceError> {
    if req.input_path.contains('\0')
        || req
            .output_path
            .as_deref()
            .is_some_and(|path| path.contains('\0'))
    {
        return Err(ServiceError::new(400, "invalid null byte in path"));
    }
    if !req.font_pt.is_finite() || !(1.0..=200.0).contains(&req.font_pt) {
        return Err(ServiceError::new(
            400,
            "font_pt must be a finite number between 1.0 and 200.0",
        ));
    }
    let input = std::path::Path::new(&req.input_path);
    if !input.exists() {
        return Err(ServiceError::new(
            404,
            format!("input file does not exist: {}", input.display()),
        ));
    }
    if !input
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(ServiceError::new(
            400,
            "only .docx files are supported for document conversion",
        ));
    }
    let output = req.output_path.as_deref().unwrap_or(&req.input_path);
    if !std::path::Path::new(output)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(ServiceError::new(
            400,
            "output_path must have a .docx extension",
        ));
    }
    let preview = if req.preview.eq_ignore_ascii_case("png") {
        PreviewFormat::Png
    } else {
        PreviewFormat::Emf
    };
    let (summary, diagnostics) = match req.target.as_str() {
        "omml" | "mathtype_to_omml" => {
            convert_to_omml_with_diagnostics(input, output, &ToOmmlOptions::default(), cancel)
        }
        "mathtype" | "omml_to_mathtype" => convert_with_diagnostics(
            input,
            output,
            &Options {
                font_pt: req.font_pt,
                preview,
                ..Default::default()
            },
            cancel,
        ),
        "upgrade_omml" | "legacy_to_omml" | "upgrade_modern_omml" => {
            upgrade_legacy_mathtype_docx_with_cancel(
                input,
                output,
                &UpgradeOptions {
                    target: UpgradeTarget::ModernOmml,
                    font_pt: req.font_pt,
                    ..Default::default()
                },
                cancel,
            )
            .map(|summary| (summary, Vec::new()))
        }
        "upgrade_mathtype" | "legacy_to_mathtype" | "upgrade_modern_mathtype" => {
            upgrade_legacy_mathtype_docx_with_cancel(
                input,
                output,
                &UpgradeOptions {
                    target: UpgradeTarget::ModernMathType,
                    font_pt: req.font_pt,
                    ..Default::default()
                },
                cancel,
            )
            .map(|summary| (summary, Vec::new()))
        }
        other => {
            return Err(ServiceError::new(
                400,
                format!("unknown document target '{other}'"),
            ))
        }
    }
    .map_err(|err| match err {
        crate::Error::Cancelled => ServiceError::new(499, "document conversion cancelled"),
        other => ServiceError::new(500, format!("document conversion error: {other}")),
    })?;
    Ok((
        ConvertDocumentResponse {
            status: "ok".into(),
            found: summary.found,
            converted: summary.converted,
            skipped: summary.skipped,
            errors: summary.errors,
            output_path: output.into(),
        },
        diagnostics,
    ))
}

/// Convert a single equation snippet between supported formats (`omml`, `mathtype`,
/// `flat_opc_*`, `mathml`, `latex`, `emf`, `png`, `picture`, `pptx_omml`).
pub fn convert_snippet(
    req: &ConvertSnippetRequest,
) -> std::result::Result<ConvertSnippetResponse, ServiceError> {
    if !req.font_pt.is_finite() || !(1.0..=200.0).contains(&req.font_pt) {
        return Err(ServiceError::new(
            400,
            "font_pt must be a finite number between 1.0 and 200.0",
        ));
    }
    let math = decode_input_to_mathml(&req.data, &req.from)
        .map_err(|err| ServiceError::new(422, format!("failed to parse input equation: {err}")))?;
    let mut response = ConvertSnippetResponse {
        status: "ok".into(),
        result: String::new(),
        target_mode: None,
        emf_path: None,
        png_path: None,
        pptx_path: None,
        omml: None,
        mathml: None,
        latex: None,
        width_pt: None,
        height_pt: None,
        depth_pt: None,
    };
    response.result = match req.to.as_str() {
        "flat_opc_omml" => {
            if let Some(reason) = crate::omml::check_omml_unsupported(&math) {
                return Err(ServiceError::new(
                    422,
                    format!("{reason} is not supported in OMML"),
                ));
            }
            mathml_to_flat_opc(&math, FlatOpcMode::ModernOmml, req.font_pt)
        }
        "flat_opc_mathtype" => {
            if let Some(reason) = crate::mtef::check_mathtype_unsupported(&math) {
                return Err(ServiceError::new(
                    422,
                    format!("{reason} is not supported in MathType"),
                ));
            }
            mathml_to_flat_opc_with_metrics(&math, FlatOpcMode::ModernMathtypeOleEmf, req.font_pt)
                .map(|packaged| {
                    response.width_pt = packaged.width_pt;
                    response.height_pt = packaged.height_pt;
                    response.depth_pt = packaged.depth_pt;
                    packaged.xml
                })
        }
        "mathtype" => {
            if let Some(reason) = crate::mtef::check_mathtype_unsupported(&math) {
                return Err(ServiceError::new(
                    422,
                    format!("{reason} is not supported in MathType"),
                ));
            }
            let mtef = mathml_to_mtef_bytes(&math)
                .ok()
                .map(|records| crate::mtef::build_mtef(&records));
            if let Ok(pic) = render_emf_with_mtef(&math, req.font_pt, mtef.as_deref()) {
                let path = std::env::temp_dir()
                    .join(format!("eqntide_snippet_{}.emf", uuid::Uuid::new_v4()));
                if std::fs::write(&path, &pic.emf).is_ok() {
                    response.emf_path = Some(path.to_string_lossy().into_owned());
                    response.width_pt = Some(pic.width_pt);
                    response.height_pt = Some(pic.height_pt);
                    response.depth_pt = Some(pic.depth_pt);
                }
            }
            mathml_to_flat_opc(&math, FlatOpcMode::ModernMathtypeOleEmf, req.font_pt)
        }
        "picture" => {
            if let Some(reason) = crate::mtef::check_mathtype_unsupported(&math) {
                return Err(ServiceError::new(
                    422,
                    format!("{reason} is not supported in MathType"),
                ));
            }
            let mtef = mathml_to_mtef_bytes(&math)
                .ok()
                .map(|records| crate::mtef::build_mtef(&records));
            let pic = render_emf_with_mtef(&math, req.font_pt, mtef.as_deref())
                .map_err(|err| ServiceError::new(500, format!("EMF render failed: {err}")))?;
            let png = render_preview(&math, req.font_pt)
                .map_err(|err| ServiceError::new(500, format!("PNG render failed: {err}")))?;
            let stem = format!("eqntide_snippet_{}", uuid::Uuid::new_v4());
            let temp_dir = std::env::temp_dir();
            let emf_file = temp_dir.join(format!("{stem}.emf"));
            let png_file = temp_dir.join(format!("{stem}.png"));
            std::fs::write(&emf_file, &pic.emf)
                .map_err(|err| ServiceError::new(500, format!("failed to write EMF: {err}")))?;
            if let Err(err) = std::fs::write(&png_file, &png.png) {
                let _ = std::fs::remove_file(&emf_file);
                return Err(ServiceError::new(
                    500,
                    format!("failed to write PNG: {err}"),
                ));
            }
            let emf_str = emf_file.to_string_lossy().into_owned();
            response.target_mode = Some("mathtype".into());
            response.emf_path = Some(emf_str.clone());
            response.png_path = Some(png_file.to_string_lossy().into_owned());
            response.width_pt = Some(pic.width_pt);
            response.height_pt = Some(pic.height_pt);
            response.depth_pt = Some(pic.depth_pt);
            response.mathml = Some(math.to_xml());
            response.latex = Some(math.to_latex());
            Ok(emf_str)
        }
        "pptx_omml" => {
            if let Some(reason) = crate::omml::check_omml_unsupported(&math) {
                return Err(ServiceError::new(
                    422,
                    format!("{reason} is not supported in OMML"),
                ));
            }
            let omml = mathml_to_omml_xml(&math)
                .map_err(|err| ServiceError::new(500, format!("OMML conversion failed: {err}")))?;
            let pptx_bytes = pptx_omml::build_omml_pptx(&math, req.font_pt)
                .map_err(|err| ServiceError::new(500, format!("PPTX build failed: {err}")))?;
            let pptx_file =
                std::env::temp_dir().join(format!("eqntide_snippet_{}.pptx", uuid::Uuid::new_v4()));
            std::fs::write(&pptx_file, &pptx_bytes)
                .map_err(|err| ServiceError::new(500, format!("failed to write PPTX: {err}")))?;
            response.target_mode = Some("omml".into());
            response.pptx_path = Some(pptx_file.to_string_lossy().into_owned());
            response.omml = Some(omml.clone());
            response.mathml = Some(math.to_xml());
            response.latex = Some(math.to_latex());
            Ok(omml)
        }
        "omml" => {
            if let Some(reason) = crate::omml::check_omml_unsupported(&math) {
                return Err(ServiceError::new(
                    422,
                    format!("{reason} is not supported in OMML"),
                ));
            }
            mathml_to_omml_xml(&math)
        }
        "mathml" => Ok(math.to_xml()),
        "latex" => Ok(math.to_latex()),
        "emf" | "emf_base64" => render_emf(&math, req.font_pt).map(|pic| base64_encode(&pic.emf)),
        "png" | "png_base64" => {
            render_preview(&math, req.font_pt).map(|pic| base64_encode(&pic.png))
        }
        other => {
            return Err(ServiceError::new(
                400,
                format!("unknown target format '{other}'"),
            ))
        }
    }
    .map_err(|err| ServiceError::new(500, format!("conversion failed: {err}")))?;
    Ok(response)
}

/// Convert a batch of equation snippets in parallel via Rayon while preserving input order
/// and isolating per-item errors (`422` counted as skipped, `400`/`500` as errors).
pub fn convert_snippets(
    req: &ConvertSnippetsRequest,
) -> std::result::Result<ConvertSnippetsResponse, ServiceError> {
    if req.items.is_empty() {
        return Err(ServiceError::new(400, "items must not be empty"));
    }
    if req.items.len() > MAX_BATCH_SNIPPETS {
        return Err(ServiceError::new(
            400,
            format!(
                "batch size {} exceeds maximum of {MAX_BATCH_SNIPPETS} items",
                req.items.len()
            ),
        ));
    }

    let results: Vec<ConvertSnippetBatchResult> = req
        .items
        .par_iter()
        .enumerate()
        .map(|(idx, item)| {
            let item_id = item
                .id
                .clone()
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| idx.to_string());
            let single_req = ConvertSnippetRequest {
                action_id: req.action_id.clone(),
                source_app: req.source_app.clone(),
                operation: req.operation.clone(),
                data: item.data.clone(),
                from: item.from.clone(),
                to: item.to.clone(),
                font_pt: item.font_pt,
            };
            match convert_snippet(&single_req) {
                Ok(resp) => ConvertSnippetBatchResult {
                    id: item_id,
                    ok: true,
                    status: 200,
                    result: Some(resp.result),
                    target_mode: resp.target_mode,
                    emf_path: resp.emf_path,
                    png_path: resp.png_path,
                    pptx_path: resp.pptx_path,
                    omml: resp.omml,
                    mathml: resp.mathml,
                    latex: resp.latex,
                    width_pt: resp.width_pt,
                    height_pt: resp.height_pt,
                    depth_pt: resp.depth_pt,
                    error: None,
                },
                Err(err) => ConvertSnippetBatchResult {
                    id: item_id,
                    ok: false,
                    status: err.status,
                    result: None,
                    target_mode: None,
                    emf_path: None,
                    png_path: None,
                    pptx_path: None,
                    omml: None,
                    mathml: None,
                    latex: None,
                    width_pt: None,
                    height_pt: None,
                    depth_pt: None,
                    error: Some(err.message),
                },
            }
        })
        .collect();

    let found = results.len();
    let converted = results.iter().filter(|item| item.ok).count();
    let skipped = results
        .iter()
        .filter(|item| !item.ok && item.status == 422)
        .count();
    let errors = results
        .iter()
        .filter(|item| !item.ok && item.status != 422)
        .count();

    Ok(ConvertSnippetsResponse {
        status: "ok".into(),
        action_id: req.action_id.clone(),
        summary: ConvertSnippetsSummary {
            found,
            converted,
            skipped,
            errors,
        },
        results,
    })
}

/// Extract and decode equations or inline shapes in exact document order from a
/// multi-equation Word Flat OPC XML package.
pub fn convert_flat_opc_batch(
    req: &ConvertFlatOpcBatchRequest,
) -> std::result::Result<ConvertFlatOpcBatchResponse, ServiceError> {
    convert_flat_opc_batch_with_diagnostics(req).map(|(response, _)| response)
}

/// Like [`convert_flat_opc_batch`], also returning failure payloads for confirmed
/// equation containers whose decoding failed.
pub(crate) fn convert_flat_opc_batch_with_diagnostics(
    req: &ConvertFlatOpcBatchRequest,
) -> std::result::Result<(ConvertFlatOpcBatchResponse, Vec<FlatOpcBatchFailure>), ServiceError> {
    if req.flat_opc.trim().is_empty() {
        return Err(ServiceError::new(400, "flat_opc must not be empty"));
    }
    let kind = match req.target_kind.as_str() {
        "omaths" => FlatOpcTargetKind::OMaths,
        "inline_shapes" => FlatOpcTargetKind::InlineShapes,
        other => {
            return Err(ServiceError::new(
                400,
                format!("unknown target_kind '{other}' (expected 'inline_shapes' or 'omaths')"),
            ))
        }
    };

    let outcome = extract_flat_opc_equations_in_order(&req.flat_opc, kind, req.expected_count)
        .map_err(|err| {
            ServiceError::new(422, format!("failed to parse Flat OPC package: {err}"))
        })?;

    match outcome {
        FlatOpcBatchExtractOutcome::Mismatch { extracted_count } => Ok((
            ConvertFlatOpcBatchResponse {
                status: "mismatch".into(),
                extracted_count,
                items: Vec::new(),
            },
            Vec::new(),
        )),
        FlatOpcBatchExtractOutcome::Ok {
            extracted_count,
            items,
        } => {
            let mut wire_items = Vec::with_capacity(items.len());
            let mut failures = Vec::new();
            for (idx, item) in items.into_iter().enumerate() {
                if item.is_equation && !item.ok {
                    let message = item
                        .error
                        .clone()
                        .unwrap_or_else(|| "equation decoding failed".into());
                    failures.push(FlatOpcBatchFailure {
                        equation_index: idx + 1,
                        message,
                        payload: item.diagnostic_payload,
                    });
                }
                wire_items.push(FlatOpcBatchItem {
                    is_equation: item.is_equation,
                    ok: item.ok,
                    latex: item.latex,
                    error: item.error,
                });
            }
            Ok((
                ConvertFlatOpcBatchResponse {
                    status: "ok".into(),
                    extracted_count,
                    items: wire_items,
                },
                failures,
            ))
        }
    }
}

/// Normalize environments and run `latex2mathml` with XML fixups for `latex_extensions`.
pub(super) fn parse_standard(clean: &str) -> crate::error::Result<MathNode> {
    // Imported LaTeX environments have equivalent native table representations.
    let normalized = latex_aliases(clean)
        .replace(r"\begin{gathered}", r"\begin{matrix}")
        .replace(r"\end{gathered}", r"\end{matrix}");
    let mml = latex2mathml::latex_to_mathml(&normalized, latex2mathml::DisplayStyle::Inline)
        .map_err(|err| crate::error::Error::Xml(format!("LaTeX parsing error: {err}")))?;
    // latex2mathml 0.2 emits Undefined AST nodes as apparent mtext successes;
    // treat these as parse failures instead of exporting diagnostic text to Office.
    if mml.contains("<mtext>[PARSE ERROR:") {
        return Err(crate::Error::Xml(
            "unsupported or invalid LaTeX command".into(),
        ));
    }
    // latex2mathml 0.2.3 writes raw `<` operators without XML escaping and `</mro>` for sized parens.
    MathNode::parse(
        &mml.replace("&lang;", "⟨")
            .replace("&rang;", "⟩")
            .replace("><</", ">&lt;</")
            .replace("<mo><&#x0338;</mo>", "<mo>&lt;&#x0338;</mo>")
            .replace("</mro>", "</mo>")
            .replace("columnalign=left", "columnalign=\"left\"")
            .replace("columnalign=right", "columnalign=\"right\""),
    )
}

// Normalize complete control words rather than replacing prefixes (`\le` must
// not corrupt `\left` or `\leq`). Preserves escaped punctuation and row separators.
fn latex_aliases(input: &str) -> String {
    let mut chars = input.chars().peekable();
    let mut output = String::with_capacity(input.len());
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }
        output.push(ch);
        if chars.peek().is_some_and(char::is_ascii_alphabetic) {
            let mut command = String::new();
            while let Some(&letter) = chars.peek().filter(|letter| letter.is_ascii_alphabetic()) {
                chars.next();
                command.push(letter);
            }
            output.push_str(match command.as_str() {
                "le" => "leq",
                "ge" => "geq",
                "ne" => "neq",
                "to" => "rightarrow",
                "gets" => "leftarrow",
                "implies" => "Rightarrow",
                "iff" => "Leftrightarrow",
                "land" => "wedge",
                "lor" => "vee",
                "lnot" => "neg",
                _ => &command,
            });
        } else if let Some(escaped) = chars.next() {
            output.push(escaped);
        }
    }
    output
}

// The editor's integral templates use limits above/below the sign. `latex2mathml`
// emits ordinary side scripts for integrals, so normalize only the LaTeX path.
// Imported MathML/OMML preserves its explicit placement and structure.
fn normalize_latex_integrals(node: &mut MathNode) {
    if node.attr("data-limloc") != Some("subSup")
        && node.children.first().is_some_and(|base| {
            base.tag == "mo"
                && base.text.trim().chars().count() == 1
                && base
                    .text
                    .trim()
                    .chars()
                    .next()
                    .is_some_and(crate::symbols::is_integral)
        })
    {
        node.tag = match node.tag.as_str() {
            "msub" => "munder".into(),
            "msup" => "mover".into(),
            "msubsup" => "munderover".into(),
            _ => node.tag.clone(),
        };
    }
    for child in &mut node.children {
        normalize_latex_integrals(child);
    }
}

#[cfg(test)]
mod tests;
