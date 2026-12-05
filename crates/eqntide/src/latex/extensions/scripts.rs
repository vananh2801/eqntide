//! Script-pair rewriting and prime normalization.

use super::*;

/// Rewrite script pairs and normalize prime nodes.
pub(super) fn rewrite_script_pairs(
    src: &str,
    marker: &str,
    nodes: &mut Vec<MathNode>,
) -> Result<String> {
    ScriptRewriter {
        src,
        pos: 0,
        marker,
        nodes,
    }
    .rewrite()
}

struct ScriptRewriter<'a> {
    src: &'a str,
    pos: usize,
    marker: &'a str,
    nodes: &'a mut Vec<MathNode>,
}

impl<'a> ScriptRewriter<'a> {
    fn peek_char(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while self.peek_char().is_some_and(char::is_whitespace) {
            self.next();
        }
    }

    fn read_command_name(&mut self) -> &'a str {
        debug_assert!(self.src[self.pos..].starts_with('\\'));
        self.next();
        let start = self.pos;
        while self.peek_char().is_some_and(|ch| ch.is_ascii_alphabetic()) {
            self.next();
        }
        if start == self.pos {
            self.next();
        }
        &self.src[start..self.pos]
    }

    fn read_braced(&mut self) -> Result<&'a str> {
        if self.next() != Some('{') {
            return Err(error("expected '{'"));
        }
        let begin = self.pos;
        let mut level = 1usize;
        while let Some(ch) = self.next() {
            match ch {
                '\\' => {
                    self.next();
                }
                '{' => level += 1,
                '}' => {
                    level -= 1;
                    if level == 0 {
                        return Ok(&self.src[begin..self.pos - 1]);
                    }
                }
                _ => {}
            }
        }
        Err(error("unclosed group"))
    }

    fn read_delim(&mut self) -> Result<&'a str> {
        let start = self.pos;
        self.skip_ws();
        if self.src[self.pos..].starts_with('\\') {
            self.read_command_name();
        } else if self.next().is_none() {
            return Err(error("missing delimiter"));
        }
        Ok(&self.src[start..self.pos])
    }

    fn read_tex_arg(&mut self) -> Result<String> {
        let ws_start = self.pos;
        self.skip_ws();
        let ws = &self.src[ws_start..self.pos];
        let atom = self
            .read_atom()?
            .ok_or_else(|| error("missing command argument"))?;
        Ok(format!("{ws}{atom}"))
    }

    fn read_left_right(&mut self, delim1: &str) -> Result<String> {
        let body_start = self.pos;
        let mut depth = 1usize;
        while self.pos < self.src.len() {
            if self.src[self.pos..].starts_with('\\') {
                let cmd_start = self.pos;
                let cmd = self.read_command_name();
                if matches!(cmd, "text" | "operatorname") {
                    self.skip_ws();
                    if self.peek_char() == Some('{') {
                        self.read_braced()?;
                    }
                } else if cmd == "left" {
                    depth += 1;
                } else if cmd == "right" {
                    depth -= 1;
                    if depth == 0 {
                        let body = &self.src[body_start..cmd_start];
                        let delim2 = self.read_delim()?;
                        let rewritten_body = rewrite_script_pairs(body, self.marker, self.nodes)?;
                        return Ok(format!("\\left{delim1}{rewritten_body}\\right{delim2}"));
                    }
                }
            } else {
                self.next();
            }
        }
        Err(error("unclosed \\left delimiter"))
    }

    fn read_begin_end(&mut self, env: &str) -> Result<String> {
        let body_start = self.pos;
        let mut level = 1usize;
        while self.pos < self.src.len() {
            if self.src[self.pos..].starts_with('\\') {
                let cmd_start = self.pos;
                let cmd = self.read_command_name();
                if matches!(cmd, "text" | "operatorname") {
                    self.skip_ws();
                    if self.peek_char() == Some('{') {
                        self.read_braced()?;
                    }
                } else if matches!(cmd, "begin" | "end") {
                    self.skip_ws();
                    if self.peek_char() == Some('{') {
                        let name = self.read_braced()?;
                        if name == env {
                            if cmd == "begin" {
                                level += 1;
                            } else {
                                level -= 1;
                                if level == 0 {
                                    let body = &self.src[body_start..cmd_start];
                                    let rewritten_body =
                                        rewrite_script_pairs(body, self.marker, self.nodes)?;
                                    return Ok(format!(
                                        "\\begin{{{env}}}{rewritten_body}\\end{{{env}}}"
                                    ));
                                }
                            }
                        }
                    }
                }
            } else {
                self.next();
            }
        }
        Err(error(format!("unclosed {env} environment")))
    }

    fn read_atom(&mut self) -> Result<Option<String>> {
        let Some(ch) = self.peek_char() else {
            return Ok(None);
        };
        if matches!(ch, '_' | '^' | '}' | '&') {
            return Ok(None);
        }
        if ch == '{' {
            let inner = self.read_braced()?;
            let rewritten = rewrite_script_pairs(inner, self.marker, self.nodes)?;
            return Ok(Some(format!("{{{rewritten}}}")));
        }
        if ch == '\\' {
            let start = self.pos;
            let cmd = self.read_command_name();
            let raw = &self.src[start..self.pos];
            return match cmd {
                "text" | "operatorname" => {
                    let ws_start = self.pos;
                    self.skip_ws();
                    let ws = &self.src[ws_start..self.pos];
                    if self.peek_char() == Some('{') {
                        let inner = self.read_braced()?;
                        Ok(Some(format!("{raw}{ws}{{{inner}}}")))
                    } else {
                        Ok(Some(format!("{raw}{ws}")))
                    }
                }
                "left" => {
                    let delim1 = self.read_delim()?;
                    Ok(Some(self.read_left_right(delim1)?))
                }
                "right" => {
                    let delim = self.read_delim()?;
                    Ok(Some(format!("{raw}{delim}")))
                }
                "begin" => {
                    let ws_start = self.pos;
                    self.skip_ws();
                    let ws = &self.src[ws_start..self.pos];
                    if self.peek_char() == Some('{') {
                        let env = self.read_braced()?;
                        let mut out = String::from(raw);
                        out.push_str(ws);
                        let body_and_end = self.read_begin_end(env)?;
                        if let Some(rest) = body_and_end.strip_prefix("\\begin") {
                            out.push_str(rest);
                            Ok(Some(out))
                        } else {
                            Ok(Some(body_and_end))
                        }
                    } else {
                        Ok(Some(format!("{raw}{ws}")))
                    }
                }
                "sqrt" => {
                    let mut out = String::from(raw);
                    let ws_pos = self.pos;
                    self.skip_ws();
                    if self.peek_char() == Some('[') {
                        out.push_str(&self.src[ws_pos..self.pos]);
                        self.next();
                        let deg_start = self.pos;
                        let mut brace_level = 0usize;
                        let mut found = false;
                        while let Some(next_ch) = self.next() {
                            match next_ch {
                                '\\' => {
                                    self.next();
                                }
                                '{' => brace_level += 1,
                                '}' => brace_level = brace_level.saturating_sub(1),
                                ']' if brace_level == 0 => {
                                    let deg = &self.src[deg_start..self.pos - 1];
                                    let rewritten_deg =
                                        rewrite_script_pairs(deg, self.marker, self.nodes)?;
                                    out.push('[');
                                    out.push_str(&rewritten_deg);
                                    out.push(']');
                                    found = true;
                                    break;
                                }
                                _ => {}
                            }
                        }
                        if !found {
                            return Err(error("unclosed root degree"));
                        }
                    } else {
                        self.pos = ws_pos;
                    }
                    out.push_str(&self.read_tex_arg()?);
                    Ok(Some(out))
                }
                "frac" | "binom" | "dbinom" | "tbinom" | "overset" | "underset" => {
                    let first = self.read_tex_arg()?;
                    let second = self.read_tex_arg()?;
                    Ok(Some(format!("{raw}{first}{second}")))
                }
                "mathrm" | "mathit" | "mathbf" | "mathbb" | "mathfrak" | "mathscr" | "mathsf"
                | "texttt" | "textit" | "textbf" | "bm" | "symbf" | "boldsymbol" | "underline"
                | "overline" | "slashed" => {
                    let arg = self.read_tex_arg()?;
                    Ok(Some(format!("{raw}{arg}")))
                }
                "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl" | "Biggr" => {
                    let delim = self.read_delim()?;
                    Ok(Some(format!("{raw}{delim}")))
                }
                _ => Ok(Some(raw.to_string())),
            };
        }
        if ch.is_ascii_digit() {
            let start = self.pos;
            let mut has_period = false;
            while let Some(next_ch) = self.peek_char() {
                if next_ch.is_ascii_digit() {
                    self.next();
                } else if next_ch == '.' && !has_period {
                    has_period = true;
                    self.next();
                } else {
                    break;
                }
            }
            return Ok(Some(self.src[start..self.pos].to_string()));
        }
        if self.src[self.pos..].starts_with(":=") {
            self.pos += 2;
            return Ok(Some(":=".to_string()));
        }
        self.next();
        Ok(Some(ch.to_string()))
    }

    fn rewrite(&mut self) -> Result<String> {
        let mut out = String::with_capacity(self.src.len());
        while self.pos < self.src.len() {
            let ws_start = self.pos;
            self.skip_ws();
            out.push_str(&self.src[ws_start..self.pos]);
            if self.pos >= self.src.len() {
                break;
            }
            let Some(mut atom) = self.read_atom()? else {
                let Some(ch) = self.next() else {
                    break;
                };
                out.push(ch);
                continue;
            };
            if atom != "'" {
                let save_prime = self.pos;
                self.skip_ws();
                let mut primes = 0usize;
                while self.peek_char() == Some('\'') {
                    self.next();
                    primes += 1;
                }
                if primes > 0 {
                    let after_prime = self.pos;
                    self.skip_ws();
                    if matches!(self.peek_char(), Some('_') | Some('^')) {
                        for _ in 0..primes {
                            atom.push('\'');
                        }
                        self.pos = after_prime;
                    } else {
                        self.pos = save_prime;
                    }
                } else {
                    self.pos = save_prime;
                }
            }
            loop {
                let save = self.pos;
                self.skip_ws();
                if let Some(op1) = self.peek_char().filter(|&ch| ch == '_' || ch == '^') {
                    self.next();
                    self.skip_ws();
                    let Some(arg1) = self.read_atom()? else {
                        self.pos = save;
                        break;
                    };
                    let after_arg1 = self.pos;
                    self.skip_ws();
                    if self
                        .peek_char()
                        .is_some_and(|ch| (op1 == '_' && ch == '^') || (op1 == '^' && ch == '_'))
                    {
                        self.next();
                        self.skip_ws();
                        if let Some(arg2) = self.read_atom()? {
                            let (sub_src, sup_src) = if op1 == '_' {
                                (arg1, arg2)
                            } else {
                                (arg2, arg1)
                            };
                            let base_node = parse_fragment(&atom, self.marker, self.nodes)?;
                            let sub_node = parse_fragment(&sub_src, self.marker, self.nodes)?;
                            let sup_node = parse_fragment(&sup_src, self.marker, self.nodes)?;
                            let msubsup = MathNode::with_children(
                                "msubsup",
                                vec![base_node, sub_node, sup_node],
                            );
                            let idx = self.nodes.len();
                            self.nodes.push(msubsup);
                            atom = format!("\\text{{{}{}}}", self.marker, encode_marker_index(idx));
                            continue;
                        }
                    }
                    self.pos = after_arg1;
                    atom = format!("{atom}{op1}{arg1}");
                    break;
                } else {
                    self.pos = save;
                    break;
                }
            }
            out.push_str(&atom);
        }
        Ok(out)
    }
}

// ── Native Macro Scanner ────────────────────────────────────────────────────

/// Rewrite script pairs and normalize prime nodes.
pub(super) fn flatten_prime_superscripts(node: &mut MathNode) {
    for child in &mut node.children {
        flatten_prime_superscripts(child);
    }
    let mut idx = 0;
    while idx + 1 < node.children.len() {
        let can_merge = node.children[idx].tag == "msup" && node.children[idx].children.len() == 2;
        if can_merge {
            if let (Some(left_count), Some(right_count)) = (
                prime_token_count(&node.children[idx].children[1]),
                prime_token_count(&node.children[idx + 1]),
            ) {
                let sum = left_count.saturating_add(right_count);
                if sum <= 3 {
                    node.children.remove(idx + 1);
                    node.children[idx].children[1] =
                        MathNode::leaf("mo", prime_glyph_for_count(sum));
                    continue;
                }
            }
        }
        idx += 1;
    }
    if node.tag == "msup" && node.children.len() == 2 {
        if let Some(outer_count) = prime_token_count(&node.children[1]) {
            let combined = if node.children[0].tag == "msup" && node.children[0].children.len() == 2
            {
                if let Some(inner_count) = prime_token_count(&node.children[0].children[1]) {
                    let sum = inner_count.saturating_add(outer_count);
                    if sum <= 3 {
                        let inner_base = node.children[0].children.remove(0);
                        node.children[0] = inner_base;
                        Some(sum)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else if outer_count <= 3 {
                Some(outer_count)
            } else {
                None
            };
            if let Some(total) = combined {
                node.children[1] = MathNode::leaf("mo", prime_glyph_for_count(total));
            }
        }
    }
}

fn prime_token_count(node: &MathNode) -> Option<u8> {
    if node.tag == "mo" && node.children.is_empty() {
        let mut total = 0u8;
        let text = node.text.trim();
        if text.is_empty() {
            return None;
        }
        for ch in text.chars() {
            let add = match ch {
                '\'' | '\u{2032}' => 1,
                '\u{2033}' => 2,
                '\u{2034}' => 3,
                _ => return None,
            };
            total = total.saturating_add(add);
        }
        return (total > 0).then_some(total);
    }
    if node.tag == "mrow" && !node.children.is_empty() {
        let mut total = 0u8;
        for child in &node.children {
            total = total.saturating_add(prime_token_count(child)?);
        }
        return (total > 0).then_some(total);
    }
    if node.tag == "msup" && node.children.len() == 2 {
        let base_count = prime_token_count(&node.children[0])?;
        let sup_count = prime_token_count(&node.children[1])?;
        return base_count.checked_add(sup_count);
    }
    None
}

fn prime_glyph_for_count(count: u8) -> &'static str {
    match count {
        1 => "\u{2032}",
        2 => "\u{2033}",
        _ => "\u{2034}",
    }
}
