//! TikZ source analysis, template management, compilation, and image metadata.
//!
//! source + template -> TeX -> PDF -> PNG with source metadata or SVG

mod analyze;
mod compat;
mod compiler;
mod metadata;
mod template;

use serde::{Deserialize, Serialize};

pub(crate) use analyze::find_tikzpicture_byte_spans;
pub use analyze::{analyze_tikz_spans, TikzAnalyzeResult, TikzMatch};
pub use compat::has_compat_definition;
pub use compiler::{
    compile_tikz_png, compile_tikz_svg, detect_available_tex_engines, TikzCompileError,
    TikzCompileOutput, TikzCompileRequest, TikzSvgOutput,
};
pub use metadata::{
    decode_shape_tag, embed_tikz_metadata_in_png, encode_shape_tag, extract_tikz_from_flat_opc,
    extract_tikz_metadata_from_png, read_png_dimensions, TIKZ_SHAPE_TAG_PREFIX,
};
pub use template::{
    compose_tex_document, load_tikz_template, load_tikz_template_in, reset_tikz_template,
    reset_tikz_template_in, save_tikz_template, save_tikz_template_in, tikz_template_path,
    tikz_template_path_in, DEFAULT_TIKZ_TEMPLATE, TIKZ_CODE_PLACEHOLDER,
};

/// Source metadata version written by EqnTide.
pub const TIKZ_METADATA_VERSION: u32 = 1;
/// Default PNG raster resolution.
pub const DEFAULT_TIKZ_DPI: u32 = 300;
/// Default time budget for compilation and rendering combined.
pub const DEFAULT_TIKZ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// TeX engine used to compile a TikZ document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TikzEngine {
    /// pdfLaTeX.
    #[default]
    Pdflatex,
    /// XeLaTeX.
    Xelatex,
    /// LuaLaTeX.
    Lualatex,
}

impl TikzEngine {
    /// Parse a case-insensitive engine name, defaulting to pdfLaTeX.
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "xelatex" => Self::Xelatex,
            "lualatex" => Self::Lualatex,
            _ => Self::Pdflatex,
        }
    }

    /// Return the engine's wire representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pdflatex => "pdflatex",
            Self::Xelatex => "xelatex",
            Self::Lualatex => "lualatex",
        }
    }

    /// Return the command name used to invoke the engine.
    pub const fn executable_name(self) -> &'static str {
        self.as_str()
    }
}

/// Background used when rasterizing a diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TikzBackground {
    /// Preserve transparency where supported by the rasterizer.
    #[default]
    Transparent,
    /// Rasterize onto opaque white.
    White,
}

impl TikzBackground {
    /// Return the background's wire representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Transparent => "transparent",
            Self::White => "white",
        }
    }
}

/// Editable source and render options carried by a generated picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TikzSourceMetadata {
    /// Metadata schema version.
    pub v: u32,
    /// Original TikZ source or complete TeX document.
    pub code: String,
    /// Template used to wrap a TikZ fragment.
    #[serde(default)]
    pub template: String,
    /// Engine selected for compilation.
    pub engine: TikzEngine,
    /// Raster resolution in dots per inch.
    pub dpi: u32,
    /// Raster background.
    pub background: TikzBackground,
}

#[cfg(test)]
mod tests;
