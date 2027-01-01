//! Local LaTeX command completion, snippet expansion, placeholder navigation, and validation.

mod validation;

#[cfg(test)]
use crate::palette;
#[cfg(test)]
use eqntide::latex::validation::MAX_DEPTH;
use std::sync::OnceLock;

use eqntide::catalog::{COMMANDS, CONTEXTUAL_COMMANDS, UNIT_COMMANDS};
use eqntide::latex::validation::{has_completion_fence_delimiter, is_unit_argument};
use validation::{is_argument_requiring_command, match_style_group_prefix};

/// Validate a desktop LaTeX source or command buffer.
pub use validation::validate_desktop_latex;

static STANDALONE_CATALOG: OnceLock<Vec<CatalogCommand>> = OnceLock::new();
static CONTEXTUAL_CATALOG: OnceLock<Vec<CatalogCommand>> = OnceLock::new();
static PRECOMPUTED_TEMPLATES: OnceLock<PrecomputedTemplates> = OnceLock::new();

/// Autocomplete entry shown in the Equation Canvas or `LaTeX source` command popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: &'static str,
    pub label: &'static str,
    pub source: &'static str,
}

/// Classification of non-empty syntax immediately following an active control word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailingContext {
    None,
    /// Trailing text starts with `_` or `^` (with non-empty bounds).
    NonEmptyScripts,
    /// Trailing text starts with `{` or `[` (with non-empty args).
    NonEmptyDelimiters,
}

/// Active `\command` token immediately preceding the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveToken {
    /// Start byte offset in the source buffer (`0` for an implicit leading canvas token, or at `\`).
    pub start_byte: usize,
    /// End byte offset in the source buffer (the caret position).
    pub end_byte: usize,
    /// End byte offset for replacement, extended past trailing ASCII letters or empty template frames.
    pub replace_end_byte: usize,
    /// Extracted command prefix without the leading backslash.
    pub prefix: String,
    /// Whether the active token is in a measurement unit argument.
    pub in_unit: bool,
    /// `true` only when `implicit_leading_backslash` is set and `start_byte == 0`.
    pub is_leading: bool,
    /// Non-empty syntax immediately following `replace_end_byte` when no empty frame matched.
    pub trailing_context: TrailingContext,
}

/// `#?`-stripped snippet text and initial caret character offset inside the expanded text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetExpansion {
    /// Expanded LaTeX snippet with `#?` markers removed.
    pub text: String,
    /// Character index where the caret should land after insertion.
    pub cursor_char_offset: usize,
}

/// Interactive state for the inline backslash command buffer on the Equation Canvas.
#[derive(Default)]
pub struct Input {
    pub name: String,
    pub selected: usize,
    pub cursor: usize,
    pub needs_focus: bool,
    pub sync_cursor: bool,
    /// Requests a one-shot scroll so the highlighted suggestion is visible.
    pub needs_scroll: bool,
    /// Tracks whether the suggestion dropdown is open.
    pub suggestions_open: bool,
    /// Session-locked top-left anchor for the floating command popup.
    pub popup_anchor: Option<eframe::egui::Pos2>,
    /// A grouped snippet replaced the implicit backslash with complete LaTeX.
    has_explicit_latex: bool,
    /// A pasted expression owns its entire source, including control words.
    pasted_expression: bool,
    /// Last rendered command textbox rectangle exposed to UI tests.
    #[cfg(test)]
    pub popup_textbox_rect: Option<eframe::egui::Rect>,
    /// Last rendered command popup rectangle exposed to UI tests.
    #[cfg(test)]
    pub popup_rect: Option<eframe::egui::Rect>,
}

impl Input {
    /// Opens a fresh command buffer with initial focus, cursor sync, and scroll reset requested.
    pub fn opened() -> Self {
        Self {
            needs_focus: true,
            sync_cursor: true,
            needs_scroll: true,
            suggestions_open: true,
            ..Self::default()
        }
    }

    /// Keep a rejected paste editable without committing it or adding a backslash.
    pub(crate) fn rejected_paste(source: String) -> Self {
        let mut input = Self {
            pasted_expression: true,
            needs_focus: true,
            ..Self::default()
        };
        input.set_name_end(source);
        input
    }

    /// Returns the number of Unicode scalar values currently in the command buffer.
    pub fn char_len(&self) -> usize {
        self.name.chars().count()
    }

    /// Reports whether the command buffer still uses the backslash that opened it.
    pub(crate) fn has_implicit_backslash(&self) -> bool {
        !(self.pasted_expression
            || self.has_explicit_latex && self.name.trim_start().starts_with('{'))
    }

    /// Returns `true` when the buffer contains only ASCII letters (a pure control-word prefix).
    pub fn is_alphabetic_prefix(&self) -> bool {
        self.name.bytes().all(|byte| byte.is_ascii_alphabetic())
    }

    /// Reports whether the buffer is a command name, control symbol, or partial fence recipe.
    #[cfg(test)]
    pub fn is_command_prefix(&self) -> bool {
        self.is_alphabetic_prefix()
            || (!self.name.is_empty()
                && COMMANDS
                    .iter()
                    .any(|(name, _, _)| name.starts_with(&self.name)))
    }

    /// Extracts the active command token at the current cursor position.
    pub fn active_token(&self) -> Option<ActiveToken> {
        active_command_token(&self.name, self.cursor, self.has_implicit_backslash())
    }

    /// Clamps `cursor` to the valid character boundary range of `name`.
    pub fn clamp_cursor(&mut self) {
        self.cursor = self.cursor.min(self.char_len());
    }

    /// Inserts `ch` at the current character cursor position and advances it.
    pub fn insert_char(&mut self, ch: char) {
        self.clamp_cursor();
        let byte_idx = self.byte_index(self.cursor);
        self.name.insert(byte_idx, ch);
        self.cursor += 1;
        self.selected = 0;
        self.sync_cursor = true;
        self.needs_scroll = true;
    }

    /// Deletes the character before the cursor. Returns `false` when the buffer
    /// is already empty so the caller can close the command popup.
    pub fn backspace(&mut self) -> bool {
        if self.name.is_empty() {
            return false;
        }
        self.clamp_cursor();
        if self.cursor > 0 {
            let start = self.byte_index(self.cursor - 1);
            let end = self.byte_index(self.cursor);
            self.name.replace_range(start..end, "");
            self.cursor -= 1;
            self.selected = 0;
            self.sync_cursor = true;
            self.needs_scroll = true;
        }
        true
    }

    /// Deletes the character at the cursor without moving the cursor position.
    pub fn delete(&mut self) {
        self.clamp_cursor();
        if self.cursor < self.char_len() {
            let start = self.byte_index(self.cursor);
            let end = self.byte_index(self.cursor + 1);
            self.name.replace_range(start..end, "");
            self.selected = 0;
            self.sync_cursor = true;
            self.needs_scroll = true;
        }
    }

    /// Moves the cursor one character to the left.
    pub fn move_left(&mut self) {
        self.clamp_cursor();
        if self.cursor > 0 {
            self.cursor -= 1;
            self.sync_cursor = true;
        }
    }

    /// Moves the cursor one character to the right.
    pub fn move_right(&mut self) {
        self.clamp_cursor();
        if self.cursor < self.char_len() {
            self.cursor += 1;
            self.sync_cursor = true;
        }
    }

    /// Moves the cursor to the start of the command buffer.
    pub fn move_home(&mut self) {
        if self.cursor != 0 {
            self.cursor = 0;
            self.sync_cursor = true;
        }
    }

    /// Moves the cursor to the end of the command buffer.
    pub fn move_end(&mut self) {
        let end = self.char_len();
        if self.cursor != end {
            self.cursor = end;
            self.sync_cursor = true;
        }
    }

    /// Replaces the command text and places the cursor at the end.
    pub fn set_name_end(&mut self, name: impl Into<String>) {
        self.name = name.into();
        self.cursor = self.char_len();
        self.selected = 0;
        self.sync_cursor = true;
        self.needs_scroll = true;
    }

    /// Replaces `token` with `command`'s expanded snippet (preserving an existing trailing
    /// `{...}` or `[...]` argument group), moves the cursor, and hides the suggestion dropdown.
    pub fn apply_snippet(&mut self, token: &ActiveToken, command: Command) {
        let expansion = expand_command_for_replace(
            command,
            token.is_leading,
            &self.name[token.replace_end_byte..],
        );
        if token.is_leading && expansion.text.starts_with('{') {
            self.has_explicit_latex = true;
        }
        let prefix_chars = self.name[..token.start_byte].chars().count();
        self.name
            .replace_range(token.start_byte..token.replace_end_byte, &expansion.text);
        self.cursor = prefix_chars + expansion.cursor_char_offset;
        self.selected = 0;
        self.sync_cursor = true;
        self.needs_scroll = true;
        self.suggestions_open = false;
    }

    fn byte_index(&self, char_idx: usize) -> usize {
        self.name
            .char_indices()
            .nth(char_idx)
            .map_or(self.name.len(), |(idx, _)| idx)
    }
}

/// Extracts the active `\token` immediately preceding `cursor_chars`.
///
/// When `implicit_leading_backslash` is `true` (Equation Canvas command buffer), byte `0` acts
/// as an implicit leading `\`. Unescaped explicit `\` tokens are also extracted, while `\\`
/// row breaks are skipped.
pub fn active_command_token(
    text: &str,
    cursor_chars: usize,
    implicit_leading_backslash: bool,
) -> Option<ActiveToken> {
    let end_byte = char_to_byte_index(text, cursor_chars);
    let before = &text[..end_byte];

    let mut candidates = Vec::new();
    if implicit_leading_backslash && is_valid_command_prefix(before) {
        candidates.push((0usize, 0usize, true));
    }

    let bytes = before.as_bytes();
    let mut byte_idx = 0usize;
    while byte_idx < bytes.len() {
        if bytes[byte_idx] == b'\\' {
            if bytes.get(byte_idx + 1) == Some(&b'\\') {
                // Skip `\\` row breaks / escaped backslashes so neither starts a command.
                byte_idx += 2;
                continue;
            }
            if is_valid_command_prefix(&before[byte_idx + 1..]) {
                candidates.push((byte_idx, byte_idx + 1, false));
            }
        }
        byte_idx += 1;
    }

    // First, check whether any valid candidate (outermost first) spans an entire empty template frame.
    for &(start_byte, prefix_start, is_leading) in &candidates {
        let prefix = &before[prefix_start..];
        if let Some(frame_end) =
            match_empty_template_frame_end(text, start_byte, end_byte, is_leading)
        {
            return Some(ActiveToken {
                start_byte,
                end_byte,
                replace_end_byte: frame_end,
                prefix: prefix.to_owned(),
                in_unit: is_unit_argument(&before[..start_byte], implicit_leading_backslash),
                is_leading,
                trailing_context: TrailingContext::None,
            });
        }
    }

    // Otherwise prefer the innermost valid `\` candidate unless an outer `\left\<delim>`
    // prefix owns the opening fence delimiter (e.g. `\left\V`, `\left\{`).
    let after_caret = &text[end_byte..];
    let mut chosen: Option<(usize, usize, bool)> = None;
    for &(start_byte, prefix_start, is_leading) in &candidates {
        let prefix = &before[prefix_start..];
        if is_leading_left_delimiter_prefix(prefix)
            && !has_closing_or_continuing_frame_tail(prefix, after_caret)
        {
            chosen = Some((start_byte, prefix_start, is_leading));
            break;
        }
        chosen = Some((start_byte, prefix_start, is_leading));
    }

    let (start_byte, prefix_start, is_leading) = chosen?;
    let prefix = &before[prefix_start..];
    let is_alpha_prefix = prefix.bytes().all(|byte| byte.is_ascii_alphabetic());
    let is_control_symbol = matches!(prefix, "," | ":" | ";" | "!");
    if !is_alpha_prefix
        && !is_control_symbol
        && has_closing_or_continuing_frame_tail(prefix, after_caret)
    {
        return None;
    }

    let replace_end_byte = if is_alpha_prefix {
        end_byte
            + text.as_bytes()[end_byte..]
                .iter()
                .take_while(|byte| byte.is_ascii_alphabetic())
                .count()
    } else {
        end_byte
    };
    let trailing_context = if is_alpha_prefix && replace_end_byte < text.len() {
        let tail = &text[replace_end_byte..];
        if starts_with_script_or_limits(tail) {
            TrailingContext::NonEmptyScripts
        } else if tail.starts_with('{')
            || tail.starts_with('[')
            || (is_left_fence_word(prefix) && has_fence_delimiter_tail(tail))
        {
            TrailingContext::NonEmptyDelimiters
        } else {
            TrailingContext::None
        }
    } else {
        TrailingContext::None
    };

    Some(ActiveToken {
        start_byte,
        end_byte,
        replace_end_byte,
        prefix: prefix.to_owned(),
        in_unit: is_unit_argument(&before[..start_byte], implicit_leading_backslash),
        is_leading,
        trailing_context,
    })
}

/// Returns deduplicated standalone autocomplete suggestions matching `prefix`
/// (prioritizing `\left` fence forms when prefixed with `left`).
#[cfg(test)]
pub fn suggestions(prefix: &str) -> Vec<Command> {
    suggestions_for_context(prefix, false)
}

/// Returns deduplicated autocomplete suggestions matching `prefix`, optionally including
/// contextual commands (`\limits`, `\nolimits`, `\right`, `\middle`) when `allow_contextual` is `true`.
pub fn suggestions_for_context(prefix: &str, allow_contextual: bool) -> Vec<Command> {
    if prefix.starts_with("left") {
        let contextual = if allow_contextual {
            CONTEXTUAL_COMMANDS
        } else {
            &[]
        };
        let is_fence_cmd = |name: &str| {
            name.starts_with("left") && !name.as_bytes().get(4).is_some_and(u8::is_ascii_alphabetic)
        };
        let mut commands: Vec<_> = COMMANDS
            .iter()
            .chain(contextual.iter())
            .map(|&(name, label, source)| Command {
                name,
                label,
                source,
            })
            .filter(|cmd| cmd.name.starts_with(prefix))
            .collect();
        commands.sort_by_key(|cmd| {
            let arrow_key = if is_fence_cmd(cmd.name) { "" } else { cmd.name };
            (cmd.name != prefix, !is_fence_cmd(cmd.name), arrow_key)
        });
        commands.dedup_by_key(|cmd| cmd.name);
        return commands;
    }

    let catalog = catalog_entries(allow_contextual);
    if prefix.is_empty() {
        return catalog.iter().map(|entry| entry.cmd).collect();
    }
    let mut commands = Vec::with_capacity(catalog.len().min(64));
    let mut exact_pos = None;
    for entry in catalog {
        if entry.cmd.name.starts_with(prefix) {
            if entry.cmd.name == prefix {
                exact_pos = Some(commands.len());
            }
            commands.push(entry.cmd);
        }
    }
    if let Some(pos) = exact_pos {
        commands[..=pos].rotate_right(1);
    }
    commands
}

/// Returns autocomplete suggestions for `token`, hiding redundant bound or delimiter templates
/// when non-empty scripts or delimiter groups already follow the control word.
pub fn suggestions_for_token(token: &ActiveToken, allow_contextual: bool) -> Vec<Command> {
    if token.prefix.starts_with("left") {
        let mut commands = suggestions_for_context(&token.prefix, allow_contextual);
        match token.trailing_context {
            TrailingContext::None => {}
            TrailingContext::NonEmptyScripts => {
                commands.retain(|cmd| !command_has_script_or_limits(cmd.name, cmd.source));
            }
            TrailingContext::NonEmptyDelimiters => {
                commands.retain(|cmd| !cmd.name.contains(['{', '[', '_', '^', ' ']));
            }
        }
        return commands;
    }

    let catalog = catalog_entries(allow_contextual);
    let capacity = if token.prefix.is_empty() {
        catalog.len()
    } else {
        catalog.len().min(64)
    };
    let mut commands = Vec::with_capacity(capacity);
    if token.in_unit {
        commands.extend(
            UNIT_COMMANDS
                .iter()
                .copied()
                .filter(|(name, _, _)| name.starts_with(&token.prefix))
                .map(|(name, label, source)| Command {
                    name,
                    label,
                    source,
                }),
        );
        // Preserve the catalog order of equal-length spellings, e.g. metre before meter.
        commands.sort_by_key(|cmd| cmd.name.len());
    }
    let mut exact_pos = None;
    for entry in catalog {
        if !(token.in_unit && entry.cmd.name == "bar")
            && entry.cmd.name.starts_with(&token.prefix)
            && entry.matches_trailing(token.trailing_context)
        {
            if entry.cmd.name == token.prefix {
                exact_pos = Some(commands.len());
            }
            commands.push(entry.cmd);
        }
    }
    if let Some(pos) = exact_pos {
        commands[..=pos].rotate_right(1);
    }
    commands
}

/// Returns `true` when at least one suggestion matches `token` without allocating or sorting.
pub fn has_any_suggestion_for_token(token: &ActiveToken, allow_contextual: bool) -> bool {
    (token.in_unit
        && UNIT_COMMANDS
            .iter()
            .copied()
            .any(|(name, _, _)| name.starts_with(&token.prefix)))
        || catalog_entries(allow_contextual).iter().any(|entry| {
            entry.cmd.name.starts_with(&token.prefix)
                && entry.matches_trailing(token.trailing_context)
        })
}

/// Looks up a standalone command whose name matches `name` exactly.
#[cfg(test)]
pub fn exact(name: &str) -> Option<Command> {
    suggestions(name).into_iter().find(|cmd| cmd.name == name)
}

/// Expands a catalog template `source` into `#?`-stripped text with the caret placed at the first
/// `#?` slot (or at the end when `source` contains no `#?`).
pub fn expand_snippet(source: &str, strip_leading_backslash: bool) -> SnippetExpansion {
    let mut text = String::with_capacity(source.len());
    let mut first_slot_chars = None;
    let mut byte_idx = 0usize;

    while byte_idx < source.len() {
        let rest = &source[byte_idx..];
        if (rest.starts_with('{') || rest.starts_with('[')) && !is_escaped_at(source, byte_idx) {
            let open_ch = rest.as_bytes()[0] as char;
            let close_ch = if open_ch == '{' { '}' } else { ']' };
            if let Some(after_close) = match_empty_slot_placeholder(&rest[1..], close_ch) {
                text.push(open_ch);
                if first_slot_chars.is_none() {
                    first_slot_chars = Some(text.chars().count());
                }
                text.push(close_ch);
                byte_idx += 1 + after_close;
                continue;
            }
        }
        if rest.starts_with("#?") {
            if first_slot_chars.is_none() {
                first_slot_chars = Some(text.chars().count());
            }
            byte_idx += 2;
            continue;
        }
        let ch = rest.chars().next().expect("non-empty slice");
        text.push(ch);
        byte_idx += ch.len_utf8();
    }

    let mut cursor_char_offset = first_slot_chars.unwrap_or_else(|| text.chars().count());
    if strip_leading_backslash && text.starts_with('\\') {
        text.remove(0);
        cursor_char_offset = cursor_char_offset.saturating_sub(1);
    }

    SnippetExpansion {
        text,
        cursor_char_offset,
    }
}

/// Expands `source` for replacing an existing token, omitting empty `#?` wrapper slots when
/// `trailing_text` already begins with the matching delimiter or script after the control word.
#[cfg(test)]
pub fn expand_snippet_for_replace(
    source: &str,
    strip_leading_backslash: bool,
    trailing_text: &str,
) -> SnippetExpansion {
    expand_for_replace_inner(source, None, strip_leading_backslash, trailing_text)
}

/// Expands a command for token replacement while preserving existing arguments and scripts.
pub fn expand_command_for_replace(
    command: Command,
    strip_leading_backslash: bool,
    trailing_text: &str,
) -> SnippetExpansion {
    expand_for_replace_inner(
        command.source,
        Some(command.name),
        strip_leading_backslash,
        trailing_text,
    )
}

/// Matches either a bare structural catalog command name or its `#?`-stripped expanded snippet
/// (without leading `\`), allowing whitespace variations inside empty slots and fences while
/// excluding argument-requiring non-structural commands.
pub fn match_empty_structural_template(latex_without_leading_backslash: &str) -> Option<Command> {
    let trimmed = latex_without_leading_backslash.trim();
    if trimmed.is_empty() {
        return None;
    }
    let templates = precomputed_templates();
    if let Some(exact_name) = templates
        .all
        .iter()
        .filter(|entry| entry.is_structural && entry.command.name == trimmed)
        .map(|entry| entry.command)
        .next()
    {
        return Some(exact_name);
    }

    let normalized = normalize_template_whitespace(trimmed);
    templates
        .all
        .iter()
        .filter(|entry| entry.is_structural && entry.normalized_without_backslash == normalized)
        .map(|entry| entry.command)
        .next()
}

/// Returns character indices of empty delimiter slots and empty scoped style bodies.
pub fn find_empty_placeholder_slots(source: &str) -> Vec<usize> {
    let mut slots = Vec::new();
    let mut chars = source.char_indices().enumerate().peekable();
    let mut escaped = false;
    while let Some((char_idx, (byte_idx, ch))) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if matches!(ch, '[' | '{') {
            let expected_close = if ch == '[' { ']' } else { '}' };
            if let Some((_, (_, next_ch))) = chars.peek() {
                if *next_ch == expected_close {
                    slots.push(char_idx + 1);
                    chars.next();
                } else if ch == '{' {
                    let after_open = &source[byte_idx + 1..];
                    if let Some((_, body)) = match_style_group_prefix(after_open) {
                        let after_space = body.trim_start();
                        if after_space.starts_with('}') {
                            let before_slot = &after_open[..after_open.len() - after_space.len()];
                            slots.push(char_idx + 1 + before_slot.chars().count());
                        }
                    }
                }
            }
        }
    }
    slots
}

/// Returns the next empty placeholder after `caret_chars`, wrapping to the first slot.
pub fn next_empty_placeholder(source: &str, caret_chars: usize) -> Option<usize> {
    let slots = find_empty_placeholder_slots(source);
    if slots.is_empty() {
        return None;
    }
    slots
        .iter()
        .copied()
        .find(|&slot| slot > caret_chars)
        .or_else(|| slots.first().copied())
}

/// Returns the previous empty placeholder before `caret_chars`, wrapping to the last slot.
pub fn previous_empty_placeholder(source: &str, caret_chars: usize) -> Option<usize> {
    let slots = find_empty_placeholder_slots(source);
    if slots.is_empty() {
        return None;
    }
    slots
        .iter()
        .rev()
        .copied()
        .find(|&slot| slot < caret_chars)
        .or_else(|| slots.last().copied())
}

#[derive(Clone, Copy)]
struct CatalogCommand {
    cmd: Command,
    has_script_or_limits: bool,
    has_delimiter_or_space: bool,
}

impl CatalogCommand {
    fn matches_trailing(self, trailing_context: TrailingContext) -> bool {
        match trailing_context {
            TrailingContext::None => true,
            TrailingContext::NonEmptyScripts => !self.has_script_or_limits,
            TrailingContext::NonEmptyDelimiters => !self.has_delimiter_or_space,
        }
    }
}

struct TemplateEntry {
    command: Command,
    expanded_with_backslash: String,
    expanded_without_backslash: String,
    normalized_without_backslash: String,
    first_word_without_backslash: String,
    is_structural: bool,
    ends_with_alpha_with_bs: bool,
    ends_with_alpha_without_bs: bool,
}

struct PrecomputedTemplates {
    all: Vec<TemplateEntry>,
    by_first_byte: [Vec<usize>; 128],
    fallback_indices: Vec<usize>,
}

fn catalog_entries(allow_contextual: bool) -> &'static [CatalogCommand] {
    let cache = if allow_contextual {
        &CONTEXTUAL_CATALOG
    } else {
        &STANDALONE_CATALOG
    };
    cache.get_or_init(|| build_catalog(allow_contextual))
}

fn build_catalog(allow_contextual: bool) -> Vec<CatalogCommand> {
    let contextual = if allow_contextual {
        CONTEXTUAL_COMMANDS
    } else {
        &[]
    };
    let mut entries: Vec<_> = COMMANDS
        .iter()
        .copied()
        .chain(contextual.iter().copied())
        .map(|(name, label, source)| CatalogCommand {
            cmd: Command {
                name,
                label,
                source,
            },
            has_script_or_limits: command_has_script_or_limits(name, source),
            has_delimiter_or_space: name.contains(['{', '[', '_', '^', ' ']),
        })
        .collect();
    entries.sort_by_key(|entry| {
        (
            leading_word(entry.cmd.name),
            entry.cmd.name.contains(r"\nolimits"),
            entry.cmd.name,
        )
    });
    entries.dedup_by_key(|entry| entry.cmd.name);
    entries
}

fn command_has_script_or_limits(name: &str, source: &str) -> bool {
    if name.contains('_') || name.contains('^') {
        return true;
    }
    let expanded = expand_snippet(source, false).text;
    let prefix_start = usize::from(expanded.starts_with('\\'));
    let word_end = prefix_start
        + expanded.as_bytes()[prefix_start..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
    let after_word = &expanded[word_end..];
    after_word.starts_with('_')
        || after_word.starts_with('^')
        || after_word.starts_with(r"\nolimits")
        || after_word.starts_with(r"\limits")
}

fn precomputed_templates() -> &'static PrecomputedTemplates {
    PRECOMPUTED_TEMPLATES.get_or_init(build_precomputed_templates)
}

fn build_precomputed_templates() -> PrecomputedTemplates {
    let mut all = Vec::new();
    let mut by_first_byte = std::array::from_fn(|_| Vec::new());
    let mut fallback_indices = Vec::new();

    for (name, label, source) in COMMANDS.iter().copied() {
        if !source.contains("#?") {
            continue;
        }
        let expanded_with_backslash = expand_snippet(source, false).text;
        let expanded_without_backslash = expand_snippet(source, true).text;
        let normalized_without_backslash =
            normalize_template_whitespace(&expanded_without_backslash);
        let trimmed_without_bs = expanded_without_backslash.trim_start();
        let word_len = trimmed_without_bs
            .bytes()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
        let first_word_without_backslash = trimmed_without_bs[..word_len].to_owned();
        let ends_with_alpha_with_bs = expanded_with_backslash
            .bytes()
            .last()
            .is_some_and(|byte| byte.is_ascii_alphabetic());
        let ends_with_alpha_without_bs = expanded_without_backslash
            .bytes()
            .last()
            .is_some_and(|byte| byte.is_ascii_alphabetic());

        let index = all.len();
        if expanded_with_backslash.starts_with('\\') {
            if let Some(&first_byte) = trimmed_without_bs.as_bytes().first() {
                if first_byte < 128 {
                    by_first_byte[usize::from(first_byte)].push(index);
                } else {
                    fallback_indices.push(index);
                }
            } else {
                fallback_indices.push(index);
            }
        } else {
            fallback_indices.push(index);
        }

        all.push(TemplateEntry {
            command: Command {
                name,
                label,
                source,
            },
            expanded_with_backslash,
            expanded_without_backslash,
            normalized_without_backslash,
            first_word_without_backslash,
            is_structural: !is_excluded_argument_command(name),
            ends_with_alpha_with_bs,
            ends_with_alpha_without_bs,
        });
    }

    for bucket in &mut by_first_byte {
        bucket.sort_by(|&left_idx, &right_idx| {
            all[right_idx]
                .expanded_without_backslash
                .len()
                .cmp(&all[left_idx].expanded_without_backslash.len())
        });
    }
    fallback_indices.sort_by(|&left_idx, &right_idx| {
        all[right_idx]
            .expanded_without_backslash
            .len()
            .cmp(&all[left_idx].expanded_without_backslash.len())
    });

    PrecomputedTemplates {
        all,
        by_first_byte,
        fallback_indices,
    }
}

fn leading_word(name: &str) -> &str {
    let alpha_len = name
        .as_bytes()
        .iter()
        .take_while(|byte| byte.is_ascii_alphabetic())
        .count();
    if alpha_len == 0 {
        name
    } else {
        &name[..alpha_len]
    }
}

fn char_to_byte_index(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(byte_idx, _)| byte_idx)
}

fn is_valid_command_prefix(prefix: &str) -> bool {
    prefix.is_empty()
        || prefix.bytes().all(|byte| byte.is_ascii_alphabetic())
        || matches!(prefix, "," | ":" | ";" | "!")
        || COMMANDS
            .iter()
            .chain(CONTEXTUAL_COMMANDS.iter())
            .any(|(name, _, _)| name.starts_with(prefix))
}

fn is_escaped_at(source: &str, byte_idx: usize) -> bool {
    let preceding_backslashes = source.as_bytes()[..byte_idx]
        .iter()
        .rev()
        .take_while(|&&byte| byte == b'\\')
        .count();
    preceding_backslashes % 2 == 1
}

fn match_empty_slot_placeholder(after_open: &str, close_ch: char) -> Option<usize> {
    let mut offset = after_open.bytes().take_while(|&byte| byte == b' ').count();
    if !after_open[offset..].starts_with("#?") {
        return None;
    }
    offset += 2;
    offset += after_open[offset..]
        .bytes()
        .take_while(|&byte| byte == b' ')
        .count();
    if after_open[offset..].starts_with(close_ch) {
        Some(offset + close_ch.len_utf8())
    } else {
        None
    }
}

fn is_excluded_argument_command(name: &str) -> bool {
    let leading_word = name
        .split(|ch: char| !ch.is_ascii_alphabetic())
        .next()
        .unwrap_or("");
    is_argument_requiring_command(leading_word)
        || !eqntide::catalog::package_signatures(leading_word).is_empty()
}

fn match_empty_template_frame_end(
    text: &str,
    start_byte: usize,
    end_byte: usize,
    is_leading: bool,
) -> Option<usize> {
    let templates = precomputed_templates();
    let tail = &text[start_byte..];
    let min_len = end_byte.saturating_sub(start_byte);
    let has_leading_backslash = tail.starts_with('\\');
    let body_tail = if is_leading {
        tail
    } else if let Some(rest) = tail.strip_prefix('\\') {
        rest
    } else {
        tail
    }
    .trim_start();
    let mut best_end = None;

    let mut check_entry = |entry: &TemplateEntry| {
        if !entry.first_word_without_backslash.is_empty()
            && !body_tail.starts_with(&entry.first_word_without_backslash)
        {
            return;
        }
        let (template, ends_with_alpha) = if is_leading {
            (
                entry.expanded_without_backslash.as_str(),
                entry.ends_with_alpha_without_bs,
            )
        } else {
            (
                entry.expanded_with_backslash.as_str(),
                entry.ends_with_alpha_with_bs,
            )
        };
        let Some(matched_len) = match_template_frame_prefix(tail, template) else {
            return;
        };
        if matched_len < min_len {
            return;
        }
        let candidate_end = start_byte + matched_len;
        let next_byte = text.as_bytes().get(candidate_end).copied();
        if ends_with_alpha && next_byte.is_some_and(|byte| byte.is_ascii_alphabetic()) {
            return;
        }
        // Reject partial matches like `\int_{}` inside `\int_{}^{2}` where scripts continue.
        let next_non_ws = text[candidate_end..]
            .bytes()
            .find(|byte| !byte.is_ascii_whitespace());
        if matches!(next_non_ws, Some(b'_' | b'^'))
            || starts_with_command_word(text[candidate_end..].trim_start(), r"\nolimits")
            || starts_with_command_word(text[candidate_end..].trim_start(), r"\limits")
        {
            return;
        }
        if best_end.is_none_or(|prev| candidate_end > prev) {
            best_end = Some(candidate_end);
        }
    };

    if is_leading || has_leading_backslash {
        if let Some(&first_byte) = body_tail.as_bytes().first() {
            if first_byte < 128 {
                for &idx in &templates.by_first_byte[usize::from(first_byte)] {
                    check_entry(&templates.all[idx]);
                }
            }
        }
    }
    for &idx in &templates.fallback_indices {
        check_entry(&templates.all[idx]);
    }

    best_end
}

fn expand_for_replace_inner(
    source: &str,
    command_name: Option<&str>,
    strip_leading_backslash: bool,
    trailing_text: &str,
) -> SnippetExpansion {
    let full = expand_snippet(source, strip_leading_backslash);
    let prefix_start = usize::from(full.text.starts_with('\\'));
    let word_end = prefix_start
        + full.text.as_bytes()[prefix_start..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
    if word_end <= prefix_start {
        return full;
    }

    let full_word = &full.text[prefix_start..word_end];
    let matches_own_default = command_name.is_some_and(|name| name == full_word);
    if !source.contains("#?") && !matches_own_default {
        return full;
    }

    let word_end = word_end
        + usize::from(
            full.text[word_end..].starts_with('*')
                && command_name.is_some_and(|name| name.ends_with('*')),
        );
    let full_tail = &full.text[word_end..];
    if source.contains("#?") && full_tail.starts_with(r"{\") {
        return full;
    }

    let trailing_is_delim = trailing_text.starts_with('{') || trailing_text.starts_with('[');
    let matches_delim = (full_tail.starts_with('(') && trailing_text.starts_with('('))
        || (full_tail.starts_with('{') && trailing_is_delim)
        || (full_tail.starts_with('[') && trailing_text.starts_with('['));
    let matches_script =
        starts_with_script_or_limits(full_tail) && starts_with_script_or_limits(trailing_text);
    if matches_delim || matches_script {
        let word = full.text[..word_end].to_owned();
        let cursor_char_offset = word.chars().count();
        return SnippetExpansion {
            text: word,
            cursor_char_offset,
        };
    }
    full
}

fn starts_with_script_or_limits(text: &str) -> bool {
    text.starts_with('_')
        || text.starts_with('^')
        || starts_with_command_word(text, r"\nolimits")
        || starts_with_command_word(text, r"\limits")
}

fn starts_with_command_word(text: &str, command: &str) -> bool {
    text.strip_prefix(command).is_some_and(|rest| {
        !rest
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic())
    })
}

fn is_leading_left_delimiter_prefix(prefix: &str) -> bool {
    prefix.starts_with(r"left\") && !prefix.contains(' ')
}

fn is_left_fence_word(prefix: &str) -> bool {
    !prefix.is_empty() && "left".starts_with(prefix)
}

fn has_fence_delimiter_tail(tail: &str) -> bool {
    let trimmed = tail.trim_start();
    has_completion_fence_delimiter(trimmed) && contains_unescaped_command(trimmed, r"\right")
}

fn has_closing_or_continuing_frame_tail(prefix: &str, after_caret: &str) -> bool {
    let (open_braces, open_brackets) = unclosed_delimiters(prefix);
    if open_braces > 0 && closes_delimiter(after_caret, '{', '}') {
        return true;
    }
    if open_brackets > 0 && closes_delimiter(after_caret, '[', ']') {
        return true;
    }
    let after_trimmed = after_caret.trim_start();
    if after_trimmed.starts_with('{')
        || after_trimmed.starts_with('[')
        || after_trimmed.starts_with('_')
        || after_trimmed.starts_with('^')
        || starts_with_command_word(after_trimmed, r"\nolimits")
        || starts_with_command_word(after_trimmed, r"\limits")
    {
        return true;
    }
    if prefix.starts_with("left") && contains_unescaped_command(after_caret, r"\right") {
        return true;
    }
    prefix.starts_with("begin{") && contains_unescaped_command(after_caret, r"\end")
}

fn unclosed_delimiters(text: &str) -> (usize, usize) {
    let mut braces = 0usize;
    let mut brackets = 0usize;
    let mut escaped = false;
    for ch in text.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        match ch {
            '{' => braces += 1,
            '}' => braces = braces.saturating_sub(1),
            '[' => brackets += 1,
            ']' => brackets = brackets.saturating_sub(1),
            _ => {}
        }
    }
    (braces, brackets)
}

fn closes_delimiter(after_caret: &str, open: char, close: char) -> bool {
    let mut depth = 0isize;
    let mut escaped = false;
    for ch in after_caret.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth < 0 {
                return true;
            }
        }
    }
    false
}

fn contains_unescaped_command(text: &str, command: &str) -> bool {
    let bytes = text.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'\\' {
            if bytes.get(idx + 1) == Some(&b'\\') {
                idx += 2;
                continue;
            }
            if starts_with_command_word(&text[idx..], command) {
                return true;
            }
        }
        idx += 1;
    }
    false
}

fn normalize_template_whitespace(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut normalized = String::with_capacity(text.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx].is_ascii_whitespace() {
            let prev_alpha = normalized
                .as_bytes()
                .last()
                .is_some_and(|byte| byte.is_ascii_alphabetic());
            let mut next_idx = idx;
            while next_idx < bytes.len() && bytes[next_idx].is_ascii_whitespace() {
                next_idx += 1;
            }
            let next_alpha = bytes
                .get(next_idx)
                .is_some_and(|byte| byte.is_ascii_alphabetic());
            if prev_alpha && next_alpha {
                normalized.push(' ');
            }
            idx = next_idx;
        } else {
            let ch = text[idx..].chars().next().expect("non-empty slice");
            normalized.push(ch);
            idx += ch.len_utf8();
        }
    }
    normalized
}

fn match_template_frame_prefix(tail: &str, template: &str) -> Option<usize> {
    let tail_bytes = tail.as_bytes();
    let tmpl_bytes = template.as_bytes();
    let mut tail_idx = 0usize;
    let mut tmpl_idx = 0usize;
    let mut prev_alpha = false;

    while tmpl_idx < tmpl_bytes.len() {
        if tmpl_bytes[tmpl_idx].is_ascii_whitespace() {
            while tmpl_idx < tmpl_bytes.len() && tmpl_bytes[tmpl_idx].is_ascii_whitespace() {
                tmpl_idx += 1;
            }
            let next_tmpl_alpha = tmpl_bytes
                .get(tmpl_idx)
                .is_some_and(|byte| byte.is_ascii_alphabetic());
            let mut tail_spaces = 0usize;
            while tail_idx < tail_bytes.len() && tail_bytes[tail_idx].is_ascii_whitespace() {
                tail_idx += 1;
                tail_spaces += 1;
            }
            if prev_alpha && next_tmpl_alpha && tail_spaces == 0 {
                return None;
            }
            prev_alpha = false;
            continue;
        }

        let tmpl_ch = template[tmpl_idx..].chars().next()?;
        if !prev_alpha || !tmpl_ch.is_ascii_alphabetic() {
            while tail_idx < tail_bytes.len() && tail_bytes[tail_idx].is_ascii_whitespace() {
                tail_idx += 1;
            }
        }
        let tail_ch = tail[tail_idx..].chars().next()?;
        if tail_ch != tmpl_ch {
            return None;
        }
        tail_idx += tail_ch.len_utf8();
        tmpl_idx += tmpl_ch.len_utf8();
        prev_alpha = tmpl_ch.is_ascii_alphabetic();
    }

    Some(tail_idx)
}

#[cfg(test)]
mod tests;
