//! Line editing and undo history for the TikZ source input.

use super::scanner::char_range_to_byte;
use eframe::egui::{
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};
use std::ops::Range;

const INDENT: &str = "  ";

/// A local source-editing command.
#[derive(Clone, Copy)]
pub(super) enum EditCommand {
    /// Insert one indentation level.
    Indent,
    /// Remove one indentation level.
    Outdent,
    /// Insert a newline with environment-aware indentation.
    Enter,
    /// Add or remove a layer of line comments.
    ToggleComment,
    /// Remove one layer of line comments.
    Uncomment,
}

/// Finds the innermost open environment when completing an end marker.
pub(super) fn closing_environment(before_name: &str) -> Option<&str> {
    let prior = before_name
        .trim_end()
        .strip_suffix('{')?
        .trim_end()
        .strip_suffix(r"\end")?;
    last_open_environment(prior).map(|(name, _)| name)
}

/// Transforms source text and returns the new character selection.
pub(super) fn edit(
    text: &str,
    cursor: CCursorRange,
    command: EditCommand,
) -> Option<(String, CCursorRange)> {
    let selection = selected_bytes(text, cursor);
    if matches!(command, EditCommand::Enter) {
        return Some(insert_newline(text, selection));
    }
    edit_lines(text, cursor, selection, command)
}

/// Inserts text that arrived in the same input batch before a local editing command.
pub(super) fn insert_text(
    text: &str,
    cursor: CCursorRange,
    inserted: &str,
    typed: bool,
) -> (String, CCursorRange) {
    let selection = selected_bytes(text, cursor);
    let caret = text[..selection.start].chars().count() + inserted.chars().count();
    let mut after = text.to_owned();
    after.replace_range(selection, inserted);
    let cursor = CCursorRange::one(CCursor::new(caret));
    if typed && inserted.ends_with('}') {
        if let Some(aligned) = align_typed_closer(&after, cursor) {
            return aligned;
        }
    }
    (after, cursor)
}

/// Reindents a newly typed closing marker if it starts the line and has a matching opener.
pub(super) fn align_typed_closer(
    text: &str,
    cursor: CCursorRange,
) -> Option<(String, CCursorRange)> {
    if !cursor.is_empty() {
        return None;
    }
    let end = selected_bytes(text, cursor).end;
    let start = line_start(text, end);
    let line = &text[start..end];
    let leading = indentation(line);
    let marker = leading_closer(line)?;
    if marker.end != line.len() {
        return None;
    }
    let matching_indent = opener_indent(&text[..start], marker.name)?;
    if leading == matching_indent {
        return None;
    }
    let mut after = text.to_owned();
    after.replace_range(start..start + leading.len(), matching_indent);
    let end = end - leading.len() + matching_indent.len();
    let cursor = CCursorRange::one(CCursor::new(after[..end].chars().count()));
    Some((after, cursor))
}

/// Applies one text mutation with explicit before and after cursor snapshots.
pub(super) fn apply_single_step_edit(
    text: &mut String,
    state: &mut TextEditState,
    after: String,
    after_cursor: CCursorRange,
) {
    if *text != after {
        let before_cursor = editor_cursor(text, state);
        let mut undoer = state.undoer();
        let before_state = (before_cursor, std::mem::take(text));
        undoer.add_undo(&before_state);
        let after_state = (after_cursor, after);
        // Feeding a changed state clears any redo branch before we pin the new undo point.
        if undoer.has_redo(&before_state) {
            undoer.feed_state(0.0, &after_state);
        }
        undoer.add_undo(&after_state);
        state.set_undoer(undoer);
        *text = after_state.1;
    }
    state.cursor.set_char_range(Some(after_cursor));
}

/// Returns the saved selection or the default caret at the end of the source.
pub(super) fn editor_cursor(text: &str, state: &TextEditState) -> CCursorRange {
    state
        .cursor
        .char_range()
        .unwrap_or_else(|| CCursorRange::one(CCursor::end_of_str(text)))
}

struct EnvironmentMarker<'text> {
    name: &'text str,
    opening: bool,
    start: usize,
    end: usize,
}

fn edit_lines(
    text: &str,
    cursor: CCursorRange,
    selection: Range<usize>,
    command: EditCommand,
) -> Option<(String, CCursorRange)> {
    let start = line_start(text, selection.start);
    let trailing_line_excluded = !selection.is_empty() && text[..selection.end].ends_with('\n');
    let end = line_end(text, selection.end - usize::from(trailing_line_excluded));
    let block = &text[start..end];
    let uncomment = match command {
        EditCommand::ToggleComment => block
            .split('\n')
            .filter(|line| !line.trim().is_empty())
            .all(is_commented),
        EditCommand::Uncomment => true,
        _ => false,
    };

    let mut after = String::with_capacity(text.len());
    after.push_str(&text[..start]);
    let mut caret = selection.start;
    for (index, line) in block.split('\n').enumerate() {
        if index > 0 {
            after.push('\n');
        }
        let (range, replacement) = line_edit(line, command, uncomment);
        if selection.is_empty() && caret >= start + range.start {
            caret = (caret + replacement.len())
                .saturating_sub(range.len())
                .max(start + range.start);
        }
        after.push_str(&line[..range.start]);
        after.push_str(replacement);
        after.push_str(&line[range.end..]);
    }
    let block_end = after.len() + usize::from(trailing_line_excluded);
    after.push_str(&text[end..]);
    if after == text {
        return None;
    }

    let after_cursor = if selection.is_empty() {
        let mut caret_cursor = cursor.primary;
        caret_cursor.index = after[..caret].chars().count().into();
        CCursorRange::one(caret_cursor)
    } else {
        let low = CCursor::new(after[..start].chars().count());
        let high = CCursor::new(after[..block_end].chars().count());
        if cursor.primary.index < cursor.secondary.index {
            CCursorRange::two(high, low)
        } else {
            CCursorRange::two(low, high)
        }
    };
    Some((after, after_cursor))
}

fn line_edit(line: &str, command: EditCommand, uncomment: bool) -> (Range<usize>, &'static str) {
    match command {
        EditCommand::Indent => (0..0, INDENT),
        EditCommand::Outdent => {
            let removed = if line.starts_with('\t') {
                1
            } else {
                line.bytes()
                    .take(INDENT.len())
                    .take_while(|&byte| byte == b' ')
                    .count()
            };
            (0..removed, "")
        }
        EditCommand::ToggleComment | EditCommand::Uncomment if !line.trim().is_empty() => {
            let leading = indentation(line).len();
            if uncomment {
                let remove = usize::from(line[leading..].starts_with('%'));
                (leading..leading + remove, "")
            } else {
                (leading..leading, "%")
            }
        }
        _ => (0..0, ""),
    }
}

fn insert_newline(text: &str, selection: Range<usize>) -> (String, CCursorRange) {
    let mut after = text.to_owned();
    after.replace_range(selection.clone(), "");
    let caret = selection.start;
    let start = line_start(&after, caret);
    let end = line_end(&after, caret);
    let left = &after[start..caret];
    let right = &after[caret..end];
    let leading = indentation(left);
    let prior = &after[..start];
    let newline = if after[end..].starts_with('\n') && after[..end].ends_with('\r')
        || prior.ends_with("\r\n")
    {
        "\r\n"
    } else {
        "\n"
    };
    let aligned = leading_closer(left)
        .and_then(|marker| opener_indent(prior, marker.name))
        .unwrap_or(leading);
    let mut openers = Vec::new();
    for marker in environment_markers(left) {
        track_environment(&mut openers, marker, aligned);
    }
    let extra = if openers.is_empty() { "" } else { INDENT };

    let mut replacement = format!(
        "{aligned}{}{newline}{aligned}{extra}",
        &left[leading.len()..]
    );
    let mut new_caret = start + replacement.len();
    let mut replace_end = caret;
    if let Some(marker) = leading_closer(right) {
        if openers.last().is_some_and(|(name, _)| *name == marker.name) {
            // Splitting a paired opener and closer leaves the caret on the indented body line.
            replacement.push_str(newline);
            replacement.push_str(aligned);
            replace_end += marker.start;
        } else if let Some(indent) = opener_indent(&after[..caret], marker.name) {
            replacement.truncate(replacement.len() - aligned.len() - extra.len());
            replacement.push_str(indent);
            replace_end += marker.start;
            new_caret = start + replacement.len();
        }
    }
    after.replace_range(start..replace_end, &replacement);
    let cursor = CCursorRange::one(CCursor::new(after[..new_caret].chars().count()));
    (after, cursor)
}

fn opener_indent<'text>(prior: &'text str, name: &str) -> Option<&'text str> {
    let (opening_name, indent) = last_open_environment(prior)?;
    (opening_name == name).then_some(indent)
}

fn last_open_environment(prior: &str) -> Option<(&str, &str)> {
    let mut openers = Vec::new();
    for line in prior.split('\n') {
        let leading = indentation(line);
        for marker in environment_markers(line) {
            track_environment(&mut openers, marker, leading);
        }
    }
    openers.pop()
}

fn track_environment<'text>(
    openers: &mut Vec<(&'text str, &'text str)>,
    marker: EnvironmentMarker<'text>,
    indent: &'text str,
) {
    if marker.opening {
        openers.push((marker.name, indent));
    } else if openers.last().is_some_and(|(name, _)| *name == marker.name) {
        openers.pop();
    }
}

fn leading_closer(line: &str) -> Option<EnvironmentMarker<'_>> {
    let marker = environment_markers(line).next()?;
    (!marker.opening && marker.start == indentation(line).len()).then_some(marker)
}

fn environment_markers(line: &str) -> impl Iterator<Item = EnvironmentMarker<'_>> {
    let mut rest = line;
    std::iter::from_fn(move || {
        while let Some(offset) = rest.find(['\\', '%']) {
            rest = &rest[offset..];
            if rest.starts_with('%') {
                rest = "";
                return None;
            }
            let start = line.len() - rest.len();
            rest = &rest[1..];
            if rest.starts_with(['\\', '%']) {
                // TeX consumes these control symbols as pairs, including escaped percent signs.
                rest = &rest[1..];
                continue;
            }
            let (opening, argument) = if let Some(argument) = rest.strip_prefix("begin") {
                (true, argument)
            } else if let Some(argument) = rest.strip_prefix("end") {
                (false, argument)
            } else {
                continue;
            };
            let Some((name, suffix)) = argument
                .trim_start_matches([' ', '\t'])
                .strip_prefix('{')
                .and_then(|argument| argument.split_once('}'))
            else {
                continue;
            };
            if !name.is_empty() && !name.contains(['{', '\\', '%']) {
                rest = suffix;
                return Some(EnvironmentMarker {
                    name,
                    opening,
                    start,
                    end: line.len() - suffix.len(),
                });
            }
        }
        None
    })
}

fn selected_bytes(text: &str, cursor: CCursorRange) -> Range<usize> {
    let [start, end] = cursor.sorted_cursors();
    let start = usize::from(start.index);
    let end = usize::from(end.index);
    char_range_to_byte(text, start..end).unwrap_or_else(|| {
        let length = text.chars().count();
        char_range_to_byte(text, start.min(length)..end.min(length))
            .expect("clamped character range")
    })
}

fn line_start(text: &str, byte: usize) -> usize {
    text[..byte].rfind('\n').map_or(0, |offset| offset + 1)
}

fn line_end(text: &str, byte: usize) -> usize {
    text[byte..]
        .find('\n')
        .map_or(text.len(), |offset| byte + offset)
}

fn indentation(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

fn is_commented(line: &str) -> bool {
    line[indentation(line).len()..].starts_with('%')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_reversed_unicode_selection_without_touching_the_trailing_line() {
        let text = "đầu\n \tgiữa\n\tcuối";
        let end = "đầu\n \tgiữa\n".chars().count();
        let cursor = CCursorRange::two(CCursor::new(end), CCursor::new(1));
        let (indented, selected) = edit(text, cursor, EditCommand::Indent).unwrap();
        assert_eq!(indented, "  đầu\n   \tgiữa\n\tcuối");
        assert_eq!(usize::from(selected.primary.index), 0);
        assert_eq!(usize::from(selected.secondary.index), end + 4);

        let (restored, selected) = edit(&indented, selected, EditCommand::Outdent).unwrap();
        assert_eq!(restored, text);
        assert_eq!(usize::from(selected.primary.index), 0);
        assert_eq!(usize::from(selected.secondary.index), end);
    }

    #[test]
    fn outdents_up_to_two_spaces_or_one_tab_and_keeps_column_zero() {
        for (before, after) in [
            (" x", "x"),
            ("   x", " x"),
            ("\t\tx", "\tx"),
            ("\t x", " x"),
            (" \tx", "\tx"),
        ] {
            let cursor = CCursorRange::default();
            assert_eq!(
                edit(before, cursor, EditCommand::Outdent),
                Some((after.to_owned(), cursor))
            );
        }
        assert!(edit("x", CCursorRange::default(), EditCommand::Outdent).is_none());
        let (after, cursor) = edit(
            "a\n",
            CCursorRange::one(CCursor::new(2)),
            EditCommand::Indent,
        )
        .unwrap();
        assert_eq!(after, "a\n  ");
        assert_eq!(usize::from(cursor.primary.index), 4);
    }

    #[test]
    fn toggles_mixed_comments_and_strips_only_one_layer() {
        let text = "  \\draw; % inline\n \t\n\t%old\n  \\node{50\\%};\nlast";
        let end = text[..text.rfind("last").unwrap()].chars().count();
        let cursor = CCursorRange::two(CCursor::new(end), CCursor::new(4));
        let (commented, cursor) = edit(text, cursor, EditCommand::ToggleComment).unwrap();
        assert_eq!(
            commented,
            "  %\\draw; % inline\n \t\n\t%%old\n  %\\node{50\\%};\nlast"
        );
        assert_eq!(usize::from(cursor.primary.index), 0);
        assert_eq!(usize::from(cursor.secondary.index), end + 3);
        let (restored, cursor) = edit(&commented, cursor, EditCommand::ToggleComment).unwrap();
        assert_eq!(restored, text);
        let (uncommented, _) = edit(&restored, cursor, EditCommand::Uncomment).unwrap();
        assert_eq!(uncommented, text.replace("%old", "old"));
        let (one_layer, _) =
            edit("  %%keep", CCursorRange::default(), EditCommand::Uncomment).unwrap();
        assert_eq!(one_layer, "  %keep");
        assert!(edit("  \t", CCursorRange::default(), EditCommand::ToggleComment).is_none());
    }

    #[test]
    fn enter_inherits_and_aligns_nested_environment_indentation() {
        let mut text = String::new();
        for (append, after) in [
            (r"\begin{tikzpicture}", "\\begin{tikzpicture}\n  "),
            (r"\begin{scope}", "\\begin{tikzpicture}\n  \\begin{scope}\n    "),
            (r"% \begin{ignored}", "\\begin{tikzpicture}\n  \\begin{scope}\n    % \\begin{ignored}\n    "),
            (r"\node{50\%};", "\\begin{tikzpicture}\n  \\begin{scope}\n    % \\begin{ignored}\n    \\node{50\\%};\n    "),
            (r"\end{scope}", "\\begin{tikzpicture}\n  \\begin{scope}\n    % \\begin{ignored}\n    \\node{50\\%};\n  \\end{scope}\n  "),
            (r"\end{tikzpicture}", "\\begin{tikzpicture}\n  \\begin{scope}\n    % \\begin{ignored}\n    \\node{50\\%};\n  \\end{scope}\n\\end{tikzpicture}\n"),
        ] {
            text.push_str(append);
            let cursor = CCursorRange::one(CCursor::end_of_str(&text));
            let (edited, cursor) = edit(&text, cursor, EditCommand::Enter).unwrap();
            assert_eq!(edited, after);
            assert_eq!(cursor.primary, CCursor::end_of_str(after));
            text = edited;
        }
    }

    #[test]
    fn respects_escaped_percent_and_splits_an_environment_pair() {
        for (line, next_indent) in [
            (r"  \% \begin{scope}", "    "),
            (r"  \\% \begin{scope}", "  "),
            (r"  \\begin{scope}", "  "),
            (r"  \begin{scope} \end{scope}", "  "),
        ] {
            let (after, _) = edit(
                line,
                CCursorRange::one(CCursor::end_of_str(line)),
                EditCommand::Enter,
            )
            .unwrap();
            assert_eq!(after, format!("{line}\n{next_indent}"));
        }

        let prefix = "\t\\begin{scope}";
        let text = format!("{prefix} \\end{{scope}}");
        let (after, cursor) = edit(
            &text,
            CCursorRange::one(CCursor::end_of_str(prefix)),
            EditCommand::Enter,
        )
        .unwrap();
        assert_eq!(after, format!("{prefix}\n\t  \n\t\\end{{scope}}"));
        assert_eq!(usize::from(cursor.primary.index), prefix.len() + 4);

        let text = "\\begin{scope}\r\n  body \\end{scope}";
        let split = text.find("\\end").unwrap();
        let (after, _) = edit(
            text,
            CCursorRange::one(CCursor::new(split)),
            EditCommand::Enter,
        )
        .unwrap();
        assert_eq!(after, "\\begin{scope}\r\n  body \r\n\\end{scope}");
    }

    #[test]
    fn aligns_only_a_matching_line_leading_closer() {
        for (text, expected) in [
            (
                "\t\\begin{scope}\n    \\end{scope}",
                Some("\t\\begin{scope}\n\t\\end{scope}"),
            ),
            ("\\begin{scope}\n  \\end{other}", None),
            ("  % \\begin{scope}\n    \\end{scope}", None),
            ("\\begin{scope}\n  % \\end{scope}", None),
            ("\\begin{scope}\n  \\end{scope}\n  \\end{scope}", None),
        ] {
            let cursor = CCursorRange::one(CCursor::end_of_str(text));
            let aligned = align_typed_closer(text, cursor);
            assert_eq!(aligned.as_ref().map(|(text, _)| text.as_str()), expected);
            if let Some((text, cursor)) = aligned {
                assert_eq!(cursor.primary, CCursor::end_of_str(&text));
            }
        }
    }

    #[test]
    fn a_new_edit_discards_an_undone_branch() {
        let mut text = "x".to_owned();
        let mut state = TextEditState::default();
        let before = editor_cursor(&text, &state);
        let (after, cursor) = edit(&text, before, EditCommand::Indent).unwrap();
        apply_single_step_edit(&mut text, &mut state, after, cursor);
        let mut undoer = state.undoer();
        let (restored_cursor, restored_text) = undoer.undo(&(cursor, text)).unwrap().clone();
        assert_eq!(restored_text, "x");
        assert_eq!(restored_cursor, before);

        text = restored_text;
        state.cursor.set_char_range(Some(restored_cursor));
        state.set_undoer(undoer);
        let (after, cursor) = edit(&text, before, EditCommand::ToggleComment).unwrap();
        apply_single_step_edit(&mut text, &mut state, after, cursor);
        let mut undoer = state.undoer();
        let restored = undoer.undo(&(cursor, text)).unwrap().clone();
        assert_eq!(undoer.redo(&restored).unwrap().1, "%x");
    }
}
