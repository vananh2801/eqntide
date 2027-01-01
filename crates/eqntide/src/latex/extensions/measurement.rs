//! Number, quantity and sexagesimal angle syntax.

use super::{error, units, Scanner};
use crate::{symbols::commands::canonical_command, Result};

const MAX_LIST_ITEMS: usize = 64;
const MAX_LIST_BYTES: usize = 16 * 1024;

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
        let name = canonical_command(name);
        let quantity = matches!(name, "qty" | "qtyrange" | "qtylist");
        let keys = self
            .optional_bracket_argument_with_offset()?
            .map(|(keys, _)| keys);
        let options = MeasurementOptions::parse(name, keys, quantity)?;
        let first = self.required(name)?;
        if name == "unit" {
            return units::format_units(first, options.slash);
        }
        if name == "ang" {
            return angle(first, options.comma);
        }
        let range = matches!(name, "qtyrange" | "numrange");
        let values = if range {
            vec![first, self.required(name)?]
        } else if matches!(name, "qtylist" | "numlist") {
            let items: Vec<_> = first
                .split(';')
                .map(str::trim)
                .take(MAX_LIST_ITEMS + 1)
                .collect();
            if items.len() > MAX_LIST_ITEMS {
                return Err(error("measurement list exceeds 64 items"));
            }
            items
        } else {
            vec![first]
        };
        let suffix = if quantity {
            let input = self.required(name).map_err(|_| {
                error(format!(
                    r"\{name} requires a non-empty unit argument in braces (up to 4096 bytes)"
                ))
            })?;
            format!(r"\,{}", units::format_units(input, options.slash)?)
        } else {
            String::new()
        };
        let mut output = String::new();
        for (index, value) in values.iter().enumerate() {
            if index != 0 {
                output.push_str(if range {
                    r"\text{ to }"
                } else if index + 1 == values.len() {
                    r"\text{ and }"
                } else {
                    r",\text{ }"
                });
            }
            output.push_str(&number(value, &options, quantity)?);
            output.push_str(&suffix);
            if values.len() > 1 && output.len() > MAX_LIST_BYTES {
                return Err(error("measurement expansion exceeds 16 KiB"));
            }
        }
        Ok(output)
    }
}

#[derive(Default)]
struct MeasurementOptions {
    comma: bool,
    slash: bool,
    separate: bool,
}

impl MeasurementOptions {
    fn parse(name: &str, keys: Option<&str>, quantity: bool) -> Result<Self> {
        let mut options = Self::default();
        if let Some(keys) = keys {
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
                    ("output-decimal-marker", "," | ".") if name != "unit" => {
                        options.comma = value == ","
                    }
                    ("per-mode", "symbol" | "power") if quantity || name == "unit" => {
                        options.slash = value == "symbol"
                    }
                    ("uncertainty-mode", "compact" | "separate")
                        if !matches!(name, "ang" | "unit") =>
                    {
                        options.separate = value == "separate"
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
        Ok(options)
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
        if value.trim().is_empty() {
            continue;
        }
        output.push_str(&decimal(value.trim(), comma)?);
        output.push_str(mark);
    }
    if output.is_empty() {
        return Err(error(r"\ang requires at least one component"));
    }
    Ok(output)
}

fn number(input: &str, options: &MeasurementOptions, quantity: bool) -> Result<String> {
    let comma = options.comma;
    let (mantissa, power) = input
        .split_once(['e', 'E'])
        .map_or((input, None), |(base, exp)| (base, Some(exp)));
    let (base, uncertainty) = if let Some((base, rest)) = mantissa.split_once('(') {
        let digits = rest
            .strip_suffix(')')
            .filter(|digits| is_digits(digits))
            .ok_or_else(|| error("invalid compact uncertainty"))?;
        (base, Some(digits))
    } else {
        (mantissa, None)
    };
    let mut output = decimal(base, comma)?;
    if let Some(digits) = uncertainty {
        if options.separate {
            // Parenthesized digits refer to the last places of the mantissa.
            let places = base
                .split_once(['.', ','])
                .map_or(0, |(_, fraction)| fraction.len());
            let mut amount = format!("{digits:0>width$}", width = places + 1);
            if places > 0 {
                amount.insert(amount.len() - places, '.');
            }
            output.push_str(r"\pm ");
            output.push_str(&decimal(&amount, comma)?);
            if quantity || power.is_some() {
                output = format!("({output})");
            }
        } else {
            output.push_str(&format!("({digits})"));
        }
    }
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
