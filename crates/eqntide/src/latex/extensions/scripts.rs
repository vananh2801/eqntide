//! Script-pair rewriting and prime normalization.

use super::*;

/// Rewrite script pairs and normalize prime nodes.
pub(super) fn rewrite_script_pairs(
    src: &str,
    marker: &str,
    nodes: &mut Vec<NativeEntry>,
    depth: usize,
) -> Result<String> {
    if depth > MAX_DEPTH {
        return Err(error("expression nesting exceeds 64 levels"));
    }
    ScriptRewriter {
        src,
        pos: 0,
        marker,
        nodes,
        depth,
    }
    .rewrite_until(StopCondition::Eof)
}

/// Normalize consecutive and nested prime superscripts into single prime glyphs.
pub(super) fn flatten_prime_superscripts(node: &mut MathNode, scope: &mut ScopeNode) {
    for (child, child_scope) in node.children.iter_mut().zip(scope.children.iter_mut()) {
        flatten_prime_superscripts(child, child_scope);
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
                    scope.children.remove(idx + 1);
                    node.children[idx].children[1] =
                        MathNode::leaf("mo", prime_glyph_for_count(sum));
                    scope.children[idx].children[1] =
                        ScopeNode::blank(&node.children[idx].children[1]);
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
                        let inner_scope = scope.children[0].children.remove(0);
                        scope.children[0] = inner_scope;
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
                scope.children[1] = ScopeNode::blank(&node.children[1]);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopCondition<'a> {
    Eof,
    CloseBrace,
    RightDelim,
    EndEnv(&'a str),
    CloseBracket,
}

struct ScriptRewriter<'a> {
    src: &'a str,
    pos: usize,
    marker: &'a str,
    nodes: &'a mut Vec<NativeEntry>,
    depth: usize,
}

impl<'a> ScriptRewriter<'a> {
    fn peek_char(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_command(&self) -> Option<&'a str> {
        if !self.src[self.pos..].starts_with('\\') {
            return None;
        }
        let start = self.pos + 1;
        let mut end = start;
        for ch in self.src[start..].chars() {
            if ch.is_ascii_alphabetic() {
                end += ch.len_utf8();
            } else {
                break;
            }
        }
        if end == start {
            let ch = self.src[start..].chars().next()?;
            end += ch.len_utf8();
        }
        Some(&self.src[start..end])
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

    fn with_nested<T>(&mut self, action: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= MAX_DEPTH {
            return Err(error("expression nesting exceeds 64 levels"));
        }
        self.depth += 1;
        let result = action(self);
        self.depth -= 1;
        result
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
        let atom = if self.peek_char() == Some('{') {
            self.read_atom()?
        } else {
            self.with_nested(|rewriter| rewriter.read_atom())?
        }
        .ok_or_else(|| error("missing command argument"))?;
        Ok(format!("{ws}{atom}"))
    }

    fn read_left_right(&mut self, delim1: &str) -> Result<String> {
        let body =
            self.with_nested(|rewriter| rewriter.rewrite_until(StopCondition::RightDelim))?;
        let delim2 = self.read_delim()?;
        Ok(format!("\\left{delim1}{body}\\right{delim2}"))
    }

    fn read_begin_end(&mut self, env: &str) -> Result<String> {
        self.with_nested(|rewriter| rewriter.rewrite_until(StopCondition::EndEnv(env)))
    }

    fn read_atom_with_extra_depth(&mut self, extra_depth: usize) -> Result<Option<String>> {
        self.depth += extra_depth;
        let result = self.read_atom();
        self.depth -= extra_depth;
        result
    }

    fn read_atom(&mut self) -> Result<Option<String>> {
        let Some(ch) = self.peek_char() else {
            return Ok(None);
        };
        if matches!(ch, '_' | '^' | '}' | '&') {
            return Ok(None);
        }
        if ch == '{' {
            self.next();
            let rewritten =
                self.with_nested(|rewriter| rewriter.rewrite_until(StopCondition::CloseBrace))?;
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
                        let body = self.read_begin_end(env)?;
                        Ok(Some(format!("{raw}{ws}{{{env}}}{body}\\end{{{env}}}")))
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
                        let rewritten_deg = self.with_nested(|rewriter| {
                            rewriter.rewrite_until(StopCondition::CloseBracket)
                        })?;
                        out.push('[');
                        out.push_str(&rewritten_deg);
                        out.push(']');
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

    fn rewrite_until(&mut self, stop: StopCondition<'_>) -> Result<String> {
        let mut out = String::new();
        let mut trailing_script_chain = 0usize;
        let mut pending_script_op = false;
        loop {
            let ws_start = self.pos;
            self.skip_ws();
            out.push_str(&self.src[ws_start..self.pos]);
            if self.pos >= self.src.len() {
                return match stop {
                    StopCondition::Eof => Ok(out),
                    StopCondition::CloseBrace => Err(error("unclosed group")),
                    StopCondition::RightDelim => Err(error("unclosed \\left delimiter")),
                    StopCondition::EndEnv(env) => Err(error(format!("unclosed {env} environment"))),
                    StopCondition::CloseBracket => Err(error("unclosed root degree")),
                };
            }
            match stop {
                StopCondition::CloseBrace if self.peek_char() == Some('}') => {
                    self.next();
                    return Ok(out);
                }
                StopCondition::CloseBracket if self.peek_char() == Some(']') => {
                    self.next();
                    return Ok(out);
                }
                StopCondition::RightDelim if self.peek_command() == Some("right") => {
                    self.read_command_name();
                    return Ok(out);
                }
                StopCondition::EndEnv(expected_env) if self.peek_command() == Some("end") => {
                    let save = self.pos;
                    self.read_command_name();
                    self.skip_ws();
                    if self.peek_char() == Some('{') {
                        let name = self.read_braced()?;
                        if name == expected_env {
                            return Ok(out);
                        }
                    }
                    self.pos = save;
                }
                _ => {}
            }
            let script_carry = if pending_script_op {
                trailing_script_chain.saturating_sub(1)
            } else {
                0
            };
            let Some(mut atom) = self.read_atom_with_extra_depth(script_carry)? else {
                let Some(ch) = self.next() else {
                    break;
                };
                if matches!(ch, '^' | '_') {
                    trailing_script_chain += 1;
                    if self.depth + trailing_script_chain > MAX_DEPTH {
                        return Err(error("expression nesting exceeds 64 levels"));
                    }
                    pending_script_op = true;
                } else {
                    trailing_script_chain = 0;
                    pending_script_op = false;
                }
                out.push(ch);
                continue;
            };
            if pending_script_op {
                pending_script_op = false;
            } else {
                trailing_script_chain = 0;
            }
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
                    let Some(arg1) = self.read_atom_with_extra_depth(trailing_script_chain)? else {
                        self.pos = save;
                        break;
                    };
                    trailing_script_chain += 1;
                    if self.depth + trailing_script_chain > MAX_DEPTH {
                        return Err(error("expression nesting exceeds 64 levels"));
                    }
                    let after_arg1 = self.pos;
                    self.skip_ws();
                    if self
                        .peek_char()
                        .is_some_and(|ch| (op1 == '_' && ch == '^') || (op1 == '^' && ch == '_'))
                    {
                        self.next();
                        self.skip_ws();
                        if let Some(arg2) =
                            self.read_atom_with_extra_depth(trailing_script_chain - 1)?
                        {
                            let (sub_src, sup_src) = if op1 == '_' {
                                (arg1, arg2)
                            } else {
                                (arg2, arg1)
                            };
                            let base_entry = parse_fragment(&atom, self.marker, self.nodes)?;
                            let sub_entry = parse_fragment(&sub_src, self.marker, self.nodes)?;
                            let sup_entry = parse_fragment(&sup_src, self.marker, self.nodes)?;
                            let msubsup = MathNode::with_children(
                                "msubsup",
                                vec![base_entry.math, sub_entry.math, sup_entry.math],
                            );
                            let msubsup_scope = ScopeNode {
                                span: None,
                                self_contained: false,
                                is_style_command: false,
                                block_self_contained: false,
                                children: vec![base_entry.scope, sub_entry.scope, sup_entry.scope],
                            };
                            let idx = self.nodes.len();
                            self.nodes.push(NativeEntry {
                                math: msubsup,
                                scope: msubsup_scope,
                            });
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
