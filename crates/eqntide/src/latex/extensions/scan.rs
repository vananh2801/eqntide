//! Shared UTF-8 cursor and token scanning for the extension passes.

use crate::latex::validation::{fence_delimiter_token, MAX_DEPTH};
use crate::{Error, Result};

/// A byte cursor whose reads advance along UTF-8 character boundaries.
pub(super) struct Cursor<'a> {
    pub(super) source: &'a str,
    pub(super) pos: usize,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self { source, pos: 0 }
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.source[self.pos..].chars().next()
    }

    pub(super) fn next(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.pos += character.len_utf8();
        Some(character)
    }

    pub(super) fn whitespace(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.next();
        }
    }

    /// Read the command after a backslash, with no leading backslash in the result.
    pub(super) fn command(&mut self) -> &'a str {
        debug_assert_eq!(self.peek(), Some('\\'));
        self.pos += 1;
        let start = self.pos;
        self.pos += command_len(&self.source[start..]);
        &self.source[start..self.pos]
    }

    /// Inspect a command name without advancing the cursor.
    pub(super) fn peek_command(&self) -> Option<&'a str> {
        let tail = self.source[self.pos..].strip_prefix('\\')?;
        let length = command_len(tail);
        (length != 0).then(|| &tail[..length])
    }

    /// Read a token, including the whole command when it starts with a backslash.
    pub(super) fn read_token(&mut self, missing: &str) -> Result<()> {
        if self.peek() == Some('\\') {
            self.command();
        } else if self.next().is_none() {
            return Err(error(missing));
        }
        Ok(())
    }

    /// Read a fence delimiter, accepting the same fallback tokens as the parser.
    pub(super) fn read_delimiter(&mut self) -> Result<&'a str> {
        let start = self.pos;
        if let Some(delimiter) = fence_delimiter_token(&self.source[start..]) {
            self.pos += delimiter.len();
        } else {
            self.read_token("missing delimiter")?;
        }
        Ok(&self.source[start..self.pos])
    }

    /// Read a group body and return its start offset, preserving escaped characters.
    pub(super) fn read_braced(&mut self, depth: usize, unclosed: &str) -> Result<(&'a str, usize)> {
        if self.next() != Some('{') {
            return Err(error("expected '{'"));
        }
        let begin = self.pos;
        let mut level = 1;
        check_depth(depth, level)?;
        while let Some(character) = self.next() {
            match character {
                '\\' => {
                    self.next();
                }
                '{' => {
                    level += 1;
                    check_depth(depth, level)?;
                }
                '}' => {
                    level -= 1;
                    if level == 0 {
                        return Ok((&self.source[begin..self.pos - 1], begin));
                    }
                }
                _ => {}
            }
        }
        Err(error(unclosed))
    }
}

/// Check a nested scan against the extension parser's depth budget.
pub(super) fn check_depth(depth: usize, additional: usize) -> Result<()> {
    if depth.saturating_add(additional) > MAX_DEPTH {
        return Err(error(format!(
            "expression nesting exceeds {MAX_DEPTH} levels"
        )));
    }
    Ok(())
}

/// Construct a LaTeX parsing error with the shared diagnostic prefix.
pub(super) fn error(message: impl Into<String>) -> Error {
    Error::Xml(format!("LaTeX parsing error: {}", message.into()))
}

fn command_len(tail: &str) -> usize {
    let letters = tail.bytes().take_while(u8::is_ascii_alphabetic).count();
    if letters == 0 {
        tail.chars().next().map_or(0, char::len_utf8)
    } else {
        letters
    }
}
