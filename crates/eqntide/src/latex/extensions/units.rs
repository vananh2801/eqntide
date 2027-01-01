//! A small unit grammar with case-sensitive prefixes and integer powers.

use super::{error, Cursor};
use crate::{
    catalog::{UNITS, UNIT_PREFIXES},
    Result,
};

/// Read unit factors without interpreting identifiers outside the argument.
pub(super) fn format_units(input: &str, slash: bool) -> Result<String> {
    let mut cursor = Cursor::new(input);
    let mut result = String::new();
    let mut factors = 0;
    loop {
        cursor.whitespace();
        if cursor.peek().is_none() {
            break;
        }
        factors += 1;
        if factors > 64 {
            return Err(error("unit expression exceeds 64 factors"));
        }
        let reciprocal = cursor.peek_command() == Some("per");
        let mut divide = false;
        if reciprocal {
            cursor.command();
            divide = slash && !result.is_empty();
        } else if matches!(cursor.peek(), Some('.' | '/' | '·')) {
            if result.is_empty() {
                return Err(error("missing first unit factor"));
            }
            divide = cursor.next() == Some('/');
        }
        cursor.whitespace();
        let symbol = read_symbol(&mut cursor)?;
        cursor.whitespace();
        let mut exponent = match cursor.peek_command() {
            Some("squared" | "cubed") => {
                if cursor.command() == "squared" {
                    2
                } else {
                    3
                }
            }
            _ if cursor.peek() == Some('^') => {
                cursor.next();
                let value = if cursor.peek() == Some('{') {
                    cursor.read_braced(0, "unclosed unit exponent")?.0
                } else {
                    let start = cursor.pos;
                    cursor.next();
                    &input[start..cursor.pos]
                };
                value
                    .parse::<i32>()
                    .ok()
                    .filter(|power| (-999..=999).contains(power))
                    .ok_or_else(|| error("invalid integer unit power"))?
            }
            _ => 1,
        };
        if reciprocal && !divide {
            exponent = -exponent
        }
        if !result.is_empty() {
            result.push_str(if divide { "/" } else { r"\," })
        }
        if symbol == "°C" {
            if exponent != 1 {
                return Err(error("unsupported Celsius power"));
            }
            result.push_str(r"^\circ\mathrm{C}");
        } else {
            let letters = symbol.replace('Ω', r"\Omega").replace('μ', r"\mu ");
            result.push_str(&format!(r"\mathrm{{{letters}}}"));
            if exponent != 1 {
                result.push_str(&format!("^{{{exponent}}}"))
            }
        }
    }
    Ok(result)
}

fn read_symbol(cursor: &mut Cursor<'_>) -> Result<String> {
    if cursor.peek() == Some('\\') {
        let mut name = cursor.command();
        let mut prefix = "";
        if let Some(symbol) = lookup(UNIT_PREFIXES, name) {
            prefix = symbol;
            cursor.whitespace();
            if cursor.peek() != Some('\\') {
                return Err(error(format!("missing unit after \\{name}")));
            }
            name = cursor.command();
        }
        let unit = lookup(UNITS, name).ok_or_else(|| error(format!("unknown unit \\{name}")))?;
        if !prefix.is_empty() && matches!(unit, "kg" | "°C") {
            return Err(error("invalid unit prefix"));
        }
        return Ok(format!("{prefix}{unit}"));
    }
    let start = cursor.pos;
    while cursor
        .peek()
        .is_some_and(|ch| ch.is_alphabetic() || ch == '°')
    {
        cursor.next();
    }
    let literal = cursor.source[start..cursor.pos].replace('µ', "μ");
    let known = |value: &str| UNITS.iter().any(|entry| entry.1 == value);
    if known(&literal)
        || UNIT_PREFIXES.iter().any(|entry| {
            literal
                .strip_prefix(entry.1)
                .is_some_and(|suffix| known(suffix) && !matches!(suffix, "kg" | "°C"))
        })
    {
        Ok(literal)
    } else {
        Err(error(format!(
            "invalid unit factor near {}",
            &cursor.source[start..]
        )))
    }
}

fn lookup<'a>(table: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
    table
        .iter()
        .find(|entry| entry.0 == name)
        .map(|entry| entry.1)
}
