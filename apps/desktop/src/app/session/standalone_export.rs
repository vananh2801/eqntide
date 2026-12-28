//! Standalone equation encoding and atomic file export.

use crate::settings::StandaloneSaveFormat;
use eqntide::{MathNode, SymbolNotation};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

impl StandaloneSaveFormat {
    /// File extension used by the native save dialog and extension completion.
    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Emf => "emf",
            Self::Mathml => "mathml",
        }
    }
}

/// Encodes an equation and commits it atomically to the chosen destination.
pub(super) fn export_standalone(
    path: PathBuf,
    math: &MathNode,
    committed_source: Option<&str>,
    font_pt: f32,
    notation: SymbolNotation,
    format: StandaloneSaveFormat,
) -> Result<(), String> {
    let path = ensure_export_extension(path, format);
    let bytes = encode_standalone_export(math, committed_source, font_pt, notation, format)?;
    write_export_atomically(&path, &bytes).map_err(|err| err.to_string())
}

/// Commits export bytes through a sibling temporary file.
pub(in crate::app) fn write_export_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.flush()?;
    file.persist(path)?;
    Ok(())
}

fn encode_standalone_export(
    math: &MathNode,
    committed_source: Option<&str>,
    font_pt: f32,
    notation: SymbolNotation,
    format: StandaloneSaveFormat,
) -> Result<Vec<u8>, String> {
    match format {
        StandaloneSaveFormat::Png => {
            let display_math = eqntide::apply_symbol_notation(math, notation);
            eqntide::render_preview(&display_math, font_pt)
                .map(|preview| preview.png)
                .map_err(|err| err.to_string())
        }
        StandaloneSaveFormat::Emf => {
            eqntide::render_emf_with_source(math, font_pt, notation, committed_source)
                .map(|preview| preview.emf)
                .map_err(|err| err.to_string())
        }
        StandaloneSaveFormat::Mathml => Ok(math.to_xml().into_bytes()),
    }
}

fn ensure_export_extension(mut path: PathBuf, format: StandaloneSaveFormat) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(format.extension());
    }
    path
}

#[cfg(test)]
mod tests;
