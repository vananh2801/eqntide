//! MTEF (v3 and v5) binary decoder → MathML (`MathNode`).
//!
//! ```text
//! OLE (.bin) ─[ole_to_mathml]─▶ MTEF byte slice
//!                                     │
//!                             [mtef_to_mathml]
//!                                     ▼
//!                       entry::decode_to_mathml (v3 / v5)
//!                                     │
//!                        v3 / v5 binary record parsers
//!                                     ▼
//!                             Vec<MtefObj> AST
//!                                     │
//!                    templates::apply_mover_to_list (sub/sup bases)
//!                                     ▼
//!               templates / characters / embellishment ─▶ MathNode tree
//! ```
//!
//! Ports the MTEF record parser, slot/mover logic, character mapping, and
//! template-to-MathML rules into a direct, zero-XSLT Rust decoder producing
//! [`MathNode`].

use crate::mathml::MathNode;
use crate::ole::extract_mtef_from_ole;

mod characters;
mod consts;
mod embellishment;
mod entry;
mod parse;
mod source;
mod stream;
mod templates;
mod v3;
mod v5;
mod verify;

#[cfg(test)]
pub(crate) use source::{read_tex_source, TexSource};
#[cfg(test)]
pub(crate) use verify::verified_tex_source;
pub(crate) use verify::{
    collect_tokens_and_spans, source_matches_body, trees_match, verified_source_for_body,
    NodeTokenSpan,
};

/// Decoded equation body paired with any independently verified `TeX Input Language` source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedMtef {
    /// Decoded intermediate MathML tree for the equation body.
    pub math: MathNode,
    /// Verified `TeX Input Language` comment attached to the stream, if present and valid.
    pub verified_source: Option<String>,
}

/// Intermediate AST node decoded from MTEF v3/v5 binary records before
/// sub/superscript base relocation and MathML conversion.
#[derive(Debug, Clone)]
pub(super) enum MtefObj {
    Char {
        typeface: u8,
        mt_code: u16,
        is_textmode: bool,
        embells: Vec<u8>,
    },
    Tmpl {
        selector: &'static str,
        variations: Vec<&'static str>,
        subobjects: Vec<MtefObj>,
    },
    Line {
        is_null: bool,
        objects: Vec<MtefObj>,
    },
    Pile {
        halign: &'static str,
        lines: Vec<MtefObj>,
    },
    Matrix {
        rows: usize,
        cols: usize,
        h_just: &'static str,
        cells: Vec<MtefObj>,
    },
    SizeMarker,
    Meta,
}

/// Convert raw MTEF bytes (after stripping the 28-byte OLE header, or extracted
/// from a WMF comment) into a [`MathNode`] `<math>` tree.
pub fn mtef_to_mathml(mtef_data: &[u8]) -> Option<MathNode> {
    try_mtef_to_mathml(mtef_data).ok().flatten()
}

/// Extract MTEF from a MathType OLE binary (`.bin`) and decode it into a [`MathNode`] tree.
pub fn ole_to_mathml(ole_data: &[u8]) -> Option<MathNode> {
    try_ole_to_mathml(ole_data).ok().flatten()
}

/// Preserve hard decoder errors for callers that report conversion failures.
pub(crate) fn try_mtef_to_mathml(data: &[u8]) -> crate::Result<Option<MathNode>> {
    entry::decode_to_mathml(data)
}

/// Decode an OLE payload while distinguishing missing data from a hard limit.
pub(crate) fn try_ole_to_mathml(data: &[u8]) -> crate::Result<Option<MathNode>> {
    match extract_mtef_from_ole(data) {
        Some(bytes) => try_mtef_to_mathml(&bytes),
        None => Ok(None),
    }
}

/// Decode an MTEF stream and attach its `TeX Input Language` source only if it verifies
/// against the decoded body.
pub fn try_mtef_to_decoded(data: &[u8]) -> crate::Result<Option<DecodedMtef>> {
    let Some(math) = try_mtef_to_mathml(data)? else {
        return Ok(None);
    };
    let verified_source = verified_source_for_body(data, &math);
    Ok(Some(DecodedMtef {
        math,
        verified_source,
    }))
}

/// Extract MTEF from an OLE payload, decode its body, and verify any embedded source comment.
pub fn try_ole_to_decoded(data: &[u8]) -> crate::Result<Option<DecodedMtef>> {
    match extract_mtef_from_ole(data) {
        Some(bytes) => try_mtef_to_decoded(&bytes),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests;
