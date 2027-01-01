//! A small unit grammar with case-sensitive prefixes and integer powers.

use super::{error, Cursor};
use crate::{
    catalog::{UNITS, UNIT_PREFIXES},
    Result,
};

/// Presentation of inverse named factors.
#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum PerMode {
    #[default]
    Power,
    Symbol,
    Fraction,
}

/// Read unit factors without interpreting identifiers outside the argument.
pub(super) fn format_units(input: &str, mode: PerMode) -> Result<String> {
    let mut cursor = Cursor::new(input);
    let mut factors = Vec::new();
    let slash = mode != PerMode::Power;
    let mut grouped = slash && !input.contains('/');
    loop {
        cursor.whitespace();
        if cursor.peek().is_none() {
            break;
        }
        if factors.len() >= 64 {
            return Err(error("unit expression exceeds 64 factors"));
        }
        let reciprocal = cursor.peek_command() == Some("per");
        let mut divide = false;
        if reciprocal {
            cursor.command();
            divide = slash && !factors.is_empty();
        } else if matches!(cursor.peek(), Some('.' | '/' | '·')) {
            if factors.is_empty() {
                return Err(error("missing first unit factor"));
            }
            divide = cursor.next() == Some('/');
        }
        cursor.whitespace();
        grouped &= cursor.peek() == Some('\\');
        let symbol = read_symbol(&mut cursor)?;
        cursor.whitespace();
        let exponent = match cursor.peek_command() {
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
        factors.push((symbol, exponent, reciprocal, divide));
    }
    if mode == PerMode::Fraction && !grouped {
        return Err(error("fraction mode requires named units"));
    }
    let mut result = String::new();
    let mut denominator = Vec::new();
    for (symbol, mut exponent, reciprocal, divide) in factors {
        let divide = divide && !grouped;
        if reciprocal && !divide {
            exponent = -exponent;
        }
        let inverse = grouped && exponent < 0;
        if inverse {
            exponent = -exponent;
        }
        let mut factor = String::new();
        if symbol == "%" {
            if exponent != 1 {
                return Err(error("unsupported percent power"));
            }
            factor.push_str(r"\%");
        } else if symbol == "°C" {
            if exponent != 1 {
                return Err(error("unsupported Celsius power"));
            }
            factor.push_str(r"^\circ\mathrm{C}");
        } else {
            let letters = symbol.replace('Ω', r"\Omega").replace('μ', r"\mu ");
            factor.push_str(&format!(r"\mathrm{{{letters}}}"));
            if exponent != 1 {
                factor.push_str(&format!("^{{{exponent}}}"))
            }
        }
        if inverse {
            denominator.push(factor);
        } else {
            if !result.is_empty() {
                result.push_str(if divide { "/" } else { r"\," });
            }
            result.push_str(&factor);
        }
    }
    if !denominator.is_empty() {
        if result.is_empty() {
            result.push('1');
        }
        if mode == PerMode::Fraction {
            return Ok(format!(r"\frac{{{result}}}{{{}}}", denominator.join(r"\,")));
        }
        result.push('/');
        if denominator.len() > 1 {
            result.push('(');
        }
        result.push_str(&denominator.join(r"\,"));
        if denominator.len() > 1 {
            result.push(')');
        }
    }
    Ok(result)
}

fn read_symbol(cursor: &mut Cursor<'_>) -> Result<String> {
    if cursor.peek() == Some('\\') {
        let mut name = cursor.command();
        if name == "%" {
            return Ok("%".into());
        }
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
        if !prefix.is_empty() && matches!(unit, "kg" | "°C" | "%") {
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
