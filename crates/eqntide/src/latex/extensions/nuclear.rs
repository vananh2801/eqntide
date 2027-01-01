//! Restricted isotope and nuclear reaction grammar.

use super::{error, parse_fragment_at, Cursor, NativeEntry, Scanner, SpanOffset};
use crate::Result;

impl Scanner<'_> {
    /// Recognize an empty base followed by numeric left scripts and a roman element.
    pub(super) fn isotope_scripts(&mut self) -> Result<Option<NativeEntry>> {
        let mut cursor = Cursor::new(&self.cursor.source[self.cursor.pos..]);
        cursor.whitespace();
        if !matches!(cursor.peek(), Some('^' | '_')) {
            return Ok(None);
        }
        let Ok((mass, charge)) = scripts(&mut cursor) else {
            return Ok(None);
        };
        cursor.whitespace();
        if cursor.peek_command() != Some("mathrm") {
            return Ok(None);
        }
        cursor.command();
        cursor.whitespace();
        let (element, _) = cursor.read_braced(self.depth, "unclosed isotope symbol")?;
        if !is_symbol(element) && !(element == "n" && mass == "1" && charge == "0") {
            return Ok(None);
        }
        self.cursor.pos += cursor.pos;
        let source = nuclide(mass, charge, element);
        parse_fragment_at(&source, SpanOffset::None, self.depth + 1).map(Some)
    }
}

/// Read a single isotope or sums of isotopes separated by a forward arrow.
pub(super) fn reaction(input: &str) -> Result<String> {
    let mut cursor = Cursor::new(input);
    let mut output = String::new();
    let mut has_arrow = false;
    for _ in 0..64 {
        cursor.whitespace();
        while cursor.peek().is_some_and(|ch| ch.is_ascii_digit()) {
            output.push(cursor.next().unwrap());
        }
        cursor.whitespace();
        let (mass, charge) = scripts(&mut cursor)?;
        let begin = cursor.pos;
        while cursor.peek().is_some_and(|ch| ch.is_ascii_alphabetic()) {
            cursor.next();
        }
        let element = &input[begin..cursor.pos];
        if !is_symbol(element) {
            return Err(error(r"invalid \ce isotope symbol"));
        }
        output.push_str(&nuclide(mass, charge, element));
        cursor.whitespace();
        match cursor.next() {
            None => return Ok(output),
            Some('+') => output.push('+'),
            Some('-') if !has_arrow && cursor.next() == Some('>') => {
                has_arrow = true;
                output.push_str(r"\rightarrow ");
            }
            _ => return Err(error(r"unsupported \ce reaction operator")),
        }
    }
    Err(error(r"\ce exceeds 64 terms"))
}

fn scripts<'a>(cursor: &mut Cursor<'a>) -> Result<(&'a str, &'a str)> {
    let charge_first = cursor.peek() == Some('_');
    let mut read = |marker| {
        cursor.whitespace();
        if cursor.next() != Some(marker) || cursor.peek() != Some('{') {
            return Err(error(r"expected \ce isotope scripts ^{A}_{Z} or _{Z}^{A}"));
        }
        let value = cursor.read_braced(0, "unclosed isotope script")?.0;
        if value.is_empty() || value.len() > 4 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(error(r"invalid \ce isotope number"));
        }
        Ok(value)
    };
    if charge_first {
        let charge = read('_')?;
        Ok((read('^')?, charge))
    } else {
        Ok((read('^')?, read('_')?))
    }
}

fn nuclide(mass: &str, charge: &str, element: &str) -> String {
    format!(r"\prescript{{{mass}}}{{{charge}}}{{\mathrm{{{element}}}}}")
}

fn is_symbol(element: &str) -> bool {
    matches!(
        element.as_bytes(),
        [b'A'..=b'Z'] | [b'A'..=b'Z', b'a'..=b'z']
    )
}
