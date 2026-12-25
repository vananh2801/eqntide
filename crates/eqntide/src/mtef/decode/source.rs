//! Bounded reader for the MathType `TeX Input Language` comment of MTEF v5 streams.
//!
//! The reader walks only the leading header records and never touches the equation body,
//! so a damaged body or comment cannot affect the other.

use super::consts::{REC_ENCODING_DEF, REC_EQN_PREFS, REC_FONT_DEF, REC_MT_COMMENT};
use super::entry::skip_stream_header;
use super::parse::parse_eqn_prefs;
use super::stream::ByteStream;
use super::v5::parse_v5_record;

/// Key string that introduces LaTeX source inside a comment record.
const TEX_INPUT_LANGUAGE: &[u8] = b"TeX Input Language";

/// Upper bound for leading header records inspected before giving up.
const MAX_HEADER_RECORDS: usize = 256;

/// Largest comment payload accepted (the MTEF extended length maximum).
const MAX_COMMENT_BYTES: usize = u16::MAX as usize;

/// Outcome of looking for committed LaTeX source in an MTEF stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TexSource {
    /// No usable source comment (legacy, v3, missing, malformed or truncated).
    Absent,
    /// One well-formed source, repeated copies being identical.
    Present(String),
    /// Several well-formed sources that disagree; none can be trusted.
    Ambiguous,
}

/// Read the `TeX Input Language` comment from raw MTEF bytes without decoding the body.
pub(crate) fn read_tex_source(data: &[u8]) -> TexSource {
    if data.first() != Some(&5) {
        return TexSource::Absent;
    }
    let mut stream = ByteStream::new(data);
    skip_stream_header(&mut stream, 5);
    let mut sources: Vec<String> = Vec::new();
    for _ in 0..MAX_HEADER_RECORDS {
        let Some(record_type) = stream.uint8() else {
            break;
        };
        match record_type {
            REC_MT_COMMENT => {
                let Some(payload) = take_comment(&mut stream, data) else {
                    break;
                };
                if let Some(source) = parse_tex_comment(payload) {
                    sources.push(source);
                }
            }
            REC_FONT_DEF | REC_ENCODING_DEF => {
                let _ = parse_v5_record(&mut stream, record_type, false, 0);
            }
            REC_EQN_PREFS => parse_eqn_prefs(&mut stream),
            tag if tag >= 20 => {
                let Some(len) = stream.mt_uint() else {
                    break;
                };
                if len > stream.remaining() {
                    break;
                }
                stream.skip_bytes(len);
            }
            _ => break,
        }
    }
    match sources.split_first() {
        None => TexSource::Absent,
        Some((first, rest)) if rest.iter().all(|other| other == first) => {
            TexSource::Present(first.clone())
        }
        Some(_) => TexSource::Ambiguous,
    }
}

/// Consume a length-prefixed comment and return its payload, or `None` if it is unframed.
fn take_comment<'a>(stream: &mut ByteStream<'_>, data: &'a [u8]) -> Option<&'a [u8]> {
    let len = stream.mt_uint()?;
    if len > MAX_COMMENT_BYTES || len > stream.remaining() {
        return None;
    }
    let start = stream.position();
    stream.skip_bytes(len);
    data.get(start..start + len)
}

/// Extract the source from `TeX Input Language\0<source>\0`; other comments yield `None`.
fn parse_tex_comment(payload: &[u8]) -> Option<String> {
    let key_end = payload.iter().position(|byte| *byte == 0)?;
    if &payload[..key_end] != TEX_INPUT_LANGUAGE {
        return None;
    }
    let value = payload[key_end + 1..].strip_suffix(&[0])?;
    if value.is_empty() || value.contains(&0) {
        return None;
    }
    std::str::from_utf8(value).ok().map(str::to_owned)
}
