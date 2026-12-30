//! Comment-aware TeX extractor for template definitions, package lists, and `.sty` files.

use super::super::catalog::TikzCompletionItem;
use std::collections::HashSet;

const MAX_PACKAGE_COMMANDS: usize = 250;
const MAX_PACKAGE_ENVIRONMENTS: usize = 60;
const MAX_PACKAGE_KEYS: usize = 150;

/// Dependencies discovered in a TikZ template, source fragment, or package file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ExtractedDeps {
    /// Package names loaded via `\usepackage` or `\RequirePackage`.
    pub(super) packages: Vec<String>,
    /// TikZ library names loaded via `\usetikzlibrary`.
    pub(super) tikz_libraries: Vec<String>,
    /// PGFplots library names loaded via `\usepgfplotslibrary`.
    pub(super) pgfplots_libraries: Vec<String>,
    /// Local relative `\input` file names found inside a `.sty` or `.code.tex` file.
    pub(super) local_inputs: Vec<String>,
}

/// Completion entries extracted from one source unit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ExtractedSymbols {
    /// Extracted LaTeX/TikZ commands.
    pub(super) commands: Vec<TikzCompletionItem>,
    /// Extracted environment names.
    pub(super) environments: Vec<TikzCompletionItem>,
    /// Extracted TikZ/PGF option keys and styles.
    pub(super) option_keys: Vec<TikzCompletionItem>,
}

impl ExtractedSymbols {
    /// Appends another symbol set while preserving insertion order and deduplicating names.
    pub(super) fn extend_unique(&mut self, other: Self) {
        extend_unique_items(&mut self.commands, other.commands);
        extend_unique_items(&mut self.environments, other.environments);
        extend_unique_items(&mut self.option_keys, other.option_keys);
    }
}

/// Controls filtering strictness during extraction.
#[derive(Clone, Copy, Debug)]
pub(super) enum ExtractMode {
    /// Symbols defined in the active TikZ document template or code pane.
    User,
    /// Symbols scraped from an installed TeX Live or MiKTeX package/library file.
    TeXPackage,
}

impl ExtractMode {
    fn is_package(self) -> bool {
        matches!(self, Self::TeXPackage)
    }
}

/// Extracts `\usepackage`, `\RequirePackage`, `\usetikzlibrary`, `\usepgfplotslibrary`, and `\input`.
pub(super) fn extract_dependencies(source: &str) -> ExtractedDeps {
    let cleaned = strip_tex_comments(source);
    extract_dependencies_cleaned(&cleaned)
}

/// Extracts user or package commands, environments, and TikZ style/option keys.
pub(super) fn extract_symbols(source: &str, mode: ExtractMode) -> ExtractedSymbols {
    let cleaned = strip_tex_comments(source);
    extract_symbols_cleaned(&cleaned, mode)
}

/// Extracts both dependencies and symbols while stripping TeX comments only once.
pub(super) fn extract_dependencies_and_symbols(
    source: &str,
    mode: ExtractMode,
) -> (ExtractedDeps, ExtractedSymbols) {
    let cleaned = strip_tex_comments(source);
    (
        extract_dependencies_cleaned(&cleaned),
        extract_symbols_cleaned(&cleaned, mode),
    )
}

struct Extractor {
    mode: ExtractMode,
    commands: Vec<TikzCompletionItem>,
    environments: Vec<TikzCompletionItem>,
    option_keys: Vec<TikzCompletionItem>,
    seen_commands: HashSet<String>,
    seen_environments: HashSet<String>,
    seen_keys: HashSet<String>,
}

impl Extractor {
    fn new(mode: ExtractMode) -> Self {
        Self {
            mode,
            commands: Vec::new(),
            environments: Vec::new(),
            option_keys: Vec::new(),
            seen_commands: HashSet::new(),
            seen_environments: HashSet::new(),
            seen_keys: HashSet::new(),
        }
    }

    fn finish(self) -> ExtractedSymbols {
        ExtractedSymbols {
            commands: self.commands,
            environments: self.environments,
            option_keys: self.option_keys,
        }
    }

    fn push_command(&mut self, name: &str, arg_count: usize) {
        if self.mode.is_package() && self.commands.len() >= MAX_PACKAGE_COMMANDS {
            return;
        }
        if !is_public_command_name(name, self.mode.is_package()) {
            return;
        }
        let full = format!("\\{name}");
        if self.seen_commands.insert(full.clone()) {
            self.commands
                .push(TikzCompletionItem::dynamic_command(full, arg_count));
        }
    }

    fn push_environment(&mut self, name: &str) {
        if self.mode.is_package() && self.environments.len() >= MAX_PACKAGE_ENVIRONMENTS {
            return;
        }
        let trimmed = name.trim();
        if !is_public_environment_name(trimmed, self.mode.is_package()) {
            return;
        }
        if self.seen_environments.insert(trimmed.to_owned()) {
            self.environments
                .push(TikzCompletionItem::dynamic_environment(trimmed.to_owned()));
        }
    }

    fn push_key(&mut self, name: &str, takes_equals: bool) {
        if self.mode.is_package() && self.option_keys.len() >= MAX_PACKAGE_KEYS {
            return;
        }
        let normalized = normalize_option_key(name);
        if !is_public_option_key(&normalized, self.mode.is_package()) {
            return;
        }
        if self.seen_keys.insert(normalized.clone()) {
            self.option_keys
                .push(TikzCompletionItem::dynamic_option_key(
                    normalized,
                    takes_equals,
                ));
        }
    }

    fn parse_latex_newcommand(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_star(text, start);
        let Some((name, after_name)) = read_macro_target(text, cursor) else {
            return start;
        };
        let mut next = skip_ws(text, after_name);
        let mut arg_count = 0usize;
        if let Some((count_str, after_count)) = read_bracketed(text, next) {
            if let Ok(parsed) = count_str.trim().parse::<usize>() {
                arg_count = parsed;
            }
            next = skip_ws(text, after_count);
            // A second `[default]` turns the first parameter into an optional `[...]` argument.
            if let Some((_, after_default)) = read_bracketed(text, next) {
                arg_count = arg_count.saturating_sub(1);
                next = skip_ws(text, after_default);
            }
        }
        self.push_command(name, arg_count);
        next
    }

    fn parse_xparse_command(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_ws(text, start);
        let Some((name, after_name)) = read_macro_target(text, cursor) else {
            return start;
        };
        let next = skip_ws(text, after_name);
        let (arg_count, after_spec) = match read_braced(text, next) {
            Some((spec, end)) => (count_xparse_mandatory_args(spec), end),
            None => (0, next),
        };
        self.push_command(name, arg_count);
        after_spec
    }

    fn parse_math_operator(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_star(text, start);
        let Some((name, after_name)) = read_macro_target(text, cursor) else {
            return start;
        };
        self.push_command(name, 0);
        after_name
    }

    fn parse_environment_def(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_star(text, start);
        let Some((env_name, after_name)) = read_braced(text, cursor) else {
            return start;
        };
        self.push_environment(env_name);
        after_name
    }

    fn parse_key_block(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_ws(text, start);
        let Some((block, after_block)) = read_braced(text, cursor) else {
            return start;
        };
        for entry in split_top_level_commas(block) {
            if let Some((key, takes_equals)) = extract_key_definition(entry) {
                self.push_key(key, takes_equals);
            }
        }
        after_block
    }

    fn parse_tikzstyle(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_ws(text, start);
        let Some((style_name, after_name)) = read_braced(text, cursor) else {
            return start;
        };
        let next = skip_ws(text, after_name);
        let takes_equals = if let Some(rest) = text.get(next..) {
            let after_eq = rest.strip_prefix('=').unwrap_or(rest);
            read_bracketed(after_eq, skip_ws(after_eq, 0))
                .is_some_and(|(body, _)| body.contains("#1"))
        } else {
            false
        };
        self.push_key(style_name, takes_equals);
        after_name
    }

    fn parse_tex_primitive_def(&mut self, text: &str, start: usize) -> usize {
        let cursor = skip_ws(text, start);
        if text.as_bytes().get(cursor) != Some(&b'\\') {
            return start;
        }
        let Some((name, after_name)) = read_control_word(text, cursor) else {
            return start;
        };
        self.push_command(name, 0);
        after_name
    }
}

fn extract_dependencies_cleaned(cleaned: &str) -> ExtractedDeps {
    let mut deps = ExtractedDeps::default();
    let mut seen_packages = HashSet::new();
    let mut seen_tikz = HashSet::new();
    let mut seen_pgfplots = HashSet::new();
    let mut seen_inputs = HashSet::new();
    let bytes = cleaned.as_bytes();
    let mut pos = 0;

    while pos < bytes.len() {
        if bytes[pos] != b'\\' {
            pos += 1;
            continue;
        }
        let Some((control, after_cmd)) = read_control_word(cleaned, pos) else {
            pos += 1;
            continue;
        };
        pos = after_cmd;
        match control {
            "usepackage" | "RequirePackage" => {
                let mut cursor = skip_ws(cleaned, pos);
                if let Some((_, next)) = read_bracketed(cleaned, cursor) {
                    cursor = skip_ws(cleaned, next);
                }
                if let Some((list, next)) = read_braced(cleaned, cursor) {
                    push_csv_names(list, &mut seen_packages, &mut deps.packages);
                    pos = next;
                }
            }
            "usetikzlibrary" => {
                let cursor = skip_ws(cleaned, pos);
                if let Some((list, next)) = read_braced(cleaned, cursor) {
                    push_csv_names(list, &mut seen_tikz, &mut deps.tikz_libraries);
                    pos = next;
                }
            }
            "usepgfplotslibrary" => {
                let cursor = skip_ws(cleaned, pos);
                if let Some((list, next)) = read_braced(cleaned, cursor) {
                    push_csv_names(list, &mut seen_pgfplots, &mut deps.pgfplots_libraries);
                    pos = next;
                }
            }
            "input" => {
                let cursor = skip_ws(cleaned, pos);
                if let Some((target, next)) = read_braced(cleaned, cursor) {
                    let trimmed = target.trim();
                    if is_safe_relative_input(trimmed) && seen_inputs.insert(trimmed.to_owned()) {
                        deps.local_inputs.push(trimmed.to_owned());
                    }
                    pos = next;
                }
            }
            _ => {}
        }
    }

    deps
}

fn extract_symbols_cleaned(cleaned: &str, mode: ExtractMode) -> ExtractedSymbols {
    let mut state = Extractor::new(mode);
    let bytes = cleaned.as_bytes();
    let mut pos = 0;

    while pos < bytes.len() {
        if bytes[pos] != b'\\' {
            pos += 1;
            continue;
        }
        let Some((control, after_cmd)) = read_control_word(cleaned, pos) else {
            pos += 1;
            continue;
        };
        pos = after_cmd;
        match control {
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => {
                pos = state.parse_latex_newcommand(cleaned, pos);
            }
            "NewDocumentCommand"
            | "RenewDocumentCommand"
            | "ProvideDocumentCommand"
            | "DeclareDocumentCommand" => {
                pos = state.parse_xparse_command(cleaned, pos);
            }
            "DeclareMathOperator" => {
                pos = state.parse_math_operator(cleaned, pos);
            }
            "newenvironment" | "renewenvironment" | "provideenvironment" => {
                pos = state.parse_environment_def(cleaned, pos);
            }
            "NewDocumentEnvironment"
            | "RenewDocumentEnvironment"
            | "ProvideDocumentEnvironment"
            | "DeclareDocumentEnvironment" => {
                pos = state.parse_environment_def(cleaned, pos);
            }
            "tikzset" | "pgfplotsset" | "ctikzset" | "tikzcdset" | "pgfkeys" => {
                pos = state.parse_key_block(cleaned, pos);
            }
            "tikzstyle" => {
                pos = state.parse_tikzstyle(cleaned, pos);
            }
            "def" | "gdef" | "edef" | "xdef" | "let" => {
                pos = state.parse_tex_primitive_def(cleaned, pos);
            }
            _ => {}
        }
    }

    state.finish()
}

fn extend_unique_items(target: &mut Vec<TikzCompletionItem>, incoming: Vec<TikzCompletionItem>) {
    if incoming.is_empty() {
        return;
    }
    let mut seen: HashSet<String> = target
        .iter()
        .map(|item| item.match_text.as_ref().to_owned())
        .collect();
    for item in incoming {
        if seen.insert(item.match_text.as_ref().to_owned()) {
            target.push(item);
        }
    }
}

fn strip_tex_comments(source: &str) -> String {
    let mut output = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let mut backslashes = 0usize;
        let mut cut = line.len();
        for (index, ch) in line.char_indices() {
            if ch == '\\' {
                backslashes += 1;
                continue;
            }
            if ch == '%' && backslashes.is_multiple_of(2) {
                cut = index;
                break;
            }
            backslashes = 0;
        }
        output.push_str(&line[..cut]);
        if cut < line.len() && line.ends_with('\n') {
            output.push('\n');
        }
    }
    output
}

fn read_control_word(text: &str, backslash_pos: usize) -> Option<(&str, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(backslash_pos) != Some(&b'\\') {
        return None;
    }
    let start = backslash_pos + 1;
    let mut end = start;
    while end < bytes.len()
        && (bytes[end].is_ascii_alphabetic() || matches!(bytes[end], b'@' | b'_' | b':'))
    {
        end += 1;
    }
    (end > start).then_some((&text[start..end], end))
}

fn read_macro_target(text: &str, start: usize) -> Option<(&str, usize)> {
    let cursor = skip_ws(text, start);
    if text.as_bytes().get(cursor) == Some(&b'{') {
        let (inside, after) = read_braced(text, cursor)?;
        let trimmed = inside.trim();
        let (name, end) = read_control_word(trimmed, 0)?;
        if end == trimmed.len() {
            return Some((name, after));
        }
        return None;
    }
    read_control_word(text, cursor)
}

fn read_braced(text: &str, start: usize) -> Option<(&str, usize)> {
    read_delimited(text, start, b'{', b'}')
}

fn read_bracketed(text: &str, start: usize) -> Option<(&str, usize)> {
    read_delimited(text, start, b'[', b']')
}

fn read_delimited(text: &str, start: usize, open: u8, close: u8) -> Option<(&str, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&open) {
        return None;
    }
    let mut depth = 1usize;
    let mut pos = start + 1;
    while pos < bytes.len() {
        let byte = bytes[pos];
        if byte == b'\\' && pos + 1 < bytes.len() {
            pos += 2;
            continue;
        }
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some((&text[start + 1..pos], pos + 1));
            }
        }
        pos += 1;
    }
    None
}

fn skip_ws(text: &str, mut pos: usize) -> usize {
    let bytes = text.as_bytes();
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

fn skip_star(text: &str, start: usize) -> usize {
    let cursor = skip_ws(text, start);
    if text.as_bytes().get(cursor) == Some(&b'*') {
        skip_ws(text, cursor + 1)
    } else {
        cursor
    }
}

fn push_csv_names(list: &str, seen: &mut HashSet<String>, target: &mut Vec<String>) {
    for raw in list.split(',') {
        let trimmed = raw.trim();
        // Package names become filename arguments to kpsewhich.
        if !trimmed.is_empty()
            && !trimmed.starts_with('-')
            && !trimmed.contains('\0')
            && !trimmed.contains(['\\', '{', '}', ' '])
            && seen.insert(trimmed.to_owned())
        {
            target.push(trimmed.to_owned());
        }
    }
}

fn is_safe_relative_input(target: &str) -> bool {
    !target.is_empty()
        && !target.starts_with('/')
        && !target.starts_with('\\')
        && !target.contains("..")
        && !target.contains(':')
        && !target.contains(['\\', '{', '}', '\n', '\r'])
}

fn count_xparse_mandatory_args(spec: &str) -> usize {
    let bytes = spec.as_bytes();
    let mut pos = 0;
    let mut count = 0;
    while pos < bytes.len() {
        if bytes[pos] == b'{' {
            if let Some((_, after)) = read_braced(spec, pos) {
                pos = after;
                continue;
            }
        }
        if bytes[pos] == b'm' {
            count += 1;
        }
        pos += 1;
    }
    count
}

fn split_top_level_commas(block: &str) -> Vec<&str> {
    let bytes = block.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0;
    let mut brace_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut pos = 0;

    while pos < bytes.len() {
        match bytes[pos] {
            b'\\' if pos + 1 < bytes.len() => {
                pos += 2;
                continue;
            }
            b'{' => brace_depth += 1,
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            b',' if brace_depth == 0 && bracket_depth == 0 => {
                parts.push(&block[start..pos]);
                start = pos + 1;
            }
            _ => {}
        }
        pos += 1;
    }
    if start < block.len() {
        parts.push(&block[start..]);
    }
    parts
}

fn extract_key_definition(entry: &str) -> Option<(&str, bool)> {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (lhs, rhs) = split_top_level_equals(trimmed);
    let lhs = lhs.trim();
    let (raw_key, handler) = lhs.rsplit_once("/.")?;
    let handler = handler.trim();
    let takes_equals = if handler.starts_with("style 2 args")
        || handler.starts_with("style n args")
        || handler.starts_with("code")
        || handler.starts_with("initial")
        || handler.starts_with("store in")
        || handler.starts_with("estore in")
        || handler.starts_with("dimen")
        || handler == "is choice"
    {
        true
    } else if handler == "style" || handler == "append style" || handler == "prefix style" {
        rhs.is_some_and(|value| value.contains("#1"))
    } else if handler == "default" || handler.starts_with("is if") {
        false
    } else {
        return None;
    };
    let key = strip_known_key_prefix(raw_key.trim())?;
    Some((key, takes_equals))
}

fn split_top_level_equals(entry: &str) -> (&str, Option<&str>) {
    let bytes = entry.as_bytes();
    let mut brace_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut pos = 0;

    while pos < bytes.len() {
        match bytes[pos] {
            b'\\' if pos + 1 < bytes.len() => {
                pos += 2;
                continue;
            }
            b'{' => brace_depth += 1,
            b'}' => brace_depth = brace_depth.saturating_sub(1),
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            b'=' if brace_depth == 0 && bracket_depth == 0 => {
                return (&entry[..pos], Some(&entry[pos + 1..]));
            }
            _ => {}
        }
        pos += 1;
    }
    (entry, None)
}

fn strip_known_key_prefix(raw: &str) -> Option<&str> {
    let stripped = raw
        .strip_prefix("/tikz/")
        .or_else(|| raw.strip_prefix("/pgfplots/"))
        .or_else(|| raw.strip_prefix("/pgf/"))
        .or_else(|| raw.strip_prefix("/circuitikz/"))
        .or_else(|| raw.strip_prefix("/tikzcd/"))
        .unwrap_or(raw);
    if stripped.is_empty() || stripped.starts_with('/') || stripped.starts_with('.') {
        return None;
    }
    Some(stripped)
}

fn normalize_option_key(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_public_command_name(name: &str, is_package: bool) -> bool {
    let min_len = if is_package { 2 } else { 1 };
    name.len() >= min_len
        && name.bytes().all(|byte| byte.is_ascii_alphabetic())
        && !matches!(
            name,
            "if" | "fi" | "else" | "relax" | "endcsname" | "csname" | "expandafter"
        )
}

fn is_public_environment_name(name: &str, is_package: bool) -> bool {
    !name.is_empty()
        && !name.contains(['@', '\\', '{', '}', ' ', '\t', '\n'])
        && (!is_package || !name.contains(['_', ':']))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'*' | b'-' | b'_'))
}

fn is_public_option_key(name: &str, is_package: bool) -> bool {
    !name.is_empty()
        && name.len() <= 48
        && !name.contains(['@', '\\', '{', '}', '#', '%', '=', ','])
        && (!is_package || !name.contains(['_', ':']))
        && !name.starts_with('.')
        && !name.starts_with('/')
}
