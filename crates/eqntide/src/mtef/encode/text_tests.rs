//! Literal `mtext` encoding cases derived from the local MathType and EqnTide DOCX samples.

use super::*;
use crate::mtef::{char_record, TF_SYMBOL, TF_TEXT, TF_VECTOR};

/// One reproducible literal-text case.
struct TextCase {
    /// LaTeX source typed by the user.
    latex: &'static str,
    /// Literal characters expected after a body-only roundtrip.
    literal: &'static str,
    /// CHAR records MathType wrote for the same run in `text1_mathtype.docx`, when ASCII-only.
    mathtype_body: Option<&'static str>,
}

/// Mixed literal runs from the text-fidelity spec.
///
/// Source comments are ignored throughout. MathType differences observed in the samples:
/// `50%` stores `%` under the function typeface and Vietnamese letters degrade to `?` in
/// both the body and the TeX comment. EqnTide keeps every literal under `TF_TEXT` with its
/// original code point.
const TEXT_CASES: &[TextCase] = &[
    TextCase {
        latex: r"\text{(c.g.c)}",
        literal: "(c.g.c)",
        mathtype_body: Some(
            "020081280002008163000200812e0002008167000200812e0002008163000200812900",
        ),
    },
    TextCase {
        latex: r"\text{a, b!}",
        literal: "a, b!",
        mathtype_body: Some("02008161000200812c00020081200002008162000200812100"),
    },
    TextCase {
        latex: r"\text{2026}",
        literal: "2026",
        mathtype_body: Some("0200813200020081300002008132000200813600"),
    },
    TextCase {
        latex: r"\text{a+b=c}",
        literal: "a+b=c",
        mathtype_body: Some("02008161000200812b0002008162000200813d000200816300"),
    },
    TextCase {
        latex: r"\text{50%}",
        literal: "50%",
        mathtype_body: None,
    },
    TextCase {
        latex: r"\text{10 cm}",
        literal: "10 cm",
        mathtype_body: Some("02008131000200813000020081200002008163000200816d00"),
    },
    TextCase {
        latex: r"\text{2025-2026}",
        literal: "2025-2026",
        mathtype_body: None,
    },
];

fn encode_decode(math: &MathNode) -> MathNode {
    let records = mathml_to_mtef_bytes(math).unwrap();
    crate::mtef::mtef_to_mathml(&crate::mtef::build_mtef(&records)).unwrap()
}

fn text_records(literal: &str) -> Vec<u8> {
    literal
        .chars()
        .flat_map(|ch| char_record(TF_TEXT, ch as u32))
        .collect()
}

fn decode_hex(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// Concatenated text of a decoded root whose children are all `<mtext>` leaves.
fn only_text_runs(decoded: &MathNode) -> String {
    let mut text = String::new();
    for node in decoded.iter() {
        match node.tag.as_str() {
            "mtext" => text.push_str(&node.text.replace('\u{00A0}', " ")),
            "math" | "mrow" => {}
            other => panic!("unexpected {other} in {}", decoded.to_xml()),
        }
    }
    text
}

#[test]
fn literal_runs_encode_like_mathtype_text_records() {
    for case in TEXT_CASES {
        let math = crate::latex::parse_latex_to_mathml(case.latex).unwrap();
        let records = mathml_to_mtef_bytes(&math).unwrap();
        assert_eq!(records, text_records(case.literal), "{}", case.latex);
        if let Some(hex) = case.mathtype_body {
            assert_eq!(records, decode_hex(hex), "MathType body for {}", case.latex);
        }
    }
}

#[test]
fn literal_runs_roundtrip_as_one_text_group() {
    for case in TEXT_CASES {
        let math = crate::latex::parse_latex_to_mathml(case.latex).unwrap();
        let decoded = encode_decode(&math);
        assert_eq!(only_text_runs(&decoded), case.literal, "{}", case.latex);
        assert_eq!(decoded.to_latex(), math.to_latex(), "{}", case.latex);
    }
}

#[test]
fn vietnamese_text_after_math_stays_in_one_text_group() {
    for (latex, literal) in [
        (r"x\text{ (điều kiện 1)}", " (điều kiện 1)"),
        (r"x\text{ Bước 1}", " Bước 1"),
        (
            r"\triangle ABC \backsim \triangle DEF\text{ (c.g.c)}",
            " (c.g.c)",
        ),
    ] {
        let math = crate::latex::parse_latex_to_mathml(latex).unwrap();
        let decoded = encode_decode(&math);
        let tail: String = decoded
            .find_all("mtext")
            .iter()
            .map(|node| node.text.replace('\u{00A0}', " "))
            .collect();
        assert_eq!(tail, literal, "{latex}");
        assert_eq!(decoded.to_latex(), math.to_latex(), "{latex}");
    }
}

#[test]
fn math_next_to_literal_text_keeps_math_semantics() {
    let math = crate::latex::parse_latex_to_mathml(r"\text{a+b}+x-1").unwrap();
    let records = mathml_to_mtef_bytes(&math).unwrap();
    let mut expected = text_records("a+b");
    expected.extend(char_record(TF_SYMBOL, '+' as u32));
    expected.extend(
        mathml_to_mtef_bytes(&crate::latex::parse_latex_to_mathml("x-1").unwrap()).unwrap(),
    );
    assert_eq!(records, expected);
    assert!(encode_decode(&math).to_latex().starts_with(r"\text{a+b}+x"));
}

#[test]
fn bold_text_keeps_vector_letters_and_literal_punctuation() {
    let mut node = MathNode::leaf("mtext", "ab-1");
    node.set_attr("mathvariant", "bold");
    let math = MathNode::with_children("math", vec![node]);
    let mut expected = char_record(TF_VECTOR, 'a' as u32);
    expected.extend(char_record(TF_VECTOR, 'b' as u32));
    expected.extend(char_record(TF_TEXT, '-' as u32));
    expected.extend(char_record(TF_VECTOR, '1' as u32));
    assert_eq!(mathml_to_mtef_bytes(&math).unwrap(), expected);
}
