//! Expand differential operators, vector notation and paired delimiters into ordinary math.

use super::{check_depth, error, Cursor, Scanner};
use crate::Result;

impl Scanner<'_> {
    /// Consume just the arguments of this operator.
    pub(super) fn operator(&mut self, name: &str) -> Result<Option<String>> {
        let result = match name {
            "vb" | "va" | "vu" | "bm" => {
                let style = if name == "bm" || self.consume_star() {
                    "boldsymbol"
                } else {
                    "mathbf"
                };
                let body = format!(r"\{style}{{{}}}", self.required(name)?);
                match name {
                    "va" => format!(r"\vec{{{body}}}"),
                    "vu" => format!(r"\hat{{{body}}}"),
                    _ => body,
                }
            }
            "vdot" => r"\boldsymbol{\cdot}".into(),
            "cross" => r"\boldsymbol{\times}".into(),
            "grad" | "curl" | "divergence" => {
                let op = match name {
                    "grad" => r"\nabla",
                    "curl" => r"\nabla\times",
                    _ => r"\nabla\cdot",
                };
                if self.follows('{') {
                    format!(r"{op}\left({}\right)", self.required(name)?)
                } else {
                    op.into()
                }
            }
            "quantity" => format!(r"\left({}\right)", self.parenthesized()?),
            "abs" => format!(r"\left|{}\right|", self.required(name)?),
            "norm" => format!(r"\left\Vert {}\right\Vert", self.required(name)?),
            "dv" | "pdv" | "dd" => self.differential(name)?,
            "bra" => format!(r"\left\langle {}\right|", self.required(name)?),
            "ket" => format!(r"\left|{}\right\rangle", self.required(name)?),
            "braket" | "Braket" => {
                let inner = self.required(name)?;
                if has_separator(inner)? {
                    if name == "braket" {
                        format!(r"\langle {inner}\rangle")
                    } else {
                        format!(r"\left\langle {inner}\right\rangle")
                    }
                } else if name == "braket" {
                    format!(
                        r"\left\langle {inner}|{}\right\rangle",
                        self.required(name)?
                    )
                } else {
                    return Err(error(r"\Braket requires a vertical separator"));
                }
            }
            "expval" => {
                let observable = self.required(name)?;
                let state = self.required(name)?;
                // Prevent exponential duplication of nested state expressions.
                if state.contains(r"\expval") {
                    return Err(error(r"nested \expval in a state is unsupported"));
                }
                format!(r"\left\langle {state}|{observable}|{state}\right\rangle")
            }
            "comm" => format!(
                r"\left[{},{}\right]",
                self.required(name)?,
                self.required(name)?
            ),
            _ => return Ok(None),
        };
        Ok(Some(result))
    }

    fn follows(&self, ch: char) -> bool {
        self.cursor.source[self.cursor.pos..]
            .trim_start()
            .starts_with(ch)
    }

    fn consume_star(&mut self) -> bool {
        if !self.follows('*') {
            return false;
        }
        self.cursor.whitespace();
        self.cursor.next();
        true
    }

    fn differential(&mut self, name: &str) -> Result<String> {
        let inline = name != "dd" && self.consume_star();
        let symbol = if name == "pdv" {
            r"\partial"
        } else {
            r"\mathrm{d}"
        };
        let power = if let Some((order, _)) = self.optional_bracket_argument_with_offset()? {
            if order.is_empty()
                || order.len() > 16
                || !order.bytes().all(|byte| byte.is_ascii_alphanumeric())
            {
                return Err(error(format!("invalid \\{name} order")));
            }
            format!("^{{{order}}}")
        } else {
            String::new()
        };
        if name == "dd" {
            let variable = if self.follows('{') {
                self.required(name)?
            } else {
                ""
            };
            return Ok(format!("{symbol}{power}{variable}"));
        }
        let first = self.required(name)?;
        let (function, variable) = if self.follows('{') {
            (first, self.required(name)?)
        } else {
            ("", first)
        };
        let (numerator, denominator) = if name == "pdv" && self.follows('{') {
            if !power.is_empty() {
                return Err(error("mixed partial already has order two"));
            }
            let last = self.required(name)?;
            (
                format!(r"\partial^{{2}} {function}"),
                format!(r"\partial {variable}\partial {last}"),
            )
        } else {
            (
                format!("{symbol}{power} {function}"),
                format!("{symbol} {variable}{power}"),
            )
        };
        if inline {
            Ok(format!("{numerator}/{denominator}"))
        } else {
            Ok(format!(r"\frac{{{numerator}}}{{{denominator}}}"))
        }
    }

    fn parenthesized(&mut self) -> Result<&str> {
        self.cursor.whitespace();
        if self.cursor.next() != Some('(') {
            return Err(error(r"expected \quantity(...)"));
        }
        let start = self.cursor.pos;
        let mut level = 1;
        while let Some(ch) = self.cursor.peek() {
            match ch {
                '\\' => {
                    self.cursor.command();
                }
                '{' => {
                    self.cursor
                        .read_braced(self.depth + level, "unclosed group")?;
                }
                '(' => {
                    level += 1;
                    check_depth(self.depth, level)?;
                    self.cursor.next();
                }
                ')' => {
                    level -= 1;
                    self.cursor.next();
                    if level == 0 {
                        let body = &self.cursor.source[start..self.cursor.pos - 1];
                        if body.trim().is_empty() {
                            return Err(error(r"empty \quantity"));
                        }
                        return Ok(body);
                    }
                }
                _ => {
                    self.cursor.next();
                }
            }
        }
        Err(error(r"unclosed \quantity"))
    }
}

fn has_separator(body: &str) -> Result<bool> {
    let mut cursor = Cursor::new(body);
    let mut count = 0;
    let mut start = 0;
    while let Some(ch) = cursor.peek() {
        match ch {
            '\\' => {
                cursor.command();
            }
            '{' => {
                cursor.read_braced(0, "unclosed state")?;
            }
            '|' => {
                if body[start..cursor.pos].trim().is_empty() {
                    return Err(error("empty Dirac operand"));
                }
                count += 1;
                cursor.next();
                start = cursor.pos;
            }
            _ => {
                cursor.next();
            }
        }
    }
    if body[start..].trim().is_empty() || count > 2 {
        return Err(error("invalid Dirac operands"));
    }
    Ok(count > 0)
}
