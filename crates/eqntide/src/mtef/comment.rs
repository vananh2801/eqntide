//! Writing and selecting the MathType `TeX Input Language` comment (MTEF record 102).

use crate::latex::verified_export_source;
use crate::mathml::MathNode;

/// Key string that introduces LaTeX source inside the comment record.
pub const TEX_INPUT_LANGUAGE_KEY: &str = "TeX Input Language";

/// MTEF record tag of a MathType comment.
const REC_MT_COMMENT: u8 = 102;

/// Largest payload expressible by the MTEF extended unsigned length.
const MAX_PAYLOAD_BYTES: usize = u16::MAX as usize;

/// Pick the LaTeX source to store next to `math`.
///
/// A committed source wins when it is representable and still describes `math`.
/// Otherwise equivalent source is generated from `math` and checked the same way.
/// Returns `None` when no trustworthy, losslessly storable source exists.
pub fn select_tex_source(committed: Option<&str>, math: &MathNode) -> Option<String> {
    let select = |source: &str| {
        verified_export_source(source, math).filter(|canonical| is_storable(canonical))
    };
    committed
        .and_then(select)
        .or_else(|| select(&math.to_latex()))
}

/// Encode a complete record 102 for `source`, or `None` if it cannot be stored losslessly.
pub(super) fn tex_comment_record(source: &str) -> Option<Vec<u8>> {
    if !is_storable(source) {
        return None;
    }
    // Direct MTEF writers may supply source without going through source selection.
    let canonical = crate::latex::canonical_source(source).ok()?;
    let source = canonical.as_str();
    if !is_storable(source) {
        return None;
    }
    let mut payload = Vec::with_capacity(TEX_INPUT_LANGUAGE_KEY.len() + source.len() + 2);
    payload.extend(TEX_INPUT_LANGUAGE_KEY.as_bytes());
    payload.push(0);
    payload.extend(source.as_bytes());
    payload.push(0);
    let mut record = vec![REC_MT_COMMENT];
    match u8::try_from(payload.len()) {
        Ok(len) if len < u8::MAX => record.push(len),
        _ => {
            record.push(u8::MAX);
            record.extend(u16::try_from(payload.len()).ok()?.to_le_bytes());
        }
    }
    record.extend(payload);
    Some(record)
}

/// Sources are stored as ASCII only: MathType's own comment encoding for other characters
/// is unverified, and substituting characters would corrupt the source.
fn is_storable(source: &str) -> bool {
    !source.is_empty()
        && source.is_ascii()
        && !source.contains('\0')
        && TEX_INPUT_LANGUAGE_KEY.len() + source.len() + 2 <= MAX_PAYLOAD_BYTES
}

#[cfg(test)]
mod tests;
