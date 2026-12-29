//! Scan TeX document and picture boundaries with UTF-16 offsets for Office hosts.

use serde::Serialize;

const DOCUMENT_CLASS: &str = r"\documentclass";
const DOCUMENT_END: &str = r"\end{document}";
const PICTURE_BEGIN: &str = r"\begin{tikzpicture}";
const PICTURE_END: &str = r"\end{tikzpicture}";

/// A replaceable TikZ source span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TikzMatch {
    /// Inclusive UTF-16 start offset.
    pub utf16_start: usize,
    /// Exclusive UTF-16 end offset.
    pub utf16_end: usize,
    /// Exact document text within the span.
    pub raw: String,
    /// Source to compile, including its surrounding environment.
    pub code: String,
}

/// TikZ spans in document order and the span at the requested caret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TikzAnalyzeResult {
    /// Non-overlapping source spans.
    pub matches: Vec<TikzMatch>,
    /// Index of the enclosing span, including its end boundary.
    pub enclosing_index: Option<usize>,
}

/// Find complete TikZ pictures and prefer their enclosing complete TeX documents.
pub fn analyze_tikz_spans(text: &str, caret_utf16: Option<usize>) -> TikzAnalyzeResult {
    let mut spans = Vec::new();
    let mut document = None;
    let mut picture_start = Position::default();
    let mut picture_depth = 0;
    let mut end = Position::default();

    while end.byte < text.len() {
        let start = end;
        let remaining = &text[start.byte..];
        let command = [DOCUMENT_CLASS, DOCUMENT_END, PICTURE_BEGIN, PICTURE_END]
            .into_iter()
            .find(|command| remaining.starts_with(command));
        if let Some(command) = command {
            end.advance(command);
            match command {
                DOCUMENT_CLASS if picture_depth == 0 => {
                    document = Some(Document {
                        start,
                        first_picture: spans.len(),
                        has_picture: false,
                    });
                }
                DOCUMENT_END => {
                    if let Some(document) = document.take().filter(|doc| doc.has_picture) {
                        spans.truncate(document.first_picture);
                        spans.push((document.start, end));
                        picture_depth = 0;
                    }
                }
                PICTURE_BEGIN => {
                    if picture_depth == 0 {
                        picture_start = start;
                    }
                    if let Some(document) = &mut document {
                        document.has_picture = true;
                    }
                    picture_depth += 1;
                }
                PICTURE_END if picture_depth > 0 => {
                    picture_depth -= 1;
                    if picture_depth == 0 {
                        spans.push((picture_start, end));
                    }
                }
                _ => {}
            }
        } else if remaining.starts_with('%') {
            let newline = remaining
                .find(['\r', '\n', '\u{000b}'])
                .unwrap_or(remaining.len());
            end.advance(&remaining[..newline]);
        } else {
            let len = next_non_comment_token_len(remaining);
            end.advance(&remaining[..len]);
        }
    }

    let matches: Vec<_> = spans
        .into_iter()
        .map(|(start, end)| {
            let raw = text[start.byte..end.byte].to_owned();
            TikzMatch {
                utf16_start: start.utf16,
                utf16_end: end.utf16,
                code: crate::latex::normalize_source_lines(&raw),
                raw,
            }
        })
        .collect();
    let enclosing_index = caret_utf16.and_then(|caret| {
        matches
            .iter()
            .position(|span| (span.utf16_start..=span.utf16_end).contains(&caret))
    });
    TikzAnalyzeResult {
        matches,
        enclosing_index,
    }
}

/// Find byte spans `(start, end)` of complete `\begin{tikzpicture}...\end{tikzpicture}` blocks.
pub(crate) fn find_tikzpicture_byte_spans(text: &str) -> Vec<(usize, usize)> {
    if !text.contains(PICTURE_BEGIN) {
        return Vec::new();
    }

    let mut spans = Vec::new();
    let mut picture_start = 0usize;
    let mut picture_depth = 0usize;
    let mut pos = 0usize;

    while pos < text.len() {
        let remaining = &text[pos..];
        if remaining.starts_with(PICTURE_BEGIN) {
            if picture_depth == 0 {
                picture_start = pos;
            }
            picture_depth += 1;
            pos += PICTURE_BEGIN.len();
        } else if remaining.starts_with(PICTURE_END) {
            pos += PICTURE_END.len();
            if picture_depth > 0 {
                picture_depth -= 1;
                if picture_depth == 0 {
                    spans.push((picture_start, pos));
                }
            }
        } else if remaining.starts_with('%') {
            let newline = remaining
                .find(['\r', '\n', '\u{000b}'])
                .unwrap_or(remaining.len());
            pos += newline;
        } else {
            pos += next_non_comment_token_len(remaining);
        }
    }

    spans
}

#[derive(Clone, Copy, Default)]
struct Position {
    byte: usize,
    utf16: usize,
}

impl Position {
    fn advance(&mut self, text: &str) {
        self.byte += text.len();
        self.utf16 += text.encode_utf16().count();
    }
}

struct Document {
    start: Position,
    first_picture: usize,
    has_picture: bool,
}

fn next_non_comment_token_len(remaining: &str) -> usize {
    let mut chars = remaining.chars();
    let first = chars.next().expect("nonempty input");
    let mut len = first.len_utf8();
    if first == '\\' {
        len += chars.next().map_or(0, char::len_utf8);
    }
    len
}
