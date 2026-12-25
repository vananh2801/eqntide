//! Tests for reading the MathType `TeX Input Language` comment independently of the body.

use super::super::{read_tex_source, TexSource};
use super::mtef_to_mathml;

/// `\text{(c.g.c)}` saved by MathType (`text1_mathtype.docx`, `oleObject1.bin`).
pub(super) const MATHTYPE_TEXT_SAMPLE: &str = concat!(
    "050100070c44534d54370001662254655820496e707574204c616e6775616765005c74657874",
    "7b28632e672e63297d001357696e416c6c4261736963436f6465506167657300110554696d65",
    "73204e657720526f6d616e00110353796d626f6c001105436f7572696572204e657700110",
    "44d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f4150f4100f445",
    "f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f40f48f417f48f41",
    "00f21a5f445f45f45f45f45f410f0c01000100010202020200020001010100030001000400",
    "000a010010000000000000000f01020081280002008163000200812e00020081670002008",
    "12e00020081630002008129000000",
);

/// Comment-free `Equation.3` interval stream (MTEF v3).
const LEGACY_V3: &[u8] = &[0x03, 0x01, 0x01, 0x03, 0x00, 0x0a, 0x01, 0x00, 0x00];

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

/// v5 header followed by the supplied leading records and an end-of-stream record.
fn stream_with(records: &[Vec<u8>]) -> Vec<u8> {
    let mut data = b"\x05\x01\x00\x07\x0cDSMT7\0\x01".to_vec();
    for record in records {
        data.extend(record);
    }
    data.extend([0x0a, 0x01, 0x00]);
    data
}

fn comment(key: &[u8], value: &[u8]) -> Vec<u8> {
    let mut payload = key.to_vec();
    payload.push(0);
    payload.extend(value);
    payload.push(0);
    framed(&payload)
}

fn framed(payload: &[u8]) -> Vec<u8> {
    let mut record = vec![102];
    if payload.len() < 0xFF {
        record.push(payload.len() as u8);
    } else {
        record.push(0xFF);
        record.extend((payload.len() as u16).to_le_bytes());
    }
    record.extend(payload);
    record
}

fn tex(value: &str) -> Vec<u8> {
    comment(b"TeX Input Language", value.as_bytes())
}

fn present(value: &str) -> TexSource {
    TexSource::Present(value.to_owned())
}

#[test]
fn reads_mathtype_sample_source() {
    let data = hex(MATHTYPE_TEXT_SAMPLE);
    assert_eq!(read_tex_source(&data), present(r"\text{(c.g.c)}"));
    assert!(mtef_to_mathml(&data).is_some());
}

#[test]
fn source_is_read_without_a_decodable_body() {
    let data = hex(MATHTYPE_TEXT_SAMPLE);
    let body_start = data.len() - 24;
    for broken in [&data[..body_start], &data[..body_start + 3]] {
        assert_eq!(read_tex_source(broken), present(r"\text{(c.g.c)}"));
    }
}

#[test]
fn non_ascii_source_degraded_by_mathtype_is_kept_literally() {
    let data = stream_with(&[tex(r"\text{Bu?c 1}")]);
    assert_eq!(read_tex_source(&data), present(r"\text{Bu?c 1}"));
}

#[test]
fn legacy_streams_and_missing_comments_are_absent() {
    assert_eq!(read_tex_source(LEGACY_V3), TexSource::Absent);
    assert_eq!(read_tex_source(&[]), TexSource::Absent);
    assert_eq!(read_tex_source(&stream_with(&[])), TexSource::Absent);
}

#[test]
fn unknown_comments_are_skipped() {
    let data = stream_with(&[comment(b"Other Tool", b"x^2"), tex("a+b")]);
    assert_eq!(read_tex_source(&data), present("a+b"));
    let only_unknown = stream_with(&[comment(b"Other Tool", b"x^2")]);
    assert_eq!(read_tex_source(&only_unknown), TexSource::Absent);
}

#[test]
fn duplicate_sources_must_agree() {
    let same = stream_with(&[tex("a+b"), tex("a+b")]);
    assert_eq!(read_tex_source(&same), present("a+b"));
    let different = stream_with(&[tex("a+b"), tex("a-b")]);
    assert_eq!(read_tex_source(&different), TexSource::Ambiguous);
}

#[test]
fn extended_lengths_are_supported_and_bounded() {
    let long = "x+".repeat(200) + "y";
    assert_eq!(read_tex_source(&stream_with(&[tex(&long)])), present(&long));

    // A declared length beyond the available bytes is never trusted.
    let mut oversized = stream_with(&[]);
    oversized.truncate(oversized.len() - 3);
    oversized.extend([102, 0xFF, 0xFF, 0xFF, b'T', b'e', b'X']);
    assert_eq!(read_tex_source(&oversized), TexSource::Absent);

    let mut short = stream_with(&[]);
    short.truncate(short.len() - 3);
    short.extend([102, 40, b'T', b'e', b'X', 0]);
    assert_eq!(read_tex_source(&short), TexSource::Absent);
}

#[test]
fn malformed_comment_strings_are_ignored() {
    let key = b"TeX Input Language";
    let framed_value = |value: &[u8]| {
        let mut payload = key.to_vec();
        payload.push(0);
        payload.extend(value);
        framed(&payload)
    };
    for record in [
        framed_value(b"a+b"),           // missing final NUL
        framed_value(b"\0"),            // empty source
        framed_value(b"a\0b\0"),        // embedded NUL
        framed_value(&[0xFF, 0xFE, 0]), // not UTF-8
        framed(key),                    // key without terminator or source
        framed(b"\0"),                  // empty key
    ] {
        assert_eq!(
            read_tex_source(&stream_with(std::slice::from_ref(&record))),
            TexSource::Absent
        );
        let data = stream_with(&[record, tex("ok")]);
        assert_eq!(read_tex_source(&data), present("ok"));
    }
}

#[test]
fn truncated_header_or_comment_never_panics() {
    let data = hex(MATHTYPE_TEXT_SAMPLE);
    // The comment record ends at byte 48 (12-byte header, tag, length, 34-byte payload).
    for cut in 0..48 {
        assert_eq!(
            read_tex_source(&data[..cut]),
            TexSource::Absent,
            "cut {cut}"
        );
    }
    assert_eq!(read_tex_source(&data[..48]), present(r"\text{(c.g.c)}"));
}
