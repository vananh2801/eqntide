//! Number, quantity and sexagesimal angle syntax.

use super::{error, units, Scanner};
use crate::Result;

impl Scanner<'_> {
    /// Format a measurement using only locally scoped options.
    pub(super) fn measurement(&mut self, name: &str) -> Result<String> {
        if name == "qty"
            && self.cursor.source[self.cursor.pos..]
                .trim_start()
                .starts_with('(')
        {
            return Err(error(r"use \quantity(...) for parentheses"));
        }
        let mut comma = false;
        let mut slash = false;
        if let Some((keys, _)) = self.optional_bracket_argument_with_offset()? {
            if keys.len() > 512 {
                return Err(error("measurement options exceed 512 bytes"));
            }
            let compact: String = keys.chars().filter(|ch| !ch.is_whitespace()).collect();
            let mut rest = compact.as_str();
            while !rest.is_empty() {
                let Some((key, value)) = rest.split_once('=') else {
                    return Err(error(format!("invalid option {rest}")));
                };
                let (value, tail) = if let Some(group) = value.strip_prefix('{') {
                    group
                        .split_once('}')
                        .ok_or_else(|| error("unclosed option value"))?
                } else {
                    value.split_at(value.find(',').unwrap_or(value.len()))
                };
                match (key, value) {
                    ("output-decimal-marker", "," | ".") if !matches!(name, "unit" | "si") => {
                        comma = value == ","
                    }
                    ("per-mode", "symbol" | "power") if !matches!(name, "num" | "ang") => {
                        slash = value == "symbol"
                    }
                    _ => return Err(error(format!("unsupported \\{name} option {key}={value}"))),
                }
                if tail.is_empty() {
                    break;
                }
                rest = tail
                    .strip_prefix(',')
                    .filter(|tail| !tail.is_empty())
                    .ok_or_else(|| error("invalid option separator"))?;
            }
        }
        let first = self.required(name)?;
        match name {
            "unit" | "si" => units::format_units(first, slash),
            "ang" => angle(first, comma),
            "num" => number(first, comma),
            _ => Ok(format!(
                r"{}\,{}",
                number(first, comma)?,
                units::format_units(
                    self.required(name).map_err(|_| error(format!(
                        r"\{name} requires a non-empty unit argument in braces (up to 4096 bytes)"
                    )))?,
                    slash
                )?
            )),
        }
    }
}

fn angle(input: &str, comma: bool) -> Result<String> {
    let mut output = String::new();
    for (index, value) in input.split(';').enumerate() {
        let mark = match index {
            0 => r"^\circ",
            1 => "'",
            2 => "''",
            _ => return Err(error(r"\ang expects up to three components")),
        };
        output.push_str(&decimal(value.trim(), comma)?);
        output.push_str(mark);
    }
    Ok(output)
}

fn number(input: &str, comma: bool) -> Result<String> {
    let (mantissa, power) = input
        .split_once(['e', 'E'])
        .map_or((input, None), |(base, exp)| (base, Some(exp)));
    let (base, uncertainty) = if let Some((base, rest)) = mantissa.split_once('(') {
        let digits = rest
            .strip_suffix(')')
            .filter(|digits| is_digits(digits))
            .ok_or_else(|| error("invalid compact uncertainty"))?;
        (base, format!("({digits})"))
    } else {
        (mantissa, String::new())
    };
    let mut output = decimal(base, comma)? + &uncertainty;
    if let Some(power) = power {
        let exp = power.strip_prefix('+').unwrap_or(power);
        if !is_digits(exp.strip_prefix('-').unwrap_or(exp)) || power.starts_with("+-") {
            return Err(error("invalid scientific exponent"));
        }
        output.push_str(&format!(r"\times 10^{{{exp}}}"));
    }
    Ok(output)
}

fn decimal(input: &str, comma: bool) -> Result<String> {
    let magnitude = input.strip_prefix(['+', '-']).unwrap_or(input);
    if let Some((whole, fraction)) = magnitude.split_once(['.', ',']) {
        if is_digits(whole) && is_digits(fraction) {
            return Ok(input.replace(['.', ','], if comma { "{,}" } else { "." }));
        }
    } else if is_digits(magnitude) {
        return Ok(input.into());
    }
    Err(error("invalid decimal in measurement"))
}

fn is_digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}
