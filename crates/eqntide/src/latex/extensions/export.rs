//! Canonicalize equation commands without reformatting unrelated source scopes.

use super::{check_depth, Scanner, SpanOffset};
use crate::symbols::commands::canonical_command;
use crate::Result;

/// Expand complete control words only. Text, escaped characters and row breaks stay literal.
pub(crate) fn canonical_source(source: &str) -> Result<String> {
    rewrite(source, 0)
}

fn rewrite(source: &str, depth: usize) -> Result<String> {
    check_depth(depth, 0)?;
    let mut scanner = Scanner::new(source, SpanOffset::None, depth);
    let mut output = String::with_capacity(source.len());
    let mut copied = 0;
    while let Some(relative) = source[scanner.cursor.pos..].find('\\') {
        let start = scanner.cursor.pos + relative;
        scanner.cursor.pos = start;
        let name = scanner.cursor.command();
        let replacement = match name {
            "text" | "operatorname" => {
                scanner.argument()?;
                continue;
            }
            // These primary commands retain their spelling. Continue scanning their arguments.
            "dv" | "pdv" | "dd" | "expval" | "comm" => continue,
            "doubleoverline" | "doubleunderline" => {
                let command = &name["double".len()..];
                let body = rewrite(scanner.argument()?, depth + 1)?;
                format!(r"\{command}{{\{command}{{{body}}}}}")
            }
            "atopfrac" => {
                let top = rewrite(scanner.argument()?, depth + 1)?;
                let bottom = rewrite(scanner.argument()?, depth + 1)?;
                format!(r"{{{top} \atop {bottom}}}")
            }
            "xrightarrow" | "xleftarrow" => scanner.export_arrow(name)?,
            "degree" => r"^\circ".to_owned(),
            _ => {
                if let Some(expanded) = scanner.operator(name)? {
                    rewrite(&expanded, depth + 1)?
                } else {
                    let canonical = canonical_command(name);
                    if canonical == name {
                        continue;
                    }
                    format!(r"\{canonical}")
                }
            }
        };
        output.push_str(&source[copied..start]);
        output.push_str(&replacement);
        copied = scanner.cursor.pos;
        // A consumed closing brace may have separated a control word from a letter.
        if replacement.ends_with(|ch: char| ch.is_ascii_alphabetic())
            && source[copied..].starts_with(|ch: char| ch.is_ascii_alphabetic())
        {
            output.push(' ');
        }
    }
    output.push_str(&source[copied..]);
    Ok(output)
}

impl Scanner<'_> {
    fn export_arrow(&mut self, name: &str) -> Result<String> {
        let below = self
            .optional_bracket_argument_with_offset()?
            .filter(|(label, _)| !label.trim().is_empty());
        let above = self.argument()?;
        let mut arrow = format!(r"\{}", &name[1..]);
        if let Some((label, _)) = below {
            let label = rewrite(label, self.depth + 1)?;
            arrow = format!(r"\underset{{{label}}}{{{arrow}}}");
        }
        if !above.trim().is_empty() || below.is_none() {
            let label = rewrite(above, self.depth + 1)?;
            arrow = format!(r"\overset{{{label}}}{{{arrow}}}");
        }
        Ok(arrow)
    }
}

#[cfg(test)]
mod tests;
