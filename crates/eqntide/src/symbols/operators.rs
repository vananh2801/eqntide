//! Operator symbols palette (± • ⊗ …), big operators and the operator tables
//! used by the OMML / MTEF converters.

/// Binary operators from the operator palette (set and logic operators live in
/// [`super::sets`] and [`super::logic`]).
pub const BINARY: &str = "+−-±∓×÷·⋅∗*∘∔\u{2295}\u{2297}\u{2299}";

macro_rules! large_operators {
    ($members:ident, $commands:ident, $(($glyph:literal, $name:literal)),+ $(,)?) => {
        /// Glyphs in this large-operator family.
        pub const $members: &str = concat!($($glyph),+);
        const $commands: &[(&str, &str)] = &[$(($glyph, $name)),+];
    };
}

large_operators!(
    BIG_OPERATORS,
    BIG_OPERATOR_COMMANDS,
    ("∑", "sum"),
    ("∐", "coprod"),
    ("∏", "prod"),
    ("⋃", "bigcup"),
    ("⋂", "bigcap"),
    ("⋁", "bigvee"),
    ("⋀", "bigwedge"),
    ("⨂", "bigotimes"),
    ("⨁", "bigoplus"),
    ("⨀", "bigodot"),
    ("⨃", "bigcupdot"),
    ("⨄", "biguplus"),
    ("⨅", "bigsqcap"),
    ("⨆", "bigsqcup"),
);

large_operators!(
    INTEGRALS,
    INTEGRAL_COMMANDS,
    ("∫", "int"),
    ("∬", "iint"),
    ("∭", "iiint"),
    ("∮", "oint"),
    ("∯", "oiint"),
    ("∰", "oiiint"),
    ("∱", "intclockwise"),
    ("∲", "varointclockwise"),
    ("∳", "ointctrclockwise"),
);

/// MTEF operators that use the symbol typeface.
pub const MTEF_SYMBOL_OPERATORS: &str = "+-=<>*/÷×·±∓∞∂∇∑∏∫√∧∨∩∪≤≥≠≈≡←→↑↓↔⟨⟩";

/// OMML run characters treated as operators.
pub const OMML_OPERATOR_CHARS: &str = "+-=<>*/÷×·±∓∞∂∇∑∏∫√∧∨∩∪≤≥≠≈≡←→↑↓↔⟨⟩(),.:;!?|'′″‴";

/// Additional OMML run characters treated as operators.
pub const OMML_OPERATOR_ALIASES: &[char] = &[
    '⋅', '−', '×', '÷', '≤', '≥', '≠', '≈', '≡', '∖', '∘', '∗', '⊕', '⊗', '⊙', '•', '⋄', '†', '‡',
    '⨿', '∈', '∉', '∋', '∌', '⊂', '⊃', '⊆', '⊇', '⊄', '⊅', '⊈', '⊉', '⊊', '⊋', '∅', '⊎', '⊓', '⊔',
    '∀', '∃', '∍', '∄', '¬', '⊤', '⊥', '⊢', '⊣', '⊨', '∴', '∵', '⇒', '⇐', '⇔', '↕', '⇕', '⇑', '⇓',
    '↗', '↘', '↙', '↖', '⤢', '⤡', '⇆', '⇄', '⇌', '⇋', '⇀', '⇁', '↼', '↽', '↦', '↩', '↪', '⟶', '⟵',
    '⟷', '⟹', '⟸', '⟺', '↶', '↷', '≪', '≫', '≺', '≻', '◁', '▷', '∼', '≃', '≅', '≐', '≜', '≙', '≒',
    '≓', '≍', '∝', '≰', '≱', '≼', '≽', '∥', '°', '⁗', '‵', '…', '⋯', '⋮', '⋱', '⋰', '⟦', '⟧', '‖',
    '∠', '∡', '∢', '△', '□', '▭', '▱', '◯', '◊', '℧', '○', '↵',
];

/// Whether the text contains exactly one large-operator or integral glyph.
pub fn is_big_op_glyph(text: &str) -> bool {
    super::single_glyph(text).is_some_and(|ch| is_big_op(ch) || is_integral(ch))
}

/// Find the glyph for a large-operator control word.
pub(crate) fn large_operator_glyph(name: &str) -> Option<&'static str> {
    BIG_OPERATOR_COMMANDS
        .iter()
        .chain(INTEGRAL_COMMANDS)
        .find_map(|&(glyph, command)| (command == name).then_some(glyph))
}

/// Find the control word for a large-operator glyph.
pub(crate) fn large_operator_command(text: &str) -> Option<&'static str> {
    BIG_OPERATOR_COMMANDS
        .iter()
        .chain(INTEGRAL_COMMANDS)
        .find_map(|&(glyph, command)| (glyph == text).then_some(command))
}

/// `true` for a binary operator of this palette.
pub fn is_binary(c: char) -> bool {
    BINARY.contains(c)
}

/// `true` for a large operator such as ∑ or ∏.
pub fn is_big_op(c: char) -> bool {
    BIG_OPERATORS.contains(c)
}

/// `true` for an integral sign.
pub fn is_integral(c: char) -> bool {
    INTEGRALS.contains(c)
}

/// The glyph actually drawn for an ASCII operator (`-` → U+2212, …).
pub fn display_char(c: char) -> char {
    match c {
        '-' => '\u{2212}',
        '*' => '\u{2217}',
        '\'' => '\u{2032}',
        '\u{301A}' => '\u{27E6}',
        '\u{301B}' => '\u{27E7}',
        c => c,
    }
}

/// MathML → MTEF: operator spellings typed as ASCII that map to one symbol.
pub fn ascii_operator_spelling(text: &str) -> Option<u32> {
    match text {
        "<=" => Some(0x2264),  // ≤
        ">=" => Some(0x2265),  // ≥
        "!=" => Some(0x2260),  // ≠
        "->" => Some(0x2192),  // →
        "<-" => Some(0x2190),  // ←
        "..." => Some(0x2026), // …
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::parse_latex_to_mathml;
    use crate::mtef::build_mtef;
    use crate::omml::{mathml_to_omml, omml_to_mathml, NS_M};
    use crate::{mathml_to_mtef_bytes, mtef_to_mathml};

    #[test]
    fn large_operator_commands_preserve_glyphs_and_limits() {
        for (command, glyph) in [
            (r"\intclockwise", "∱"),
            (r"\bigsqcup", "⨆"),
            (r"\biguplus", "⨄"),
            (r"\bigcupdot", "⨃"),
            (r"\bigsqcap", "⨅"),
        ] {
            assert!(is_big_op_glyph(glyph));
            assert!(!is_big_op_glyph(&format!("{glyph}{glyph}")));

            let latex = format!("{command}_{{i}}^{{n}} x");
            let math = parse_latex_to_mathml(&latex).unwrap();
            assert_eq!(math.children[0].tag, "munderover", "{latex}");
            assert_eq!(math.children[0].children[0].text, glyph, "{latex}");
            assert!(math.to_latex().starts_with(command), "{}", math.to_latex());

            let omml = mathml_to_omml(&math).unwrap();
            assert!(omml.iter().iter().any(|node| node.is(NS_M, "nary")));
            let from_omml = omml_to_mathml(&omml).unwrap();
            let from_mtef =
                mtef_to_mathml(&build_mtef(&mathml_to_mtef_bytes(&math).unwrap())).unwrap();
            for decoded in [from_omml, from_mtef] {
                let exported = decoded.to_latex();
                assert!(exported.contains(command), "{exported}");
                assert!(exported.contains("_{i}^{n}"), "{exported}");
                assert!(decoded
                    .iter()
                    .iter()
                    .any(|node| node.tag == "mo" && node.text == glyph));
            }
        }
        assert!(is_integral('∱'));
    }
}
