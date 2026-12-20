//! Per-file conversion policy for the CLI.

use std::path::Path;

use eqntide::docx::{
    convert_to_omml_with_diagnostics, convert_with_diagnostics, ConversionSummary, EmbedMode,
    EquationDiagnostic, Options, PreviewFormat, ToOmmlOptions,
};
use eqntide::error::Result as ConvResult;

use super::{Args, PreviewArg, TargetArg};

/// Convert one `.docx` file according to the parsed CLI options and return any equation diagnostics.
pub(super) fn convert_single_file_with_diagnostics(
    source: &Path,
    destination: &Path,
    args: &Args,
) -> ConvResult<(ConversionSummary, Vec<EquationDiagnostic>)> {
    if let Some(parent) = destination.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    if args.target() == TargetArg::Omml {
        let options = ToOmmlOptions {
            font_pt: args.font_size.0,
            math_font: args
                .math_font
                .clone()
                .or_else(|| ToOmmlOptions::default().math_font),
        };
        convert_to_omml_with_diagnostics(source, destination, &options, None)
    } else {
        let options = Options {
            symbol_notation: args.symbol_notation.into(),
            mode: if args.omml_fallback {
                EmbedMode::OmmlFallback
            } else {
                EmbedMode::Preview
            },
            retypeset_modern: true,
            font_pt: args.font_size.0,
            preview: match args.preview {
                PreviewArg::Emf => PreviewFormat::Emf,
                PreviewArg::Png => PreviewFormat::Png,
            },
        };
        convert_with_diagnostics(source, destination, &options, None)
    }
}
