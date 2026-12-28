//! Transport-independent document, snippet, and batch conversion services.
//!
//! request -> input decoding -> engine codecs -> results + encoded artifacts
//! document -> DOCX pipeline -> result + per-equation diagnostics

mod batch;
mod contracts;
mod document;
mod input;
mod snippet;

use crate::docx::*;

pub use crate::error::{ServiceError, ServiceErrorKind};
pub use batch::{convert_flat_opc_batch, convert_flat_opc_batch_with_diagnostics};
pub use contracts::{
    ArtifactKind, ConvertDocumentRequest, ConvertDocumentResponse, ConvertFlatOpcBatchRequest,
    ConvertFlatOpcBatchResponse, ConvertSnippetRequest, ConvertSnippetResponse, DiagnosticPayload,
    DocumentTarget, EquationFormat, FlatOpcBatchItem, FlatOpcSelection, GeneratedArtifact,
};
pub use document::{
    convert_document, convert_document_with_cancel, convert_document_with_cancel_and_diagnostics,
    DocumentConversion,
};
pub use input::{decode_input_to_mathml, decode_input_with_source};
pub use snippet::convert_snippet;

/// Maximum snippets accepted in one bridge batch.
pub const MAX_BATCH_SNIPPETS: usize = 256;

/// Per-item failure diagnostic produced during bulk Flat OPC equation extraction.
#[derive(Debug, Clone)]
pub struct FlatOpcBatchFailure {
    /// One-based failed equation index in document order.
    pub equation_index: usize,
    /// Human-readable decoding failure.
    pub message: String,
    /// Original equation data for an optional diagnostic report.
    pub payload: Option<DiagnosticPayload>,
}

#[cfg(test)]
mod tests;
