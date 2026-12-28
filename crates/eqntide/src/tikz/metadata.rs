//! Store editable TikZ source in PNG international text and Office shape tags.

use std::io::{self, Read, Write};

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use quick_xml::{events::Event, Reader};

use super::{TikzSourceMetadata, TIKZ_METADATA_VERSION};
use crate::{docx::base64_decode, Error, Result};

/// Prefix distinguishing source tags from unrelated shape metadata.
pub const TIKZ_SHAPE_TAG_PREFIX: &str = "EqnTideTikZ:";

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const TIKZ_KEYWORD: &[u8] = b"EqnTideTikZ\0";
const MAX_METADATA_BYTES: usize = 4 * 1024 * 1024;
const MAX_COMPRESSED_METADATA_BYTES: usize = MAX_METADATA_BYTES + 64 * 1024;
const MAX_SHAPE_TAG_BYTES: usize = 32_000;

/// Embed compressed UTF-8 source metadata immediately before the PNG's end chunk.
pub fn embed_tikz_metadata_in_png(png_bytes: &[u8], meta: &TikzSourceMetadata) -> Result<Vec<u8>> {
    read_png_dimensions(png_bytes)?;
    if meta.v != TIKZ_METADATA_VERSION {
        return Err(invalid_data("unsupported TikZ metadata version"));
    }
    let json = serde_json::to_vec(meta).map_err(invalid_data)?;
    if json.len() > MAX_METADATA_BYTES {
        return Err(invalid_data("TikZ metadata exceeds the PNG size limit"));
    }
    let mut data = TIKZ_KEYWORD.to_vec();
    data.extend_from_slice(&[1, 0, 0, 0]);
    let mut encoder = ZlibEncoder::new(data, Compression::default());
    encoder.write_all(&json)?;
    let data = encoder.finish()?;

    let mut png = PNG_SIGNATURE.to_vec();
    let mut input = &png_bytes[PNG_SIGNATURE.len()..];
    loop {
        let chunk = PngChunk::read(input)?;
        if chunk.kind == b"IEND" {
            chunk.validate_end()?;
            png.extend_from_slice(&(data.len() as u32).to_be_bytes());
            png.extend_from_slice(b"iTXt");
            png.extend_from_slice(&data);
            png.extend_from_slice(&chunk_crc(b"iTXt", &data).to_be_bytes());
            png.extend_from_slice(input);
            return Ok(png);
        }
        if chunk.tikz_text().is_none() {
            png.extend_from_slice(&input[..chunk.len]);
        }
        input = &input[chunk.len..];
    }
}

/// Read editable metadata from a PNG, if its TikZ text chunk is present.
pub fn extract_tikz_metadata_from_png(png_bytes: &[u8]) -> Result<Option<TikzSourceMetadata>> {
    read_png_dimensions(png_bytes)?;
    let mut input = &png_bytes[PNG_SIGNATURE.len()..];
    let mut found = None;
    loop {
        let chunk = PngChunk::read(input)?;
        if chunk.kind == b"IEND" {
            chunk.validate_end()?;
            return Ok(found);
        }
        if let Some(data) = chunk.tikz_text() {
            chunk.validate_crc()?;
            found = Some(decode_text(data)?);
        }
        input = &input[chunk.len..];
    }
}

/// Return PNG width and height in pixels from its header.
pub fn read_png_dimensions(png: &[u8]) -> Result<(u32, u32)> {
    let input = png
        .strip_prefix(PNG_SIGNATURE)
        .ok_or_else(|| invalid_data("invalid PNG signature"))?;
    let header = PngChunk::read(input)?;
    if header.kind != b"IHDR" || header.data.len() != 13 {
        return Err(invalid_data("missing or invalid PNG IHDR chunk"));
    }
    header.validate_crc()?;
    let width = read_u32(&header.data[..4]);
    let height = read_u32(&header.data[4..8]);
    if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
        return Err(invalid_data("invalid PNG dimensions"));
    }
    Ok((width, height))
}

/// Find the first PNG with editable TikZ metadata in a Flat OPC binary part.
pub fn extract_tikz_from_flat_opc(flat_opc: &str) -> Result<Option<(TikzSourceMetadata, Vec<u8>)>> {
    let mut reader = Reader::from_str(flat_opc);
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(start) if start.local_name().as_ref() == b"binaryData" => {
                let text = read_binary_data(&mut reader)?;
                let prefix: String = text
                    .chars()
                    .filter(|ch| !ch.is_ascii_whitespace())
                    .take(12)
                    .collect();
                if !base64_decode(&prefix).is_some_and(|bytes| bytes.starts_with(PNG_SIGNATURE)) {
                    continue;
                }
                let png = base64_decode(&text)
                    .ok_or_else(|| invalid_data("invalid Flat OPC PNG base64"))?;
                if let Some(meta) = extract_tikz_metadata_from_png(&png)? {
                    return Ok(Some((meta, png)));
                }
            }
            Event::Eof => return Ok(None),
            _ => {}
        }
    }
}

/// Encode a shape tag, omitting the template when needed to fit the host limit.
///
/// An empty tag means the source itself exceeds the limit. The PNG retains the full metadata.
pub fn encode_shape_tag(meta: &TikzSourceMetadata) -> String {
    let encode = |json: String| {
        (TIKZ_SHAPE_TAG_PREFIX.len() + json.len() <= MAX_SHAPE_TAG_BYTES)
            .then(|| format!("{TIKZ_SHAPE_TAG_PREFIX}{json}"))
    };
    serde_json::to_string(meta)
        .ok()
        .and_then(encode)
        .or_else(|| {
            encode(
                serde_json::json!({
                    "v": meta.v,
                    "code": meta.code,
                    "engine": meta.engine,
                    "dpi": meta.dpi,
                    "background": meta.background,
                })
                .to_string(),
            )
        })
        .unwrap_or_default()
}

/// Decode a supported TikZ shape tag.
pub fn decode_shape_tag(raw: &str) -> Option<TikzSourceMetadata> {
    if raw.len() > MAX_SHAPE_TAG_BYTES {
        return None;
    }
    let json = raw.strip_prefix(TIKZ_SHAPE_TAG_PREFIX)?;
    let meta: TikzSourceMetadata = serde_json::from_str(json).ok()?;
    (meta.v == TIKZ_METADATA_VERSION).then_some(meta)
}

struct PngChunk<'a> {
    kind: &'a [u8],
    data: &'a [u8],
    crc: u32,
    len: usize,
}

impl<'a> PngChunk<'a> {
    fn read(input: &'a [u8]) -> Result<Self> {
        let invalid = || invalid_data("truncated PNG chunk");
        let header = input.get(..8).ok_or_else(invalid)?;
        let data_len = read_u32(&header[..4]) as usize;
        let len = data_len.checked_add(12).ok_or_else(invalid)?;
        let bytes = input.get(..len).ok_or_else(invalid)?;
        Ok(Self {
            kind: &header[4..],
            data: &bytes[8..len - 4],
            crc: read_u32(&bytes[len - 4..]),
            len,
        })
    }

    fn tikz_text(&self) -> Option<&'a [u8]> {
        if self.kind == b"iTXt" {
            self.data.strip_prefix(TIKZ_KEYWORD)
        } else {
            None
        }
    }

    fn validate_crc(&self) -> Result<()> {
        if chunk_crc(self.kind, self.data) != self.crc {
            return Err(invalid_data("invalid PNG chunk checksum"));
        }
        Ok(())
    }

    fn validate_end(&self) -> Result<()> {
        if !self.data.is_empty() {
            return Err(invalid_data("invalid PNG IEND chunk"));
        }
        self.validate_crc()
    }
}

fn decode_text(data: &[u8]) -> Result<TikzSourceMetadata> {
    let malformed = || invalid_data("invalid TikZ iTXt fields");
    let (flags, text) = data.split_at_checked(2).ok_or_else(malformed)?;
    let mut fields = text.splitn(3, |byte| *byte == 0);
    let payload = fields.nth(2).ok_or_else(malformed)?;
    let decompressed;
    let json = match flags {
        [0, 0] => payload,
        [1, 0] if payload.len() <= MAX_COMPRESSED_METADATA_BYTES => {
            let decoder = ZlibDecoder::new(payload);
            let mut bytes = Vec::new();
            decoder
                .take(MAX_METADATA_BYTES as u64 + 1)
                .read_to_end(&mut bytes)?;
            decompressed = bytes;
            &decompressed
        }
        [1, 0] => {
            return Err(invalid_data(
                "compressed TikZ metadata exceeds the PNG size limit",
            ))
        }
        _ => return Err(malformed()),
    };
    if json.len() > MAX_METADATA_BYTES {
        return Err(invalid_data("TikZ metadata exceeds the PNG size limit"));
    }
    let meta: TikzSourceMetadata = serde_json::from_slice(json).map_err(invalid_data)?;
    if meta.v != TIKZ_METADATA_VERSION {
        return Err(invalid_data("unsupported TikZ metadata version"));
    }
    Ok(meta)
}

fn read_binary_data(reader: &mut Reader<&[u8]>) -> Result<String> {
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::End(_) => return Ok(text),
            Event::Text(data) => text.push_str(&data.decode().map_err(xml_error)?),
            Event::CData(data) => text.push_str(&data.decode().map_err(xml_error)?),
            Event::Comment(_) | Event::PI(_) => {}
            _ => return Err(Error::Xml("invalid Flat OPC binaryData element".into())),
        }
    }
}

fn chunk_crc(kind: &[u8], data: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(data);
    hasher.finalize()
}

fn read_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes(bytes.try_into().expect("four-byte PNG field"))
}

fn invalid_data(message: impl std::fmt::Display) -> Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string()).into()
}

fn xml_error(error: impl std::fmt::Display) -> Error {
    Error::Xml(error.to_string())
}
