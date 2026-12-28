//! Document conversion and structured failure diagnostics.

use std::path::Path;

use super::*;

/// A document conversion with explicit filesystem paths.
pub struct DocumentConversion<'a> {
    request: &'a ConvertDocumentRequest,
    input: &'a Path,
    output: &'a Path,
    require_docx_output: bool,
}

impl<'a> DocumentConversion<'a> {
    /// Use native filesystem paths and allow any explicit destination filename.
    pub fn with_paths(
        request: &'a ConvertDocumentRequest,
        input: &'a Path,
        output: &'a Path,
    ) -> Self {
        Self {
            request,
            input,
            output,
            require_docx_output: false,
        }
    }
}

impl<'a> From<&'a ConvertDocumentRequest> for DocumentConversion<'a> {
    fn from(request: &'a ConvertDocumentRequest) -> Self {
        Self {
            request,
            input: Path::new(&request.input_path),
            output: Path::new(
                request
                    .output_path
                    .as_deref()
                    .unwrap_or(&request.input_path),
            ),
            require_docx_output: true,
        }
    }
}

/// Convert a `.docx` document using engine-owned target and format options.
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
/// diagnostics for both smart document targets.
pub fn convert_document_with_cancel_and_diagnostics<'a>(
    conversion: impl Into<DocumentConversion<'a>>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> std::result::Result<(ConvertDocumentResponse, Vec<EquationDiagnostic>), ServiceError> {
    let DocumentConversion {
        request: req,
        input,
        output,
        require_docx_output,
    } = conversion.into();
    if [input, output]
        .iter()
        .any(|path| path.as_os_str().as_encoded_bytes().contains(&0))
    {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "invalid null byte in path",
        ));
    }
    if req
        .font_pt
        .is_some_and(|points| !points.is_finite() || !(1.0..=200.0).contains(&points))
    {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "font_pt must be a finite number between 1.0 and 200.0",
        ));
    }
    if !matches!(req.target.as_str(), "omml" | "mathtype") {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            format!("unknown document target '{}'", req.target),
        ));
    }
    if !input.exists() {
        return Err(ServiceError::new(
            ServiceErrorKind::NotFound,
            format!("input file does not exist: {}", input.display()),
        ));
    }
    if !input
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "only .docx files are supported for document conversion",
        ));
    }
    if require_docx_output
        && !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "output_path must have a .docx extension",
        ));
    }
    let preview = req.preview;
    let (summary, diagnostics) = match req.target.as_str() {
        "omml" => convert_to_omml_with_diagnostics(
            input,
            output,
            &ToOmmlOptions {
                font_pt: req.font_pt,
                math_font: req
                    .math_font
                    .clone()
                    .or_else(|| ToOmmlOptions::default().math_font),
            },
            cancel,
        ),
        "mathtype" => convert_with_diagnostics(
            input,
            output,
            &Options {
                symbol_notation: req.symbol_notation,
                font_pt: req.font_pt,
                preview,
                mode: req.embed_mode,
                retypeset_modern: req.retypeset_modern,
            },
            cancel,
        ),
        other => {
            return Err(ServiceError::new(
                ServiceErrorKind::InvalidInput,
                format!("unknown document target '{other}'"),
            ))
        }
    }
    .map_err(|err| match err {
        crate::Error::Cancelled => {
            ServiceError::new(ServiceErrorKind::Cancelled, "document conversion cancelled")
        }
        other => ServiceError::new(
            ServiceErrorKind::Execution,
            format!("document conversion error: {other}"),
        ),
    })?;
    Ok((
        ConvertDocumentResponse {
            found: summary.found,
            converted: summary.converted,
            skipped: summary.skipped,
            errors: summary.errors,
            output_path: output.to_string_lossy().into_owned(),
        },
        diagnostics,
    ))
}
