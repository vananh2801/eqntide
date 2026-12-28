//! Extract MathType payloads from EMF and WMF comments.

use super::{extract_mtef_from_ole, get_u16, get_u32, MAX_MTEF_BYTES};

const WMF_PLACEABLE: [u8; 4] = [0xD7, 0xCD, 0xC6, 0x9A];
/// Vendor signature in MathType metafile comments.
pub(crate) const WMF_SIGNATURE: &[u8] = b"Design Science, Inc.\x00";

/// Extract the MTEF byte stream embedded inside a MathType EMF picture
/// (`EMR_COMMENT` with `"AppsMFCC"` signature), if any.
pub fn extract_mtef_from_emf(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 88 {
        return None;
    }
    // Verify EMF signature at offset 40 (dSignature == 0x464D_4520 " EMF") and record type 1 (EMR_HEADER)
    if get_u32(data, 0)? != 1 || get_u32(data, 40)? != 0x464D_4520 {
        return None;
    }

    let mut pos = 0;
    let mut total: Option<usize> = None;
    let mut payload = Vec::new();

    while pos + 8 <= data.len() {
        let kind = get_u32(data, pos)?;
        let size = get_u32(data, pos + 4)? as usize;
        if size < 8 || !size.is_multiple_of(4) {
            break;
        }
        let next_pos = pos.checked_add(size)?;
        if next_pos > data.len() {
            break;
        }

        if kind == 0x0000_0046 && size >= 12 {
            // EMR_COMMENT record:
            // offset + 8: cbData (u32)
            // offset + 12: CommentData (cbData bytes)
            let cb_data = get_u32(data, pos + 8)? as usize;
            let data_end = pos.saturating_add(12).saturating_add(cb_data).min(next_pos);
            if pos + 12 <= data_end {
                let comment_data = &data[pos + 12..data_end];
                if let Some(app_off) = comment_data
                    .windows(8)
                    .position(|window| window == b"AppsMFCC")
                {
                    let chunk = &comment_data[app_off..];
                    if chunk.len() >= 18 {
                        let size_total = get_u32(chunk, 10)? as usize;
                        let size_chunk = get_u32(chunk, 14)? as usize;
                        let mut body = &chunk[18..];
                        if body.starts_with(WMF_SIGNATURE) {
                            body = &body[WMF_SIGNATURE.len()..];
                        }
                        if total.is_none() {
                            total = Some(size_total);
                        }
                        let take = if size_chunk > 0 && size_chunk <= body.len() {
                            &body[..size_chunk]
                        } else {
                            body
                        };
                        if payload.len().saturating_add(take.len()) > MAX_MTEF_BYTES {
                            return None;
                        }
                        payload.extend_from_slice(take);
                    }
                }
            }
        } else if kind == 14 {
            // EMR_EOF record
            break;
        }

        pos = next_pos;
    }

    if payload.is_empty() {
        return None;
    }
    if let Some(length) = total {
        if length > 0 && length < payload.len() {
            payload.truncate(length);
        }
    }
    if matches!(payload.first(), Some(3 | 5)) {
        Some(payload)
    } else {
        None
    }
}

/// Extract the MTEF byte stream embedded inside a MathType WMF picture
/// (`META_ESCAPE` / `MFCOMMENT` with `"AppsMFCC"` signature), if any.
pub fn extract_mtef_from_wmf(data: &[u8]) -> Option<Vec<u8>> {
    let off = if data.starts_with(&WMF_PLACEABLE) {
        22
    } else {
        0
    };
    let mut pos = off + 18; // skip standard METAHEADER
    let mut total: Option<usize> = None;
    let mut payload = Vec::new();

    while pos + 6 <= data.len() {
        let size = get_u32(data, pos)? as usize;
        let func = get_u16(data, pos + 4)?;
        if size < 3 {
            break;
        }
        if func == 0x0626 && pos + 10 <= data.len() {
            // META_ESCAPE
            let esc = get_u16(data, pos + 6)?;
            let count = get_u16(data, pos + 8)? as usize;
            let chunk_end = (pos + 10 + count).min(data.len());
            let chunk = &data[pos + 10..chunk_end];
            if esc == 15 && chunk.len() >= 18 && &chunk[..8] == b"AppsMFCC" {
                let size_total = get_u32(chunk, 10)? as usize;
                let size_chunk = get_u32(chunk, 14)? as usize;
                let mut body = &chunk[18..];
                if body.starts_with(WMF_SIGNATURE) {
                    body = &body[WMF_SIGNATURE.len()..];
                }
                if total.is_none() {
                    total = Some(size_total);
                }
                let take = if size_chunk > 0 && size_chunk <= body.len() {
                    &body[..size_chunk]
                } else {
                    body
                };
                if payload.len().saturating_add(take.len()) > MAX_MTEF_BYTES {
                    return None;
                }
                payload.extend_from_slice(take);
            }
        }
        pos = pos.checked_add(size.checked_mul(2)?)?;
    }

    if payload.is_empty() {
        return None;
    }
    if let Some(length) = total {
        if length > 0 && length < payload.len() {
            payload.truncate(length);
        }
    }
    if matches!(payload.first(), Some(3 | 5)) {
        Some(payload)
    } else {
        None
    }
}

/// Older EqnTide previews sometimes stored bare v5 records whose first tag
/// (3=template or 5=matrix) was mistaken for a stream version. Only repair when
/// wrapping those exact records reproduces the paired OLE's complete MTEF.
pub(crate) fn repair_legacy_metafile_mtef(mtef: Vec<u8>, ole: Option<&[u8]>) -> Vec<u8> {
    if let Some(reference) = ole.and_then(extract_mtef_from_ole) {
        let complete = crate::mtef::build_mtef(&mtef);
        if complete == reference {
            return complete;
        }
    }
    mtef
}
