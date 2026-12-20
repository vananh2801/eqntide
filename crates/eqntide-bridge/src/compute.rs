//! Bridge batch orchestration and conversion error translation.

use rayon::prelude::*;

use eqntide::service::{ServiceError, ServiceErrorKind, MAX_BATCH_SNIPPETS};

use super::protocol::{
    ConvertSnippetBatchResult, ConvertSnippetsRequest, ConvertSnippetsResponse,
    ConvertSnippetsSummary,
};

/// Map a transport-independent conversion failure to the existing HTTP contract.
pub(crate) fn service_error_status(error: &ServiceError) -> u16 {
    match error.kind {
        ServiceErrorKind::InvalidInput => 400,
        ServiceErrorKind::NotFound => 404,
        ServiceErrorKind::Unsupported => 422,
        ServiceErrorKind::Cancelled => 499,
        ServiceErrorKind::Execution => 500,
    }
}

/// Convert a batch of equation snippets in parallel via Rayon while preserving input order
/// and isolating per-item errors (`422` counted as skipped, `400`/`500` as errors).
pub(crate) fn convert_snippets(
    req: &ConvertSnippetsRequest,
) -> std::result::Result<ConvertSnippetsResponse, ServiceError> {
    let default_notation = eqntide::config::load_active_symbol_notation();
    convert_snippets_with_default_notation(req, default_notation)
}

/// Like [`convert_snippets`], using an explicit fallback notation for omitted items.
pub(crate) fn convert_snippets_with_default_notation(
    req: &ConvertSnippetsRequest,
    default_notation: eqntide::SymbolNotation,
) -> std::result::Result<ConvertSnippetsResponse, ServiceError> {
    if req.items.is_empty() {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "items must not be empty",
        ));
    }
    if req.items.len() > MAX_BATCH_SNIPPETS {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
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
            let single_req = eqntide::service::ConvertSnippetRequest {
                data: item.data.as_str().into(),
                from: item.from.clone().into(),
                to: item.to.clone().into(),
                font_pt: item.font_pt,
                symbol_notation: item.symbol_notation.unwrap_or(default_notation),
            };
            match eqntide::service::convert_snippet(&single_req)
                .and_then(super::artifacts::publish_snippet)
            {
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
                    status: service_error_status(&err),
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

impl<'input> From<&'input super::protocol::ConvertSnippetRequest>
    for eqntide::service::ConvertSnippetRequest<'input>
{
    fn from(request: &'input super::protocol::ConvertSnippetRequest) -> Self {
        Self {
            data: request.data.as_str().into(),
            from: request.from.clone().into(),
            to: request.to.clone().into(),
            font_pt: request.font_pt,
            symbol_notation: request
                .symbol_notation
                .unwrap_or_else(eqntide::config::load_active_symbol_notation),
        }
    }
}

impl<'input> From<&'input super::protocol::ConvertFlatOpcBatchRequest>
    for eqntide::service::ConvertFlatOpcBatchRequest<'input>
{
    fn from(request: &'input super::protocol::ConvertFlatOpcBatchRequest) -> Self {
        Self {
            flat_opc: request.flat_opc.as_str().into(),
            target_kind: request.target_kind.clone().into(),
            expected_count: request.expected_count,
        }
    }
}

impl<'input> From<&'input super::protocol::AnalyzeLatexRequest>
    for eqntide::latex::AnalyzeLatexRequest<'input>
{
    fn from(request: &'input super::protocol::AnalyzeLatexRequest) -> Self {
        Self {
            text: request.text.as_str().into(),
            caret_utf16: request.caret_utf16,
            mode: request.mode.clone(),
            max_match_len: request.max_match_len,
        }
    }
}

impl From<eqntide::service::ConvertFlatOpcBatchResponse>
    for super::protocol::ConvertFlatOpcBatchResponse
{
    fn from(output: eqntide::service::ConvertFlatOpcBatchResponse) -> Self {
        Self {
            status: if output.mismatch {
                "mismatch".into()
            } else {
                "ok".into()
            },
            extracted_count: output.extracted_count,
            items: output.items.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<eqntide::latex::AnalyzeLatexResponse> for super::protocol::AnalyzeLatexResponse {
    fn from(output: eqntide::latex::AnalyzeLatexResponse) -> Self {
        Self {
            status: "ok".into(),
            matches: output.matches.into_iter().map(Into::into).collect(),
            enclosing_index: output.enclosing_index,
            is_bare_latex: output.is_bare_latex,
        }
    }
}

impl From<eqntide::service::FlatOpcBatchItem> for super::protocol::FlatOpcBatchItem {
    fn from(output: eqntide::service::FlatOpcBatchItem) -> Self {
        Self {
            is_equation: output.is_equation,
            ok: output.ok,
            latex: output.latex,
            error: output.error,
        }
    }
}

impl From<eqntide::latex::LatexMatch> for super::protocol::LatexMatch {
    fn from(output: eqntide::latex::LatexMatch) -> Self {
        Self {
            utf16_start: output.utf16_start,
            utf16_end: output.utf16_end,
            raw: output.raw,
            latex: output.latex,
            delimiter: output.delimiter,
        }
    }
}

/// Adapt the wire request and response around the engine operation.
pub(crate) fn convert_snippet(
    request: &super::protocol::ConvertSnippetRequest,
) -> Result<super::protocol::ConvertSnippetResponse, ServiceError> {
    eqntide::service::convert_snippet(&request.into()).and_then(super::artifacts::publish_snippet)
}

/// Adapt the wire request and response around the engine operation.
pub(crate) fn analyze_latex(
    request: &super::protocol::AnalyzeLatexRequest,
) -> Result<super::protocol::AnalyzeLatexResponse, ServiceError> {
    eqntide::latex::analyze_latex(&request.into()).map(Into::into)
}

/// Adapt Flat OPC extraction while retaining per-equation diagnostic payloads.
pub(crate) fn convert_flat_opc_batch_with_diagnostics(
    request: &super::protocol::ConvertFlatOpcBatchRequest,
) -> Result<
    (
        super::protocol::ConvertFlatOpcBatchResponse,
        Vec<eqntide::service::FlatOpcBatchFailure>,
    ),
    ServiceError,
> {
    eqntide::service::convert_flat_opc_batch_with_diagnostics(&request.into())
        .map(|(output, failures)| (output.into(), failures))
}

#[cfg(test)]
mod tests;
