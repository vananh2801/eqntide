//! Conversion conversion stages.

use super::*;

/// Convert into a temporary sibling before committing, preserving inputs on failure.
pub(crate) fn convert_item(
    item: &BatchItem,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
    timestamp: &str,
) -> Result<crate::batch::ConvertDocumentResponse, String> {
    match convert_item_with_cancel(
        item,
        target,
        font_pt,
        eqntide::SymbolNotation::International,
        overwrite,
        timestamp,
        None,
    ) {
        BatchItemOutcome::Finished { result, .. } => result,
        BatchItemOutcome::Cancelled => Err("document conversion cancelled".into()),
    }
}

/// Convert a single standalone file path without folder-root grouping metadata.
#[allow(dead_code)]
pub(crate) fn convert_one(
    input: &Path,
    target: &str,
    font_pt: Option<f32>,
    overwrite: bool,
) -> Result<crate::batch::ConvertDocumentResponse, String> {
    convert_item(
        &BatchItem::file(input.to_path_buf()),
        target,
        font_pt,
        overwrite,
        "",
    )
}
