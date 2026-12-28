//! Per-file conversion policy for the CLI.

use std::path::Path;

use eqntide::docx::{EmbedMode, EquationDiagnostic, PreviewFormat};
use eqntide::service::{
    convert_document_with_cancel_and_diagnostics, ConvertDocumentRequest, ConvertDocumentResponse,
    DocumentConversion, DocumentTarget, ServiceError,
};

use super::{Args, PreviewArg, TargetArg};

/// Convert one document according to the CLI options and return its equation diagnostics.
pub(super) fn convert_single_file_with_diagnostics(
    source: &Path,
    destination: &Path,
    args: &Args,
) -> Result<(ConvertDocumentResponse, Vec<EquationDiagnostic>), ServiceError> {
    let request = ConvertDocumentRequest {
        symbol_notation: args.symbol_notation.into(),
        target: match args.target() {
            TargetArg::Omml => DocumentTarget::Omml,
            TargetArg::Mathtype => DocumentTarget::Mathtype,
        },
        embed_mode: if args.omml_fallback {
            EmbedMode::OmmlFallback
        } else {
            EmbedMode::Preview
        },
        font_pt: args.font_size.0,
        math_font: args.math_font.clone(),
        preview: match args.preview {
            PreviewArg::Emf => PreviewFormat::Emf,
            PreviewArg::Png => PreviewFormat::Png,
        },
        ..ConvertDocumentRequest::default()
    };
    convert_document_with_cancel_and_diagnostics(
        DocumentConversion::with_paths(&request, source, destination),
        None,
    )
}
