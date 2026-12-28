//! BMP Letterlike glyphs used by mathematical alphabets.

const LETTERS: &[(StyledAlphabet, char, char)] = &[
    (StyledAlphabet::DoubleStruck, 'C', 'ℂ'),
    (StyledAlphabet::DoubleStruck, 'H', 'ℍ'),
    (StyledAlphabet::DoubleStruck, 'N', 'ℕ'),
    (StyledAlphabet::DoubleStruck, 'P', 'ℙ'),
    (StyledAlphabet::DoubleStruck, 'Q', 'ℚ'),
    (StyledAlphabet::DoubleStruck, 'R', 'ℝ'),
    (StyledAlphabet::DoubleStruck, 'Z', 'ℤ'),
    (StyledAlphabet::Fraktur, 'C', 'ℭ'),
    (StyledAlphabet::Fraktur, 'H', 'ℌ'),
    (StyledAlphabet::Fraktur, 'I', 'ℑ'),
    (StyledAlphabet::Fraktur, 'R', 'ℜ'),
    (StyledAlphabet::Fraktur, 'Z', 'ℨ'),
    (StyledAlphabet::Script, 'B', 'ℬ'),
    (StyledAlphabet::Script, 'E', 'ℰ'),
    (StyledAlphabet::Script, 'F', 'ℱ'),
    (StyledAlphabet::Script, 'H', 'ℋ'),
    (StyledAlphabet::Script, 'I', 'ℐ'),
    (StyledAlphabet::Script, 'L', 'ℒ'),
    (StyledAlphabet::Script, 'M', 'ℳ'),
    (StyledAlphabet::Script, 'R', 'ℛ'),
    (StyledAlphabet::Script, 'e', 'ℯ'),
    (StyledAlphabet::Script, 'g', 'ℊ'),
    (StyledAlphabet::Script, 'l', 'ℓ'),
    (StyledAlphabet::Script, 'o', 'ℴ'),
];

/// Math alphabet represented by a BMP Letterlike glyph.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StyledAlphabet {
    /// Blackboard bold.
    DoubleStruck,
    /// Fraktur.
    Fraktur,
    /// Script or calligraphic.
    Script,
}

/// Return a BMP glyph for a styled ASCII letter.
pub(crate) fn styled_letter(alphabet: StyledAlphabet, letter: char) -> Option<char> {
    LETTERS
        .iter()
        .find_map(|&(style, plain, glyph)| (style == alphabet && plain == letter).then_some(glyph))
}

/// Return the style and ASCII letter for a BMP glyph.
pub(crate) fn letter_style(glyph: char) -> Option<(StyledAlphabet, char)> {
    LETTERS
        .iter()
        .find_map(|&(style, plain, styled)| (styled == glyph).then_some((style, plain)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::parse_latex_to_mathml;
    use crate::mathml::MathNode;
    use crate::mtef::build_mtef;
    use crate::render::render_preview;
    use crate::{mathml_to_mtef_bytes, mtef_to_mathml};

    #[test]
    fn bmp_styled_letters_match_rendering_and_mtef() {
        for (alphabet, letter, glyph, command) in [
            (StyledAlphabet::DoubleStruck, 'R', 'ℝ', r"\mathbb{R}"),
            (StyledAlphabet::Fraktur, 'C', 'ℭ', r"\mathfrak{C}"),
            (StyledAlphabet::Script, 'L', 'ℒ', r"\mathcal{L}"),
        ] {
            assert_eq!(styled_letter(alphabet, letter), Some(glyph));
            assert_eq!(letter_style(glyph), Some((alphabet, letter)));
            let styled = parse_latex_to_mathml(command).unwrap();
            let unicode = MathNode::parse(&format!("<math><mi>{glyph}</mi></math>")).unwrap();
            let styled_mtef = mathml_to_mtef_bytes(&styled).unwrap();
            let decoded_styled = mtef_to_mathml(&build_mtef(&styled_mtef)).unwrap();
            let decoded_unicode =
                mtef_to_mathml(&build_mtef(&mathml_to_mtef_bytes(&unicode).unwrap())).unwrap();
            assert_eq!(decoded_styled, decoded_unicode);
            assert!(
                render_preview(&styled, 12.0).unwrap().png
                    == render_preview(&unicode, 12.0).unwrap().png,
                "{command} and {glyph} should draw the same glyph",
            );
        }
    }
}
