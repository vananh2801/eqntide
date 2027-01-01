//! Framing, selection and Unicode-handling tests for the source comment writer.

use super::*;
use crate::mtef::decode::source_matches_body;
use crate::mtef::decode::{read_tex_source, verified_tex_source, TexSource};
use crate::mtef::{build_mtef, build_mtef_with_notation, build_mtef_with_source};
use crate::SymbolNotation;

const HEADER_LEN: usize = 12;

fn math(latex: &str) -> MathNode {
    crate::latex::parse_latex_to_mathml(latex).unwrap()
}

fn records(latex: &str) -> Vec<u8> {
    crate::mtef::encode::mathml_to_mtef_bytes(&math(latex)).unwrap()
}

/// Hand-assembled record: tag, MTEF unsigned length, key, NUL, source, NUL.
fn expected_record(length_bytes: &[u8], source: &str) -> Vec<u8> {
    let mut bytes = vec![102];
    bytes.extend(length_bytes);
    bytes.extend(b"TeX Input Language\0");
    bytes.extend(source.as_bytes());
    bytes.push(0);
    bytes
}

#[test]
fn short_lengths_are_one_byte() {
    // 19 key bytes + 4 source bytes + 1 terminator = 24 = 0x18.
    assert_eq!(
        tex_comment_record("a+b="),
        Some(expected_record(&[0x18], "a+b="))
    );
    // Largest inline length is 254 = 19 + (234) + 1.
    let longest_inline = "x".repeat(234);
    let record = tex_comment_record(&longest_inline).unwrap();
    assert_eq!(&record[..2], &[102, 254]);
    assert_eq!(record.len(), 2 + 254);
}

#[test]
fn extended_lengths_use_ff_and_little_endian() {
    // 255 cannot be inline because 0xFF introduces the extended form.
    let first_extended = "x".repeat(235);
    assert_eq!(
        tex_comment_record(&first_extended),
        Some(expected_record(&[0xFF, 0xFF, 0x00], &first_extended))
    );
    // 19 + 300 + 1 = 320 = 0x0140.
    let long = "y".repeat(300);
    assert_eq!(
        tex_comment_record(&long),
        Some(expected_record(&[0xFF, 0x40, 0x01], &long))
    );
}

#[test]
fn unstorable_sources_are_omitted_not_altered() {
    assert_eq!(tex_comment_record(""), None);
    assert_eq!(tex_comment_record("a\0b"), None);
    assert_eq!(tex_comment_record(r"\text{điều kiện}"), None);
    assert_eq!(tex_comment_record(&"x".repeat(65_516)), None);
    assert!(tex_comment_record(&"x".repeat(65_515)).is_some());
}

#[test]
fn builder_places_the_comment_after_the_header_for_every_notation() {
    let body = records(r"\backsim x+\frac{1}{2}");
    for notation in [SymbolNotation::Textbook, SymbolNotation::Ams] {
        let plain = build_mtef_with_notation(&body, notation);
        let with = build_mtef_with_source(&body, notation, Some(r"\backsim x+\frac{1}{2}"));
        let comment = tex_comment_record(r"\backsim x+\frac{1}{2}").unwrap();
        assert_eq!(&with[..HEADER_LEN], &plain[..HEADER_LEN]);
        assert_eq!(&with[HEADER_LEN..HEADER_LEN + comment.len()], &comment[..]);
        assert_eq!(&with[HEADER_LEN + comment.len()..], &plain[HEADER_LEN..]);
        assert_eq!(
            read_tex_source(&with),
            TexSource::Present(r"\backsim x+\frac{1}{2}".to_owned())
        );
        assert_eq!(
            crate::mtef::mtef_to_mathml(&with),
            crate::mtef::mtef_to_mathml(&plain)
        );
    }
    assert_eq!(
        build_mtef_with_source(&body, SymbolNotation::Ams, None),
        build_mtef_with_notation(&body, SymbolNotation::Ams)
    );
    assert_eq!(
        build_mtef(&body),
        build_mtef_with_notation(&body, SymbolNotation::default())
    );
}

#[test]
fn selection_prefers_matching_committed_source_then_generates() {
    let tree = math(r"\mathbf{ab}+\mathbf{c}");
    // Explicit grouping is kept when the committed source is still correct.
    assert_eq!(
        select_tex_source(Some(r"\mathbf{ab}+\mathbf{c}"), &tree).as_deref(),
        Some(r"\mathbf{ab}+\mathbf{c}")
    );
    // Stale, malformed or absent committed sources fall back to generated LaTeX.
    for committed in [Some(r"\mathbf{abc}+1"), Some(r"\frac{"), Some(""), None] {
        let chosen = select_tex_source(committed, &tree).unwrap();
        assert!(
            source_matches_body(&chosen, &tree),
            "{committed:?} -> {chosen}"
        );
    }
}

#[test]
fn generated_source_roundtrips_through_the_written_stream() {
    for latex in [
        r"\frac{1}{3}",
        r"x^2-2x+1=0",
        r"\sqrt{a}+\sum_{i=1}^{n} i",
        r"\text{(c.g.c)}",
        r"\mathit{ABC}",
    ] {
        let tree = math(latex);
        let source = select_tex_source(None, &tree).unwrap();
        let stream =
            build_mtef_with_source(&records(latex), SymbolNotation::Textbook, Some(&source));
        assert_eq!(verified_tex_source(&stream), Some(source), "{latex}");
    }
}

#[test]
fn non_ascii_sources_are_never_written_or_substituted() {
    let latex = r"x\text{ (điều kiện 1)}";
    let tree = math(latex);
    // Neither the committed nor the generated form is ASCII, so no comment is selected.
    assert_eq!(select_tex_source(Some(latex), &tree), None);
    let stream = build_mtef_with_source(&records(latex), SymbolNotation::Textbook, Some(latex));
    assert_eq!(
        stream,
        build_mtef_with_notation(&records(latex), SymbolNotation::Textbook)
    );
    assert_eq!(read_tex_source(&stream), TexSource::Absent);
    // The body keeps the Vietnamese text regardless.
    let decoded = crate::mtef::mtef_to_mathml(&stream).unwrap();
    assert!(decoded.to_latex().contains("điều kiện 1"));
}

#[test]
fn canonical_comments_are_written_and_legacy_comments_are_checked_first() {
    let original = r"\vb{F}\le\qty{5}{\newton}";
    let canonical = r"\mathbf{F}\leq\qty{5}{\newton}";
    let body = records(original);
    let output = build_mtef_with_source(&body, SymbolNotation::Ams, Some(original));
    assert_eq!(
        read_tex_source(&output),
        TexSource::Present(canonical.into())
    );
    assert_eq!(verified_tex_source(&output).as_deref(), Some(canonical));

    // Simulate a pre-normalization writer independently of the current comment encoder.
    let mut legacy = build_mtef(&body);
    let length = (TEX_INPUT_LANGUAGE_KEY.len() + original.len() + 2) as u8;
    legacy.splice(HEADER_LEN..HEADER_LEN, expected_record(&[length], original));
    assert_eq!(verified_tex_source(&legacy).as_deref(), Some(canonical));
    let digit = legacy
        .iter()
        .skip(HEADER_LEN)
        .position(|byte| *byte == b'5')
        .unwrap();
    legacy[HEADER_LEN + digit] = b'7';
    assert_eq!(verified_tex_source(&legacy), None);
}
