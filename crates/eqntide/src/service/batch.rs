//! Ordered Flat OPC batch extraction and per-item diagnostics.

use super::*;

/// Extract and decode equations or inline shapes in exact document order from a
/// multi-equation Word Flat OPC XML package.
pub fn convert_flat_opc_batch(
    req: &ConvertFlatOpcBatchRequest,
) -> std::result::Result<ConvertFlatOpcBatchResponse, ServiceError> {
    convert_flat_opc_batch_with_diagnostics(req).map(|(response, _)| response)
}

/// Like [`convert_flat_opc_batch`], also returning failure payloads for confirmed
/// equation containers whose decoding failed.
pub fn convert_flat_opc_batch_with_diagnostics(
    req: &ConvertFlatOpcBatchRequest,
) -> std::result::Result<(ConvertFlatOpcBatchResponse, Vec<FlatOpcBatchFailure>), ServiceError> {
    if req.flat_opc.trim().is_empty() {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "flat_opc must not be empty",
        ));
    }
    let kind = match req.target_kind.as_str() {
        "omaths" => FlatOpcTargetKind::OMaths,
        "inline_shapes" => FlatOpcTargetKind::InlineShapes,
        other => {
            return Err(ServiceError::new(
                ServiceErrorKind::InvalidInput,
                format!("unknown target_kind '{other}' (expected 'inline_shapes' or 'omaths')"),
            ))
        }
    };

    let outcome = extract_flat_opc_equations_in_order(&req.flat_opc, kind, req.expected_count)
        .map_err(|err| {
            ServiceError::new(
                ServiceErrorKind::Unsupported,
                format!("failed to parse Flat OPC package: {err}"),
            )
        })?;

    match outcome {
        FlatOpcBatchExtractOutcome::Mismatch { extracted_count } => Ok((
            ConvertFlatOpcBatchResponse {
                mismatch: true,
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
                        payload: item.diagnostic_payload.map(|payload| match payload {
                            FlatOpcDiagnosticPayload::Text(label, text) => {
                                DiagnosticPayload::Text(label, text)
                            }
                            FlatOpcDiagnosticPayload::Binary(name, bytes) => {
                                DiagnosticPayload::Binary(name, bytes)
                            }
                        }),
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
                    mismatch: false,
                    extracted_count,
                    items: wire_items,
                },
                failures,
            ))
        }
    }
}
