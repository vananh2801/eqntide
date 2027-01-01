//! Tolerant TikZ source analysis for highlighting and caret context.

use std::ops::Range;

const PATH_COMMANDS: &[&str] = &[
    "draw",
    "path",
    "fill",
    "filldraw",
    "shade",
    "shadedraw",
    "clip",
    "node",
    "coordinate",
    "pic",
    "matrix",
    "addplot",
];
const BRACKET_COMMANDS: &[&str] = &[
    "tikz",
    "scope",
    "scoped",
    "tkzTabInit",
    "tkzTabLine",
    "tkzTabVar",
    "tkzTabIma",
    "tkzTabVal",
    "tkzTabSlope",
    "tkzTabSetup",
];
const BRACE_COMMANDS: &[&str] = &[
    "tikzset",
    "pgfplotsset",
    "ctikzset",
    "tikzcdset",
    "forestset",
];
const PATH_OPERATIONS: &[&str] = &["node", "coordinate", "pic", "edge", "to", "plot", "matrix"];
const OPTION_ENVIRONMENTS: &[&str] = &[
    "tikzpicture",
    "scope",
    "axis",
    "semilogxaxis",
    "semilogyaxis",
    "loglogaxis",
    "polaraxis",
    "ternaryaxis",
    "groupplot",
    "circuitikz",
    "tikzcd",
    "forest",
];
const UNITS: &[&str] = &[
    "pt", "pc", "in", "bp", "cm", "mm", "dd", "cc", "sp", "ex", "em", "mu", "nd", "nc",
];

/// A semantic role in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TikzTokenKind {
    /// A TeX control word or an unfinished backslash.
    Command,
    /// A name in a `\begin` or `\end` argument.
    Environment,
    /// The key in a recognized TikZ option list.
    OptionKey,
    /// A numeric literal, including a recognized unit if present.
    Number,
    /// An unescaped percent sign through the end of its logical line.
    Comment,
    /// Source without a specialized semantic role.
    Plain,
}

/// A nonempty UTF-8 source span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TikzSpan {
    /// The semantic role used for highlighting.
    pub(super) kind: TikzTokenKind,
    /// Checked byte boundaries into the scanned source.
    pub(super) byte_range: Range<usize>,
}

/// An active token and the syntax immediately following it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct TikzCompletionSite {
    /// The semantic role of the token.
    pub(super) kind: TikzTokenKind,
    /// The full token range, including any suffix past the caret.
    pub(super) byte_range: Range<usize>,
    /// The last byte offset at which the site accepts a caret.
    cursor_end: usize,
    /// Whether a command already has a braced or optional argument.
    pub(super) has_following_args: bool,
    /// Whether a key already has a value separator.
    pub(super) has_following_equals: bool,
}

/// Source analysis that callers can retain for a source revision.
#[derive(Debug)]
pub(super) struct TikzScan {
    /// Ordered spans that cover the entire source without overlap.
    pub(super) spans: Vec<TikzSpan>,
    /// Logical line starts, including the final empty line after a newline.
    pub(super) line_starts: Vec<usize>,
    sites: Vec<TikzCompletionSite>,
}

impl TikzScan {
    /// Finds the active token for a checked byte offset in the scanned source.
    pub(super) fn completion_site_at(&self, cursor_byte: usize) -> Option<&TikzCompletionSite> {
        let span = self
            .spans
            .partition_point(|span| span.byte_range.end < cursor_byte);
        if self.spans[span..]
            .iter()
            .take_while(|span| span.byte_range.start <= cursor_byte)
            .any(|span| span.kind == TikzTokenKind::Comment)
        {
            return None;
        }
        let mut index = self
            .sites
            .partition_point(|site| site.byte_range.start <= cursor_byte)
            .checked_sub(1)?;
        let site = &self.sites[index];
        if site.kind == TikzTokenKind::Command && site.byte_range.start == cursor_byte {
            index = index.checked_sub(1)?;
        }
        let site = &self.sites[index];
        (cursor_byte <= site.cursor_end).then_some(site)
    }
}

/// Scans source in logical order, accepting unfinished commands and groups.
pub(super) fn scan(source: &str) -> TikzScan {
    let mut scanner = Scanner {
        source,
        offset: 0,
        groups: vec![Frame::root()],
        following: Following::None,
        spans: Vec::new(),
        sites: Vec::new(),
    };
    scanner.run();
    scanner.emit(TikzTokenKind::Plain, source.len()..source.len());
    TikzScan {
        spans: scanner.spans,
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
            .collect(),
        sites: scanner.sites,
    }
}

/// Converts a Unicode scalar offset to a checked UTF-8 byte offset.
pub(super) fn char_to_byte(source: &str, offset: usize) -> Option<usize> {
    source
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(source.len()))
        .nth(offset)
}

/// Converts a checked UTF-8 byte offset to a Unicode scalar offset.
pub(super) fn byte_to_char(source: &str, offset: usize) -> Option<usize> {
    Some(source.get(..offset)?.chars().count())
}

/// Skips whitespace and TeX comments between tokens.
pub(super) fn skip_trivia(mut tail: &str) -> &str {
    loop {
        tail = tail.trim_start();
        if !tail.starts_with('%') {
            return tail;
        }
        tail = &tail[line_len(tail)..];
    }
}

/// Locates the first empty slot among a command's existing adjacent arguments.
pub(super) fn first_empty_argument(mut tail: &str, required: usize) -> Option<usize> {
    let original_len = tail.len();
    let mut required_left = required;
    while required_left > 0 {
        tail = skip_trivia(tail);
        let close = match tail.as_bytes().first()? {
            b'{' => {
                required_left -= 1;
                '}'
            }
            b'[' => ']',
            _ => return None,
        };
        if tail[1..].starts_with(close) {
            return Some(original_len - tail.len() + 1);
        }
        tail = &tail[argument_end(tail, close)?..];
    }
    None
}

/// Converts a character range, rejecting reversed and out-of-bounds endpoints.
pub(super) fn char_range_to_byte(source: &str, range: Range<usize>) -> Option<Range<usize>> {
    let width = range.end.checked_sub(range.start)?;
    let mut offsets = source
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(source.len()));
    let start = offsets.nth(range.start)?;
    let end = if width == 0 {
        start
    } else {
        offsets.nth(width - 1)?
    };
    Some(start..end)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Text,
    Square,
    Point,
    Environment { opens_options: bool },
    Options(OptionPhase),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OptionPhase {
    Key,
    Separator { style: bool },
    Value { style: bool },
}

#[derive(Clone, Copy, Default)]
enum Following {
    #[default]
    None,
    Command,
    AddPlot,
    AddPlotPlus,
    BracketOptions,
    BraceOptions,
    Environment {
        opening: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MathDelimiter {
    InlineDollar,
    DisplayDollars,
    InlineControl,
    DisplayControl,
}

struct Frame {
    group: Group,
    close: Option<char>,
    brace_frame: Option<usize>,
    blocked: bool,
    math: Option<MathDelimiter>,
    in_path: bool,
}

impl Frame {
    fn root() -> Self {
        Self {
            group: Group::Text,
            close: None,
            brace_frame: None,
            blocked: false,
            math: None,
            in_path: false,
        }
    }

    fn blocks_children(&self) -> bool {
        self.blocked || matches!(self.group, Group::Options(_) | Group::Environment { .. })
    }
}

struct Scanner<'src> {
    source: &'src str,
    offset: usize,
    groups: Vec<Frame>,
    following: Following,
    spans: Vec<TikzSpan>,
    sites: Vec<TikzCompletionSite>,
}

impl Scanner<'_> {
    fn run(&mut self) {
        while let Some(ch) = self.source[self.offset..].chars().next() {
            if ch.is_whitespace() {
                // A fresh option can be empty even when the next line already contains code.
                if ch == '\n' && self.frame().group == Group::Options(OptionPhase::Key) {
                    self.empty_site(TikzTokenKind::OptionKey, self.offset);
                }
                self.offset += ch.len_utf8();
                continue;
            }
            // Control symbols consume a backslash pair or an escaped percent before this check.
            if ch == '%' {
                let end = self.offset + line_len(&self.source[self.offset..]);
                self.emit(TikzTokenKind::Comment, self.offset..end);
                self.offset = end;
                continue;
            }
            if self.frame().group == Group::Options(OptionPhase::Key) {
                self.option_key();
                continue;
            }
            if ch != '{' && self.frame().group == Group::Options(OptionPhase::Value { style: true })
            {
                self.frame_mut().group = Group::Options(OptionPhase::Value { style: false });
            }
            let following = std::mem::take(&mut self.following);
            match ch {
                '\\' => self.control_sequence(),
                '{' | '[' | '(' => self.open_group(ch, following),
                '}' | ']' | ')' => self.close_group(ch),
                '$' => self.dollar(),
                ',' | '=' => self.option_separator(ch),
                ';' => {
                    self.frame_mut().in_path = false;
                    self.offset += 1;
                }
                '3' if matches!(following, Following::AddPlot) => {
                    self.following = Following::AddPlotPlus;
                    self.offset += 1;
                }
                '+' if matches!(following, Following::AddPlot | Following::AddPlotPlus) => {
                    self.following = Following::BracketOptions;
                    self.offset += 1;
                }
                _ => self.word_or_number(ch),
            }
        }
        if self.frame().group == Group::Options(OptionPhase::Key) {
            self.option_key();
        }
    }

    fn control_sequence(&mut self) {
        let start = self.offset;
        let name = &self.source[start + 1..];
        let name_len = prefix_len(name, |ch| ch.is_alphabetic() || ch == '@');
        if name_len == 0 {
            if let Some(symbol) = name.chars().next().filter(|ch| !ch.is_whitespace()) {
                self.offset += 1 + symbol.len_utf8();
                match symbol {
                    '(' => self.frame_mut().math = Some(MathDelimiter::InlineControl),
                    '[' => self.frame_mut().math = Some(MathDelimiter::DisplayControl),
                    ')' if self.frame().math == Some(MathDelimiter::InlineControl) => {
                        self.frame_mut().math = None;
                    }
                    ']' if self.frame().math == Some(MathDelimiter::DisplayControl) => {
                        self.frame_mut().math = None;
                    }
                    _ => {}
                }
                return;
            }
        }
        let command_name = &name[..name_len];
        if self.frame().close == Some(']')
            && matches!(
                self.frame().group,
                Group::Options(OptionPhase::Key | OptionPhase::Separator { .. })
            )
            && is_statement_command(command_name)
        {
            // Recover from an unclosed `[` option list when a new TikZ statement starts.
            self.groups.pop();
        }
        // Include the star only for package commands with a registered starred form.
        let starred = name.as_bytes().get(name_len) == Some(&b'*')
            && !eqntide::catalog::package_signatures(&name[..=name_len]).is_empty();
        self.offset += 1 + name_len + usize::from(starred);
        let range = start..self.offset;
        self.emit(TikzTokenKind::Command, range.clone());
        if !self.frame().blocks_children() {
            self.sites.push(TikzCompletionSite {
                kind: TikzTokenKind::Command,
                cursor_end: range.end,
                byte_range: range,
                has_following_args: skip_trivia(&self.source[self.offset..])
                    .starts_with(['{', '[']),
                has_following_equals: false,
            });
        }
        self.following = match command_name {
            "begin" => Following::Environment { opening: true },
            "end" => Following::Environment { opening: false },
            command if PATH_COMMANDS.contains(&command) => {
                self.frame_mut().in_path = true;
                if command == "addplot" {
                    Following::AddPlot
                } else {
                    Following::BracketOptions
                }
            }
            command if BRACKET_COMMANDS.contains(&command) => Following::BracketOptions,
            command if BRACE_COMMANDS.contains(&command) => Following::BraceOptions,
            "left" | "right" | "middle" | "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr"
            | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl" | "Biggr" => Following::None,
            _ => Following::Command,
        };
    }

    fn open_group(&mut self, ch: char, following: Following) {
        let parent = self.frame();
        let (group, blocked) = match (ch, following, parent.group) {
            ('{', Following::Environment { .. }, _) => (
                Group::Environment {
                    opens_options: false,
                },
                parent.blocks_children(),
            ),
            ('{', Following::BraceOptions, _) => {
                (Group::Options(OptionPhase::Key), parent.blocks_children())
            }
            ('{', _, Group::Options(OptionPhase::Value { style: true })) => {
                (Group::Options(OptionPhase::Key), parent.blocked)
            }
            ('[', Following::BracketOptions | Following::AddPlot | Following::AddPlotPlus, _) => {
                (Group::Options(OptionPhase::Key), parent.blocks_children())
            }
            ('[', Following::None, _) if parent.in_path && parent.math.is_none() => {
                (Group::Options(OptionPhase::Key), parent.blocks_children())
            }
            ('[', _, _) => (
                Group::Square,
                parent.blocks_children()
                    || matches!(following, Following::Command)
                    || parent.math.is_none(),
            ),
            ('(', _, _) => (
                Group::Point,
                parent.blocks_children() || parent.math.is_none(),
            ),
            _ => (Group::Text, parent.blocks_children()),
        };
        let close = match ch {
            '{' => '}',
            '[' => ']',
            _ => ')',
        };
        let math = parent.math;
        let brace_frame = if ch == '{' {
            Some(self.groups.len())
        } else {
            parent.brace_frame
        };
        if matches!(
            parent.group,
            Group::Options(OptionPhase::Value { style: true })
        ) {
            self.frame_mut().group = Group::Options(OptionPhase::Value { style: false });
        }
        self.groups.push(Frame {
            group,
            close: Some(close),
            brace_frame,
            blocked,
            math,
            in_path: false,
        });
        self.offset += 1;
        if let ('{', Following::Environment { opening }) = (ch, following) {
            self.environment_name(opening);
        } else if self.frame().group == Group::Options(OptionPhase::Key)
            && starts_empty_option_site(self.frame().close, &self.source[self.offset..])
        {
            self.empty_site(TikzTokenKind::OptionKey, self.offset);
        }
    }

    fn close_group(&mut self, ch: char) {
        let matching = if ch == '}' {
            // An unfinished bracket or parenthesis in a braced label cannot absorb its closing brace.
            self.frame().brace_frame
        } else {
            (self.frame().close == Some(ch)).then_some(self.groups.len() - 1)
        };
        if let Some(index) = matching {
            self.following = match self.groups[index].group {
                Group::Environment {
                    opens_options: true,
                } => Following::BracketOptions,
                Group::Environment { .. } | Group::Text | Group::Square => Following::Command,
                _ => Following::None,
            };
            self.groups.truncate(index);
        }
        self.offset += 1;
    }

    fn empty_site(&mut self, kind: TikzTokenKind, at: usize) {
        if !self.frame().blocked {
            self.sites.push(TikzCompletionSite {
                kind,
                byte_range: at..at,
                cursor_end: at,
                has_following_args: false,
                has_following_equals: false,
            });
        }
    }

    fn environment_name(&mut self, opening: bool) {
        let tail = &self.source[self.offset..];
        let name_source = skip_trivia(tail);
        let leading = &tail[..tail.len() - name_source.len()];
        if let Some(newline) = leading.find('\n') {
            self.empty_site(TikzTokenKind::Environment, self.offset + newline);
        }
        let start = self.offset + tail.len() - name_source.len();
        let name_len = prefix_len(name_source, |ch| {
            ch.is_alphanumeric() || matches!(ch, '*' | '-' | '@' | '_')
        });
        let end = start + name_len;
        let after = skip_trivia(&self.source[end..]);
        // Keep comment spans in their original order when trivia contains a comment.
        if self.source[self.offset..start].contains('%')
            || (!after.is_empty()
                && !after.starts_with('}')
                && !self.source[end..self.source.len() - after.len()].contains('\n'))
        {
            return;
        }
        self.emit(TikzTokenKind::Environment, start..end);
        if !self.frame().blocked {
            self.sites.push(TikzCompletionSite {
                kind: TikzTokenKind::Environment,
                byte_range: start..end,
                cursor_end: end,
                has_following_args: false,
                has_following_equals: false,
            });
        }
        let opens_options = opening && OPTION_ENVIRONMENTS.contains(&&self.source[start..end]);
        self.frame_mut().group = Group::Environment { opens_options };
        self.offset = end;
    }

    fn option_key(&mut self) {
        let start = self.offset;
        let tail = &self.source[start..];
        let candidate_len = prefix_len(tail, |ch| {
            is_identifier_char(ch)
                || ch.is_whitespace()
                || matches!(ch, '/' | '.' | '-' | '>' | '<' | '!')
        });
        let after = skip_trivia(&tail[candidate_len..]);
        let close = self.frame().close;
        let delimiter = after.chars().next();
        let terminated = delimiter.is_none() || delimiter == close || after.starts_with([',', '=']);
        let unclosed_continuation =
            !terminated && close == Some(']') && matches!(delimiter, Some('(' | '{' | ';' | '\\'));
        // A later command must not invalidate an unfinished key or become part of its edit.
        let candidate_len = if terminated {
            candidate_len
        } else {
            tail[..candidate_len].find('\n').unwrap_or(candidate_len)
        };
        let key = tail[..candidate_len].trim_end();
        let end = start + key.len();
        let valid = (terminated
            || tail[candidate_len..].starts_with('\n')
            || (unclosed_continuation && !key.is_empty()))
            && (candidate_len > 0
                || tail.is_empty()
                || delimiter == close
                || after.starts_with(','));
        let style = valid
            && key.rsplit_once('/').is_some_and(|(_, suffix)| {
                matches!(suffix, ".style" | ".append style" | ".prefix style")
            });
        self.frame_mut().group = Group::Options(OptionPhase::Separator { style });
        if valid {
            self.emit(TikzTokenKind::OptionKey, start..end);
            if !self.frame().blocked {
                self.sites.push(TikzCompletionSite {
                    kind: TikzTokenKind::OptionKey,
                    byte_range: start..end,
                    cursor_end: start + candidate_len,
                    has_following_args: false,
                    has_following_equals: after.starts_with('='),
                });
            }
            self.offset += candidate_len;
        }
    }

    fn option_separator(&mut self, ch: char) {
        if let Group::Options(phase) = self.frame().group {
            if ch == ',' {
                self.frame_mut().group = Group::Options(OptionPhase::Key);
                let next_offset = self.offset + 1;
                if starts_empty_option_site(self.frame().close, &self.source[next_offset..]) {
                    self.empty_site(TikzTokenKind::OptionKey, next_offset);
                }
            } else if let OptionPhase::Separator { style } = phase {
                self.frame_mut().group = Group::Options(OptionPhase::Value { style });
            }
        }
        self.offset += 1;
    }

    fn dollar(&mut self) {
        let (delimiter, len) = if self.source[self.offset..].starts_with("$$") {
            (MathDelimiter::DisplayDollars, 2)
        } else {
            (MathDelimiter::InlineDollar, 1)
        };
        let math = &mut self.frame_mut().math;
        match *math {
            None => *math = Some(delimiter),
            Some(active) if active == delimiter => *math = None,
            _ => {}
        }
        self.offset += len;
    }

    fn word_or_number(&mut self, ch: char) {
        let start = self.offset;
        let tail = &self.source[start..];
        if let Some(len) = number_len(self.source, start) {
            self.emit(TikzTokenKind::Number, start..start + len);
            self.offset += len;
        } else if is_identifier_char(ch) {
            let len = prefix_len(tail, is_identifier_char);
            if self.frame().in_path && PATH_OPERATIONS.contains(&&tail[..len]) {
                self.following = Following::BracketOptions;
            }
            self.offset += len;
        } else {
            self.offset += ch.len_utf8();
        }
    }

    fn frame(&self) -> &Frame {
        self.groups.last().expect("root frame")
    }

    fn frame_mut(&mut self) -> &mut Frame {
        self.groups.last_mut().expect("root frame")
    }

    fn emit(&mut self, kind: TikzTokenKind, range: Range<usize>) {
        let end = self.spans.last().map_or(0, |span| span.byte_range.end);
        if end < range.start {
            self.spans.push(TikzSpan {
                kind: TikzTokenKind::Plain,
                byte_range: end..range.start,
            });
        }
        if !range.is_empty() {
            self.spans.push(TikzSpan {
                kind,
                byte_range: range,
            });
        }
    }
}

fn number_len(source: &str, start: usize) -> Option<usize> {
    let tail = &source[start..];
    if !tail.starts_with(|ch: char| ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.')) {
        return None;
    }
    let before = &source[..start];
    if before.ends_with(|ch| is_identifier_char(ch) || ch == '.')
        || before
            .strip_suffix(['-', '+'])
            .is_some_and(|text| text.ends_with(is_identifier_char))
    {
        return None;
    }
    let integer = usize::from(tail.starts_with(['+', '-']));
    let mut end = integer + prefix_len(&tail[integer..], |ch| ch.is_ascii_digit());
    if let Some(decimal) = tail[end..].strip_prefix('.') {
        let digits = prefix_len(decimal, |ch| ch.is_ascii_digit());
        if digits > 0 {
            end += 1 + digits;
        }
    }
    if end == integer {
        return None;
    }
    let unit_len = prefix_len(&tail[end..], |ch| ch.is_ascii_alphabetic());
    if unit_len > 0 && !UNITS.contains(&&tail[end..end + unit_len]) {
        return None;
    }
    end += unit_len;
    (!tail[end..].starts_with(is_identifier_char)).then_some(end)
}

fn argument_end(argument: &str, close: char) -> Option<usize> {
    let mut pending = vec![close];
    let mut chars = argument.char_indices().skip(1);
    while let Some((offset, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '%' => {
                for (_, ch) in chars.by_ref() {
                    if ch == '\n' {
                        break;
                    }
                }
            }
            '{' => pending.push('}'),
            '[' if pending.last() == Some(&']') => pending.push(']'),
            ch if pending.last() == Some(&ch) => {
                pending.pop();
                if pending.is_empty() {
                    return Some(offset + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn line_len(tail: &str) -> usize {
    tail.find('\n').unwrap_or(tail.len())
}

fn prefix_len(source: &str, accepts: impl Fn(char) -> bool) -> usize {
    source.find(|ch| !accepts(ch)).unwrap_or(source.len())
}

fn is_identifier_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ('\u{0300}'..='\u{036f}').contains(&ch)
}

fn starts_empty_option_site(close: Option<char>, tail: &str) -> bool {
    tail.chars().next().is_some_and(|next| {
        matches!(next, ' ' | '\t') || (close == Some(']') && matches!(next, '(' | '{' | ';' | '\\'))
    })
}

fn is_statement_command(command: &str) -> bool {
    matches!(command, "begin" | "end" | "foreach")
        || PATH_COMMANDS.contains(&command)
        || BRACKET_COMMANDS.contains(&command)
        || BRACE_COMMANDS.contains(&command)
}

/// Converts a byte range, rejecting reversed, unaligned, and out-of-bounds endpoints.
#[cfg(test)]
fn byte_range_to_char(source: &str, range: Range<usize>) -> Option<Range<usize>> {
    source.get(range.clone())?;
    Some(byte_to_char(source, range.start)?..byte_to_char(source, range.end)?)
}

#[cfg(test)]
mod tests;
