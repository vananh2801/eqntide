//! Cleanup conversion stages.

// ── Text Escaping & Whitespace Cleanup ───────────────────────────────────────

/// Internal conversion stage helper.
pub(super) fn trim_trailing_whitespace(out: &mut String) {
    while out.ends_with(' ') {
        out.pop();
    }
}

/// Internal conversion stage helper.
pub(super) fn escape_latex_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '{' => escaped.push_str("\\{"),
            '}' => escaped.push_str("\\}"),
            '%' => escaped.push_str("\\%"),
            '&' => escaped.push_str("\\&"),
            '$' => escaped.push_str("\\$"),
            '#' => escaped.push_str("\\#"),
            '_' => escaped.push_str("\\_"),
            '\\' => escaped.push_str("\\textbackslash{}"),
            '~' => escaped.push_str("\\textasciitilde{}"),
            '^' => escaped.push_str("\\textasciicircum{}"),
            '\u{00A0}' => escaped.push(' '),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Internal conversion stage helper.
pub(super) fn clean_latex_output(raw: &str) -> String {
    // Collapse math-mode whitespace while copying `\text{...}` arguments verbatim.
    const TEXT_START: &str = r"\text{";
    let mut result = String::with_capacity(raw.len());
    let mut prev_space = false;
    let mut chars = raw.char_indices();
    let mut text_depth = 0;
    let mut escaped = false;
    while let Some((offset, ch)) = chars.next() {
        if text_depth > 0 {
            result.push(ch);
            if !escaped {
                match ch {
                    '{' => text_depth += 1,
                    '}' => text_depth -= 1,
                    _ => {}
                }
            }
        } else if !escaped && ch == '\\' && raw[offset..].starts_with(TEXT_START) {
            result.push_str(TEXT_START);
            for _ in 1..TEXT_START.len() {
                chars.next();
            }
            text_depth = 1;
            prev_space = false;
            continue;
        } else if ch.is_whitespace() {
            if !prev_space {
                result.push(' ');
                prev_space = true;
            }
        } else {
            result.push(ch);
            prev_space = false;
        }
        escaped = !escaped && ch == '\\';
    }
    result.trim().to_string()
}
