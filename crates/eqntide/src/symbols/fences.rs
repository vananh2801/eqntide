//! Fence symbols (parentheses, brackets, braces, bars).

/// Opening fences.
pub const OPEN: &str = "([{⟨⌊⌈⟦〚\u{2329}";

/// Closing fences.
pub const CLOSE: &str = ")]}⟩⌋⌉⟧〛\u{232A}";

/// Vertical bars.
pub const BARS: &str = "|‖\u{2223}\u{2225}";

/// `true` for an opening fence.
pub fn is_open(c: char) -> bool {
    OPEN.contains(c)
}

/// `true` for a closing fence.
pub fn is_close(c: char) -> bool {
    CLOSE.contains(c)
}

/// `true` for a vertical bar.
pub fn is_bar(c: char) -> bool {
    BARS.contains(c)
}

/// The opening fence matching a closing one (other characters map to themselves).
pub fn open_for(c: char) -> char {
    match c {
        ')' => '(',
        ']' => '[',
        '}' => '{',
        '⟩' => '⟨',
        '\u{232A}' => '\u{2329}',
        '⌋' => '⌊',
        '⌉' => '⌈',
        '⟧' => '⟦',
        '〛' => '〚',
        o => o,
    }
}

/// Whether the text is a single MathML delimiter glyph.
pub fn is_delimiter_text(text: &str) -> bool {
    super::single_glyph(text).is_some_and(is_delimiter_glyph)
}

/// Whether the glyph is a delimiter or a vertical bar.
pub(crate) fn is_delimiter_glyph(ch: char) -> bool {
    is_open(ch) || is_close(ch) || is_bar(ch)
}
