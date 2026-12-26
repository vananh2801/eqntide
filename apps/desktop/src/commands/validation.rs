//! Desktop LaTeX validation for Equation Canvas command buffers and `LaTeX source`.

pub(super) const MAX_DEPTH: usize = 64;

/// Returns `true` for desktop LaTeX commands that require non-empty braced arguments.
pub fn is_argument_requiring_command(name: &str) -> bool {
    matches!(
        name,
        "text"
            | "mathbb"
            | "mathfrak"
            | "mathcal"
            | "mathscr"
            | "mathrm"
            | "mathbf"
            | "mathit"
            | "boldsymbol"
            | "operatorname"
            | "mathord"
            | "hspace"
            | "textstyle"
            | "displaystyle"
            | "enclose"
    )
}

/// Validates desktop LaTeX input (both Equation Canvas command buffers and `LaTeX source`)
/// for argument completeness, balanced `\left`/`\right` fences, nesting depth, and specialized
/// font-alphabet constraints.
pub fn validate_desktop_latex(source: &str) -> Result<(), String> {
    validate_desktop_latex_depth(source, 0)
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
        let Some(ch) = self.peek_char() else {
            return false;
        };
        if ch == '\\' {
            self.pos += 1;
            let Some(next) = self.peek_char() else {
                return false;
            };
            if next.is_ascii_alphabetic() {
                while self
                    .peek_char()
                    .is_some_and(|next_ch| next_ch.is_ascii_alphabetic())
                {
                    self.pos += 1;
                }
            } else {
                self.pos += next.len_utf8();
            }
            return true;
        }
        if matches!(
            ch,
            '(' | ')'
                | '['
                | ']'
                | '|'
                | '.'
                | '/'
                | '<'
                | '>'
                | '⟨'
                | '⟩'
                | '⌊'
                | '⌋'
                | '⌈'
                | '⌉'
                | '⟦'
                | '⟧'
                | '‖'
        ) {
            self.pos += ch.len_utf8();
            return true;
        }
        false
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
                "text" => {
                    scanner.skip_ws();
                    let Some(inner) = scanner.read_braced(atom_base_depth)? else {
                        return Err(bare_command_error("text"));
                    };
                    if inner.is_empty() {
                        return Err(bare_command_error("text"));
                    }
                }
                "mathbb" | "mathcal" | "mathscr" | "mathfrak" => {
                    scanner.skip_ws();
                    let Some(inner) = scanner.read_braced(atom_base_depth)? else {
                        return Err(bare_command_error(cmd));
                    };
                    let trimmed = inner.trim();
                    if trimmed.is_empty() {
                        return Err(bare_command_error(cmd));
                    }
                    validate_specialized_alphabet(cmd, trimmed)?;
                }
                "mathrm" | "mathbf" | "mathit" | "boldsymbol" | "operatorname" | "textstyle"
                | "displaystyle" | "mathord" => {
                    scanner.skip_ws();
                    let Some(inner) = scanner.read_braced(atom_base_depth)? else {
                        return Err(bare_command_error(cmd));
                    };
                    if inner.trim().is_empty() {
                        return Err(bare_command_error(cmd));
                    }
                    validate_desktop_latex_depth(inner, atom_base_depth + 1)?;
                }
                "hspace" => {
                    scanner.skip_ws();
                    let Some(inner) = scanner.read_braced(atom_base_depth)? else {
                        return Err(bare_command_error("hspace"));
                    };
                    if inner.trim().is_empty() {
                        return Err(bare_command_error("hspace"));
                    }
                }
                "enclose" => {
                    scanner.skip_ws();
                    let Some(notation) = scanner.read_braced(atom_base_depth)? else {
                        return Err(bare_command_error("enclose"));
                    };
                    if notation.trim().is_empty() {
                        return Err(bare_command_error("enclose"));
                    }
                    scanner.skip_ws();
                    let Some(body) = scanner.read_braced(atom_base_depth)? else {
                        return Err(bare_command_error("enclose"));
                    };
                    if body.trim().is_empty() {
                        return Err(bare_command_error("enclose"));
                    }
                    validate_desktop_latex_depth(body, atom_base_depth + 1)?;
                }
                "sqrt" => {
                    let saved = scanner.pos;
                    scanner.skip_ws();
                    if let Some(degree) = scanner.read_bracketed(atom_base_depth)? {
                        validate_desktop_latex_depth(degree, atom_base_depth + 1)?;
                    } else if scanner.rest().starts_with('[') {
                        scanner.pos = saved;
                        continue;
                    }
                    let arg_saved = scanner.pos;
                    scanner.skip_ws();
                    if let Some(radicand) = scanner.read_braced(atom_base_depth)? {
                        validate_desktop_latex_depth(radicand, atom_base_depth + 1)?;
                    } else {
                        scanner.pos = arg_saved;
                    }
                }
                "frac" | "dfrac" | "tfrac" | "binom" | "dbinom" | "tbinom" | "overset"
                | "underset" => {
                    let first_saved = scanner.pos;
                    scanner.skip_ws();
                    if let Some(first) = scanner.read_braced(atom_base_depth)? {
                        validate_desktop_latex_depth(first, atom_base_depth + 1)?;
                        let second_saved = scanner.pos;
                        scanner.skip_ws();
                        if let Some(second) = scanner.read_braced(atom_base_depth)? {
                            validate_desktop_latex_depth(second, atom_base_depth + 1)?;
                        } else {
                            scanner.pos = second_saved;
                        }
                    } else {
                        scanner.pos = first_saved;
                    }
                }
                "underline" | "overline" | "slashed" | "bm" | "symbf" | "mathsf" | "texttt"
                | "textit" | "textbf" => {
                    let arg_saved = scanner.pos;
                    scanner.skip_ws();
                    if let Some(inner) = scanner.read_braced(atom_base_depth)? {
                        validate_desktop_latex_depth(inner, atom_base_depth + 1)?;
                    } else {
                        scanner.pos = arg_saved;
                    }
                }
                _ => {}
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

fn bare_command_error(name: &str) -> String {
    match name {
        "text" => r"Invalid LaTeX command. Use \text{...} to insert text.".into(),
        "enclose" => r"Invalid LaTeX command. Use \enclose{notation}{...} with non-empty notation and body arguments.".into(),
        "textstyle" | "displaystyle" => format!(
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

fn validate_specialized_alphabet(cmd: &str, trimmed: &str) -> Result<(), String> {
    let valid = match cmd {
        "mathbb" => trimmed
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch == 'k'),
        "mathcal" => trimmed
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch == 'l'),
        "mathscr" | "mathfrak" => trimmed.chars().all(|ch| ch.is_ascii_alphabetic()),
        _ => true,
    };
    if valid {
        return Ok(());
    }
    Err(match cmd {
        "mathbb" => r"Invalid LaTeX command: \mathbb{...} supports only uppercase A-Z and k (no digits, operators, or nested scripts; place exponents outside like \mathbb{R}^2).".into(),
        "mathcal" => r"Invalid LaTeX command: \mathcal{...} supports only uppercase A-Z and l (no digits, operators, or nested scripts; place exponents outside like \mathcal{A}^2).".into(),
        "mathscr" => r"Invalid LaTeX command: \mathscr{...} supports only letters A-Z and a-z (no digits, operators, or nested scripts; place exponents outside like \mathscr{A}^2).".into(),
        "mathfrak" => r"Invalid LaTeX command: \mathfrak{...} supports only letters A-Z and a-z (no digits, operators, or nested scripts; place exponents outside like \mathfrak{g}^2).".into(),
        _ => bare_command_error(cmd),
    })
}

fn match_style_group_prefix(inner: &str) -> Option<(&'static str, &str)> {
    let trimmed = inner.trim_start();
    for cmd in ["textstyle", "displaystyle"] {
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
