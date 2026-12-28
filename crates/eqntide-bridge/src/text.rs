//! Sanitize user-facing text and bound diagnostic previews.

/// Whitespace and terminal-control handling for each text destination.
#[derive(Clone, Copy)]
pub(crate) enum TextStyle {
    Log,
    DialogSingleLine,
    DialogMultiline,
}

/// Remove terminal control sequences and cap the display text by character count.
pub(crate) fn sanitize_text(raw: &str, limit: usize, style: TextStyle) -> String {
    let is_log = matches!(style, TextStyle::Log);
    let raw = if is_log { raw.trim() } else { raw };
    let mut chars = raw.chars().peekable();
    let mut cleaned = String::new();
    let mut count = 0;
    while let Some(character) = chars.next() {
        if is_log && count == limit {
            break;
        }
        let visible = match character {
            '\x1b' => {
                skip_escape(&mut chars, is_log);
                None
            }
            '\u{009b}' if !is_log => {
                skip_csi(&mut chars);
                None
            }
            '\u{0090}' | '\u{0098}' | '\u{009d}' | '\u{009e}' | '\u{009f}' if !is_log => {
                skip_control_string(&mut chars, is_log);
                None
            }
            character if !character.is_control() => Some(character),
            control => visible_whitespace(control, chars.peek().copied(), style),
        };
        if let Some(character) = visible {
            cleaned.push(character);
            count += 1;
        }
    }
    if is_log {
        cleaned
    } else {
        cleaned
            .trim()
            .chars()
            .take(limit)
            .collect::<String>()
            .trim()
            .to_owned()
    }
}

/// Truncate at a Unicode character boundary and append an ellipsis when needed.
pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    let Some((end, _)) = text.char_indices().nth(max_chars) else {
        return text.to_owned();
    };
    format!("{}...", &text[..end])
}

fn visible_whitespace(character: char, next: Option<char>, style: TextStyle) -> Option<char> {
    match (style, character) {
        (TextStyle::Log, '\r' | '\n' | '\t') => Some(' '),
        (TextStyle::DialogSingleLine, '\r') if next != Some('\n') => Some(' '),
        (TextStyle::DialogSingleLine, '\n') => Some(' '),
        (TextStyle::DialogSingleLine | TextStyle::DialogMultiline, '\n' | '\t') => Some(character),
        _ => None,
    }
}

fn skip_escape(chars: &mut std::iter::Peekable<impl Iterator<Item = char>>, is_log: bool) {
    match chars.peek().copied() {
        Some('[') => {
            chars.next();
            skip_csi(chars);
        }
        Some(']') => {
            chars.next();
            skip_control_string(chars, is_log);
        }
        Some('P' | 'X' | '^' | '_') if !is_log => {
            chars.next();
            skip_control_string(chars, is_log);
        }
        Some(next) if is_log => {
            if ('@'..='_').contains(&next) {
                chars.next();
            }
        }
        Some(_) => {
            for escaped in chars.by_ref() {
                if !(' '..='/').contains(&escaped) {
                    break;
                }
            }
        }
        None => {}
    }
}

fn skip_csi(chars: &mut impl Iterator<Item = char>) {
    for character in chars.by_ref() {
        if ('@'..='~').contains(&character) {
            break;
        }
    }
}

fn skip_control_string(chars: &mut std::iter::Peekable<impl Iterator<Item = char>>, is_log: bool) {
    while let Some(character) = chars.next() {
        if character == '\x07' || (!is_log && character == '\u{009c}') {
            break;
        }
        if character == '\x1b' && chars.peek() == Some(&'\\') {
            chars.next();
            break;
        }
    }
}
