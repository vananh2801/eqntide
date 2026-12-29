//! Transport-neutral text analysis inputs and UTF-16 span results.

use std::borrow::Cow;

/// Engine-owned AnalyzeLatexRequest conversion data.
#[derive(Clone, Debug)]
pub struct AnalyzeLatexRequest<'input> {
    /// Text to analyze.
    pub text: Cow<'input, str>,
    /// Optional caret offset in UTF-16 code units.
    pub caret_utf16: Option<usize>,
    /// Optional analysis mode identifier.
    pub mode: Option<String>,
    /// Optional maximum matched span length in UTF-16 code units.
    pub max_match_len: Option<usize>,
    /// Optional inclusive UTF-16 start of the active selection window within `text`.
    pub selection_start_utf16: Option<usize>,
    /// Optional exclusive UTF-16 end of the active selection window within `text`.
    pub selection_end_utf16: Option<usize>,
}

/// Engine-owned AnalyzeLatexResponse conversion data.
#[derive(Clone, Debug)]
pub struct AnalyzeLatexResponse {
    /// Delimited formulas in text order.
    pub matches: Vec<LatexMatch>,
    /// Index of the formula containing the caret.
    pub enclosing_index: Option<usize>,
    /// Whether the full input resembles bare LaTeX.
    pub is_bare_latex: bool,
}

/// Engine-owned LatexMatch conversion data.
#[derive(Clone, Debug)]
pub struct LatexMatch {
    /// Start offset in UTF-16 code units.
    pub utf16_start: usize,
    /// End offset in UTF-16 code units.
    pub utf16_end: usize,
    /// Matched text including delimiters.
    pub raw: String,
    /// LaTeX representation when produced.
    pub latex: String,
    /// Delimiter form surrounding the formula.
    pub delimiter: String,
}
