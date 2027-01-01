//! Number, quantity and sexagesimal angle syntax.

use super::{error, units, Cursor, Scanner};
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
            return units::format_units(first, options.per_mode);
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
            format!(r"\,{}", units::format_units(input, options.per_mode)?)
        } else {
            String::new()
        };
        let mut output = String::new();
        for (index, value) in values.iter().enumerate() {
            if index != 0 {
                let separator = if range {
                    options.range.unwrap_or(" to ")
                } else if values.len() == 2 {
                    options.pair.unwrap_or(" and ")
                } else if index + 1 == values.len() {
                    options.last.unwrap_or(" and ")
                } else {
                    output.push(',');
                    " "
                };
                output.push_str(&format!(r"\text{{{separator}}}"));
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
struct MeasurementOptions<'a> {
    comma: bool,
    per_mode: units::PerMode,
    group: Option<bool>,
    separator: Option<&'static str>,
    round: bool,
    precision: Option<usize>,
    range: Option<&'a str>,
    pair: Option<&'a str>,
    last: Option<&'a str>,
    separate: bool,
}

impl<'a> MeasurementOptions<'a> {
    fn parse(name: &str, keys: Option<&'a str>, quantity: bool) -> Result<Self> {
        let mut options = Self::default();
        if let Some(keys) = keys {
            if keys.len() > 512 {
                return Err(error("measurement options exceed 512 bytes"));
            }
            let numeric = !matches!(name, "unit" | "ang");
            let list = matches!(name, "qtylist" | "numlist");
            let mut rest = keys.trim();
            while !rest.is_empty() {
                let Some((key, value)) = rest.split_once('=') else {
                    return Err(error(format!("invalid option {rest}")));
                };
                let value = value.trim_start();
                let (value, tail) = if value.starts_with('{') {
                    let mut cursor = Cursor::new(value);
                    let group = cursor.read_braced(0, "unclosed option value")?.0;
                    (group, &value[cursor.pos..])
                } else {
                    value.split_at(value.find(',').unwrap_or(value.len()))
                };
                let key = key.trim();
                match key {
                    "range-phrase" if matches!(name, "numrange" | "qtyrange") => {
                        options.range = Some(phrase(value)?)
                    }
                    "list-pair-separator" if list => options.pair = Some(phrase(value)?),
                    "list-final-separator" if list => options.last = Some(phrase(value)?),
                    _ => match (key, value.trim()) {
                        ("output-decimal-marker", "," | ".") if name != "unit" => {
                            options.comma = value.trim() == ","
                        }
                        ("per-mode", mode) if quantity || name == "unit" => {
                            options.per_mode = match mode {
                                "power" => units::PerMode::Power,
                                "symbol" => units::PerMode::Symbol,
                                "fraction" => units::PerMode::Fraction,
                                _ => return Err(error("unsupported per-mode")),
                            }
                        }
                        ("group-digits", mode @ ("integer" | "none")) if numeric => {
                            options.group = Some(mode == "integer")
                        }
                        ("group-separator", separator) if numeric => {
                            options.separator = Some(match separator {
                                "," => "{,}",
                                "." => ".",
                                r"\," => r"\,",
                                _ => return Err(error("unsupported group separator")),
                            })
                        }
                        ("round-mode", "places") if numeric => options.round = true,
                        ("round-precision", digits) if numeric => {
                            options.precision = Some(
                                digits
                                    .parse::<usize>()
                                    .ok()
                                    .filter(|precision| *precision <= 64)
                                    .ok_or_else(|| {
                                        error("round-precision must be between 0 and 64")
                                    })?,
                            );
                        }
                        ("uncertainty-mode", "compact" | "separate")
                            if !matches!(name, "ang" | "unit") =>
                        {
                            options.separate = value.trim() == "separate"
                        }
                        _ => {
                            return Err(error(format!("unsupported \\{name} option {key}={value}")))
                        }
                    },
                }
                let tail = tail.trim_start();
                if tail.is_empty() {
                    break;
                }
                rest = tail
                    .strip_prefix(',')
                    .filter(|tail| !tail.trim().is_empty())
                    .ok_or_else(|| error("invalid option separator"))?;
            }
        }
        if options.precision.is_some() && !options.round {
            return Err(error("round-precision requires round-mode=places"));
        }
        Ok(options)
    }
}

fn phrase(value: &str) -> Result<&str> {
    let value = value
        .strip_prefix(r"\text{")
        .and_then(|body| body.strip_suffix('}'))
        .unwrap_or(value);
    if value.is_empty()
        || !value
            .chars()
            .all(|ch| ch.is_alphabetic() || " ,.-–".contains(ch))
    {
        return Err(error("expected plain separator text"));
    }
    Ok(value)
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
    if options.round && uncertainty.is_some() {
        return Err(error("decimal rounding with uncertainty is unsupported"));
    }
    let mut output = formatted_decimal(base, options)?;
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
            output.push_str(&formatted_decimal(&amount, options)?);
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

fn formatted_decimal(input: &str, options: &MeasurementOptions) -> Result<String> {
    if !options.round && !options.group.unwrap_or(options.separator.is_some()) {
        return decimal(input, options.comma);
    }
    let validated = decimal(input, false)?;
    let magnitude = validated.strip_prefix(['+', '-']).unwrap_or(&validated);
    let sign = &validated[..validated.len() - magnitude.len()];
    let (whole, fraction) = magnitude.split_once('.').unwrap_or((magnitude, ""));
    let mut digits = whole.to_owned();
    let mut places = fraction.len();
    if options.round {
        places = options.precision.unwrap_or(2);
        digits.push_str(&fraction[..fraction.len().min(places)]);
        digits.extend(std::iter::repeat_n(
            '0',
            places.saturating_sub(fraction.len()),
        ));
        // Carry through the decimal point without a binary floating-point conversion.
        if fraction
            .as_bytes()
            .get(places)
            .is_some_and(|digit| *digit >= b'5')
        {
            let zeros = digits.len() - digits.trim_end_matches('9').len();
            digits.truncate(digits.len() - zeros);
            let next = digits.pop().map_or('1', |ch| char::from(ch as u8 + 1));
            digits.push(next);
            digits.extend(std::iter::repeat_n('0', zeros));
        }
    } else {
        digits.push_str(fraction);
    }
    let (whole, fraction) = digits.split_at(digits.len() - places);
    let mut output = String::new();
    if !options.round || digits.bytes().any(|digit| digit != b'0') {
        output.push_str(sign);
    }
    if options.group.unwrap_or(options.separator.is_some()) && whole.len() >= 5 {
        for (index, digit) in whole.char_indices() {
            if index > 0 && (whole.len() - index).is_multiple_of(3) {
                output.push_str(options.separator.unwrap_or(r"\,"));
            }
            output.push(digit);
        }
    } else {
        output.push_str(whole);
    }
    if places != 0 {
        output.push_str(if options.comma { "{,}" } else { "." });
        output.push_str(fraction);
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
