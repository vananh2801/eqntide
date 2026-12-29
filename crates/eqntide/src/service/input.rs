//! Decode equation representations with format-hint precedence.

use crate::latex::{is_verified_latex, parse_latex_with_scopes};
use crate::mtef::decode::{try_mtef_to_decoded, try_ole_to_decoded, DecodedMtef};
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf};
use crate::{docx::*, MathNode};

/// Decode any supported equation input representation into a [`MathNode`].
pub fn decode_input_to_mathml(data: &str, format: &str) -> crate::error::Result<MathNode> {
    decode_input_with_source(data, format).map(|decoded| decoded.math)
}

/// Decode any supported equation input representation into a [`MathNode`] paired with any
/// independently verified `TeX Input Language` source.
pub fn decode_input_with_source(data: &str, format: &str) -> crate::error::Result<DecodedMtef> {
    let trimmed = data.trim();

    if format == "latex"
        || trimmed.starts_with('$')
        || trimmed.starts_with(r"\[")
        || trimmed.starts_with(r"\(")
    {
        let parsed = parse_latex_with_scopes(trimmed)?;
        // Keep line breaks beside display delimiters when the scanner supplied the body.
        let source = if parsed.source == trimmed && data.contains(['\r', '\n', '\u{b}']) {
            data.to_owned()
        } else {
            parsed.source
        };
        let verified_source = is_verified_latex(&source, &parsed.math).then_some(source);
        return Ok(DecodedMtef {
            math: parsed.math,
            verified_source,
        });
    }

    if format == "flat_opc_omml" {
        return flat_opc_to_decoded_with_kind(trimmed, FlatOpcInputKind::Omml);
    }

    if format == "flat_opc_mathtype" {
        return flat_opc_to_decoded_with_kind(trimmed, FlatOpcInputKind::Mathtype);
    }

    if format == "flat_opc" || trimmed.contains("<pkg:package") || trimmed.starts_with("<?xml") {
        return flat_opc_to_decoded(trimmed);
    }

    if format == "omml"
        || trimmed.contains("<m:oMath")
        || trimmed.contains("<w:p")
        || trimmed.contains("<w:wordDocument")
        || trimmed.contains("<m:oMathPara")
    {
        return flat_opc_to_decoded(trimmed);
    }

    if format == "mathml" || trimmed.starts_with("<math") {
        return Ok(DecodedMtef {
            math: MathNode::parse(trimmed)?,
            verified_source: None,
        });
    }

    if format == "ole_base64" {
        let bin = base64_decode(trimmed).ok_or_else(|| {
            crate::error::Error::Xml("invalid base64 encoding for OLE data".into())
        })?;
        return try_ole_to_decoded(&bin)?.ok_or_else(|| {
            crate::error::Error::InvalidMtef("failed to decode MTEF from OLE data".into())
        });
    }

    if format == "emf_base64" {
        let bin = base64_decode(trimmed).ok_or_else(|| {
            crate::error::Error::Xml("invalid base64 encoding for EMF data".into())
        })?;
        let mtef = extract_mtef_from_emf(&bin).ok_or_else(|| {
            crate::error::Error::InvalidMtef("no embedded MTEF comment found in EMF".into())
        })?;
        return try_mtef_to_decoded(&mtef)?.ok_or_else(|| {
            crate::error::Error::InvalidMtef("failed to decode MTEF from EMF comment".into())
        });
    }

    if format == "wmf_base64" {
        let bin = base64_decode(trimmed).ok_or_else(|| {
            crate::error::Error::Xml("invalid base64 encoding for WMF data".into())
        })?;
        let mtef = extract_mtef_from_wmf(&bin).ok_or_else(|| {
            crate::error::Error::InvalidMtef("no embedded MTEF found in WMF".into())
        })?;
        return try_mtef_to_decoded(&mtef)?.ok_or_else(|| {
            crate::error::Error::InvalidMtef("failed to decode MTEF from WMF".into())
        });
    }

    // Fallback: attempt Flat OPC / XML parse, then MathNode parse.
    if let Ok(decoded) = flat_opc_to_decoded(trimmed) {
        return Ok(decoded);
    }
    if let Ok(math) = MathNode::parse(trimmed) {
        return Ok(DecodedMtef {
            math,
            verified_source: None,
        });
    }

    Err(crate::error::Error::Xml(format!(
        "unrecognized equation input format: '{format}'"
    )))
}
