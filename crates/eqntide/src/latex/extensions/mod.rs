//! Native LaTeX commands and recursive extension scanning.

use crate::latex::LatexScope;
use crate::{MathNode, Result};
mod export;
mod markers;
mod measurement;
mod native;
mod nuclear;
mod operators;
mod scan;
mod scripts;
mod units;
pub(crate) use export::canonical_source;
use markers::*;
use scan::{check_depth, error, Cursor};
use scripts::*;

/// Whether a single scoped command expands to a tree without its original command name.
pub fn is_command_expansion(snippet: &str) -> bool {
    Cursor::new(snippet)
        .peek_command()
        .is_some_and(|name| !crate::catalog::package_signatures(name).is_empty())
}

/// Tree-aligned source span and style-containment metadata for an extension AST node.
#[derive(Clone, Debug, Default)]
pub(super) struct ScopeNode {
    /// UTF-8 byte span `(start, end)` in the clean root LaTeX string, if mapped.
    pub(super) span: Option<(usize, usize)>,
    /// True when this node's source span can be emitted standalone without outer context.
    pub(super) self_contained: bool,
    /// True when an enclosing style command should not downgrade this node's own style scope.
    pub(super) is_style_command: bool,
    /// True when syntax can leak onto appended siblings (e.g. unbraced `\displaystyle` or `\sum\nolimits`).
    pub(super) block_self_contained: bool,
    /// Child scope nodes matching `MathNode::children` in index order.
    pub(super) children: Vec<ScopeNode>,
}

impl ScopeNode {
    /// Creates an unscoped [`ScopeNode`] skeleton mirroring `node`'s child structure.
    pub(super) fn blank(node: &MathNode) -> Self {
        Self {
            span: None,
            self_contained: false,
            is_style_command: false,
            block_self_contained: false,
            children: node.children.iter().map(Self::blank).collect(),
        }
    }

    /// Creates an unscoped container [`ScopeNode`] wrapping `children`.
    pub(super) fn with_children(children: Vec<ScopeNode>) -> Self {
        Self {
            span: None,
            self_contained: false,
            is_style_command: false,
            block_self_contained: false,
            children,
        }
    }
}

/// Parsed [`MathNode`] paired with its parallel [`ScopeNode`] tree.
#[derive(Clone, Debug)]
pub(super) struct NativeEntry {
    /// Parsed MathML node.
    pub(super) math: MathNode,
    /// Parallel scope metadata aligned with `math`.
    pub(super) scope: ScopeNode,
}

impl NativeEntry {
    /// Wraps `math` with a blank [`ScopeNode`] tree.
    pub(super) fn unscoped(math: MathNode) -> Self {
        let scope = ScopeNode::blank(&math);
        Self { math, scope }
    }
}

/// Maps local byte offsets within a parsed sub-slice back to the clean root LaTeX string.
#[derive(Clone, Copy, Debug)]
pub(super) enum SpanOffset {
    /// Local offset `0` starts at the given byte offset in the root string.
    Direct(usize),
    /// Maps only the slice `[local_start .. local_start + local_len]` (e.g. synthesized matrix body).
    OffsetSlice {
        local_start: usize,
        local_len: usize,
        root_start: usize,
    },
    /// Span tracking disabled (used by [`parse`] when scopes are not requested).
    None,
}

impl SpanOffset {
    fn resolve(self, local_pos: usize) -> Option<usize> {
        match self {
            Self::Direct(base) => Some(base + local_pos),
            Self::OffsetSlice {
                local_start,
                local_len,
                root_start,
            } if local_pos >= local_start && local_pos <= local_start + local_len => {
                Some(root_start + (local_pos - local_start))
            }
            _ => None,
        }
    }

    fn sub(self, local_start: usize, local_len: usize) -> Self {
        match self {
            Self::Direct(base) => Self::Direct(base + local_start),
            Self::OffsetSlice {
                local_start: ls,
                local_len: ll,
                root_start,
            } if local_start >= ls && local_start + local_len <= ls + ll => {
                Self::Direct(root_start + (local_start - ls))
            }
            _ => Self::None,
        }
    }
}

/// Parse a trimmed LaTeX math body (without outer delimiters) into a [`MathNode`].
pub(super) fn parse(source: &str) -> Result<MathNode> {
    parse_at(source, SpanOffset::None, 0).map(|entry| entry.math)
}

/// Parse a trimmed LaTeX math body while extracting explicit self-contained source scopes.
pub(super) fn parse_with_scopes(source: &str) -> Result<(MathNode, Vec<LatexScope>)> {
    let entry = parse_at(source, SpanOffset::Direct(0), 0)?;
    let mut scopes = Vec::new();
    let mut path = Vec::new();
    collect_scopes(&entry.scope, &mut path, &mut scopes);
    Ok((entry.math, scopes))
}

// ── Script-Pair Preprocessor ────────────────────────────────────────────────
struct Scanner<'a> {
    cursor: Cursor<'a>,
    span_offset: SpanOffset,
    depth: usize,
    nodes: Vec<NativeEntry>,
    expects_argument: bool,
    bracket_arg_stack: Vec<bool>,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str, span_offset: SpanOffset, depth: usize) -> Self {
        Self {
            cursor: Cursor::new(source),
            span_offset,
            depth,
            nodes: Vec::new(),
            expects_argument: false,
            bracket_arg_stack: Vec::new(),
        }
    }

    fn span(&self, start: usize, end: usize) -> Option<(usize, usize)> {
        let root_start = self.span_offset.resolve(start)?;
        let root_end = self.span_offset.resolve(end)?;
        (root_start <= root_end).then_some((root_start, root_end))
    }

    fn child_offset(&self, local_start: usize, local_len: usize) -> SpanOffset {
        self.span_offset.sub(local_start, local_len)
    }

    fn matrix_body_offset(&self, body_start: usize, body_len: usize) -> SpanOffset {
        match self.span_offset.resolve(body_start) {
            Some(root_start) => SpanOffset::OffsetSlice {
                local_start: "\\begin{matrix}".len(),
                local_len: body_len,
                root_start,
            },
            None => SpanOffset::None,
        }
    }
    fn consume_degree_superscript(&mut self) -> bool {
        let save = self.cursor.pos;
        if self.cursor.next() != Some('^') {
            self.cursor.pos = save;
            return false;
        }
        self.cursor.whitespace();
        if self.cursor.source[self.cursor.pos..].starts_with('{') {
            self.cursor.next();
            self.cursor.whitespace();
            if self.cursor.source[self.cursor.pos..].starts_with("\\circ")
                && command_end(self.cursor.source, self.cursor.pos + 5)
            {
                self.cursor.pos += 5;
                self.cursor.whitespace();
                if self.cursor.next() == Some('}') {
                    return true;
                }
            }
        } else if self.cursor.source[self.cursor.pos..].starts_with("\\circ")
            && command_end(self.cursor.source, self.cursor.pos + 5)
        {
            self.cursor.pos += 5;
            return true;
        }
        self.cursor.pos = save;
        false
    }

    fn try_braced_extension(&mut self) -> Result<Option<NativeEntry>> {
        let save = self.cursor.pos;
        let (inner, inner_offset) = self.argument_with_offset()?;
        if inner.is_empty() && !self.expects_argument {
            if let Some(entry) = self.isotope_scripts()? {
                return Ok(Some(entry));
            }
        }
        let trimmed = inner.trim_start();
        let trim_shift = inner.len() - trimmed.len();
        for (cmd, display) in [("\\displaystyle", "true"), ("\\textstyle", "false")] {
            if let Some(rest) = trimmed.strip_prefix(cmd) {
                if rest.is_empty()
                    || !rest
                        .chars()
                        .next()
                        .is_some_and(|ch| ch.is_ascii_alphabetic())
                {
                    let rest_offset = inner_offset + trim_shift + cmd.len();
                    let mut body = parse_at(
                        rest,
                        self.child_offset(rest_offset, rest.len()),
                        self.depth + 1,
                    )?;
                    let body = if body.math.children.len() == 1 {
                        NativeEntry {
                            math: body.math.children.remove(0),
                            scope: body.scope.children.remove(0),
                        }
                    } else {
                        body.math.tag = "mrow".into();
                        body.math.attrs.clear();
                        body
                    };
                    let mut style = MathNode::with_children("mstyle", vec![body.math]);
                    style.set_attr("displaystyle", display);
                    return Ok(Some(NativeEntry {
                        math: style,
                        scope: ScopeNode::with_children(vec![body.scope]),
                    }));
                }
            }
        }
        if let Some((num_src, den_src, den_shift)) = split_top_level_atop(inner) {
            let num = parse_fragment_at(
                num_src,
                self.child_offset(inner_offset, num_src.len()),
                self.depth + 1,
            )?;
            let den = parse_fragment_at(
                den_src,
                self.child_offset(inner_offset + den_shift, den_src.len()),
                self.depth + 1,
            )?;
            let mut frac = MathNode::with_children("mfrac", vec![num.math, den.math]);
            frac.set_attr("linethickness", "0");
            return Ok(Some(NativeEntry {
                math: frac,
                scope: ScopeNode::with_children(vec![num.scope, den.scope]),
            }));
        }
        if !self.expects_argument {
            if let Ok(mut body) = parse_fragment_at(
                inner,
                self.child_offset(inner_offset, inner.len()),
                self.depth + 1,
            ) {
                if body.math.is_non_ordinary_single_mo() {
                    body.math.make_ordinary_mo();
                    return Ok(Some(body));
                }
            }
        }
        self.cursor.pos = save;
        Ok(None)
    }

    /// Read a bounded, non-empty braced argument.
    fn required(&mut self, name: &str) -> Result<&'a str> {
        self.cursor.whitespace();
        if self.cursor.peek() != Some('{') {
            return Err(error(format!("\\{name} requires a braced argument")));
        }
        let body = self.argument()?.trim();
        if body.is_empty() || body.len() > 4096 {
            return Err(error(format!(
                "\\{name} needs a non-empty argument of at most 4096 bytes"
            )));
        }
        Ok(body)
    }

    /// Return one argument without outer braces, preserving nested/escaped groups.
    fn argument(&mut self) -> Result<&'a str> {
        self.argument_with_offset().map(|(arg, _)| arg)
    }

    fn argument_with_offset(&mut self) -> Result<(&'a str, usize)> {
        self.cursor.whitespace();
        let start = self.cursor.pos;
        if self.cursor.peek() == Some('{') {
            return self
                .cursor
                .read_braced(self.depth, "unclosed command argument");
        }
        self.cursor.read_token("missing command argument")?;
        Ok((&self.cursor.source[start..self.cursor.pos], start))
    }

    fn optional_bracket_argument_with_offset(&mut self) -> Result<Option<(&'a str, usize)>> {
        let save = self.cursor.pos;
        self.cursor.whitespace();
        if !self.cursor.source[self.cursor.pos..].starts_with('[') {
            self.cursor.pos = save;
            return Ok(None);
        }
        self.cursor.next();
        let begin = self.cursor.pos;
        let mut brace_level = 0usize;
        while let Some(ch) = self.cursor.next() {
            match ch {
                '\\' => {
                    self.cursor.next();
                }
                '{' => {
                    brace_level += 1;
                    check_depth(self.depth, brace_level)?;
                }
                '}' => brace_level = brace_level.saturating_sub(1),
                ']' if brace_level == 0 => {
                    return Ok(Some((
                        &self.cursor.source[begin..self.cursor.pos - 1],
                        begin,
                    )));
                }
                _ => {}
            }
        }
        Err(error("unclosed optional bracket argument"))
    }

    fn math_argument(&mut self) -> Result<NativeEntry> {
        let (arg, offset) = self.argument_with_offset()?;
        let mut parsed = parse_at(arg, self.child_offset(offset, arg.len()), self.depth + 1)?;
        if parsed.math.children.len() == 1 {
            Ok(NativeEntry {
                math: parsed.math.children.remove(0),
                scope: parsed.scope.children.remove(0),
            })
        } else {
            parsed.math.tag = "mrow".into();
            parsed.math.attrs.clear();
            Ok(parsed)
        }
    }

    fn prescript_argument(&mut self) -> Result<NativeEntry> {
        let (arg, offset) = self.argument_with_offset()?;
        if arg.trim().is_empty() {
            return Ok(NativeEntry::unscoped(MathNode::new("none")));
        }
        let mut parsed = parse_at(arg, self.child_offset(offset, arg.len()), self.depth + 1)?;
        if parsed.math.children.len() == 1 {
            Ok(NativeEntry {
                math: parsed.math.children.remove(0),
                scope: parsed.scope.children.remove(0),
            })
        } else {
            parsed.math.tag = "mrow".into();
            parsed.math.attrs.clear();
            Ok(parsed)
        }
    }

    fn environment_body_with_offset(&mut self, environment: &str) -> Result<(&'a str, usize)> {
        let start = self.cursor.pos;
        let mut level = 1usize;
        check_depth(self.depth, level)?;
        while self.cursor.pos < self.cursor.source.len() {
            if self.cursor.source[self.cursor.pos..].starts_with('\\') {
                let command_start = self.cursor.pos;
                let command = self.cursor.command();
                if matches!(command, "begin" | "end") {
                    let name = self.argument()?;
                    if name == environment {
                        if command == "begin" {
                            level += 1;
                            check_depth(self.depth, level)?;
                        } else {
                            level -= 1;
                            if level == 0 {
                                return Ok((&self.cursor.source[start..command_start], start));
                            }
                        }
                    }
                }
            } else {
                self.cursor.next();
            }
        }
        Err(error(format!("unclosed {environment} environment")))
    }
}

fn collect_scopes(scope: &ScopeNode, path: &mut Vec<usize>, out: &mut Vec<LatexScope>) {
    if let Some((start, end)) = scope.span {
        if scope.self_contained && !path.is_empty() {
            out.push(LatexScope {
                path: path.clone(),
                start,
                end,
                self_contained: true,
            });
        }
    }
    for (idx, child) in scope.children.iter().enumerate() {
        path.push(idx);
        collect_scopes(child, path, out);
        path.pop();
    }
}

fn parse_at(source: &str, span_offset: SpanOffset, depth: usize) -> Result<NativeEntry> {
    check_depth(depth, 0)?;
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
                check_depth(depth, nesting)?;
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

    let mut scanner = Scanner::new(source, span_offset, depth);
    let mut output = String::new();
    // Pick a marker absent from user text rather than reserving a user-visible name.
    let mut marker = "EQNTIDENATIVE".to_string();
    while source.contains(&marker) {
        marker.push('X');
    }
    while scanner.cursor.pos < source.len() {
        if !source[scanner.cursor.pos..].starts_with('\\') {
            if source[scanner.cursor.pos..].starts_with('{') {
                let start = scanner.cursor.pos;
                if let Some(mut entry) = scanner.try_braced_extension()? {
                    scanner.expects_argument = false;
                    entry.scope.span = scanner.span(start, scanner.cursor.pos);
                    entry.scope.self_contained =
                        !entry.scope.block_self_contained && entry.scope.span.is_some();
                    output.push_str(&format!(
                        "\\text{{{marker}{}}}",
                        encode_marker_index(scanner.nodes.len())
                    ));
                    scanner.nodes.push(entry);
                    continue;
                }
            }
            if source[scanner.cursor.pos..].starts_with('^') && scanner.consume_degree_superscript()
            {
                scanner.expects_argument = false;
                output.push_str(&format!(
                    "\\text{{{marker}{}}}",
                    encode_marker_index(scanner.nodes.len())
                ));
                scanner
                    .nodes
                    .push(NativeEntry::unscoped(MathNode::leaf("mo", "°")));
                continue;
            }
            let Some(ch) = scanner.cursor.next() else {
                break;
            };
            if ch == '[' {
                if scanner.expects_argument {
                    scanner.expects_argument = false;
                    scanner.bracket_arg_stack.push(true);
                } else if !scanner.bracket_arg_stack.is_empty() {
                    scanner.bracket_arg_stack.push(false);
                }
            } else if ch == ']' && !scanner.bracket_arg_stack.is_empty() {
                scanner.expects_argument = scanner.bracket_arg_stack.pop().unwrap_or(false);
            } else if matches!(ch, '_' | '^') {
                scanner.expects_argument = true;
            } else if !ch.is_whitespace() {
                scanner.expects_argument = false;
            }
            if ch == '°' {
                output.push_str(&format!(
                    "\\text{{{marker}{}}}",
                    encode_marker_index(scanner.nodes.len())
                ));
                scanner
                    .nodes
                    .push(NativeEntry::unscoped(MathNode::leaf("mo", "°")));
            } else {
                output.push(ch);
            }
            continue;
        }
        let start = scanner.cursor.pos;
        let name = scanner.cursor.command();
        if matches!(name, "left" | "right" | "middle") {
            scanner.cursor.whitespace();
            let delimiter_start = scanner.cursor.pos;
            let delimiter = scanner.cursor.read_delimiter()?;
            // latex2mathml accepts literal bars but lacks these command names.
            if matches!(
                delimiter,
                r"\Vert" | r"\lVert" | r"\rVert" | r"\vert" | r"\lvert" | r"\rvert"
            ) {
                scanner.expects_argument = false;
                output.push_str(&source[start..delimiter_start]);
                output.push_str(if delimiter.contains("Vert") {
                    r"\|"
                } else {
                    "|"
                });
                continue;
            }
            scanner.expects_argument = false;
            output.push_str(&source[start..scanner.cursor.pos]);
            continue;
        }
        if name == "operatorname" {
            scanner.argument()?;
            scanner.expects_argument = false;
            output.push_str(&source[start..scanner.cursor.pos]);
            continue;
        }
        if let Some(mut entry) = scanner.native(name)? {
            scanner.expects_argument = false;
            entry.scope.span = scanner.span(start, scanner.cursor.pos);
            entry.scope.self_contained =
                !entry.scope.block_self_contained && entry.scope.span.is_some();
            output.push_str(&format!(
                "\\text{{{marker}{}}}",
                encode_marker_index(scanner.nodes.len())
            ));
            scanner.nodes.push(entry);
        } else {
            scanner.expects_argument = unhandled_command_takes_arg(name);
            output.push_str(&source[start..scanner.cursor.pos]);
        }
    }
    let rewritten = rewrite_script_pairs(&output, &marker, &mut scanner.nodes, depth)?;
    let mut math = crate::latex::parse_standard(&rewritten)?;
    let mut scope = ScopeNode::blank(&math);
    replace_markers(&mut math, &mut scope, &marker, &scanner.nodes);
    flatten_prime_superscripts(&mut math, &mut scope);
    if depth == 0 {
        combine_script_pairs(&mut math, &mut scope);
    }
    Ok(NativeEntry { math, scope })
}

fn parse_fragment_at(arg: &str, span_offset: SpanOffset, depth: usize) -> Result<NativeEntry> {
    let mut parsed = parse_at(arg, span_offset, depth)?;
    if parsed.math.children.len() == 1 {
        Ok(NativeEntry {
            math: parsed.math.children.remove(0),
            scope: parsed.scope.children.remove(0),
        })
    } else {
        parsed.math.tag = "mrow".into();
        parsed.math.attrs.clear();
        Ok(parsed)
    }
}

fn unhandled_command_takes_arg(name: &str) -> bool {
    matches!(
        name,
        "sqrt"
            | "root"
            | "phantom"
            | "hphantom"
            | "vphantom"
            | "color"
            | "textcolor"
            | "colorbox"
            | "fcolorbox"
            | "mathsf"
            | "mathtt"
            | "textsf"
            | "texttt"
            | "textrm"
            | "textbf"
            | "textit"
            | "mbox"
            | "hbox"
            | "pmb"
            | "stackrel"
            | "sideset"
            | "mathbin"
            | "mathrel"
            | "mathpunct"
            | "mathopen"
            | "mathclose"
            | "mathop"
            | "mathinner"
            | "not"
            | "accent"
            | "end"
    )
}
