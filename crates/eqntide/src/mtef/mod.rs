//! MTEF 5.0 binary format.
//!
//! Binary format verified by reverse-engineering fixture files from
//! <https://github.com/jure/mathtype> (MTEF parser Ruby gem).
//!
//! Record sizes:
//!
//! | record | type | size |
//! | --- | --- | --- |
//! | END  | `0x00` | 1 byte (no options byte) |
//! | LINE | `0x01` | 2 bytes: type + options |
//! | CHAR | `0x02` | 5 bytes: type + options + typeface + MTCode lo + hi (+ optional font_pos) |
//! | TMPL | `0x03` | 5 bytes header: type + options + selector + variation + tmpl_opts |
//! | SIZE | `0x09` | 4 bytes: type + `0x65` + size lo + hi |
//! | FULL | `0x0a` | 1 byte |
//! | SUB  | `0x0b` | 1 byte |
//! | SUB2 | `0x0c` | 1 byte |
//!
//! TMPL selectors: `0x0a` tmROOT, `0x0b` tmFRACT, `0x1b` tmSUB, `0x1c` tmSUP,
//! `0x1d` tmSUBSUP (for the three script templates the base precedes the TMPL
//! in the parent LINE).
//!
//! Typeface byte = typeface + 128.

//! # Layout of this module
//!
//! | Module       | Contents                                          |
//! |--------------|---------------------------------------------------|
//! | `records`    | END/LINE/CHAR/SIZE/TMPL primitives               |
//! | `typeface`   | typeface constants, [`classify_char`]            |
//! | `charmap`    | Unicode ↔ MTCode mapping and typeface rules      |
//! | `templates`  | fraction, radicals, sub/superscripts             |
//! | `encode`     | MathML → MTEF encoder                            |
//! | `decode`     | MTEF → MathML decoder                            |

pub mod charmap;
mod comment;
mod records;
mod templates;
mod typeface;

pub mod decode;
pub mod encode;

pub use crate::symbols::greek::{greek, is_greek_codepoint, GREEK};
pub use charmap::*;
pub use comment::{select_tex_source, TEX_INPUT_LANGUAGE_KEY};
pub use decode::{
    mtef_to_mathml, ole_to_mathml, try_mtef_to_decoded, try_ole_to_decoded, DecodedMtef,
};
pub use records::*;
pub use templates::*;
pub use typeface::*;

/// MTEF v5 definition records (`ENCODING_DEF`, `FONT_DEF`, `FONT_STYLE_DEF`)
/// for MathType's bundled Euclid fonts (`Euclid Fraktur`, `Euclid Math One`,
/// `Euclid Math Two`).
///
/// Predefined encodings in MTEF v5 occupy indices 1..=4 (`MTCode`, `Unknown`,
/// `Symbol`, `MTExtra`), so the three `ENCODING_DEF` records below define:
/// - Encoding #5: `"EuclidFraktur"`
/// - Encoding #6: `"EuclidMath1"`
/// - Encoding #7: `"EuclidMath2"`
///
/// The three `FONT_DEF` records (`0x11`) define:
/// - Font #1: encoding #5, `"Euclid Fraktur"`
/// - Font #2: encoding #6, `"Euclid Math One"`
/// - Font #3: encoding #7, `"Euclid Math Two"`
///
/// The five `FONT_STYLE_DEF` records (`0x08`) define explicit font styles
/// referenced by negative signed typefaces (`256 - index`, stored biased by +128):
/// - Style #1 (`TF_FRAKTUR = 255`, biased `0x7F`): Font #1 (`Euclid Fraktur`), Plain (`0`)
/// - Style #2 (`TF_SCRIPT = 254`, biased `0x7E`): Font #2 (`Euclid Math One`), Plain (`0`)
/// - Style #3 (`TF_DOUBLESTRUCK = 253`, biased `0x7D`): Font #3 (`Euclid Math Two`), Plain (`0`)
/// - Style #4 (`TF_FRAKTUR_BOLD = 252`, biased `0x7C`): Font #1 (`Euclid Fraktur`), Bold (`1`)
/// - Style #5 (`TF_SCRIPT_BOLD = 251`, biased `0x7B`): Font #2 (`Euclid Math One`), Bold (`1`)
const EUCLID_FONT_DEFS: &[u8] = b"\
\x13EuclidFraktur\x00\
\x13EuclidMath1\x00\
\x13EuclidMath2\x00\
\x11\x05Euclid Fraktur\x00\
\x11\x06Euclid Math One\x00\
\x11\x07Euclid Math Two\x00\
\x08\x01\x00\
\x08\x02\x00\
\x08\x03\x00\
\x08\x01\x01\
\x08\x02\x01";

/// Font #4 uses explicit WinAllCodePages encoding #8; style #6 selects it as Bold.
/// All encodings precede fonts, which precede styles, matching native MathType order.
const EUCLID_AND_YU_GOTHIC_FONT_DEFS: &[u8] = b"\
\x13EuclidFraktur\x00\
\x13EuclidMath1\x00\
\x13EuclidMath2\x00\
\x13WinAllCodePages\x00\
\x11\x05Euclid Fraktur\x00\
\x11\x06Euclid Math One\x00\
\x11\x07Euclid Math Two\x00\
\x11\x08Yu Gothic\x00\
\x08\x01\x00\
\x08\x02\x00\
\x08\x03\x00\
\x08\x01\x01\
\x08\x02\x01\
\x08\x04\x01";

/// Font #4 (`MS Gothic`) uses WinAllCodePages encoding #8; style #7 selects it as Plain.
/// Style #6 is an unused placeholder so explicit typeface `TF_PARALLEL` (`-7`) keeps index #7.
const EUCLID_AND_MS_GOTHIC_FONT_DEFS: &[u8] = b"\
\x13EuclidFraktur\x00\
\x13EuclidMath1\x00\
\x13EuclidMath2\x00\
\x13WinAllCodePages\x00\
\x11\x05Euclid Fraktur\x00\
\x11\x06Euclid Math One\x00\
\x11\x07Euclid Math Two\x00\
\x11\x08MS Gothic\x00\
\x08\x01\x00\
\x08\x02\x00\
\x08\x03\x00\
\x08\x01\x01\
\x08\x02\x01\
\x08\x01\x00\
\x08\x04\x00";

/// Fonts #4 (`Yu Gothic`) and #5 (`MS Gothic`) share WinAllCodePages encoding #8:
/// style #6 selects `Yu Gothic` Bold (`TF_BACKSIM`) and style #7 selects `MS Gothic` Plain (`TF_PARALLEL`).
const EUCLID_AND_TEXTBOOK_FONT_DEFS: &[u8] = b"\
\x13EuclidFraktur\x00\
\x13EuclidMath1\x00\
\x13EuclidMath2\x00\
\x13WinAllCodePages\x00\
\x11\x05Euclid Fraktur\x00\
\x11\x06Euclid Math One\x00\
\x11\x07Euclid Math Two\x00\
\x11\x08Yu Gothic\x00\
\x11\x08MS Gothic\x00\
\x08\x01\x00\
\x08\x02\x00\
\x08\x03\x00\
\x08\x01\x01\
\x08\x02\x01\
\x08\x04\x01\
\x08\x05\x00";

/// Font #4 uses explicit WinAllCodePages encoding #8; style #6 selects it as Plain.
/// All encodings precede fonts, which precede styles, matching native MathType order.
const EUCLID_AND_MALGUN_GOTHIC_FONT_DEFS: &[u8] = b"\
\x13EuclidFraktur\x00\
\x13EuclidMath1\x00\
\x13EuclidMath2\x00\
\x13WinAllCodePages\x00\
\x11\x05Euclid Fraktur\x00\
\x11\x06Euclid Math One\x00\
\x11\x07Euclid Math Two\x00\
\x11\x08Malgun Gothic\x00\
\x08\x01\x00\
\x08\x02\x00\
\x08\x03\x00\
\x08\x01\x01\
\x08\x02\x01\
\x08\x04\x00";

/// Inspect a [`crate::MathNode`] tree for mathematical structures that are not natively supported
/// in MathType MTEF 5.0.
///
/// Returns a descriptive name of the unsupported construct if found.
pub fn check_mathtype_unsupported(node: &crate::MathNode) -> Option<&'static str> {
    for n in node.iter() {
        if n.tag == "menclose" {
            let notation = n.attr("notation").unwrap_or("");
            for token in notation.split_whitespace() {
                match token {
                    "verticalstrike" => return Some("Vertical strike"),
                    "circle" => return Some("Circle enclosure"),
                    "phasorangle" => return Some("Phasor angle"),
                    _ => {}
                }
            }
        }
    }
    None
}

pub(crate) fn enclose_has_token(latex: &str, token: &str) -> bool {
    let mut rest = latex;
    while let Some(idx) = rest.find(r"\enclose{") {
        let after = &rest[idx + r"\enclose{".len()..];
        if let Some(end) = after.find('}') {
            if after[..end].split_whitespace().any(|t| t == token) {
                return true;
            }
            rest = &after[end + 1..];
        } else {
            if after.split_whitespace().any(|t| t == token) {
                return true;
            }
            break;
        }
    }
    false
}

/// Inspect a LaTeX string for mathematical structures that are not natively supported
/// in MathType MTEF 5.0.
pub fn check_mathtype_unsupported_latex(latex: &str) -> Option<&'static str> {
    if latex.contains("verticalstrike") {
        Some("Vertical strike")
    } else if latex.contains("phasorangle") {
        Some("Phasor angle")
    } else if enclose_has_token(latex, "circle") {
        Some("Circle enclosure")
    } else {
        None
    }
}

/// Wrap equation content bytes in a complete MTEF 5.0 stream (the part that
/// follows the 28-byte `EQNOLEFILEHDR`).
pub fn build_mtef(equation_bytes: &[u8]) -> Vec<u8> {
    build_mtef_with_notation(equation_bytes, crate::SymbolNotation::default())
}

/// Wrap equation records in MTEF 5.0 with notation-specific geometry font definitions.
pub(crate) fn build_mtef_with_notation(
    equation_bytes: &[u8],
    notation: crate::SymbolNotation,
) -> Vec<u8> {
    build_mtef_with_source(equation_bytes, notation, None)
}

/// Wrap equation records in MTEF 5.0 and, when `source` is representable, store it as a
/// `TeX Input Language` comment right after the stream header.
///
/// Callers should obtain `source` from [`select_tex_source`]. A source that cannot be
/// stored losslessly (non-ASCII, NUL, oversized) is omitted rather than altered.
pub fn build_mtef_with_source(
    equation_bytes: &[u8],
    notation: crate::SymbolNotation,
    source: Option<&str>,
) -> Vec<u8> {
    let header: [u8; 12] = [
        0x05, // MTEF version 5
        0x00, // platform: 0 = Windows
        0x00, // product: 0 = MathType
        0x05, // product version 5 (as in a genuine MathType 5 file)
        0x00, // product subversion 0
        0x44, 0x53, 0x4D, 0x54, 0x35, 0x00, // app key "DSMT5\0"
        0x00, // equation options: 0 = display/block
    ];
    let has_backsim = uses_backsim_font_defs(equation_bytes);
    let has_parallel = uses_parallel_font_defs(equation_bytes);
    let font_defs = match notation {
        crate::SymbolNotation::Textbook => match (has_backsim, has_parallel) {
            (true, true) => EUCLID_AND_TEXTBOOK_FONT_DEFS,
            (true, false) => EUCLID_AND_YU_GOTHIC_FONT_DEFS,
            (false, true) => EUCLID_AND_MS_GOTHIC_FONT_DEFS,
            (false, false) if uses_euclid_font_defs(equation_bytes) => EUCLID_FONT_DEFS,
            (false, false) => &[],
        },
        crate::SymbolNotation::Ams => {
            if has_backsim {
                EUCLID_AND_MALGUN_GOTHIC_FONT_DEFS
            } else if uses_euclid_font_defs(equation_bytes) {
                EUCLID_FONT_DEFS
            } else {
                &[]
            }
        }
    };
    let rewritten_ams;
    let body_bytes = if notation == crate::SymbolNotation::Ams && has_parallel {
        rewritten_ams = rewrite_parallel_to_mtextra(equation_bytes);
        rewritten_ams.as_slice()
    } else {
        equation_bytes
    };
    let mut out = Vec::with_capacity(header.len() + font_defs.len() + body_bytes.len() + 12);
    out.extend_from_slice(&header);
    if let Some(comment) = source.and_then(comment::tex_comment_record) {
        out.extend(comment);
    }
    if body_bytes.windows(3).any(|window| {
        window[0] == 2 && window[1] & !1 == 0 && window[2] == TF_BOLD_ITALIC.wrapping_add(128)
    }) {
        append_bold_italic_defs(&mut out, font_defs);
    } else {
        out.extend_from_slice(font_defs);
    }
    // main line: FULL + LINE + content + END
    out.extend_from_slice(FULL);
    out.extend(line(false));
    out.extend_from_slice(body_bytes);
    out.extend_from_slice(END);
    out
}

/// Build the complete `Equation Native` OLE stream:
/// `EQNOLEFILEHDR` (28 bytes) + MTEF data.
pub fn make_equation_native(equation_bytes: &[u8]) -> Vec<u8> {
    make_equation_native_with_notation(equation_bytes, crate::SymbolNotation::default())
}

/// Build the complete `Equation Native` OLE stream with notation-specific fonts.
pub(crate) fn make_equation_native_with_notation(
    equation_bytes: &[u8],
    notation: crate::SymbolNotation,
) -> Vec<u8> {
    wrap_equation_native(&build_mtef_with_notation(equation_bytes, notation))
}

/// Prefix a complete MTEF stream with the 28-byte `EQNOLEFILEHDR`.
///
/// Producers build the MTEF once and hand the same bytes to this wrapper and to the
/// preview renderer, so the OLE object and its preview can never diverge.
pub fn wrap_equation_native(mtef_data: &[u8]) -> Vec<u8> {
    // EQNOLEFILEHDR: cbHdr(WORD) + version(DWORD) + cf(WORD) + cbObject(DWORD) + reserved(16)
    let mut out = Vec::with_capacity(28 + mtef_data.len());
    out.extend_from_slice(&28u16.to_le_bytes());
    out.extend_from_slice(&0x0002_0000u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(mtef_data.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out.extend_from_slice(mtef_data);
    out
}

/// Insert an explicit font before the style table without renumbering other styles.
fn append_bold_italic_defs(out: &mut Vec<u8>, defs: &[u8]) {
    let (font_index, style_count) = match defs {
        [] => (1, 0),
        EUCLID_FONT_DEFS => (4, 5),
        EUCLID_AND_TEXTBOOK_FONT_DEFS => (6, 7),
        EUCLID_AND_MS_GOTHIC_FONT_DEFS => (5, 7),
        _ => (5, 6),
    };
    let (fonts, styles) = defs.split_at(defs.len() - style_count * 3);
    // WinAllCodePages follows the optional three Euclid encodings.
    if font_index == 1 {
        out.extend_from_slice(b"\x13WinAllCodePages\0");
    } else if font_index == 4 {
        let split = fonts
            .iter()
            .position(|byte| *byte == 0x11)
            .expect("Euclid font table");
        out.extend_from_slice(&fonts[..split]);
        out.extend_from_slice(b"\x13WinAllCodePages\0");
        out.extend_from_slice(&fonts[split..]);
    } else {
        out.extend_from_slice(fonts);
    }
    out.extend_from_slice(&[0x11, if font_index == 1 { 5 } else { 8 }]);
    out.extend_from_slice(b"Times New Roman\0");
    out.extend_from_slice(styles);
    for _ in style_count..7 {
        out.extend_from_slice(&[0x08, font_index, 0]);
    }
    out.extend_from_slice(&[0x08, font_index, 3]);
}

/// Check for explicit Euclid CHAR records with 8-bit font positions.
fn uses_euclid_font_defs(equation_bytes: &[u8]) -> bool {
    equation_bytes.windows(3).any(|window| {
        window[0] == 0x02 && (window[1] & 0x04) != 0 && (0x7B..=0x7F).contains(&window[2])
    })
}

/// Check for explicit backsim CHAR records (`typeface == TF_BACKSIM`, `MTCode == 0x223D`).
fn uses_backsim_font_defs(equation_bytes: &[u8]) -> bool {
    equation_bytes.windows(5).any(|window| {
        window[0] == 0x02
            && (window[1] & !0x01) == 0
            && window[2] == TF_BACKSIM.wrapping_add(128)
            && window[3] == 0x3D
            && window[4] == 0x22
    })
}

/// Check for explicit parallel CHAR records (`typeface == TF_PARALLEL`, `MTCode == 0x2225`).
fn uses_parallel_font_defs(equation_bytes: &[u8]) -> bool {
    equation_bytes.windows(5).any(is_parallel_char_record)
}

fn is_parallel_char_record(window: &[u8]) -> bool {
    window.len() == 5
        && window[0] == 0x02
        && (window[1] & !0x01) == 0
        && window[2] == TF_PARALLEL.wrapping_add(128)
        && window[3] == 0x25
        && window[4] == 0x22
}

/// Rewrite `TF_PARALLEL` `0x2225` CHAR records to built-in `TF_MTEXTRA` for AMS mode.
fn rewrite_parallel_to_mtextra(equation_bytes: &[u8]) -> Vec<u8> {
    let mut out = equation_bytes.to_vec();
    let mut idx = 0;
    while idx + 5 <= out.len() {
        if is_parallel_char_record(&out[idx..idx + 5]) {
            out[idx + 2] = TF_MTEXTRA.wrapping_add(128);
            idx += 5;
        } else {
            idx += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::parse_latex_to_mathml;

    #[test]
    fn test_unsupported_mathtype_detection() {
        let cases = [
            (r"\enclose{verticalstrike}{x}", "Vertical strike"),
            (
                r"\enclose{horizontalstrike verticalstrike}{x}",
                "Vertical strike",
            ),
            (r"\enclose{circle}{x}", "Circle enclosure"),
            (r"\enclose{box circle}{x}", "Circle enclosure"),
            (r"\enclose{phasorangle}{x}", "Phasor angle"),
        ];

        for (latex, expected) in cases {
            let math = parse_latex_to_mathml(latex).unwrap();
            assert_eq!(
                check_mathtype_unsupported(&math),
                Some(expected),
                "Failed on MathNode for {latex}"
            );
            assert_eq!(
                check_mathtype_unsupported_latex(latex),
                Some(expected),
                "Failed on LaTeX for {latex}"
            );
        }

        // MathType-supported formulas must return None
        let supported = [
            r"\frac{a}{b}",
            r"\enclose{longdiv}{144}",
            r"\enclose{roundedbox}{x+y}",
            r"\underddddot{x}",
            r"\cancel{x}",
            r"\bcancel{x}",
            r"\xcancel{x}",
            r"\boxed{x}",
            r"\enclose{horizontalstrike}{x}",
            r"\enclose{actuarial}{n}",
            r"\bigcirc",
        ];

        for latex in supported {
            let math = parse_latex_to_mathml(latex).unwrap();
            assert_eq!(
                check_mathtype_unsupported(&math),
                None,
                "False positive on MathNode for {latex}"
            );
            assert_eq!(
                check_mathtype_unsupported_latex(latex),
                None,
                "False positive on LaTeX for {latex}"
            );
        }
    }
}
