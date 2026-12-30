//! Desktop LaTeX validation for Equation Canvas command buffers and `LaTeX source`.

use eqntide::latex::validation::{
    command_arguments, fence_delimiter_token, CommandArguments, SpecializedAlphabet, MAX_DEPTH,
    STYLE_DECLARATIONS,
};

/// Returns whether the command requires non-empty braced arguments.
pub(super) fn is_argument_requiring_command(name: &str) -> bool {
    command_arguments(name).required_arity() > 0
}

/// Validates desktop LaTeX input (both Equation Canvas command buffers and `LaTeX source`)
/// for argument completeness, balanced `\left`/`\right` fences, nesting depth, and specialized
/// font-alphabet constraints.
pub fn validate_desktop_latex(source: &str) -> Result<(), String> {
    validate_desktop_latex_depth(source, 0)
}

/// Splits the start of a scoped group into a style declaration and its remaining text.
pub(super) fn match_style_group_prefix(inner: &str) -> Option<(&'static str, &str)> {
    let trimmed = inner.trim_start();
    for &cmd in STYLE_DECLARATIONS {
        if let Some(after_cmd) = trimmed
            .strip_prefix('\\')
            .and_then(|rest| rest.strip_prefix(cmd))
        {
            if after_cmd.is_empty() || !after_cmd.as_bytes()[0].is_ascii_alphabetic() {
                return Some((cmd, after_cmd));
            }
        }
    }
    None
}

struct Scanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn read_delimiter_token(&mut self) -> bool {
        let Some(token) = fence_delimiter_token(self.rest()) else {
            return false;
        };
        self.pos += token.len();
        true
    }

    fn read_braced(&mut self, base_depth: usize) -> Result<Option<&'a str>, String> {
        if !self.rest().starts_with('{') {
            return Ok(None);
        }
        let start = self.pos + 1;
        let mut brace_depth = 1usize;
        if base_depth + brace_depth > MAX_DEPTH {
            return Err(nesting_depth_error());
        }
        let mut escaped = false;
        for (offset, ch) in self.src[start..].char_indices() {
            if !escaped {
                match ch {
                    '{' => {
                        brace_depth += 1;
                        if base_depth + brace_depth > MAX_DEPTH {
                            return Err(nesting_depth_error());
                        }
                    }
                    '}' => {
                        brace_depth -= 1;
                        if brace_depth == 0 {
                            let end = start + offset;
                            self.pos = end + 1;
                            return Ok(Some(&self.src[start..end]));
                        }
                    }
                    _ => {}
                }
            }
            escaped = !escaped && ch == '\\';
        }
        Ok(None)
    }

    fn read_bracketed(&mut self, base_depth: usize) -> Result<Option<&'a str>, String> {
        if !self.rest().starts_with('[') {
            return Ok(None);
        }
        let start = self.pos + 1;
        let mut bracket_depth = 1usize;
        if base_depth + bracket_depth > MAX_DEPTH {
            return Err(nesting_depth_error());
        }
        let mut escaped = false;
        for (offset, ch) in self.src[start..].char_indices() {
            if !escaped {
                match ch {
                    '[' => {
                        bracket_depth += 1;
                        if base_depth + bracket_depth > MAX_DEPTH {
                            return Err(nesting_depth_error());
                        }
                    }
                    ']' => {
                        bracket_depth -= 1;
                        if bracket_depth == 0 {
                            let end = start + offset;
                            self.pos = end + 1;
                            return Ok(Some(&self.src[start..end]));
                        }
                    }
                    _ => {}
                }
            }
            escaped = !escaped && ch == '\\';
        }
        Ok(None)
    }
}

fn validate_desktop_latex_depth(source: &str, depth: usize) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(nesting_depth_error());
    }
    let mut scanner = Scanner {
        src: source,
        pos: 0,
    };
    let mut left_depth = 0usize;
    let mut env_depth = 0usize;
    let mut script_depth = 0usize;
    let mut expecting_script_atom = false;
    while let Some(ch) = scanner.peek_char() {
        let current_depth = depth + left_depth + env_depth;
        let mut was_script_atom = false;
        if matches!(ch, '^' | '_') {
            script_depth += 1;
            if current_depth + script_depth > MAX_DEPTH {
                return Err(nesting_depth_error());
            }
            expecting_script_atom = true;
        } else if !ch.is_whitespace() {
            was_script_atom = expecting_script_atom;
            if !expecting_script_atom {
                script_depth = 0;
            }
            expecting_script_atom = false;
        }
        let atom_base_depth = if was_script_atom {
            current_depth + script_depth - 1
        } else {
            current_depth
        };
        if ch == '{' {
            let saved = scanner.pos;
            if let Some(inner) = scanner.read_braced(atom_base_depth)? {
                if let Some((cmd, body)) = match_style_group_prefix(inner) {
                    if body.trim().is_empty() {
                        return Err(bare_command_error(cmd));
                    }
                    validate_desktop_latex_depth(body, atom_base_depth + 1)?;
                } else {
                    validate_desktop_latex_depth(inner, atom_base_depth + 1)?;
                }
            } else {
                if let Some((cmd, _)) = match_style_group_prefix(&scanner.src[saved + 1..]) {
                    return Err(bare_command_error(cmd));
                }
                scanner.pos = saved + 1;
            }
            continue;
        }
        if ch == '\\' {
            scanner.pos += 1;
            let Some(next) = scanner.peek_char() else {
                break;
            };
            if !next.is_ascii_alphabetic() {
                scanner.pos += next.len_utf8();
                continue;
            }
            let cmd_start = scanner.pos;
            while scanner
                .peek_char()
                .is_some_and(|next_ch| next_ch.is_ascii_alphabetic())
            {
                scanner.pos += 1;
            }
            let cmd = &scanner.src[cmd_start..scanner.pos];
            match cmd {
                "left" => {
                    scanner.skip_ws();
                    if !scanner.read_delimiter_token() {
                        return Err(
                            r"Invalid LaTeX command. Use \left...\right with matching delimiters."
                                .into(),
                        );
                    }
                    left_depth += 1;
                    if depth + left_depth + env_depth > MAX_DEPTH {
                        return Err(nesting_depth_error());
                    }
                }
                "right" => {
                    if left_depth == 0 {
                        return Err(
                            r"Invalid LaTeX command. Unmatched \right delimiter without a preceding \left."
                                .into(),
                        );
                    }
                    left_depth -= 1;
                    scanner.skip_ws();
                    if !scanner.read_delimiter_token() {
                        return Err(
                            r"Invalid LaTeX command. Use \left...\right with a closing delimiter."
                                .into(),
                        );
                    }
                }
                "middle" => {
                    if left_depth == 0 {
                        return Err(
                            r"Invalid LaTeX command. \middle must appear between \left and \right."
                                .into(),
                        );
                    }
                    scanner.skip_ws();
                    if !scanner.read_delimiter_token() {
                        return Err(
                            r"Invalid LaTeX command. \middle requires a delimiter token.".into(),
                        );
                    }
                }
                "begin" => {
                    env_depth += 1;
                    if depth + left_depth + env_depth > MAX_DEPTH {
                        return Err(nesting_depth_error());
                    }
                }
                "end" => {
                    env_depth = env_depth.saturating_sub(1);
                }
                _ => validate_command_arguments(&mut scanner, cmd, atom_base_depth)?,
            }
            continue;
        }
        scanner.pos += ch.len_utf8();
        if ch.is_ascii_digit() {
            let mut has_point = false;
            while let Some(next) = scanner.peek_char() {
                if next == '.' && !has_point {
                    has_point = true;
                } else if !next.is_ascii_digit() {
                    break;
                }
                scanner.pos += 1;
            }
        }
    }
    if left_depth > 0 {
        return Err(
            r"Invalid LaTeX command. Unclosed \left delimiter must end with \right.".into(),
        );
    }
    Ok(())
}

fn validate_command_arguments(
    scanner: &mut Scanner<'_>,
    cmd: &str,
    depth: usize,
) -> Result<(), String> {
    let arguments = command_arguments(cmd);
    match arguments {
        CommandArguments::None => {}
        CommandArguments::Text
        | CommandArguments::Literal
        | CommandArguments::Math
        | CommandArguments::StyleDeclaration
        | CommandArguments::Alphabet(_)
        | CommandArguments::Enclosure => {
            for idx in 0..arguments.required_arity() {
                scanner.skip_ws();
                let Some(inner) = scanner.read_braced(depth)? else {
                    return Err(bare_command_error(cmd));
                };
                let content = if arguments == CommandArguments::Text {
                    inner
                } else {
                    inner.trim()
                };
                if content.is_empty() {
                    return Err(bare_command_error(cmd));
                }
                match arguments {
                    CommandArguments::Alphabet(alphabet) => {
                        validate_specialized_alphabet(alphabet, content)?
                    }
                    CommandArguments::Math | CommandArguments::StyleDeclaration => {
                        validate_desktop_latex_depth(inner, depth + 1)?
                    }
                    CommandArguments::Enclosure if idx == 1 => {
                        validate_desktop_latex_depth(inner, depth + 1)?
                    }
                    _ => {}
                }
            }
        }
        CommandArguments::MathIfBraced(arity) => {
            for _ in 0..arity {
                let saved = scanner.pos;
                scanner.skip_ws();
                let Some(inner) = scanner.read_braced(depth)? else {
                    scanner.pos = saved;
                    break;
                };
                validate_desktop_latex_depth(inner, depth + 1)?;
            }
        }
        CommandArguments::Root => {
            let saved = scanner.pos;
            scanner.skip_ws();
            if let Some(degree) = scanner.read_bracketed(depth)? {
                validate_desktop_latex_depth(degree, depth + 1)?;
            } else if scanner.rest().starts_with('[') {
                scanner.pos = saved;
                return Ok(());
            }
            let arg_saved = scanner.pos;
            scanner.skip_ws();
            if let Some(radicand) = scanner.read_braced(depth)? {
                validate_desktop_latex_depth(radicand, depth + 1)?;
            } else {
                scanner.pos = arg_saved;
            }
        }
    }
    Ok(())
}

fn bare_command_error(name: &str) -> String {
    match name {
        "text" => r"Invalid LaTeX command. Use \text{...} to insert text.".into(),
        "enclose" => r"Invalid LaTeX command. Use \enclose{notation}{...} with non-empty notation and body arguments.".into(),
        _ if STYLE_DECLARATIONS.contains(&name) => format!(
            r"Invalid LaTeX command. Use \{name}{{...}} or {{\{name} ...}} with a non-empty body."
        ),
        _ => format!(
            r"Invalid LaTeX command. Use \{name}{{...}} with a non-empty braced argument."
        ),
    }
}

fn nesting_depth_error() -> String {
    format!("Invalid LaTeX command: nesting depth exceeds maximum allowed ({MAX_DEPTH}).")
}

fn validate_specialized_alphabet(
    alphabet: SpecializedAlphabet,
    trimmed: &str,
) -> Result<(), String> {
    if alphabet.accepts(trimmed) {
        return Ok(());
    }
    Err(match alphabet {
        SpecializedAlphabet::DoubleStruck => r"Invalid LaTeX command: \mathbb{...} supports only uppercase A-Z and k (no digits, operators, or nested scripts; place exponents outside like \mathbb{R}^2).".into(),
        SpecializedAlphabet::Calligraphic => r"Invalid LaTeX command: \mathcal{...} supports only uppercase A-Z and l (no digits, operators, or nested scripts; place exponents outside like \mathcal{A}^2).".into(),
        SpecializedAlphabet::Script => r"Invalid LaTeX command: \mathscr{...} supports only letters A-Z and a-z (no digits, operators, or nested scripts; place exponents outside like \mathscr{A}^2).".into(),
        SpecializedAlphabet::Fraktur => r"Invalid LaTeX command: \mathfrak{...} supports only letters A-Z and a-z (no digits, operators, or nested scripts; place exponents outside like \mathfrak{g}^2).".into(),
    })
}
