//! Shared completion state and token handling for the desktop editors.

/// Keyboard interception and placeholder navigation.
pub(super) mod keys;
/// Suggestion list layout and rendering.
pub(super) mod popup;

use crate::commands::{self, ActiveToken, Command};
use eframe::egui;
use std::sync::Arc;

/// An active token and its ordered catalog matches.
pub(super) type Suggestions = (ActiveToken, Arc<Vec<Command>>);

/// Cached completion lookup and shortcut state for one editor.
#[derive(Default)]
pub(super) struct CompletionPopupState {
    cached_candidates: Option<CachedCandidates>,
    ctrl_space_held: bool,
}

impl CompletionPopupState {
    /// Resolves catalog matches once per text and character cursor position.
    pub(super) fn resolve_suggestions(
        &mut self,
        text: &str,
        cursor_char: usize,
        implicit_leading_backslash: bool,
    ) -> Option<Suggestions> {
        if let Some(cached) = &self.cached_candidates {
            if cached.text == text
                && cached.cursor_char == cursor_char
                && cached.implicit_leading_backslash == implicit_leading_backslash
            {
                return cached.suggestions.clone();
            }
        }

        let suggestions =
            active_token(text, cursor_char, implicit_leading_backslash).map(|token| {
                let candidates =
                    Arc::new(commands::suggestions_for_token(&token, !token.is_leading));
                (token, candidates)
            });
        self.cached_candidates = Some(CachedCandidates {
            text: text.to_owned(),
            cursor_char,
            implicit_leading_backslash,
            suggestions: suggestions.clone(),
        });
        suggestions
    }

    /// Retains the visible canvas catalog while the caret stays inside its original span.
    pub(super) fn resolve_canvas_suggestions(
        &mut self,
        input: &commands::Input,
    ) -> Option<Suggestions> {
        let text = input.name.as_str();
        let cursor_char = input.cursor;
        let implicit_leading_backslash = input.has_implicit_backslash();
        let query_char = self
            .cached_candidates
            .as_ref()
            .filter(|cached| {
                cached.text == text
                    && cached.implicit_leading_backslash == implicit_leading_backslash
            })
            .filter(|cached| cursor_char <= cached.cursor_char)
            .filter(|cached| {
                cached.suggestions.as_ref().is_some_and(|(token, _)| {
                    token.start_byte == 0 || cursor_char > text[..token.start_byte].chars().count()
                })
            })
            .map_or(cursor_char, |cached| cached.cursor_char);
        self.resolve_suggestions(text, query_char, implicit_leading_backslash)
    }

    /// Drops the cached catalog lookup when the editor closes its completion session.
    pub(super) fn clear_candidates(&mut self) {
        self.cached_candidates = None;
    }
}

/// Extracts the active token, excluding reserved desktop pin commands.
pub(super) fn active_token(
    text: &str,
    cursor_char: usize,
    implicit_leading_backslash: bool,
) -> Option<ActiveToken> {
    let token = commands::active_command_token(text, cursor_char, implicit_leading_backslash)?;
    (!is_reserved_pin_token(text, &token)).then_some(token)
}

/// Reports whether a command prefix belongs to the desktop pin picker.
pub(super) fn is_reserved_pin_prefix(prefix: &str) -> bool {
    matches!(prefix.as_bytes(), b"pin" | [b'p', b'i', b'n', b'0'..=b'9'])
}

/// Determines whether a direct edit should open suggestions for the canvas command buffer.
pub(super) fn should_auto_open_canvas_suggestions(input: &commands::Input) -> bool {
    let Some(token) = input.active_token() else {
        return false;
    };
    if is_reserved_pin_token(&input.name, &token) {
        return false;
    }
    let after = &input.name[token.end_byte..];
    if !input.suggestions_open
        && after
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric())
    {
        return false;
    }
    if token.prefix.contains('{') && after.starts_with('}') {
        return false;
    }
    if token.prefix.ends_with('}') || token.prefix.ends_with(')') {
        let candidates = commands::suggestions_for_token(&token, !token.is_leading);
        if candidates.len() == 1
            && commands::expand_snippet(candidates[0].source, token.is_leading).text == token.prefix
        {
            return false;
        }
    }
    true
}

/// Cycles the selected row and requests scrolling after an Up or Down press.
pub(super) fn cycle_selection(
    selected: &mut usize,
    needs_scroll: &mut bool,
    count: usize,
    key: egui::Key,
) -> bool {
    if count == 0 {
        return false;
    }
    let current = (*selected).min(count - 1);
    *selected = match key {
        egui::Key::ArrowDown => (current + 1) % count,
        egui::Key::ArrowUp => current.checked_sub(1).unwrap_or(count - 1),
        _ => return false,
    };
    *needs_scroll = true;
    true
}

struct CachedCandidates {
    text: String,
    cursor_char: usize,
    implicit_leading_backslash: bool,
    suggestions: Option<Suggestions>,
}

fn is_reserved_pin_token(text: &str, token: &ActiveToken) -> bool {
    let name_start = token.start_byte + usize::from(!token.is_leading);
    let name = text[name_start..]
        .split(|character: char| !character.is_ascii_alphanumeric())
        .next()
        .unwrap_or_default();
    is_reserved_pin_prefix(&token.prefix) || is_reserved_pin_prefix(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_pin_prefixes_are_exact_and_excluded_in_both_editors() {
        for suffix in ["", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"] {
            let name = format!("pin{suffix}");
            assert!(is_reserved_pin_prefix(&name));
            assert!(active_token(&name, 2, true).is_none());
            assert!(active_token(&format!(r"\{name}"), 3, false).is_none());
        }
        for name in ["pi", "ping", "Pin", "pin10", "pin١"] {
            assert!(!is_reserved_pin_prefix(name));
        }
        assert!(active_token("pi", 2, true).is_some());
        assert!(active_token(r"\pi", 3, false).is_some());
    }

    #[test]
    fn candidates_are_reused_only_at_the_same_text_and_character_cursor() {
        let mut state = CompletionPopupState::default();
        let text = r"λ\alpha";
        let (token, original) = state.resolve_suggestions(text, 4, false).unwrap();
        assert_eq!(token.prefix, "al");
        let (_, cached) = state.resolve_suggestions(text, 4, false).unwrap();
        assert!(Arc::ptr_eq(&original, &cached));
        let (token, moved) = state.resolve_suggestions(text, 5, false).unwrap();
        assert_eq!(token.prefix, "alp");
        assert!(!Arc::ptr_eq(&original, &moved));
        let (token, edited) = state.resolve_suggestions(r"λ\aleph", 5, false).unwrap();
        assert_eq!(token.prefix, "ale");
        assert!(!Arc::ptr_eq(&moved, &edited));
    }
}
