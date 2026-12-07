//! Native LaTeX commands and recursive extension scanning.

use crate::{Error, MathNode, Result};
mod markers;
mod native;
mod scripts;
use markers::*;
use scripts::*;

const MAX_DEPTH: usize = 64;

/// Parse a trimmed LaTeX math body (without outer delimiters) into a [`MathNode`].
pub(super) fn parse(source: &str) -> Result<MathNode> {
    parse_at(source, 0)
}

fn parse_at(source: &str, depth: usize) -> Result<MathNode> {
    if depth > MAX_DEPTH {
        return Err(error("expression nesting exceeds 64 levels"));
    }
    let mut nesting = 0usize;
    let mut escaped = false;
    for ch in source.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '{' => {
                nesting += 1;
                if nesting + depth > MAX_DEPTH {
                    return Err(error("expression nesting exceeds 64 levels"));
                }
            }
            '}' => {
                nesting = nesting
                    .checked_sub(1)
                    .ok_or_else(|| error("unexpected closing brace"))?
            }
            _ => {}
        }
    }
    if nesting != 0 {
        return Err(error("unclosed group"));
    }

    let mut scanner = Scanner {
        source,
        pos: 0,
        depth,
        nodes: Vec::new(),
    };
    let mut output = String::new();
    // Pick a marker absent from user text rather than reserving a user-visible name.
    let mut marker = "EQNTIDENATIVE".to_string();
    while source.contains(&marker) {
        marker.push('X');
    }
    while scanner.pos < source.len() {
        if !source[scanner.pos..].starts_with('\\') {
            if source[scanner.pos..].starts_with('{') {
                if let Some(node) = scanner.try_braced_extension()? {
                    output.push_str(&format!(
                        "\\text{{{marker}{}}}",
                        encode_marker_index(scanner.nodes.len())
                    ));
                    scanner.nodes.push(node);
                    continue;
                }
            }
            if source[scanner.pos..].starts_with('^') && scanner.consume_degree_superscript() {
                output.push_str(&format!(
                    "\\text{{{marker}{}}}",
                    encode_marker_index(scanner.nodes.len())
                ));
                scanner.nodes.push(MathNode::leaf("mo", "°"));
                continue;
            }
            let Some(ch) = scanner.next() else {
                break;
            };
            if ch == '°' {
                output.push_str(&format!(
                    "\\text{{{marker}{}}}",
                    encode_marker_index(scanner.nodes.len())
                ));
                scanner.nodes.push(MathNode::leaf("mo", "°"));
            } else {
                output.push(ch);
            }
            continue;
        }
        let start = scanner.pos;
        let name = scanner.command();
        if matches!(name.as_str(), "left" | "right" | "middle") {
            scanner.whitespace();
            if source[scanner.pos..].starts_with('\\') {
                let delimiter_start = scanner.pos;
                let delimiter = scanner.command();
                // latex2mathml 0.2 accepts literal bars but lacks the common command names.
                if matches!(
                    delimiter.as_str(),
                    "Vert" | "lVert" | "rVert" | "vert" | "lvert" | "rvert"
                ) {
                    output.push_str(&source[start..delimiter_start]);
                    output.push_str(if delimiter.contains("Vert") {
                        r"\|"
                    } else {
                        "|"
                    });
                    continue;
                }
            } else if scanner.next().is_none() {
                return Err(error("missing delimiter"));
            }
            output.push_str(&source[start..scanner.pos]);
            continue;
        }
        if name == "operatorname" {
            scanner.argument()?;
            output.push_str(&source[start..scanner.pos]);
            continue;
        }
        if let Some(node) = scanner.native(&name)? {
            output.push_str(&format!(
                "\\text{{{marker}{}}}",
                encode_marker_index(scanner.nodes.len())
            ));
            scanner.nodes.push(node);
        } else {
            output.push_str(&source[start..scanner.pos]);
        }
    }
    let rewritten = rewrite_script_pairs(&output, &marker, &mut scanner.nodes, depth)?;
    let mut math = crate::latex::parse_standard(&rewritten)?;
    replace_markers(&mut math, &marker, &scanner.nodes);
    flatten_prime_superscripts(&mut math);
    Ok(math)
}

// ── Script-Pair Preprocessor ────────────────────────────────────────────────
struct Scanner<'a> {
    source: &'a str,
    pos: usize,
    depth: usize,
    nodes: Vec<MathNode>,
}

impl<'a> Scanner<'a> {
    fn next(&mut self) -> Option<char> {
        let ch = self.source[self.pos..].chars().next()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn whitespace(&mut self) {
        while self.source[self.pos..]
            .chars()
            .next()
            .is_some_and(char::is_whitespace)
        {
            self.next();
        }
    }

    fn consume_degree_superscript(&mut self) -> bool {
        let save = self.pos;
        if self.next() != Some('^') {
            self.pos = save;
            return false;
        }
        self.whitespace();
        if self.source[self.pos..].starts_with('{') {
            self.next();
            self.whitespace();
            if self.source[self.pos..].starts_with("\\circ")
                && command_end(self.source, self.pos + 5)
            {
                self.pos += 5;
                self.whitespace();
                if self.next() == Some('}') {
                    return true;
                }
            }
        } else if self.source[self.pos..].starts_with("\\circ")
            && command_end(self.source, self.pos + 5)
        {
            self.pos += 5;
            return true;
        }
        self.pos = save;
        false
    }

    fn try_braced_extension(&mut self) -> Result<Option<MathNode>> {
        let save = self.pos;
        let inner = self.argument()?;
        let trimmed = inner.trim_start();
        for (cmd, display) in [("\\displaystyle", "true"), ("\\textstyle", "false")] {
            if let Some(rest) = trimmed.strip_prefix(cmd) {
                if rest.is_empty()
                    || !rest
                        .chars()
                        .next()
                        .is_some_and(|ch| ch.is_ascii_alphabetic())
                {
                    let mut body = parse_at(rest, self.depth + 1)?;
                    let body = if body.children.len() == 1 {
                        body.children.remove(0)
                    } else {
                        body.tag = "mrow".into();
                        body.attrs.clear();
                        body
                    };
                    let mut style = MathNode::with_children("mstyle", vec![body]);
                    style.set_attr("displaystyle", display);
                    return Ok(Some(style));
                }
            }
        }
        if let Some((num_src, den_src)) = split_top_level_atop(inner) {
            let num = parse_fragment_at(num_src, self.depth + 1)?;
            let den = parse_fragment_at(den_src, self.depth + 1)?;
            let mut frac = MathNode::with_children("mfrac", vec![num, den]);
            frac.set_attr("linethickness", "0");
            return Ok(Some(frac));
        }
        self.pos = save;
        Ok(None)
    }

    fn command(&mut self) -> String {
        debug_assert!(self.source[self.pos..].starts_with('\\'));
        self.next();
        let start = self.pos;
        while self.source[self.pos..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            self.next();
        }
        if start == self.pos {
            self.next();
        }
        self.source[start..self.pos].to_string()
    }

    /// Return one argument without outer braces, preserving nested/escaped groups.
    fn argument(&mut self) -> Result<&'a str> {
        self.whitespace();
        let start = self.pos;
        if self.next() == Some('{') {
            let begin = self.pos;
            let mut level = 1usize;
            if self.depth + level > MAX_DEPTH {
                return Err(error("expression nesting exceeds 64 levels"));
            }
            while let Some(ch) = self.next() {
                match ch {
                    '\\' => {
                        self.next();
                    }
                    '{' => {
                        level += 1;
                        if self.depth + level > MAX_DEPTH {
                            return Err(error("expression nesting exceeds 64 levels"));
                        }
                    }
                    '}' => {
                        level -= 1;
                        if level == 0 {
                            return Ok(&self.source[begin..self.pos - 1]);
                        }
                    }
                    _ => {}
                }
            }
            Err(error("unclosed command argument"))
        } else {
            self.pos = start;
            if self.source[self.pos..].starts_with('\\') {
                self.command();
            } else if self.next().is_none() {
                return Err(error("missing command argument"));
            }
            Ok(&self.source[start..self.pos])
        }
    }

    fn optional_bracket_argument(&mut self) -> Result<Option<&'a str>> {
        let save = self.pos;
        self.whitespace();
        if !self.source[self.pos..].starts_with('[') {
            self.pos = save;
            return Ok(None);
        }
        self.next();
        let begin = self.pos;
        let mut brace_level = 0usize;
        while let Some(ch) = self.next() {
            match ch {
                '\\' => {
                    self.next();
                }
                '{' => {
                    brace_level += 1;
                    if self.depth + brace_level > MAX_DEPTH {
                        return Err(error("expression nesting exceeds 64 levels"));
                    }
                }
                '}' => brace_level = brace_level.saturating_sub(1),
                ']' if brace_level == 0 => {
                    return Ok(Some(&self.source[begin..self.pos - 1]));
                }
                _ => {}
            }
        }
        Err(error("unclosed optional bracket argument"))
    }

    fn math_argument(&mut self) -> Result<MathNode> {
        let arg = self.argument()?;
        let mut math = parse_at(arg, self.depth + 1)?;
        if math.children.len() == 1 {
            Ok(math.children.remove(0))
        } else {
            math.tag = "mrow".into();
            math.attrs.clear();
            Ok(math)
        }
    }

    fn prescript_argument(&mut self) -> Result<MathNode> {
        let arg = self.argument()?;
        if arg.trim().is_empty() {
            return Ok(MathNode::new("none"));
        }
        let mut math = parse_at(arg, self.depth + 1)?;
        if math.children.len() == 1 {
            Ok(math.children.remove(0))
        } else {
            math.tag = "mrow".into();
            math.attrs.clear();
            Ok(math)
        }
    }

    fn environment_body(&mut self, environment: &str) -> Result<&'a str> {
        let start = self.pos;
        let mut level = 1usize;
        if self.depth + level > MAX_DEPTH {
            return Err(error("expression nesting exceeds 64 levels"));
        }
        while self.pos < self.source.len() {
            if self.source[self.pos..].starts_with('\\') {
                let command_start = self.pos;
                let command = self.command();
                if matches!(command.as_str(), "begin" | "end") {
                    let name = self.argument()?;
                    if name == environment {
                        if command == "begin" {
                            level += 1;
                            if self.depth + level > MAX_DEPTH {
                                return Err(error("expression nesting exceeds 64 levels"));
                            }
                        } else {
                            level -= 1;
                            if level == 0 {
                                return Ok(&self.source[start..command_start]);
                            }
                        }
                    }
                }
            } else {
                self.next();
            }
        }
        Err(error(format!("unclosed {environment} environment")))
    }
}

fn parse_fragment_at(arg: &str, depth: usize) -> Result<MathNode> {
    let mut math = parse_at(arg, depth)?;
    if math.children.len() == 1 {
        Ok(math.children.remove(0))
    } else {
        math.tag = "mrow".into();
        math.attrs.clear();
        Ok(math)
    }
}

fn error(message: impl Into<String>) -> Error {
    Error::Xml(format!("LaTeX parsing error: {}", message.into()))
}
