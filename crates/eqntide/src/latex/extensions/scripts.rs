//! Script-pair rewriting and prime normalization.

use crate::latex::validation::{command_arguments, CommandArguments};
use crate::mathml::{prime_glyph_for_count, prime_token_count};

use super::*;

/// Rewrite script pairs and normalize prime nodes.
pub(super) fn rewrite_script_pairs(
    src: &str,
    marker: &str,
    nodes: &mut Vec<NativeEntry>,
    depth: usize,
) -> Result<String> {
    check_depth(depth, 0)?;
    ScriptRewriter {
        cursor: Cursor::new(src),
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

/// Merge complementary scripts after prime folding has consumed adjacent prime tokens.
pub(super) fn combine_script_pairs(node: &mut MathNode, scope: &mut ScopeNode) {
    for (child, child_scope) in node.children.iter_mut().zip(&mut scope.children) {
        combine_script_pairs(child, child_scope);
    }
    if let Some(merge) = node.combine_scripts() {
        merge.apply(
            &mut scope.children,
            |child| child.children,
            ScopeNode::default,
        );
    }
    if let Some(prime) = node.normalize_derivative() {
        prime.apply(
            &mut scope.children,
            ScopeNode::with_children,
            ScopeNode::default(),
            ScopeNode::default,
        );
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
    cursor: Cursor<'a>,
    marker: &'a str,
    nodes: &'a mut Vec<NativeEntry>,
    depth: usize,
}

impl<'a> ScriptRewriter<'a> {
    fn with_nested<T>(&mut self, action: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        check_depth(self.depth, 1)?;
        self.depth += 1;
        let result = action(self);
        self.depth -= 1;
        result
    }

    fn read_delim(&mut self) -> Result<&'a str> {
        let start = self.cursor.pos;
        self.cursor.whitespace();
        self.cursor.read_delimiter()?;
        Ok(&self.cursor.source[start..self.cursor.pos])
    }

    fn read_tex_arg(&mut self) -> Result<String> {
        let ws_start = self.cursor.pos;
        self.cursor.whitespace();
        let ws = &self.cursor.source[ws_start..self.cursor.pos];
        let atom = if self.cursor.peek() == Some('{') {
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
        let Some(ch) = self.cursor.peek() else {
            return Ok(None);
        };
        if matches!(ch, '_' | '^' | '}' | '&') {
            return Ok(None);
        }
        if ch == '{' {
            self.cursor.next();
            let rewritten =
                self.with_nested(|rewriter| rewriter.rewrite_until(StopCondition::CloseBrace))?;
            return Ok(Some(format!("{{{rewritten}}}")));
        }
        if ch == '\\' {
            let start = self.cursor.pos;
            let cmd = self.cursor.command();
            let raw = &self.cursor.source[start..self.cursor.pos];
            return match cmd {
                "text" | "operatorname" => {
                    let ws_start = self.cursor.pos;
                    self.cursor.whitespace();
                    let ws = &self.cursor.source[ws_start..self.cursor.pos];
                    if self.cursor.peek() == Some('{') {
                        let inner = self.cursor.read_braced(self.depth, "unclosed group")?.0;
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
                    let ws_start = self.cursor.pos;
                    self.cursor.whitespace();
                    let ws = &self.cursor.source[ws_start..self.cursor.pos];
                    if self.cursor.peek() == Some('{') {
                        let env = self.cursor.read_braced(self.depth, "unclosed group")?.0;
                        let body = self.read_begin_end(env)?;
                        Ok(Some(format!("{raw}{ws}{{{env}}}{body}\\end{{{env}}}")))
                    } else {
                        Ok(Some(format!("{raw}{ws}")))
                    }
                }
                "sqrt" => {
                    let mut out = String::from(raw);
                    let ws_pos = self.cursor.pos;
                    self.cursor.whitespace();
                    if self.cursor.peek() == Some('[') {
                        out.push_str(&self.cursor.source[ws_pos..self.cursor.pos]);
                        self.cursor.next();
                        let rewritten_deg = self.with_nested(|rewriter| {
                            rewriter.rewrite_until(StopCondition::CloseBracket)
                        })?;
                        out.push('[');
                        out.push_str(&rewritten_deg);
                        out.push(']');
                    } else {
                        self.cursor.pos = ws_pos;
                    }
                    out.push_str(&self.read_tex_arg()?);
                    Ok(Some(out))
                }
                "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl" | "Biggr" => {
                    let delim = self.read_delim()?;
                    Ok(Some(format!("{raw}{delim}")))
                }
                _ => {
                    let arity = match command_arguments(cmd) {
                        CommandArguments::MathIfBraced(arity) => arity,
                        CommandArguments::Math | CommandArguments::Alphabet(_) => 1,
                        _ => 0,
                    };
                    let mut rewritten = raw.to_string();
                    for _ in 0..arity {
                        rewritten.push_str(&self.read_tex_arg()?);
                    }
                    Ok(Some(rewritten))
                }
            };
        }
        if ch.is_ascii_digit() {
            let start = self.cursor.pos;
            let mut has_period = false;
            while let Some(next_ch) = self.cursor.peek() {
                if next_ch.is_ascii_digit() {
                    self.cursor.next();
                } else if next_ch == '.' && !has_period {
                    has_period = true;
                    self.cursor.next();
                } else {
                    break;
                }
            }
            return Ok(Some(self.cursor.source[start..self.cursor.pos].to_string()));
        }
        if self.cursor.source[self.cursor.pos..].starts_with(":=") {
            self.cursor.pos += 2;
            return Ok(Some(":=".to_string()));
        }
        self.cursor.next();
        Ok(Some(ch.to_string()))
    }

    fn rewrite_until(&mut self, stop: StopCondition<'_>) -> Result<String> {
        let mut out = String::new();
        let mut trailing_script_chain = 0usize;
        let mut pending_script_op = false;
        loop {
            let ws_start = self.cursor.pos;
            self.cursor.whitespace();
            out.push_str(&self.cursor.source[ws_start..self.cursor.pos]);
            if self.cursor.pos >= self.cursor.source.len() {
                return match stop {
                    StopCondition::Eof => Ok(out),
                    StopCondition::CloseBrace => Err(error("unclosed group")),
                    StopCondition::RightDelim => Err(error("unclosed \\left delimiter")),
                    StopCondition::EndEnv(env) => Err(error(format!("unclosed {env} environment"))),
                    StopCondition::CloseBracket => Err(error("unclosed root degree")),
                };
            }
            match stop {
                StopCondition::CloseBrace if self.cursor.peek() == Some('}') => {
                    self.cursor.next();
                    return Ok(out);
                }
                StopCondition::CloseBracket if self.cursor.peek() == Some(']') => {
                    self.cursor.next();
                    return Ok(out);
                }
                StopCondition::RightDelim if self.cursor.peek_command() == Some("right") => {
                    self.cursor.command();
                    return Ok(out);
                }
                StopCondition::EndEnv(expected_env)
                    if self.cursor.peek_command() == Some("end") =>
                {
                    let save = self.cursor.pos;
                    self.cursor.command();
                    self.cursor.whitespace();
                    if self.cursor.peek() == Some('{') {
                        let name = self.cursor.read_braced(self.depth, "unclosed group")?.0;
                        if name == expected_env {
                            return Ok(out);
                        }
                    }
                    self.cursor.pos = save;
                }
                _ => {}
            }
            let script_carry = if pending_script_op {
                trailing_script_chain.saturating_sub(1)
            } else {
                0
            };
            let Some(mut atom) = self.read_atom_with_extra_depth(script_carry)? else {
                let Some(ch) = self.cursor.next() else {
                    break;
                };
                if matches!(ch, '^' | '_') {
                    trailing_script_chain += 1;
                    check_depth(self.depth, trailing_script_chain)?;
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
                let save_prime = self.cursor.pos;
                self.cursor.whitespace();
                let mut primes = 0usize;
                while self.cursor.peek() == Some('\'') {
                    self.cursor.next();
                    primes += 1;
                }
                if primes > 0 {
                    let after_prime = self.cursor.pos;
                    self.cursor.whitespace();
                    if matches!(self.cursor.peek(), Some('_') | Some('^')) {
                        for _ in 0..primes {
                            atom.push('\'');
                        }
                        atom = format!("{{{atom}}}");
                        self.cursor.pos = after_prime;
                    } else {
                        self.cursor.pos = save_prime;
                    }
                } else {
                    self.cursor.pos = save_prime;
                }
            }
            loop {
                let save = self.cursor.pos;
                self.cursor.whitespace();
                if let Some(op1) = self.cursor.peek().filter(|&ch| ch == '_' || ch == '^') {
                    self.cursor.next();
                    self.cursor.whitespace();
                    let Some(arg1) = self.read_atom_with_extra_depth(trailing_script_chain)? else {
                        self.cursor.pos = save;
                        break;
                    };
                    trailing_script_chain += 1;
                    check_depth(self.depth, trailing_script_chain)?;
                    let after_arg1 = self.cursor.pos;
                    self.cursor.whitespace();
                    // A trailing apostrophe belongs to the base, outside the subscript argument.
                    if op1 == '_' && self.cursor.peek() == Some('\'') {
                        while self.cursor.peek() == Some('\'') {
                            self.cursor.next();
                            atom.push('\'');
                        }
                        atom = format!("{{{atom}}}_{{{arg1}}}");
                        break;
                    }
                    if self
                        .cursor
                        .peek()
                        .is_some_and(|ch| (op1 == '_' && ch == '^') || (op1 == '^' && ch == '_'))
                    {
                        self.cursor.next();
                        self.cursor.whitespace();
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
                    self.cursor.pos = after_arg1;
                    atom = format!("{atom}{op1}{arg1}");
                    break;
                } else {
                    self.cursor.pos = save;
                    break;
                }
            }
            out.push_str(&atom);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_rewriter_leaves_style_declarations_without_arguments() {
        for source in [r"\displaystyle", r"{\textstyle}", r"{\displaystyle} x"] {
            let mut nodes = Vec::new();
            assert_eq!(
                rewrite_script_pairs(source, "eqntide-marker", &mut nodes, 0).unwrap(),
                source,
            );
        }
    }
}
