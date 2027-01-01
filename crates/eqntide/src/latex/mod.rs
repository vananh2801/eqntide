//! Reusable equation parsing and UTF-16 text scanning.
//!
//! source -> extensions -> standard parser -> normalized MathNode
//! text -> scan -> bounded UTF-16 spans

mod contracts;
mod extensions;
mod scan;
/// Shared input validation and completion metadata.
pub mod validation;

use crate::mtef::decode::{
    collect_tokens_and_spans, source_matches_body, trees_match, NodeTokenSpan,
};
use crate::symbols::commands::standard_command;
use crate::MathNode;

pub use contracts::{AnalyzeLatexRequest, AnalyzeLatexResponse, LatexMatch};
pub(crate) use extensions::canonical_source;
pub use extensions::is_command_expansion;
pub use scan::{analyze_latex, is_bare_latex, scan_delimited_latex, DEFAULT_MAX_MATCH_LEN};

/// Source byte span `(start, end)` attached to an explicit command or group in [`ParsedLatex`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatexScope {
    /// Child-index path from the `<math>` root to the scoped [`MathNode`].
    pub path: Vec<usize>,
    /// Inclusive UTF-8 start byte offset in [`ParsedLatex::source`].
    pub start: usize,
    /// Exclusive UTF-8 end byte offset in [`ParsedLatex::source`].
    pub end: usize,
    /// True when this scope is self-contained in math mode without inheriting an ancestor style.
    pub self_contained: bool,
}

/// Parsed LaTeX equation pairing the clean source body, [`MathNode`] AST, and explicit scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLatex {
    /// Trimmed LaTeX math body with outer delimiters removed.
    pub source: String,
    /// Parsed MathML AST.
    pub math: MathNode,
    /// Explicit command and group scopes extracted during parsing.
    pub scopes: Vec<LatexScope>,
}

/// Resolved source override bound to a contiguous child slice inside `target` MathML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignedScope {
    /// Child-index path from the `<math>` root to the parent container.
    pub parent_path: Vec<usize>,
    /// Inclusive starting child index in the parent container.
    pub start_child: usize,
    /// Exclusive ending child index in the parent container.
    pub end_child: usize,
    /// Original LaTeX source for that subtree or sibling range.
    pub source: String,
}

/// Convert Office paragraphs and soft breaks to editor and TeX line feeds.
pub fn normalize_source_lines(source: &str) -> String {
    if !source.contains(['\r', '\u{000b}']) {
        return source.to_owned();
    }
    source
        .replace("\r\n", "\n")
        .replace(['\r', '\u{000b}'], "\n")
}

/// Parse a LaTeX math string into a [`MathNode`] via `latex_extensions` and `latex2mathml`.
pub fn parse_latex_to_mathml(latex_str: &str) -> crate::error::Result<MathNode> {
    let clean = strip_math_delimiters(latex_str);
    let mut math = extensions::parse(clean)?;
    normalize_latex_integrals(&mut math);
    Ok(math)
}

/// Parse a LaTeX math string while retaining explicit self-contained command and group scopes.
pub fn parse_latex_with_scopes(latex_str: &str) -> crate::error::Result<ParsedLatex> {
    let clean = strip_math_delimiters(latex_str);
    let (mut math, scopes) = extensions::parse_with_scopes(clean)?;
    normalize_latex_integrals(&mut math);
    Ok(ParsedLatex {
        source: clean.to_owned(),
        math,
        scopes,
    })
}

/// Returns `true` when `source` parses within limits and semantically matches `math`.
pub fn is_verified_latex(source: &str, math: &MathNode) -> bool {
    source_matches_body(source, math)
}

/// Preserve matching source groups while exporting aliases with their primary spelling.
/// Validate the original first so a stale comment can never authorize its replacement.
pub fn verified_export_source(source: &str, math: &MathNode) -> Option<String> {
    if !source_matches_body(source, math) {
        return None;
    }
    let canonical = canonical_source(source).ok()?;
    (canonical == source || source_matches_body(&canonical, math)).then_some(canonical)
}

/// Align verified [`ParsedLatex`] scopes onto `target` (which may come from MTEF/OMML decoding),
/// returning `None` when `parsed` does not match `target` within verification limits.
pub fn align_scopes_to_math(parsed: &ParsedLatex, target: &MathNode) -> Option<Vec<AlignedScope>> {
    if parsed.source.len() > u16::MAX as usize || !trees_match(&parsed.math, target) {
        return None;
    }
    let mut aligned = Vec::new();
    if &parsed.math == target {
        for scope in parsed.scopes.iter().filter(|scope| scope.self_contained) {
            if let Some((&last_idx, parent_path)) = scope.path.split_last() {
                if let Some(snippet) = parsed.source.get(scope.start..scope.end) {
                    aligned.push(AlignedScope {
                        parent_path: parent_path.to_vec(),
                        start_child: last_idx,
                        end_child: last_idx + 1,
                        source: snippet.to_owned(),
                    });
                }
            }
        }
        return Some(aligned);
    }
    let (_, parsed_spans) = collect_tokens_and_spans(&parsed.math)?;
    let (_, target_spans) = collect_tokens_and_spans(target)?;
    for scope in parsed.scopes.iter().filter(|scope| scope.self_contained) {
        let Some(snippet) = parsed.source.get(scope.start..scope.end) else {
            continue;
        };
        let Some(scope_span) = span_at_path(&parsed_spans, &scope.path) else {
            continue;
        };
        if scope_span.range.0 >= scope_span.range.1 {
            continue;
        }
        let mut path = Vec::new();
        collect_matching_ranges(
            &target_spans,
            scope_span.range,
            snippet,
            &mut path,
            &mut aligned,
        );
    }
    Some(aligned)
}

fn strip_math_delimiters(latex_str: &str) -> &str {
    let mut clean = latex_str.trim();
    if clean.starts_with("$$") && clean.ends_with("$$") && clean.len() >= 4 {
        clean = clean[2..clean.len() - 2].trim();
    } else if clean.starts_with('$') && clean.ends_with('$') && clean.len() >= 2 {
        clean = clean[1..clean.len() - 1].trim();
    } else if (clean.starts_with(r"\[") && clean.ends_with(r"\]")
        || clean.starts_with(r"\(") && clean.ends_with(r"\)"))
        && clean.len() >= 4
    {
        clean = clean[2..clean.len() - 2].trim();
    }
    clean
}

fn span_at_path<'a>(root: &'a NodeTokenSpan, path: &[usize]) -> Option<&'a NodeTokenSpan> {
    let mut current = root;
    for &index in path {
        current = current.children.get(index)?;
    }
    Some(current)
}

fn collect_matching_ranges(
    parent: &NodeTokenSpan,
    target_range: (usize, usize),
    snippet: &str,
    path: &mut Vec<usize>,
    out: &mut Vec<AlignedScope>,
) {
    let children = &parent.children;
    for start_idx in 0..children.len() {
        let first = &children[start_idx];
        if first.range.0 > target_range.0 {
            break;
        }
        if first.range.0 == target_range.0 && first.range.0 < first.range.1 {
            for (offset, last) in children[start_idx..].iter().enumerate() {
                if last.range.1 > target_range.1 {
                    break;
                }
                if last.range.1 == target_range.1 && last.range.0 < last.range.1 {
                    out.push(AlignedScope {
                        parent_path: path.clone(),
                        start_child: start_idx,
                        end_child: start_idx + offset + 1,
                        source: snippet.to_owned(),
                    });
                    break;
                }
            }
        }
    }
    for (idx, child) in children.iter().enumerate() {
        if child.range.0 <= target_range.0 && child.range.1 >= target_range.1 {
            path.push(idx);
            collect_matching_ranges(child, target_range, snippet, path, out);
            path.pop();
        }
    }
}

/// Normalize environments and run `latex2mathml` with XML fixups for `latex_extensions`.
fn parse_standard(clean: &str) -> crate::error::Result<MathNode> {
    // Imported LaTeX environments have equivalent native table representations.
    let normalized = latex_aliases(&normalize_source_lines(clean))
        .replace(r"\begin{gathered}", r"\begin{matrix}")
        .replace(r"\end{gathered}", r"\end{matrix}");
    let mml = latex2mathml::latex_to_mathml(&normalized, latex2mathml::DisplayStyle::Inline)
        .map_err(|err| crate::error::Error::Xml(format!("LaTeX parsing error: {err}")))?;
    // latex2mathml 0.2 emits Undefined AST nodes as apparent mtext successes;
    // treat these as parse failures instead of exporting diagnostic text to Office.
    if mml.contains("<mtext>[PARSE ERROR:") {
        return Err(crate::Error::Xml(
            "unsupported or invalid LaTeX command".into(),
        ));
    }
    // latex2mathml 0.2.3 writes raw `<` operators without XML escaping and `</mro>` for sized parens.
    MathNode::parse_latex_fragment(
        &mml.replace("&lang;", "⟨")
            .replace("&rang;", "⟩")
            .replace("><</", ">&lt;</")
            .replace("<mo><&#x0338;</mo>", "<mo>&lt;&#x0338;</mo>")
            .replace("</mro>", "</mo>")
            .replace("columnalign=left", "columnalign=\"left\"")
            .replace("columnalign=right", "columnalign=\"right\""),
    )
}

// Normalize complete control words rather than replacing prefixes (`\le` must
// not corrupt `\left` or `\leq`). Preserves escaped punctuation and row separators.
fn latex_aliases(input: &str) -> String {
    let mut chars = input.chars().peekable();
    let mut output = String::with_capacity(input.len());
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }
        output.push(ch);
        if chars.peek().is_some_and(char::is_ascii_alphabetic) {
            let mut command = String::new();
            while let Some(&letter) = chars.peek().filter(|letter| letter.is_ascii_alphabetic()) {
                chars.next();
                command.push(letter);
            }
            output.push_str(standard_command(&command));
        } else if let Some(escaped) = chars.next() {
            output.push(escaped);
        }
    }
    output
}

// The editor's integral templates use limits above/below the sign. `latex2mathml`
// emits ordinary side scripts for integrals, so normalize only the LaTeX path.
// Imported MathML/OMML preserves its explicit placement and structure.
fn normalize_latex_integrals(node: &mut MathNode) {
    if node.attr("data-limloc") != Some("subSup")
        && node.children.first().is_some_and(|base| {
            base.tag == "mo"
                && base.text.trim().chars().count() == 1
                && base
                    .text
                    .trim()
                    .chars()
                    .next()
                    .is_some_and(crate::symbols::is_integral)
        })
    {
        node.tag = match node.tag.as_str() {
            "msub" => "munder".into(),
            "msup" => "mover".into(),
            "msubsup" => "munderover".into(),
            _ => node.tag.clone(),
        };
    }
    for child in &mut node.children {
        normalize_latex_integrals(child);
    }
}

#[cfg(test)]
mod tests;
