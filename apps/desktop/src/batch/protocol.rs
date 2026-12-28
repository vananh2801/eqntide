//! Serialized requests and result events exchanged with the batch worker.

use super::*;

/// Serialized batch result retained by the desktop worker protocol.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ConvertDocumentResponse {
    /// Worker result status.
    pub(crate) status: String,
    /// Worker result found.
    pub(crate) found: usize,
    /// Worker result converted.
    pub(crate) converted: usize,
    /// Worker result skipped.
    pub(crate) skipped: usize,
    /// Worker result errors.
    pub(crate) errors: usize,
    /// Worker result output path.
    pub(crate) output_path: String,
}

impl From<eqntide::service::ConvertDocumentResponse> for ConvertDocumentResponse {
    fn from(output: eqntide::service::ConvertDocumentResponse) -> Self {
        Self {
            status: "ok".into(),
            found: output.found,
            converted: output.converted,
            skipped: output.skipped,
            errors: output.errors,
            output_path: output.output_path,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct WorkerRequest {
    pub(super) items: Vec<(usize, BatchItem)>,
    pub(super) target: String,
    pub(super) font_pt: Option<f32>,
    #[serde(default)]
    pub(super) symbol_notation: eqntide::SymbolNotation,
    pub(super) overwrite: bool,
    pub(super) timestamp: String,
}

#[derive(Serialize, Deserialize)]
pub(super) enum WorkerEvent {
    Item {
        orig_idx: usize,
        result: Result<crate::batch::ConvertDocumentResponse, StatusMessage>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        diagnostics: Vec<eqntide::docx::EquationDiagnostic>,
    },
}
