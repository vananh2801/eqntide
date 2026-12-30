//! Offline completion vocabulary and edits for the TikZ code pane.
//!
//! Entries follow standard LaTeX syntax and the [AMS math guide](https://www.latex-project.org/help/documentation/amsldoc.pdf).
//! TikZ and PGFplots entries follow the [PGF/TikZ manual](https://tikz.dev/) and its linked PGFplots manual.
//! The [TeXstudio CWL documentation](https://texstudio-org.github.io/background.html)
//! informs the distinction between command, environment, and key contexts.

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;

use super::scanner::{byte_to_char, char_to_byte, first_empty_argument, TikzScan, TikzTokenKind};

macro_rules! framed {
    ($name:literal, $_detail:literal, $suffix:literal $(,)?) => {
        TikzCompletionItem::static_framed($name, concat!($name, $suffix), $suffix)
    };
}

macro_rules! key {
    ($name:literal, $_detail:literal $(,)?) => {
        TikzCompletionItem::static_key($name, concat!($name, "="))
    };
}

const COMMON_COMMANDS: &[&str] = &[
    r"\draw",
    r"\node",
    r"\path",
    r"\fill",
    r"\coordinate",
    r"\begin",
    r"\end",
];

const COMMANDS: &[TikzCompletionItem] = &[
    plain(r"\draw", "Stroke a path"),
    plain(r"\path", "Construct a path"),
    plain(r"\node", "Add a node"),
    plain(r"\coordinate", "Declare a coordinate"),
    plain(r"\scope", "Open a local TikZ scope"),
    plain(r"\endscope", "Close a local TikZ scope"),
    plain(r"\scoped", "Apply local options to a TikZ command"),
    plain(r"\clip", "Clip to a path"),
    plain(r"\fill", "Fill a path"),
    plain(r"\filldraw", "Fill and stroke a path"),
    plain(r"\shade", "Shade a path"),
    plain(r"\shadedraw", "Shade and stroke a path"),
    plain(r"\pic", "Place a reusable picture"),
    plain(r"\matrix", "Arrange nodes in a matrix"),
    plain(r"\foreach", "Iterate over a list"),
    plain(r"\addplot", "Add a PGFplots data series"),
    plain(r"\addlegendentry", "Add a PGFplots legend entry"),
    framed!(r"\tikz", "Typeset an inline picture", "{}"),
    framed!(r"\tikzset", "Set TikZ keys or define styles", "{}"),
    framed!(r"\usetikzlibrary", "Load TikZ libraries", "{}"),
    framed!(r"\pgfplotsset", "Set PGFplots keys", "{}"),
    framed!(
        r"\pgfmathsetmacro",
        "Store a PGF math result in a macro",
        "{}{}",
    ),
    framed!(
        r"\pgfmathtruncatemacro",
        "Store a truncated PGF math result",
        "{}{}",
    ),
    framed!(r"\pgfmathparse", "Evaluate a PGF math expression", "{}"),
    framed!(r"\pgfdeclarelayer", "Declare a drawing layer", "{}"),
    framed!(r"\pgfsetlayers", "Set the drawing layer order", "{}"),
    framed!(r"\begin", "Begin an environment", "{}"),
    framed!(r"\end", "End an environment", "{}"),
    framed!(r"\frac", "Fraction", "{}{}"),
    framed!(r"\dfrac", "Display-style fraction", "{}{}"),
    framed!(r"\tfrac", "Text-style fraction", "{}{}"),
    framed!(r"\sqrt", "Square root with optional index", "{}"),
    framed!(r"\binom", "Binomial coefficient", "{}{}"),
    framed!(r"\overset", "Place a symbol above another", "{}{}"),
    framed!(r"\underset", "Place a symbol below another", "{}{}"),
    framed!(r"\text", "Text within a math expression", "{}"),
    framed!(r"\textbf", "Bold text", "{}"),
    framed!(r"\textit", "Italic text", "{}"),
    framed!(r"\textrm", "Roman text", "{}"),
    framed!(r"\emph", "Emphasized text", "{}"),
    framed!(r"\mathbf", "Bold math letters", "{}"),
    framed!(r"\mathrm", "Upright Roman math letters", "{}"),
    framed!(r"\mathit", "Italic math letters", "{}"),
    framed!(r"\mathsf", "Sans-serif math letters", "{}"),
    framed!(r"\mathcal", "Calligraphic math letters", "{}"),
    framed!(r"\mathbb", "Blackboard bold math letters", "{}"),
    framed!(r"\operatorname", "Name a math operator", "{}"),
    framed!(r"\hat", "Hat accent", "{}"),
    framed!(r"\bar", "Bar accent", "{}"),
    framed!(r"\vec", "Vector accent", "{}"),
    framed!(r"\dot", "Dot accent", "{}"),
    framed!(r"\overline", "Line over an expression", "{}"),
    framed!(r"\underline", "Line under an expression", "{}"),
    framed!(r"\label", "Label a numbered object", "{}"),
    framed!(r"\ref", "Reference a label", "{}"),
    framed!(r"\documentclass", "Select a document class", "{}"),
    framed!(r"\usepackage", "Load a LaTeX package", "{}"),
    framed!(r"\newcommand", "Define a LaTeX command", "{}{}"),
    framed!(r"\renewcommand", "Redefine a LaTeX command", "{}{}"),
    plain(r"\left", "Open a scalable delimiter"),
    plain(r"\right", "Close a scalable delimiter"),
    plain(r"\middle", "Add a scalable middle delimiter"),
    plain(r"\sum", "Summation operator"),
    plain(r"\prod", "Product operator"),
    plain(r"\int", "Integral operator"),
    plain(r"\iint", "Double integral operator"),
    plain(r"\oint", "Contour integral operator"),
    plain(r"\lim", "Limit operator"),
    plain(r"\sin", "Sine function"),
    plain(r"\cos", "Cosine function"),
    plain(r"\tan", "Tangent function"),
    plain(r"\log", "Logarithm"),
    plain(r"\ln", "Natural logarithm"),
    plain(r"\exp", "Exponential function"),
    plain(r"\infty", "Infinity symbol"),
    plain(r"\partial", "Partial derivative symbol"),
    plain(r"\cdot", "Centered multiplication dot"),
    plain(r"\times", "Multiplication sign"),
    plain(r"\pm", "Plus or minus sign"),
    plain(r"\leq", "Less than or equal sign"),
    plain(r"\geq", "Greater than or equal sign"),
    plain(r"\neq", "Not equal sign"),
    plain(r"\approx", "Approximately equal sign"),
    plain(r"\to", "Right arrow"),
    plain(r"\rightarrow", "Right arrow"),
    plain(r"\leftarrow", "Left arrow"),
    plain(r"\mapsto", "Maps-to arrow"),
    plain(r"\alpha", "Lowercase alpha"),
    plain(r"\beta", "Lowercase beta"),
    plain(r"\gamma", "Lowercase gamma"),
    plain(r"\delta", "Lowercase delta"),
    plain(r"\epsilon", "Lowercase epsilon"),
    plain(r"\varepsilon", "Variant lowercase epsilon"),
    plain(r"\zeta", "Lowercase zeta"),
    plain(r"\eta", "Lowercase eta"),
    plain(r"\theta", "Lowercase theta"),
    plain(r"\vartheta", "Variant lowercase theta"),
    plain(r"\iota", "Lowercase iota"),
    plain(r"\kappa", "Lowercase kappa"),
    plain(r"\lambda", "Lowercase lambda"),
    plain(r"\mu", "Lowercase mu"),
    plain(r"\nu", "Lowercase nu"),
    plain(r"\xi", "Lowercase xi"),
    plain(r"\pi", "Lowercase pi"),
    plain(r"\varpi", "Variant lowercase pi"),
    plain(r"\rho", "Lowercase rho"),
    plain(r"\varrho", "Variant lowercase rho"),
    plain(r"\sigma", "Lowercase sigma"),
    plain(r"\varsigma", "Variant lowercase sigma"),
    plain(r"\tau", "Lowercase tau"),
    plain(r"\upsilon", "Lowercase upsilon"),
    plain(r"\phi", "Lowercase phi"),
    plain(r"\varphi", "Variant lowercase phi"),
    plain(r"\chi", "Lowercase chi"),
    plain(r"\psi", "Lowercase psi"),
    plain(r"\omega", "Lowercase omega"),
    plain(r"\Gamma", "Uppercase gamma"),
    plain(r"\Delta", "Uppercase delta"),
    plain(r"\Theta", "Uppercase theta"),
    plain(r"\Lambda", "Uppercase lambda"),
    plain(r"\Xi", "Uppercase xi"),
    plain(r"\Pi", "Uppercase pi"),
    plain(r"\Sigma", "Uppercase sigma"),
    plain(r"\Upsilon", "Uppercase upsilon"),
    plain(r"\Phi", "Uppercase phi"),
    plain(r"\Psi", "Uppercase psi"),
    plain(r"\Omega", "Uppercase omega"),
];

const ENVIRONMENTS: &[TikzCompletionItem] = &[
    plain("tikzpicture", "TikZ picture"),
    plain("scope", "Locally scoped TikZ options"),
    plain("pgfonlayer", "Draw on a named layer"),
    plain("axis", "PGFplots axes"),
    plain("semilogxaxis", "Plot with a logarithmic x-axis"),
    plain("semilogyaxis", "Plot with a logarithmic y-axis"),
    plain("loglogaxis", "Plot with two logarithmic axes"),
    plain("groupplot", "Layout multiple PGFplots axes"),
    plain("aligned", "Aligned equations within math mode"),
    plain("alignedat", "Aligned math with explicit column spacing"),
    plain("align", "Display aligned equations"),
    plain("align*", "Display unnumbered aligned equations"),
    plain("equation", "Display a numbered equation"),
    plain("equation*", "Display an unnumbered equation"),
    plain("gather", "Display centered equations"),
    plain("split", "Split an equation over several lines"),
    plain("array", "Math array with column specifications"),
    plain("cases", "Piecewise expressions"),
    plain("pmatrix", "Matrix with parentheses"),
    plain("bmatrix", "Matrix with square brackets"),
    plain("Bmatrix", "Matrix with braces"),
    plain("vmatrix", "Matrix with single vertical bars"),
    plain("Vmatrix", "Matrix with double vertical bars"),
    plain("matrix", "Matrix without delimiters"),
    plain("center", "Centered text or figures"),
    plain("document", "LaTeX document body"),
    plain("figure", "Floating figure"),
    plain("minipage", "Locally boxed page"),
];

const OPTION_KEYS: &[TikzCompletionItem] = &[
    plain("ultra thin", "Set an extra fine stroke"),
    plain("very thin", "Set a very fine stroke"),
    plain("thin", "Set a fine stroke"),
    plain("semithick", "Set a medium stroke"),
    plain("thick", "Set a thick stroke"),
    plain("very thick", "Set a very thick stroke"),
    plain("ultra thick", "Set the thickest preset stroke"),
    plain("solid", "Use a continuous stroke"),
    plain("dashed", "Use a dashed stroke"),
    plain("densely dashed", "Use closely spaced dashes"),
    plain("loosely dashed", "Use widely spaced dashes"),
    plain("dotted", "Use a dotted stroke"),
    plain("densely dotted", "Use closely spaced dots"),
    plain("loosely dotted", "Use widely spaced dots"),
    plain("dash dot", "Alternate dashes and dots"),
    plain("rounded corners", "Round path corners"),
    plain("sharp corners", "Use sharp path corners"),
    plain("circle", "Use a circular node shape"),
    plain("rectangle", "Use a rectangular node shape"),
    plain("ellipse", "Use an elliptical node shape"),
    plain("diamond", "Use a diamond node shape"),
    plain("midway", "Place the node halfway along a path"),
    plain("sloped", "Rotate the node along the path"),
    plain(
        "transform shape",
        "Apply the current transform to the node shape",
    ),
    plain("overlay", "Exclude the path from the bounding box"),
    plain("help lines", "Apply the help-line style"),
    plain("clip", "Clip to this path"),
    plain("smooth", "Smooth a plot path"),
    plain("->", "Add an arrow tip at the end"),
    plain("<-", "Add an arrow tip at the start"),
    plain("<->", "Add arrow tips at both ends"),
    key!("line width", "Set stroke width"),
    key!("line cap", "Set the shape of stroke ends"),
    key!("line join", "Set the shape of stroke joins"),
    key!("dash pattern", "Define a custom dash pattern"),
    key!("color", "Set the drawing color"),
    plain("draw", "Stroke the path, optionally with a color"),
    plain("fill", "Fill the path, optionally with a color"),
    key!("text", "Set node text color"),
    key!("opacity", "Set overall opacity"),
    key!("fill opacity", "Set fill opacity"),
    key!("draw opacity", "Set stroke opacity"),
    key!("text opacity", "Set text opacity"),
    key!("scale", "Scale both coordinate axes"),
    key!("xscale", "Scale the horizontal coordinate axis"),
    key!("yscale", "Scale the vertical coordinate axis"),
    key!("x", "Set the horizontal coordinate vector"),
    key!("y", "Set the vertical coordinate vector"),
    key!("xshift", "Shift horizontally"),
    key!("yshift", "Shift vertically"),
    key!("shift", "Shift by a coordinate vector"),
    key!("rotate", "Rotate by an angle"),
    key!("rotate around", "Rotate around a coordinate"),
    key!("anchor", "Choose the node anchor"),
    key!("align", "Align multiline node text"),
    key!("text width", "Set the wrapping width for node text"),
    key!("inner sep", "Set padding inside the node border"),
    key!("outer sep", "Set the margin outside the node border"),
    key!("minimum size", "Set minimum node width and height"),
    key!("minimum width", "Set minimum node width"),
    key!("minimum height", "Set minimum node height"),
    key!("node distance", "Set the default distance between nodes"),
    plain("above", "Place the node above a reference"),
    plain("below", "Place the node below a reference"),
    plain("left", "Place the node left of a reference"),
    plain("right", "Place the node right of a reference"),
    plain("above left", "Place the node above and to the left"),
    plain("above right", "Place the node above and to the right"),
    plain("below left", "Place the node below and to the left"),
    plain("below right", "Place the node below and to the right"),
    key!("pos", "Set a fractional position along a path"),
    plain("bend left", "Route a path with a left bend"),
    plain("bend right", "Route a path with a right bend"),
    key!("in", "Set the incoming path angle"),
    key!("out", "Set the outgoing path angle"),
    key!("looseness", "Set the curvature of a routed path"),
    key!("shorten >", "Shorten the path at the end"),
    key!("shorten <", "Shorten the path at the start"),
    key!("arrows", "Set start and end arrow tips"),
    key!(">", "Set the default arrow tip"),
    key!("font", "Set the node font"),
    key!("label", "Add a label to a node"),
    key!("pin", "Add an edge-connected label to a node"),
    key!("label distance", "Set the distance of a node label"),
    key!("pin distance", "Set the distance of a node pin"),
    key!("every node/.style", "Define a style for all nodes"),
    key!("every path/.style", "Define a style for all paths"),
    key!("every picture/.style", "Define a style for all pictures"),
    key!("every scope/.style", "Define a style for all scopes"),
    key!("every edge/.style", "Define a style for all edges"),
    key!("row sep", "Set matrix row spacing"),
    key!("column sep", "Set matrix column spacing"),
];

/// A curated or discovered suggestion and its insertion behavior.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TikzCompletionItem {
    /// Case-sensitive text matched against the active prefix.
    pub(super) match_text: Cow<'static, str>,
    /// Title shown in the completion popup.
    pub(super) display_title: Cow<'static, str>,
    /// Text replacing the active name or key.
    pub(super) insertion_text: Cow<'static, str>,
    /// Whether to insert an equals sign when the key has no value separator.
    pub(super) takes_equals: bool,
    /// Optional frame to append when a command has no following argument.
    pub(super) argument_template: Option<TikzArgumentTemplate>,
}

impl TikzCompletionItem {
    /// Builds a static plain command, environment, or flag key entry.
    pub(super) const fn static_plain(name: &'static str) -> Self {
        Self {
            match_text: Cow::Borrowed(name),
            display_title: Cow::Borrowed(name),
            insertion_text: Cow::Borrowed(name),
            takes_equals: false,
            argument_template: None,
        }
    }

    /// Builds a static command entry with a mandatory argument frame.
    pub(super) const fn static_framed(
        name: &'static str,
        display_title: &'static str,
        suffix: &'static str,
    ) -> Self {
        Self {
            match_text: Cow::Borrowed(name),
            display_title: Cow::Borrowed(display_title),
            insertion_text: Cow::Borrowed(name),
            takes_equals: false,
            argument_template: Some(TikzArgumentTemplate {
                suffix: Cow::Borrowed(suffix),
                first_slot_char: 1,
            }),
        }
    }

    /// Builds a static value-taking option key entry.
    pub(super) const fn static_key(name: &'static str, display_title: &'static str) -> Self {
        Self {
            match_text: Cow::Borrowed(name),
            display_title: Cow::Borrowed(display_title),
            insertion_text: Cow::Borrowed(name),
            takes_equals: true,
            argument_template: None,
        }
    }

    /// Builds a dynamically discovered command with an optional number of `{}` argument slots.
    pub(super) fn dynamic_command(name: String, arg_count: usize) -> Self {
        let clamped_args = arg_count.min(4);
        let (display_title, argument_template) = if clamped_args > 0 {
            let suffix = "{}".repeat(clamped_args);
            let title = format!("{name}{suffix}");
            (
                Cow::Owned(title),
                Some(TikzArgumentTemplate {
                    suffix: Cow::Owned(suffix),
                    first_slot_char: 1,
                }),
            )
        } else {
            (Cow::Owned(name.clone()), None)
        };
        Self {
            match_text: Cow::Owned(name.clone()),
            display_title,
            insertion_text: Cow::Owned(name),
            takes_equals: false,
            argument_template,
        }
    }

    /// Builds a dynamically discovered environment entry.
    pub(super) fn dynamic_environment(name: String) -> Self {
        Self {
            match_text: Cow::Owned(name.clone()),
            display_title: Cow::Owned(name.clone()),
            insertion_text: Cow::Owned(name),
            takes_equals: false,
            argument_template: None,
        }
    }

    /// Builds a dynamically discovered TikZ option key or style entry.
    pub(super) fn dynamic_option_key(name: String, takes_equals: bool) -> Self {
        let display_title = if takes_equals {
            Cow::Owned(format!("{name}="))
        } else {
            Cow::Owned(name.clone())
        };
        Self {
            match_text: Cow::Owned(name.clone()),
            display_title,
            insertion_text: Cow::Owned(name),
            takes_equals,
            argument_template: None,
        }
    }
}

/// A template for a command's empty argument slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TikzArgumentTemplate {
    /// Suffix added immediately after the completed command name.
    pub(super) suffix: Cow<'static, str>,
    /// Character offset into the suffix for the first editable slot.
    pub(super) first_slot_char: usize,
}

/// Additional dynamic completion slices merged on top of the static baseline.
#[derive(Default)]
pub(super) struct ExtraVocabulary<'a> {
    /// Extra command entries in priority order.
    pub(super) commands: &'a [TikzCompletionItem],
    /// Extra environment entries in priority order.
    pub(super) environments: &'a [TikzCompletionItem],
    /// Extra option-key entries in priority order.
    pub(super) option_keys: &'a [TikzCompletionItem],
}

/// The active token, its surrounding syntax, and all matching suggestions.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct TikzCompletionContext {
    /// The completion role of the active token.
    pub(super) kind: TikzTokenKind,
    /// The full active token range in UTF-8 bytes.
    pub(super) replace_byte_range: Range<usize>,
    /// Token text before the caret, with option-key whitespace normalized.
    pub(super) prefix: String,
    /// Whether the token already has a following argument.
    pub(super) has_following_args: bool,
    /// Whether the token already has an equals sign.
    pub(super) has_following_equals: bool,
    /// All matches in exact-first order, with common TikZ entries prioritized.
    pub(super) candidates: Vec<TikzCompletionItem>,
}

/// The result of accepting a suggestion against the scanned source.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct TikzCompletionEdit {
    /// The token range to replace in the original source.
    pub(super) replace_byte_range: Range<usize>,
    /// Text to insert for the selected suggestion.
    pub(super) replacement: String,
    /// Caret offset in Unicode scalars in the resulting source.
    pub(super) caret_char: usize,
}

/// Resolves a caret against the static baseline vocabulary.
#[cfg(test)]
pub(super) fn resolve_scanned_completion(
    source: &str,
    scanned: &TikzScan,
    cursor_char: usize,
) -> Option<TikzCompletionContext> {
    resolve_scanned_completion_with_extra(source, scanned, cursor_char, ExtraVocabulary::default())
}

/// Resolves a caret against the static baseline plus template, package, and TeX entries.
pub(super) fn resolve_scanned_completion_with_extra(
    source: &str,
    scanned: &TikzScan,
    cursor_char: usize,
    extra: ExtraVocabulary<'_>,
) -> Option<TikzCompletionContext> {
    let _timer = super::metrics::Stage::start("tikz-query");
    let cursor_byte = char_to_byte(source, cursor_char)?;
    let site = scanned.completion_site_at(cursor_byte)?;
    let typed = source.get(site.byte_range.start..cursor_byte)?;
    let (prefix, base_entries, extra_entries) = match site.kind {
        TikzTokenKind::Command if !typed.is_empty() => (typed.to_owned(), COMMANDS, extra.commands),
        TikzTokenKind::Environment => (typed.to_owned(), ENVIRONMENTS, extra.environments),
        TikzTokenKind::OptionKey => (option_prefix(typed), OPTION_KEYS, extra.option_keys),
        _ => return None,
    };
    let mut seen: HashSet<&str> = HashSet::new();
    let mut candidates = Vec::new();
    for item in base_entries.iter().chain(extra_entries.iter()) {
        if item.match_text.starts_with(&prefix) && seen.insert(item.match_text.as_ref()) {
            candidates.push(item.clone());
        }
    }
    // Surface common drawing commands first, keeping exact names ahead of extensions.
    let preferred = match site.kind {
        TikzTokenKind::Command => COMMON_COMMANDS,
        TikzTokenKind::Environment => &["tikzpicture", "scope", "axis"][..],
        _ => &["thick", "dashed", "line width", "color", "fill"][..],
    };
    let closing = (site.kind == TikzTokenKind::Environment)
        .then(|| super::editing::closing_environment(&source[..site.byte_range.start]))
        .flatten();
    candidates.sort_unstable_by(|left, right| {
        let left_key = (
            left.match_text.as_ref() != prefix.as_str(),
            Some(left.match_text.as_ref()) != closing,
            preferred
                .iter()
                .position(|name| *name == left.match_text.as_ref())
                .unwrap_or(usize::MAX),
            left.match_text.len(),
            left.match_text.as_ref(),
        );
        let right_key = (
            right.match_text.as_ref() != prefix.as_str(),
            Some(right.match_text.as_ref()) != closing,
            preferred
                .iter()
                .position(|name| *name == right.match_text.as_ref())
                .unwrap_or(usize::MAX),
            right.match_text.len(),
            right.match_text.as_ref(),
        );
        left_key.cmp(&right_key)
    });
    Some(TikzCompletionContext {
        kind: site.kind,
        replace_byte_range: site.byte_range.clone(),
        prefix,
        has_following_args: site.has_following_args,
        has_following_equals: site.has_following_equals,
        candidates,
    })
}

/// Builds a replacement for a candidate from a context resolved against the same source.
pub(super) fn build_completion_edit(
    source: &str,
    context: &TikzCompletionContext,
    item: &TikzCompletionItem,
) -> TikzCompletionEdit {
    let mut replacement = item.insertion_text.as_ref().to_owned();
    let mut relative_caret = replacement.chars().count();
    if context.kind == TikzTokenKind::Environment
        && context.prefix.len() == context.replace_byte_range.len()
    {
        // Keep a later closing brace, including one separated by a TeX comment.
        let tail = &source[context.replace_byte_range.end..];
        if tail.starts_with('}') {
            relative_caret += 1;
        } else if !super::scanner::skip_trivia(tail).starts_with('}') {
            replacement.push('}');
            relative_caret += 1;
        }
    }
    if item.takes_equals && !context.has_following_equals {
        replacement.push('=');
        relative_caret += 1;
    }
    if let Some(template) = &item.argument_template {
        if context.has_following_args {
            let tail = &source[context.replace_byte_range.end..];
            let required = template.suffix.matches("{}").count();
            if let Some(slot) = first_empty_argument(tail, required) {
                relative_caret += tail[..slot].chars().count();
            }
        } else {
            replacement.push_str(template.suffix.as_ref());
            relative_caret += template.first_slot_char;
        }
    }
    let start_char = byte_to_char(source, context.replace_byte_range.start)
        .expect("completion context must match the source revision");
    TikzCompletionEdit {
        replace_byte_range: context.replace_byte_range.clone(),
        replacement,
        caret_char: start_char + relative_caret,
    }
}

const fn plain(name: &'static str, _detail: &'static str) -> TikzCompletionItem {
    TikzCompletionItem::static_plain(name)
}

fn option_prefix(typed: &str) -> String {
    let mut prefix = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    if !prefix.is_empty() && typed.ends_with(char::is_whitespace) {
        prefix.push(' ');
    }
    prefix
}

#[cfg(test)]
mod tests;
