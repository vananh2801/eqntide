//! Public settings and result types of a conversion run.

use crate::SymbolNotation;

/// Default contextual font size when document properties provide no size.
pub const DEFAULT_FONT_PT: f32 = 12.0;

/// How each converted equation is written into `document.xml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmbedMode {
    /// A bare MathType OLE object with a rendered preview picture — exactly
    /// what Word writes for a MathType equation. Word, WPS and LibreOffice all
    /// *show* it (as the picture); MathType can edit it. The original equation is replaced.
    #[default]
    Preview,
    /// Keep native OMML visible (generated for OLE/metafile sources): wrap the OLE object and OMML in an
    /// `mc:AlternateContent` whose `Requires` makes Word choose the OMML. The
    /// OLE object is stored but never displayed.
    OmmlFallback,
}

/// Picture format of the preview drawn for each MathType object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewFormat {
    /// Vector EMF: sharp at any zoom. What Word and WPS prefer for OLE previews.
    #[default]
    Emf,
    /// Raster PNG (288 dpi): works everywhere but gets blurry when enlarged.
    Png,
}

/// Conversion settings for mixed equations → Modern MathType (`convert*`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Geometry convention used for rendered MathType previews.
    pub symbol_notation: SymbolNotation,
    /// How equations are embedded.
    pub mode: EmbedMode,
    /// Fixed preview size in points, or contextual Auto sizing with a 12 pt fallback.
    pub font_pt: Option<f32>,
    /// Picture format of the previews (ignored in [`EmbedMode::OmmlFallback`]).
    pub preview: PreviewFormat,
    /// Re-typeset existing Equation.DSMT objects alongside legacy and OMML equations.
    pub retypeset_modern: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            symbol_notation: SymbolNotation::International,
            mode: EmbedMode::Preview,
            font_pt: None,
            preview: PreviewFormat::Emf,
            retypeset_modern: true,
        }
    }
}

/// Conversion settings for MathType → OMML (`convert_to_omml*`).
#[derive(Debug, Clone, PartialEq)]
pub struct ToOmmlOptions {
    /// Optional math font name (defaults to `"Cambria Math"`) to apply to `<m:r>` runs and `<m:ctrlPr>`.
    pub math_font: Option<String>,
    /// Fixed size in points, or contextual Auto sizing with a 12 pt fallback.
    pub font_pt: Option<f32>,
}

impl Default for ToOmmlOptions {
    fn default() -> Self {
        ToOmmlOptions {
            math_font: Some("Cambria Math".into()),
            font_pt: None,
        }
    }
}

/// Outcome of a conversion run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConversionSummary {
    /// Equations found in the document.
    pub found: usize,
    /// Equations successfully converted and replaced.
    pub converted: usize,
    /// Equations left untouched because there was nothing to convert
    /// (empty content, or an unsupported layout — see the log).
    pub skipped: usize,
    /// Equations that failed to convert (left in their original form).
    pub errors: usize,
}

/// Structured failure detail captured for a single equation during DOCX conversion.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EquationDiagnostic {
    /// 1-based equation index within the document conversion run.
    pub equation_index: usize,
    /// Package XML part containing the failing equation (e.g. `"word/document.xml"`).
    pub part_name: String,
    /// Pipeline stage where the failure occurred (e.g. `"omml_to_mathml"`, `"ole_decode"`).
    pub stage: String,
    /// Human-readable diagnostic error message.
    pub message: String,
    /// Optional label describing `text_payload` (e.g. `"omml"`, `"xml"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_kind: Option<String>,
    /// Optional serialized equation XML/text payload for reproduction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_payload: Option<String>,
    /// Optional binary payload `(suggested_filename, raw_bytes)` (e.g. `("oleObject1.bin", ...)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_payload: Option<(String, Vec<u8>)>,
}
