//! Pure-Rust, linear-time LaTeX delimiter scanner with UTF-16 offset mapping.

use super::{AnalyzeLatexRequest, AnalyzeLatexResponse, LatexMatch};

use crate::error::{ServiceError, ServiceErrorKind};

/// Default maximum matched LaTeX span length in UTF-16 code units.
pub const DEFAULT_MAX_MATCH_LEN: usize = 2000;

const BARE_LATEX_MAX_LEN: usize = 1000;
const BARE_EQUATION_MAX_LEN: usize = 120;
const TIKZ_BEGIN_MARKER: &str = r"\begin{tikzpicture}";
const TIKZ_END_MARKER: &str = r"\end{tikzpicture}";
const BARE_LATEX_MARKERS: &[&str] = &[
    r"\frac", r"\dfrac", r"\sqrt", r"\sum", r"\int", r"\alpha", r"\beta", r"\gamma", r"\times",
    r"\pm", r"\le", r"\ge", r"\ne",
];

/// Analyze text for delimited LaTeX formulas, optional caret enclosure, and bare-formula cues.
pub fn analyze_latex(
    req: &AnalyzeLatexRequest,
) -> std::result::Result<AnalyzeLatexResponse, ServiceError> {
    let mode = AnalyzeMode::parse(req.mode.as_deref())?;
    let selection_window = resolve_selection_window(
        &req.text,
        req.selection_start_utf16,
        req.selection_end_utf16,
    )?;
    let max_match_len = req.max_match_len.unwrap_or(DEFAULT_MAX_MATCH_LEN);
    let tikz_spans = crate::tikz::find_tikzpicture_byte_spans(&req.text);

    let matches = match mode {
        AnalyzeMode::BareCheck => Vec::new(),
        AnalyzeMode::Delimited | AnalyzeMode::Caret => match selection_window {
            Some(window) => {
                let target_text = &req.text[window.start_byte..window.end_byte];
                let clipped_tikz_spans: Vec<(usize, usize)> = tikz_spans
                    .iter()
                    .filter(|&&(span_start, span_end)| {
                        span_start < window.end_byte && window.start_byte < span_end
                    })
                    .map(|&(span_start, span_end)| {
                        (
                            span_start.max(window.start_byte) - window.start_byte,
                            span_end.min(window.end_byte) - window.start_byte,
                        )
                    })
                    .collect();
                scan_delimited_latex_with_tikz(target_text, max_match_len, &clipped_tikz_spans)
            }
            None => scan_delimited_latex_with_tikz(&req.text, max_match_len, &tikz_spans),
        },
    };
    let enclosing_index = match mode {
        AnalyzeMode::BareCheck => None,
        AnalyzeMode::Delimited | AnalyzeMode::Caret => req.caret_utf16.and_then(|caret| {
            matches
                .iter()
                .position(|item| item.utf16_start <= caret && caret <= item.utf16_end)
        }),
    };
    let bare_latex = match selection_window {
        Some(window) => {
            if window.start_byte == window.end_byte
                || tikz_spans.iter().any(|&(span_start, span_end)| {
                    span_start < window.end_byte && window.start_byte < span_end
                })
            {
                false
            } else {
                is_bare_latex(&req.text[window.start_byte..window.end_byte])
            }
        }
        None => is_bare_latex(&req.text),
    };
    Ok(AnalyzeLatexResponse {
        matches,
        enclosing_index,
        is_bare_latex: bare_latex,
    })
}

/// Scan `text` in linear time for delimited LaTeX formulas (`$$...$$`, `\[...\]`, `\(...\)`, `$...$`).
pub fn scan_delimited_latex(text: &str, max_match_len: usize) -> Vec<LatexMatch> {
    if text.is_empty() || max_match_len == 0 {
        return Vec::new();
    }
    let tikz_spans = crate::tikz::find_tikzpicture_byte_spans(text);
    scan_delimited_latex_with_tikz(text, max_match_len, &tikz_spans)
}

/// Check whether `text` resembles a standalone bare LaTeX formula (matching WPS `isLatexText`).
pub fn is_bare_latex(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.encode_utf16().count() > BARE_LATEX_MAX_LEN {
        return false;
    }
    if trimmed
        .chars()
        .any(|ch| matches!(ch, '\u{0001}' | '\u{FFFC}' | '\u{0007}' | '\t'))
    {
        return false;
    }
    if trimmed.contains(TIKZ_BEGIN_MARKER)
        || trimmed.contains(TIKZ_END_MARKER)
        || !crate::tikz::find_tikzpicture_byte_spans(trimmed).is_empty()
    {
        return false;
    }
    let is_begin_env = is_begin_end_environment(trimmed);
    if trimmed
        .chars()
        .any(|ch| matches!(ch, '\r' | '\n' | '\u{000B}'))
        && !is_begin_env
    {
        return false;
    }

    let has_wrapped_delimiters = (trimmed.starts_with('$')
        && trimmed.ends_with('$')
        && trimmed.len() >= 2
        && !trimmed.trim_matches('$').trim().is_empty())
        || (trimmed.starts_with(r"\[")
            && trimmed.ends_with(r"\]")
            && trimmed.len() >= 4
            && !trimmed[2..trimmed.len() - 2].trim().is_empty())
        || (trimmed.starts_with(r"\(")
            && trimmed.ends_with(r"\)")
            && trimmed.len() >= 4
            && !trimmed[2..trimmed.len() - 2].trim().is_empty());

    if has_wrapped_delimiters
        || is_begin_env
        || BARE_LATEX_MARKERS
            .iter()
            .any(|marker| trimmed.contains(marker))
    {
        return true;
    }

    if trimmed.encode_utf16().count() <= BARE_EQUATION_MAX_LEN
        && trimmed.contains('=')
        && trimmed.contains(['+', '-', '^', '_'])
    {
        return count_prose_words(trimmed) < 3;
    }

    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnalyzeMode {
    Delimited,
    Caret,
    BareCheck,
}

impl AnalyzeMode {
    fn parse(raw: Option<&str>) -> std::result::Result<Self, ServiceError> {
        match raw.map(str::trim) {
            None | Some("") | Some("delimited") => Ok(Self::Delimited),
            Some("caret") => Ok(Self::Caret),
            Some("bare_check") => Ok(Self::BareCheck),
            Some(other) => Err(ServiceError::new(
                ServiceErrorKind::InvalidInput,
                format!("unsupported analyze mode '{other}'"),
            )),
        }
    }
}

#[derive(Clone, Copy)]
struct SelectionWindow {
    start_byte: usize,
    end_byte: usize,
}

struct TextScanIndex {
    utf16_at_byte: Vec<usize>,
    inline_break_prefix: Vec<usize>,
    display_break_prefix: Vec<usize>,
    anchor_prefix: Vec<usize>,
    tikz_barrier_prefix: Vec<usize>,
    double_breaks: Vec<(usize, usize)>,
    close_dollars: Vec<usize>,
    close_ddollars: Vec<usize>,
    close_brackets: Vec<usize>,
    close_parens: Vec<usize>,
}

impl TextScanIndex {
    fn build(text: &str, tikz_spans: &[(usize, usize)]) -> Self {
        let len = text.len();
        let mut utf16_at_byte = vec![0usize; len + 1];
        let mut inline_break_prefix = vec![0usize; len + 1];
        let mut display_break_prefix = vec![0usize; len + 1];
        let mut anchor_prefix = vec![0usize; len + 1];
        let mut tikz_barrier_prefix = vec![0usize; len + 1];
        let mut double_breaks = Vec::new();

        let mut utf16_pos = 0usize;
        let mut inline_breaks = 0usize;
        let mut display_breaks = 0usize;
        let mut anchors = 0usize;
        let mut tikz_barriers = 0usize;
        let mut tikz_cursor = 0usize;
        let mut last_nl_start: Option<usize> = None;

        let mut chars = text.char_indices().peekable();
        while let Some((byte_idx, ch)) = chars.next() {
            while tikz_cursor < tikz_spans.len() && tikz_spans[tikz_cursor].1 <= byte_idx {
                tikz_cursor += 1;
            }
            let in_tikz = tikz_spans
                .get(tikz_cursor)
                .is_some_and(|&(span_start, span_end)| {
                    span_start <= byte_idx && byte_idx < span_end
                });

            utf16_at_byte[byte_idx] = utf16_pos;
            inline_break_prefix[byte_idx] = inline_breaks;
            display_break_prefix[byte_idx] = display_breaks;
            anchor_prefix[byte_idx] = anchors;
            tikz_barrier_prefix[byte_idx] = tikz_barriers;

            utf16_pos += ch.len_utf16();
            if is_inline_break_char(ch) {
                inline_breaks += 1;
            }
            if is_display_break_char(ch) {
                display_breaks += 1;
            }
            if is_anchor_char(ch) {
                anchors += 1;
            }
            if in_tikz {
                tikz_barriers += 1;
            }

            match ch {
                '\r' => {
                    let nl_start = byte_idx;
                    let mut nl_end = byte_idx + 1;
                    if let Some(&(next_idx, '\n')) = chars.peek() {
                        chars.next();
                        utf16_at_byte[next_idx] = utf16_pos;
                        inline_break_prefix[next_idx] = inline_breaks;
                        display_break_prefix[next_idx] = display_breaks;
                        anchor_prefix[next_idx] = anchors;
                        tikz_barrier_prefix[next_idx] = tikz_barriers;
                        utf16_pos += 1;
                        inline_breaks += 1;
                        if in_tikz {
                            tikz_barriers += 1;
                        }
                        nl_end = next_idx + 1;
                    }
                    if let Some(prev_start) = last_nl_start {
                        double_breaks.push((prev_start, nl_end));
                    }
                    last_nl_start = Some(nl_start);
                }
                '\n' => {
                    if let Some(prev_start) = last_nl_start {
                        double_breaks.push((prev_start, byte_idx + 1));
                    }
                    last_nl_start = Some(byte_idx);
                }
                ' ' | '\t' => {}
                _ => {
                    last_nl_start = None;
                }
            }
        }
        utf16_at_byte[len] = utf16_pos;
        inline_break_prefix[len] = inline_breaks;
        display_break_prefix[len] = display_breaks;
        anchor_prefix[len] = anchors;
        tikz_barrier_prefix[len] = tikz_barriers;

        let bytes = text.as_bytes();
        let mut close_dollars = Vec::new();
        let mut close_ddollars = Vec::new();
        let mut close_brackets = Vec::new();
        let mut close_parens = Vec::new();
        let mut backslashes = 0usize;
        let mut close_tikz_cursor = 0usize;

        for (idx, &byte) in bytes.iter().enumerate() {
            while close_tikz_cursor < tikz_spans.len() && tikz_spans[close_tikz_cursor].1 <= idx {
                close_tikz_cursor += 1;
            }
            if tikz_spans
                .get(close_tikz_cursor)
                .is_some_and(|&(span_start, span_end)| span_start <= idx && idx < span_end)
            {
                backslashes = 0;
                continue;
            }

            if byte == b'\\' {
                if backslashes.is_multiple_of(2) {
                    match bytes.get(idx + 1).copied() {
                        Some(b']') => close_brackets.push(idx),
                        Some(b')') => close_parens.push(idx),
                        _ => {}
                    }
                }
                backslashes += 1;
            } else {
                if byte == b'$' && backslashes.is_multiple_of(2) {
                    close_dollars.push(idx);
                    if bytes.get(idx + 1) == Some(&b'$') {
                        close_ddollars.push(idx);
                    }
                }
                backslashes = 0;
            }
        }

        Self {
            utf16_at_byte,
            inline_break_prefix,
            display_break_prefix,
            anchor_prefix,
            tikz_barrier_prefix,
            double_breaks,
            close_dollars,
            close_ddollars,
            close_brackets,
            close_parens,
        }
    }
}

enum CandidateOutcome {
    Matched { item: LatexMatch, next_pos: usize },
    SkipSpan { next_pos: usize },
    Rejected,
}

fn scan_delimited_latex_with_tikz(
    text: &str,
    max_match_len: usize,
    tikz_spans: &[(usize, usize)],
) -> Vec<LatexMatch> {
    if text.is_empty() || max_match_len == 0 {
        return Vec::new();
    }

    let index = TextScanIndex::build(text, tikz_spans);
    let bytes = text.as_bytes();
    let mut matches = Vec::new();

    let mut ddollar_cursor = 0usize;
    let mut dollar_cursor = 0usize;
    let mut bracket_cursor = 0usize;
    let mut paren_cursor = 0usize;
    let mut db_cursor = 0usize;
    let mut tikz_cursor = 0usize;

    let mut pos = 0usize;
    let mut backslashes = 0usize;

    while pos < bytes.len() {
        while tikz_cursor < tikz_spans.len() && tikz_spans[tikz_cursor].1 <= pos {
            tikz_cursor += 1;
        }
        if let Some(&(span_start, span_end)) = tikz_spans.get(tikz_cursor) {
            if pos >= span_start && pos < span_end {
                pos = span_end;
                backslashes = 0;
                continue;
            }
        }

        let byte = bytes[pos];
        if byte == b'$' && backslashes.is_multiple_of(2) {
            if bytes.get(pos + 1) == Some(&b'$') {
                let inner_start = pos + 2;
                let outcome = evaluate_candidate(
                    text,
                    &index,
                    &mut db_cursor,
                    pos,
                    2,
                    next_at_or_after(&index.close_ddollars, &mut ddollar_cursor, inner_start),
                    2,
                    false,
                    "$$",
                    max_match_len,
                );
                pos = apply_outcome(outcome, &mut matches, pos + 2);
            } else {
                let inner_start = pos + 1;
                let outcome = evaluate_candidate(
                    text,
                    &index,
                    &mut db_cursor,
                    pos,
                    1,
                    next_at_or_after(&index.close_dollars, &mut dollar_cursor, inner_start),
                    1,
                    true,
                    "$",
                    max_match_len,
                );
                pos = apply_outcome(outcome, &mut matches, pos + 1);
            }
            backslashes = 0;
            continue;
        }

        if byte == b'\\' {
            if backslashes.is_multiple_of(2) {
                match bytes.get(pos + 1).copied() {
                    Some(b'[') => {
                        let inner_start = pos + 2;
                        let outcome = evaluate_candidate(
                            text,
                            &index,
                            &mut db_cursor,
                            pos,
                            2,
                            next_at_or_after(
                                &index.close_brackets,
                                &mut bracket_cursor,
                                inner_start,
                            ),
                            2,
                            false,
                            r"\[",
                            max_match_len,
                        );
                        pos = apply_outcome(outcome, &mut matches, pos + 2);
                        backslashes = 0;
                        continue;
                    }
                    Some(b'(') => {
                        let inner_start = pos + 2;
                        let outcome = evaluate_candidate(
                            text,
                            &index,
                            &mut db_cursor,
                            pos,
                            2,
                            next_at_or_after(&index.close_parens, &mut paren_cursor, inner_start),
                            2,
                            true,
                            r"\(",
                            max_match_len,
                        );
                        pos = apply_outcome(outcome, &mut matches, pos + 2);
                        backslashes = 0;
                        continue;
                    }
                    _ => {}
                }
            }
            backslashes += 1;
            pos += 1;
            continue;
        }

        backslashes = 0;
        pos += 1;
    }

    matches
}

fn resolve_selection_window(
    text: &str,
    start_utf16: Option<usize>,
    end_utf16: Option<usize>,
) -> std::result::Result<Option<SelectionWindow>, ServiceError> {
    let (win_start, win_end) = match (start_utf16, end_utf16) {
        (None, None) => return Ok(None),
        (Some(win_start), Some(win_end)) => (win_start, win_end),
        _ => {
            return Err(ServiceError::new(
                ServiceErrorKind::InvalidInput,
                "selection_start_utf16 and selection_end_utf16 must both be provided",
            ));
        }
    };
    if win_start > win_end {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "selection_start_utf16 must not exceed selection_end_utf16",
        ));
    }

    let mut utf16_pos = 0usize;
    let mut start_byte = None;
    let mut end_byte = None;
    for (byte_idx, ch) in text.char_indices() {
        if utf16_pos == win_start {
            start_byte = Some(byte_idx);
        }
        if utf16_pos == win_end {
            end_byte = Some(byte_idx);
        }
        utf16_pos += ch.len_utf16();
    }
    if utf16_pos == win_start {
        start_byte = Some(text.len());
    }
    if utf16_pos == win_end {
        end_byte = Some(text.len());
    }

    if win_end > utf16_pos {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "selection_end_utf16 exceeds text UTF-16 length",
        ));
    }
    let (Some(start_byte), Some(end_byte)) = (start_byte, end_byte) else {
        return Err(ServiceError::new(
            ServiceErrorKind::InvalidInput,
            "selection window splits a UTF-16 surrogate pair",
        ));
    };

    Ok(Some(SelectionWindow {
        start_byte,
        end_byte,
    }))
}

#[allow(clippy::too_many_arguments)]
fn evaluate_candidate(
    text: &str,
    index: &TextScanIndex,
    db_cursor: &mut usize,
    open_pos: usize,
    open_len: usize,
    close_pos: Option<usize>,
    close_len: usize,
    is_inline: bool,
    delimiter: &str,
    max_match_len: usize,
) -> CandidateOutcome {
    let Some(close_start) = close_pos else {
        return CandidateOutcome::Rejected;
    };
    let inner_start = open_pos + open_len;
    let raw_end = close_start + close_len;
    let utf16_start = index.utf16_at_byte[open_pos];
    let utf16_end = index.utf16_at_byte[raw_end];

    if is_inline {
        if index.inline_break_prefix[close_start] != index.inline_break_prefix[inner_start] {
            return CandidateOutcome::Rejected;
        }
    } else {
        if index.display_break_prefix[close_start] != index.display_break_prefix[inner_start] {
            return CandidateOutcome::Rejected;
        }
        while *db_cursor < index.double_breaks.len()
            && index.double_breaks[*db_cursor].0 < inner_start
        {
            *db_cursor += 1;
        }
        if *db_cursor < index.double_breaks.len()
            && index.double_breaks[*db_cursor].1 <= close_start
        {
            return CandidateOutcome::Rejected;
        }
    }

    if index.tikz_barrier_prefix[close_start] != index.tikz_barrier_prefix[inner_start] {
        return CandidateOutcome::Rejected;
    }

    let has_anchor = index.anchor_prefix[close_start] != index.anchor_prefix[inner_start];
    if has_anchor || utf16_end - utf16_start > max_match_len {
        return if matches!(delimiter, "$" | "$$") {
            CandidateOutcome::SkipSpan { next_pos: raw_end }
        } else {
            CandidateOutcome::Rejected
        };
    }

    let body = &text[inner_start..close_start];
    let inner = body.trim();
    if inner.is_empty() {
        return CandidateOutcome::SkipSpan { next_pos: raw_end };
    }

    CandidateOutcome::Matched {
        item: LatexMatch {
            utf16_start,
            utf16_end,
            raw: text[open_pos..raw_end].to_owned(),
            latex: if body.contains(['\r', '\n', '\u{b}']) {
                body.to_owned()
            } else {
                inner.to_owned()
            },
            delimiter: delimiter.to_owned(),
        },
        next_pos: raw_end,
    }
}

fn apply_outcome(
    outcome: CandidateOutcome,
    matches: &mut Vec<LatexMatch>,
    fallback_next_pos: usize,
) -> usize {
    match outcome {
        CandidateOutcome::Matched { item, next_pos } => {
            matches.push(item);
            next_pos
        }
        CandidateOutcome::SkipSpan { next_pos } => next_pos,
        CandidateOutcome::Rejected => fallback_next_pos,
    }
}

fn next_at_or_after(positions: &[usize], cursor: &mut usize, min_pos: usize) -> Option<usize> {
    while *cursor < positions.len() && positions[*cursor] < min_pos {
        *cursor += 1;
    }
    positions.get(*cursor).copied()
}

fn is_inline_break_char(ch: char) -> bool {
    matches!(ch, '\r' | '\n' | '\u{0007}' | '\u{000B}')
}

fn is_display_break_char(ch: char) -> bool {
    ch == '\u{0007}'
}

fn is_anchor_char(ch: char) -> bool {
    matches!(ch, '\u{0001}' | '\u{FFFC}')
}

fn is_begin_end_environment(trimmed: &str) -> bool {
    if !trimmed.starts_with(r"\begin") || !trimmed.ends_with('}') {
        return false;
    }
    let Some(end_idx) = trimmed.rfind(r"\end{") else {
        return false;
    };
    let env_name = &trimmed[end_idx + 5..trimmed.len() - 1];
    !env_name.is_empty() && !env_name.contains('}')
}

fn count_prose_words(text: &str) -> usize {
    let mut words = 0usize;
    let mut run_len = 0usize;
    for ch in text.chars() {
        if ch.is_alphabetic() {
            run_len += 1;
        } else {
            if run_len >= 3 {
                words += 1;
            }
            run_len = 0;
        }
    }
    if run_len >= 3 {
        words += 1;
    }
    words
}
