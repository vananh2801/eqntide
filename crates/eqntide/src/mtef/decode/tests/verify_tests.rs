//! Source-versus-body validation tests, including real MathType samples.

use super::super::{source_matches_body, verified_tex_source};
use super::mtef_to_mathml;
use super::tex_source_tests::MATHTYPE_TEXT_SAMPLE;
use crate::mathml::MathNode;

/// `(source, MTEF hex)` pairs from `text1_mathtype.docx` (`oleObject6/8/9/10/11/13/14.bin`).
const SAMPLES: &[(&str, &str)] = &[
    (
        r"\text{50%}",
        concat!(
            "050100070c44534d54370001661e54655820496e707574204c616e6775616765005c7465",
            "78747b3530257d001357696e416c6c4261736963436f6465506167657300110554696d65",
            "73204e657720526f6d616e00110353796d626f6c001105436f7572696572204e65770011",
            "044d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f4150f4100",
            "f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f40f48f4",
            "17f48f4100f21a5f445f45f45f45f45f410f0c0100010001020202020002000101010003",
            "0001000400000a010010000000000000000f010200813500020081300002008225000000",
        ),
    ),
    (
        r"\mathrm{ABC}",
        concat!(
            "050100070c44534d54370001662054655820496e707574204c616e6775616765005c6d61",
            "7468726d7b4142437d001357696e416c6c4261736963436f646550616765730011055469",
            "6d6573204e657720526f6d616e00110353796d626f6c001105436f7572696572204e6577",
            "0011044d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f4150f",
            "4100f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f40f",
            "48f417f48f4100f21a5f445f45f45f45f45f410f0c010001000102020202000200010101",
            "00030001000400000a010010000000000000000f01020081410002008142000200814300",
            "0000",
        ),
    ),
    (
        r"\mathbf{ABC}",
        concat!(
            "050100070c44534d54370001662054655820496e707574204c616e6775616765005c6d61",
            "746862667b4142437d001357696e416c6c4261736963436f646550616765730011055469",
            "6d6573204e657720526f6d616e00110353796d626f6c001105436f7572696572204e6577",
            "0011044d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f4150f",
            "4100f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f40f",
            "48f417f48f4100f21a5f445f45f45f45f45f410f0c010001000102020202000200010101",
            "00030001000400000a010010000000000000000f01020087410002008742000200874300",
            "0000",
        ),
    ),
    (
        r"\mathit{ABC}",
        concat!(
            "050100070c44534d54370001662054655820496e707574204c616e6775616765005c6d61",
            "746869747b4142437d001357696e416c6c4261736963436f646550616765730011055469",
            "6d6573204e657720526f6d616e00110353796d626f6c001105436f7572696572204e6577",
            "0011044d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f4150f",
            "4100f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f40f",
            "48f417f48f4100f21a5f445f45f45f45f45f410f0c010001000102020202000200010101",
            "00030001000400000a010010000000000000000f01020083410002008342000200834300",
            "0000",
        ),
    ),
    (
        r"\mathrm{kg/m}",
        concat!(
            "050100070c44534d54370001662154655820496e707574204c616e6775616765005c6d61",
            "7468726d7b6b672f6d7d001357696e416c6c4261736963436f6465506167657300110554",
            "696d6573204e657720526f6d616e00110353796d626f6c001105436f7572696572204e65",
            "770011044d5420457874726100120008212f27f25f218f212f475f4150f21f1e4150f415",
            "0f4100f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f4100f4",
            "0f48f417f48f4100f21a5f445f45f45f45f45f410f0c0100010001020202020002000101",
            "0100030001000400000a010010000000000000000f010200816b0002008167000200812f",
            "000200816d000000",
        ),
    ),
    (
        r"\mathbf{x^2-2x+1=0}",
        concat!(
            "050100070c44534d54370001662754655820496e707574204c616e6775616765005c6d61",
            "746862667b785e322d32782b313d307d001357696e416c6c4261736963436f6465506167",
            "657300110554696d6573204e657720526f6d616e00110353796d626f6c001105436f7572",
            "696572204e65770011044d5420457874726100120008212f27f25f218f212f475f4150f2",
            "1f1e4150f4150f4100f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21",
            "f4100f4100f40f48f417f48f4100f21a5f445f45f45f45f45f410f0c0100010001020202",
            "0200020001010100030001000400000a010010000000000000000f0102008778000f0003",
            "001c00000b010101000f01020087320000000a02048612222d0200873200020087780002",
            "04862b002b02008731000204863d003d02008730000000",
        ),
    ),
    (
        r"\mathbf{(c.g.c)}",
        concat!(
            "050100070c44534d54370001662454655820496e707574204c616e6775616765005c6d61",
            "746862667b28632e672e63297d001357696e416c6c4261736963436f6465506167657300",
            "110554696d6573204e657720526f6d616e00110353796d626f6c001105436f7572696572",
            "204e65770011044d5420457874726100120008212f27f25f218f212f475f4150f21f1e41",
            "50f4150f4100f445f425f48f425f4100f4100f435f4100f21f20a5f20a25f48f21f4100f",
            "4100f40f48f417f48f4100f21a5f445f45f45f45f45f410f0c0100010001020202020002",
            "0001010100030001000400000a010010000000000000000f010200822800020087630002",
            "00822e0002008767000200822e00020087630002008229000000",
        ),
    ),
];

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

fn all_samples() -> Vec<(&'static str, Vec<u8>)> {
    let mut samples = vec![(r"\text{(c.g.c)}", hex(MATHTYPE_TEXT_SAMPLE))];
    samples.extend(SAMPLES.iter().map(|(source, data)| (*source, hex(data))));
    samples
}

/// Replace `from` with an equally long `to`, keeping the comment framing valid.
fn edit_source(data: &[u8], from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let at = data
        .windows(from.len())
        .position(|window| window == from.as_bytes())
        .unwrap();
    let mut edited = data.to_vec();
    edited[at..at + from.len()].copy_from_slice(to.as_bytes());
    edited
}

fn body(latex: &str) -> MathNode {
    let math = crate::latex::parse_latex_to_mathml(latex).unwrap();
    let records = crate::mtef::encode::mathml_to_mtef_bytes(&math).unwrap();
    mtef_to_mathml(&crate::mtef::build_mtef(&records)).unwrap()
}

#[test]
fn mathtype_samples_verify_against_their_own_bodies() {
    for (source, data) in all_samples() {
        assert_eq!(
            verified_tex_source(&data).as_deref(),
            Some(source),
            "{source}"
        );
    }
}

#[test]
fn mathtype_samples_with_stale_comments_are_rejected() {
    for (source, from, to) in [
        (r"\text{50%}", "50%", "51%"),
        (r"\mathbf{ABC}", "ABC", "ABD"),
        (r"\mathbf{ABC}", "mathbf", "mathrm"),
        (r"\mathrm{ABC}", "mathrm", "mathbf"),
        (r"\mathit{ABC}", "mathit", "mathrm"),
        (r"\mathrm{kg/m}", "kg/m", "kg*m"),
        (r"\mathbf{x^2-2x+1=0}", "x^2", "x_2"),
        (r"\mathbf{x^2-2x+1=0}", "-2x", "+2x"),
        (r"\mathbf{x^2-2x+1=0}", "+1=0", "+1<0"),
        (r"\mathbf{(c.g.c)}", "(c.g.c)", "(c.g.d)"),
    ] {
        let (_, data) = all_samples()
            .into_iter()
            .find(|(sample, _)| *sample == source)
            .unwrap();
        let edited = edit_source(&data, from, to);
        assert!(
            mtef_to_mathml(&edited).is_some(),
            "{source} body still decodes"
        );
        assert_eq!(verified_tex_source(&edited), None, "{source}: {from}->{to}");
    }
}

#[test]
fn generated_bodies_accept_their_own_source() {
    for latex in [
        r"\mathit{ABC}",
        r"\mathbf{ABC}+1",
        r"\frac{a}{b}+\sqrt{x}",
        r"x^2-2x+1=0",
        r"\sum_{i=1}^{n} i",
        r"\sin\alpha",
        r"\text{ (điều kiện 1)}",
        r"x\text{ Bước 1}",
        r"\mathrm{kg/m}",
    ] {
        assert!(source_matches_body(latex, &body(latex)), "{latex}");
    }
}

#[test]
fn changed_numbers_operators_scripts_and_styles_are_rejected() {
    let base = body(r"\mathbf{x^2}-2");
    assert!(source_matches_body(r"\mathbf{x^2}-2", &base));
    for stale in [
        r"\mathbf{x^3}-2",
        r"\mathbf{x^2}-3",
        r"\mathbf{x^2}+2",
        r"\mathbf{x_2}-2",
        r"\mathbf{x}^2-2",
        r"\mathrm{x^2}-2",
        r"x^2-2",
        r"\mathbf{x^2}",
    ] {
        assert!(!source_matches_body(stale, &base), "{stale}");
    }
}

#[test]
fn unparsable_oversized_or_empty_inputs_are_rejected() {
    let base = body("x+1");
    assert!(!source_matches_body(r"\frac{", &base));
    assert!(!source_matches_body("", &base));
    assert!(!source_matches_body(&"{".repeat(5_000), &base));
    assert!(!source_matches_body(&"x".repeat(70_000), &base));
    let long = "a".repeat(60_000);
    assert!(!source_matches_body(&long, &body(&long)));
    assert!(!source_matches_body("x+1", &MathNode::new("math")));
}
