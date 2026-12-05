//! Base64 conversion stages.

use super::*;

/// Encode binary bytes to standard base64 string.
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let (chunks, remainder) = data.as_chunks::<3>();

    for chunk in chunks {
        let triple = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[(triple & 0x3F) as usize] as char);
    }

    match remainder.len() {
        1 => {
            let triple = (remainder[0] as u32) << 16;
            out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
            out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let triple = ((remainder[0] as u32) << 16) | ((remainder[1] as u32) << 8);
            out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
            out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
            out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }

    out
}

/// Decode standard base64 string, ignoring whitespace and newlines.
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut buf = Vec::with_capacity(input.len() * 3 / 4);
    let mut chunk = [0u8; 4];
    let mut chunk_len = 0;

    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64, // sentinel for padding
            _ => return None,
        };
        chunk[chunk_len] = val;
        chunk_len += 1;
        if chunk_len == 4 {
            let (c0, c1, c2, c3) = (chunk[0], chunk[1], chunk[2], chunk[3]);
            if c0 == 64 || c1 == 64 {
                return None; // padding cannot be in first two positions
            }
            let b0 = (c0 << 2) | (c1 >> 4);
            buf.push(b0);
            if c2 != 64 {
                let b1 = ((c1 & 0x0F) << 4) | (c2 >> 2);
                buf.push(b1);
                if c3 != 64 {
                    let b2 = ((c2 & 0x03) << 6) | c3;
                    buf.push(b2);
                }
            } else if c3 != 64 {
                return None; // cannot have data after padding
            }
            chunk_len = 0;
        }
    }
    if chunk_len != 0 {
        return None; // truncated input
    }
    Some(buf)
}
