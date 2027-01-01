//! Native structures, environments, accents, and operators.

use super::*;
use crate::latex::validation::specialized_alphabet;
use crate::symbols::commands::canonical_command;
use crate::symbols::functions::native_limit_name;
use crate::symbols::operators::large_operator_glyph;

impl Scanner<'_> {
    /// Parse a native command and its source scope.
    pub(super) fn native(&mut self, name: &str) -> Result<Option<NativeEntry>> {
        if let Some((glyph, tag)) = large_operator_glyph(canonical_command(name))
            .map(|glyph| (glyph, "mo"))
            .or_else(|| native_limit_name(name).map(|function| (function, "mi")))
        {
            let node = MathNode::leaf(tag, glyph);
            let before = self.cursor.pos;
            self.cursor.whitespace();
            let mut side = false;
            if self.cursor.source[self.cursor.pos..].starts_with("\\nolimits")
                && command_end(self.cursor.source, self.cursor.pos + 9)
            {
                self.cursor.pos += 9;
                side = true;
            } else if self.cursor.source[self.cursor.pos..].starts_with("\\limits")
                && command_end(self.cursor.source, self.cursor.pos + 7)
            {
                self.cursor.pos += 7;
            }
            let (mut sub, mut sup) = (None, None);
            loop {
                self.cursor.whitespace();
                if self.cursor.source[self.cursor.pos..].starts_with('_') && sub.is_none() {
                    self.cursor.next();
                    sub = Some(self.math_argument()?);
                } else if self.cursor.source[self.cursor.pos..].starts_with('^') && sup.is_none() {
                    self.cursor.next();
                    sup = Some(self.math_argument()?);
                } else {
                    break;
                }
            }
            let mut entry = match (sub, sup) {
                (Some(lower), Some(upper)) => {
                    let base_scope = ScopeNode::blank(&node);
                    NativeEntry {
                        math: MathNode::with_children(
                            if side { "msubsup" } else { "munderover" },
                            vec![node, lower.math, upper.math],
                        ),
                        scope: ScopeNode::with_children(vec![base_scope, lower.scope, upper.scope]),
                    }
                }
                (Some(lower), None) => {
                    let base_scope = ScopeNode::blank(&node);
                    NativeEntry {
                        math: MathNode::with_children(
                            if side { "msub" } else { "munder" },
                            vec![node, lower.math],
                        ),
                        scope: ScopeNode::with_children(vec![base_scope, lower.scope]),
                    }
                }
                (None, Some(upper)) => {
                    let base_scope = ScopeNode::blank(&node);
                    NativeEntry {
                        math: MathNode::with_children(
                            if side { "msup" } else { "mover" },
                            vec![node, upper.math],
                        ),
                        scope: ScopeNode::with_children(vec![base_scope, upper.scope]),
                    }
                }
                _ => {
                    self.cursor.pos = if side { self.cursor.pos } else { before };
                    let mut entry = NativeEntry::unscoped(node);
                    if side {
                        entry.scope.block_self_contained = true;
                    }
                    entry
                }
            };
            if side {
                entry.math.set_attr("data-limloc", "subSup");
            }
            return Ok(Some(entry));
        }
        let style = specialized_alphabet(name)
            .map(|alphabet| alphabet.mathvariant())
            .or(match name {
                "mathrm" => Some("normal"),
                "mathbf" => Some("bold"),
                "mathit" => Some("italic"),
                "boldsymbol" => Some("bold-italic"),
                _ => None,
            });
        if let Some(style) = style {
            let mut styled = self.math_argument()?;
            apply_style(&mut styled.math, &mut styled.scope, style);
            styled.scope.is_style_command = true;
            return Ok(Some(styled));
        }
        let entry = match name {
            "qty" | "SI" | "qtyrange" | "SIrange" | "numrange" | "numlist" | "qtylist"
            | "SIlist" | "unit" | "si" | "num" | "ang" => {
                let source = self.measurement(name)?;
                parse_fragment_at(&source, SpanOffset::None, self.depth + 1)?
            }
            "ce" => {
                let source = nuclear::reaction(self.required(name)?)?;
                parse_fragment_at(&source, SpanOffset::None, self.depth + 1)?
            }
            "text" => {
                NativeEntry::unscoped(MathNode::leaf("mtext", &unescape_text(self.argument()?)))
            }
            "frac" | "dfrac" | "tfrac" | "sfrac" | "tsfrac" | "atopfrac" => {
                let num = self.math_argument()?;
                let den = self.math_argument()?;
                let mut frac = MathNode::with_children("mfrac", vec![num.math, den.math]);
                match name {
                    "dfrac" => frac.set_attr("displaystyle", "true"),
                    "tfrac" => frac.set_attr("displaystyle", "false"),
                    "sfrac" => frac.set_attr("bevelled", "true"),
                    "tsfrac" => {
                        frac.set_attr("bevelled", "true");
                        frac.set_attr("displaystyle", "false");
                    }
                    "atopfrac" => frac.set_attr("linethickness", "0"),
                    _ => {}
                }
                NativeEntry {
                    math: frac,
                    scope: ScopeNode::with_children(vec![num.scope, den.scope]),
                }
            }
            "binom" | "dbinom" | "tbinom" => {
                let num = self.math_argument()?;
                let den = self.math_argument()?;
                let mut frac = MathNode::with_children("mfrac", vec![num.math, den.math]);
                frac.set_attr("linethickness", "0");
                match name {
                    "dbinom" => frac.set_attr("displaystyle", "true"),
                    "tbinom" => frac.set_attr("displaystyle", "false"),
                    _ => {}
                }
                wrap_fenced_frac(
                    "(",
                    ")",
                    NativeEntry {
                        math: frac,
                        scope: ScopeNode::with_children(vec![num.scope, den.scope]),
                    },
                )
            }
            "genfrac" => {
                let left = self.argument()?.trim();
                let right = self.argument()?.trim();
                let thickness = self.argument()?.trim();
                let style = self.argument()?.trim();
                let num = self.math_argument()?;
                let den = self.math_argument()?;
                let mut frac = MathNode::with_children("mfrac", vec![num.math, den.math]);
                if matches!(thickness, "0" | "0pt" | "0px" | "none") {
                    frac.set_attr("linethickness", "0");
                }
                match style {
                    "0" => frac.set_attr("displaystyle", "true"),
                    "1" => frac.set_attr("displaystyle", "false"),
                    _ => {}
                }
                let frac_entry = NativeEntry {
                    math: frac,
                    scope: ScopeNode::with_children(vec![num.scope, den.scope]),
                };
                if left.is_empty() && right.is_empty() {
                    frac_entry
                } else {
                    wrap_fenced_frac(
                        normalize_genfrac_delim(left),
                        normalize_genfrac_delim(right),
                        frac_entry,
                    )
                }
            }
            "textstyle" | "displaystyle" => {
                self.cursor.whitespace();
                let body = if self.cursor.source[self.cursor.pos..].starts_with('{') {
                    let save = self.cursor.pos;
                    let (arg, arg_offset) = self.argument_with_offset()?;
                    if self.cursor.source[self.cursor.pos..].trim().is_empty() {
                        parse_fragment_at(
                            arg,
                            self.child_offset(arg_offset, arg.len()),
                            self.depth + 1,
                        )?
                    } else {
                        let tail = &self.cursor.source[save..];
                        self.cursor.pos = self.cursor.source.len();
                        parse_fragment_at(
                            tail,
                            self.child_offset(save, tail.len()),
                            self.depth + 1,
                        )?
                    }
                } else {
                    let tail_start = self.cursor.pos;
                    let tail = &self.cursor.source[tail_start..];
                    self.cursor.pos = self.cursor.source.len();
                    parse_fragment_at(
                        tail,
                        self.child_offset(tail_start, tail.len()),
                        self.depth + 1,
                    )?
                };
                let mut style = MathNode::with_children("mstyle", vec![body.math]);
                style.set_attr(
                    "displaystyle",
                    if name == "textstyle" { "false" } else { "true" },
                );
                let mut scope = ScopeNode::with_children(vec![body.scope]);
                scope.block_self_contained = true;
                NativeEntry { math: style, scope }
            }
            "prescript" => {
                let sup = self.prescript_argument()?;
                let sub = self.prescript_argument()?;
                let base = self.math_argument()?;
                let prescripts = MathNode::new("mprescripts");
                let prescripts_scope = ScopeNode::blank(&prescripts);
                NativeEntry {
                    math: MathNode::with_children(
                        "mmultiscripts",
                        vec![base.math, prescripts, sub.math, sup.math],
                    ),
                    scope: ScopeNode::with_children(vec![
                        base.scope,
                        prescripts_scope,
                        sub.scope,
                        sup.scope,
                    ]),
                }
            }
            "enclose" | "boxed" | "cancel" | "bcancel" | "xcancel" => {
                let notation = match name {
                    "enclose" => self.argument()?.to_string(),
                    "boxed" => "box".into(),
                    "cancel" => "updiagonalstrike".into(),
                    "bcancel" => "downdiagonalstrike".into(),
                    _ => "updiagonalstrike downdiagonalstrike".into(),
                };
                if notation.split_whitespace().any(|part| {
                    !matches!(
                        part,
                        "box"
                            | "roundedbox"
                            | "circle"
                            | "phasorangle"
                            | "top"
                            | "bottom"
                            | "left"
                            | "right"
                            | "longdiv"
                            | "actuarial"
                            | "horizontalstrike"
                            | "verticalstrike"
                            | "updiagonalstrike"
                            | "downdiagonalstrike"
                            | "radical"
                    )
                }) {
                    return Err(error("unsupported enclosure notation"));
                }
                let body = self.math_argument()?;
                let mut enclose = MathNode::with_children("menclose", vec![body.math]);
                enclose.set_attr("notation", &notation);
                NativeEntry {
                    math: enclose,
                    scope: ScopeNode::with_children(vec![body.scope]),
                }
            }
            "mathord" => {
                let mut arg = self.math_argument()?;
                if arg.math.is_non_ordinary_single_mo() {
                    arg.math.make_ordinary_mo();
                }
                arg
            }
            "overset" | "underset" => {
                let mark = self.math_argument()?;
                let mut base = self.math_argument()?;
                if name == "overset" && base.math.tag == "munder" {
                    base.math.children.push(mark.math);
                    base.scope.children.push(mark.scope);
                    NativeEntry {
                        math: MathNode::with_children("munderover", base.math.children),
                        scope: ScopeNode::with_children(base.scope.children),
                    }
                } else if name == "underset" && base.math.tag == "mover" {
                    let base_math = base.math.children.remove(0);
                    let over_math = base.math.children.remove(0);
                    let base_scope = base.scope.children.remove(0);
                    let over_scope = base.scope.children.remove(0);
                    NativeEntry {
                        math: MathNode::with_children(
                            "munderover",
                            vec![base_math, mark.math, over_math],
                        ),
                        scope: ScopeNode::with_children(vec![base_scope, mark.scope, over_scope]),
                    }
                } else {
                    NativeEntry {
                        math: MathNode::with_children(
                            if name == "overset" { "mover" } else { "munder" },
                            vec![base.math, mark.math],
                        ),
                        scope: ScopeNode::with_children(vec![base.scope, mark.scope]),
                    }
                }
            }
            "xrightarrow" | "xleftarrow" => {
                let below_raw = self.optional_bracket_argument_with_offset()?;
                let (above_raw, above_offset) = self.argument_with_offset()?;
                let arrow = MathNode::leaf("mo", if name == "xrightarrow" { "→" } else { "←" });
                let arrow_scope = ScopeNode::blank(&arrow);
                if let Some((below_src, below_offset)) =
                    below_raw.filter(|(text, _)| !text.trim().is_empty())
                {
                    let below = parse_fragment_at(
                        below_src,
                        self.child_offset(below_offset, below_src.len()),
                        self.depth + 1,
                    )?;
                    if above_raw.trim().is_empty() {
                        NativeEntry {
                            math: MathNode::with_children("munder", vec![arrow, below.math]),
                            scope: ScopeNode::with_children(vec![arrow_scope, below.scope]),
                        }
                    } else {
                        let above = parse_fragment_at(
                            above_raw,
                            self.child_offset(above_offset, above_raw.len()),
                            self.depth + 1,
                        )?;
                        NativeEntry {
                            math: MathNode::with_children(
                                "munderover",
                                vec![arrow, below.math, above.math],
                            ),
                            scope: ScopeNode::with_children(vec![
                                arrow_scope,
                                below.scope,
                                above.scope,
                            ]),
                        }
                    }
                } else {
                    let above = parse_fragment_at(
                        above_raw,
                        self.child_offset(above_offset, above_raw.len()),
                        self.depth + 1,
                    )?;
                    NativeEntry {
                        math: MathNode::with_children("mover", vec![arrow, above.math]),
                        scope: ScopeNode::with_children(vec![arrow_scope, above.scope]),
                    }
                }
            }
            "overaccent" | "underaccent" => {
                let (raw_mark, mark_offset) = self.argument_with_offset()?;
                let mut mark = if raw_mark.chars().count() == 1 {
                    NativeEntry::unscoped(MathNode::leaf("mo", raw_mark))
                } else {
                    let mut parsed = parse_at(
                        raw_mark,
                        self.child_offset(mark_offset, raw_mark.len()),
                        self.depth + 1,
                    )?;
                    if parsed.math.children.len() == 1 {
                        NativeEntry {
                            math: parsed.math.children.remove(0),
                            scope: parsed.scope.children.remove(0),
                        }
                    } else {
                        parsed.math.tag = "mrow".into();
                        parsed.math.attrs.clear();
                        parsed
                    }
                };
                mark.math.set_attr("stretchy", "true");
                let base = self.math_argument()?;
                let mut scripted = MathNode::with_children(
                    if name == "overaccent" {
                        "mover"
                    } else {
                        "munder"
                    },
                    vec![base.math, mark.math],
                );
                scripted.set_attr(
                    if name == "overaccent" {
                        "accent"
                    } else {
                        "accentunder"
                    },
                    "true",
                );
                NativeEntry {
                    math: scripted,
                    scope: ScopeNode::with_children(vec![base.scope, mark.scope]),
                }
            }
            "doubleoverline" | "doubleunderline" => {
                let body = self.math_argument()?;
                let tag = if name == "doubleoverline" {
                    "mover"
                } else {
                    "munder"
                };
                let inner = accent_entry(tag, body, "¯");
                accent_entry(tag, inner, "¯")
            }
            "hspace" => {
                let width = self.argument()?.trim();
                let units = ["em", "ex", "mu", "pt"];
                let number = units
                    .iter()
                    .find_map(|unit| width.strip_suffix(unit))
                    .ok_or_else(|| error("hspace requires em, ex, mu or pt units"))?;
                if !number.trim().parse::<f32>().is_ok_and(f32::is_finite) {
                    return Err(error("invalid hspace dimension"));
                }
                let mut space = MathNode::new("mspace");
                space.set_attr("width", width);
                NativeEntry::unscoped(space)
            }
            "," | ":" | ";" | "!" | " " | "quad" | "qquad" | "enspace" | "thinspace"
            | "medspace" | "thickspace" | "negthinspace" => {
                let width = match name {
                    "," | "thinspace" => "0.166667em",
                    ":" | "medspace" => "0.222222em",
                    ";" | "thickspace" => "0.277778em",
                    "!" | "negthinspace" => "-0.166667em",
                    "enspace" => "0.5em",
                    "qquad" => "2em",
                    _ => "1em",
                };
                let mut space = MathNode::new("mspace");
                space.set_attr("width", width);
                NativeEntry::unscoped(space)
            }
            "begin" => {
                let start = self.cursor.pos;
                let environment = self.argument()?;
                if matches!(environment, "Bmatrix" | "Vmatrix" | "cases") {
                    let (body, body_offset) = self.environment_body_with_offset(environment)?;
                    let matrix = format!("\\begin{{matrix}}{body}\\end{{matrix}}");
                    let body_span = self.matrix_body_offset(body_offset, body.len());
                    let mut parsed = parse_at(&matrix, body_span, self.depth + 1)?;
                    if environment == "cases" {
                        set_table_alignment(&mut parsed.math, "left");
                    }
                    let table = if parsed.math.children.len() == 1 {
                        NativeEntry {
                            math: parsed.math.children.remove(0),
                            scope: parsed.scope.children.remove(0),
                        }
                    } else {
                        parsed.math.tag = "mrow".into();
                        parsed.math.attrs.clear();
                        parsed
                    };
                    let (open, close) = match environment {
                        "Bmatrix" => ("{", "}"),
                        "Vmatrix" => ("‖", "‖"),
                        _ => ("{", ""),
                    };
                    let mut left = MathNode::leaf("mo", open);
                    left.set_attr("stretchy", "true");
                    left.set_attr("form", "prefix");
                    let left_scope = ScopeNode::blank(&left);
                    let mut right = MathNode::leaf("mo", close);
                    right.set_attr("stretchy", "true");
                    right.set_attr("form", "postfix");
                    let right_scope = ScopeNode::blank(&right);
                    NativeEntry {
                        math: MathNode::with_children("mrow", vec![left, table.math, right]),
                        scope: ScopeNode::with_children(vec![left_scope, table.scope, right_scope]),
                    }
                } else if environment == "aligned" {
                    let (body, body_offset) = self.environment_body_with_offset("aligned")?;
                    let matrix = format!("\\begin{{matrix}}{body}\\end{{matrix}}");
                    let body_span = self.matrix_body_offset(body_offset, body.len());
                    let mut parsed = parse_at(&matrix, body_span, self.depth + 1)?;
                    set_table_alignment(&mut parsed.math, "left");
                    if parsed.math.children.len() == 1 {
                        NativeEntry {
                            math: parsed.math.children.remove(0),
                            scope: parsed.scope.children.remove(0),
                        }
                    } else {
                        parsed.math.tag = "mrow".into();
                        parsed.math.attrs.clear();
                        parsed
                    }
                } else if environment != "array" {
                    self.cursor.pos = start;
                    return Ok(None);
                } else {
                    let columns = self.argument()?.trim();
                    if columns.is_empty()
                        || columns.chars().any(|ch| !matches!(ch, 'l' | 'c' | 'r'))
                    {
                        return Err(error("array columns must contain l, c or r"));
                    }
                    let (body, body_offset) = self.environment_body_with_offset("array")?;
                    let matrix = format!("\\begin{{matrix}}{body}\\end{{matrix}}");
                    let body_span = self.matrix_body_offset(body_offset, body.len());
                    let mut parsed = parse_at(&matrix, body_span, self.depth + 1)?;
                    let aligns = columns
                        .chars()
                        .map(|ch| match ch {
                            'l' => "left",
                            'r' => "right",
                            _ => "center",
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    set_table_alignment(&mut parsed.math, &aligns);
                    if parsed.math.children.len() == 1 {
                        NativeEntry {
                            math: parsed.math.children.remove(0),
                            scope: parsed.scope.children.remove(0),
                        }
                    } else {
                        parsed.math.tag = "mrow".into();
                        parsed.math.attrs.clear();
                        parsed
                    }
                }
            }
            "limits" | "nolimits" => return Err(error("limits must follow a large operator")),
            _ => {
                if let Some(source) = self.operator(name)? {
                    parse_fragment_at(&source, SpanOffset::None, self.depth + 1)?
                } else if let Some((tag, glyph)) = accent_spec(name) {
                    let body = self.math_argument()?;
                    let mut result = accent_entry(tag, body, glyph);
                    // Brace labels are stacked above/below the brace, not side scripts.
                    if matches!(
                        name,
                        "overbrace"
                            | "underbrace"
                            | "overbracket"
                            | "underbracket"
                            | "overgroup"
                            | "undergroup"
                            | "overparen"
                            | "underparen"
                    ) {
                        let before = self.cursor.pos;
                        self.cursor.whitespace();
                        let script = if tag == "mover" { '^' } else { '_' };
                        if self.cursor.source[self.cursor.pos..].starts_with(script) {
                            self.cursor.next();
                            let label = self.math_argument()?;
                            result = NativeEntry {
                                math: MathNode::with_children(tag, vec![result.math, label.math]),
                                scope: ScopeNode::with_children(vec![result.scope, label.scope]),
                            };
                        } else {
                            self.cursor.pos = before;
                        }
                    }
                    result
                } else if let Some(symbol) = symbol_or_alias(name) {
                    NativeEntry::unscoped(symbol)
                } else if let Some(symbol) = crate::catalog::lookup::symbol(name) {
                    NativeEntry::unscoped(symbol)
                } else {
                    return Ok(None);
                }
            }
        };
        Ok(Some(entry))
    }
}

/// Apply `mathvariant` to leaves lacking an explicit inner style, preserving nested style scopes.
fn apply_style(target: &mut MathNode, scope: &mut ScopeNode, value: &str) -> bool {
    let mut applied = false;
    if matches!(target.tag.as_str(), "mi" | "mo" | "mn") && target.attr("mathvariant").is_none() {
        target.set_attr("mathvariant", value);
        applied = true;
    }
    for (child, child_scope) in target.children.iter_mut().zip(scope.children.iter_mut()) {
        if apply_style(child, child_scope, value) {
            applied = true;
        }
    }
    if applied && !scope.is_style_command {
        scope.self_contained = false;
    }
    applied
}

fn normalize_genfrac_delim(delim: &str) -> &str {
    match delim {
        "" | "." => "",
        "\\{" => "{",
        "\\}" => "}",
        "\\|" | "\\Vert" | "\\lVert" | "\\rVert" => "‖",
        "\\langle" => "⟨",
        "\\rangle" => "⟩",
        "\\lfloor" => "⌊",
        "\\rfloor" => "⌋",
        "\\lceil" => "⌈",
        "\\rceil" => "⌉",
        "\\llbracket" => "⟦",
        "\\rrbracket" => "⟧",
        other => other,
    }
}

fn set_table_alignment(target: &mut MathNode, value: &str) {
    if target.tag == "mtable" {
        target.set_attr("columnalign", value);
    } else {
        for child in &mut target.children {
            set_table_alignment(child, value);
        }
    }
}

fn wrap_fenced_frac(open_delim: &str, close_delim: &str, frac: NativeEntry) -> NativeEntry {
    let mut open = MathNode::leaf("mo", open_delim);
    open.set_attr("stretchy", "true");
    open.set_attr("form", "prefix");
    let open_scope = ScopeNode::blank(&open);
    let mut close = MathNode::leaf("mo", close_delim);
    close.set_attr("stretchy", "true");
    close.set_attr("form", "postfix");
    let close_scope = ScopeNode::blank(&close);
    NativeEntry {
        math: MathNode::with_children("mrow", vec![open, frac.math, close]),
        scope: ScopeNode::with_children(vec![open_scope, frac.scope, close_scope]),
    }
}

fn accent_entry(tag: &str, base: NativeEntry, glyph: &str) -> NativeEntry {
    let mut mark = MathNode::leaf("mo", glyph);
    mark.set_attr("stretchy", "true");
    let mark_scope = ScopeNode::blank(&mark);
    let mut node = MathNode::with_children(tag, vec![base.math, mark]);
    node.set_attr(
        if tag == "mover" {
            "accent"
        } else {
            "accentunder"
        },
        "true",
    );
    NativeEntry {
        math: node,
        scope: ScopeNode::with_children(vec![base.scope, mark_scope]),
    }
}

fn accent_spec(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "dot" => ("mover", "˙"),
        "ddot" => ("mover", "¨"),
        "dddot" => ("mover", "⃛"),
        "ddddot" => ("mover", "⃜"),
        "underdot" => ("munder", "˙"),
        "underddot" => ("munder", "¨"),
        "underdddot" => ("munder", "⃛"),
        "underddddot" => ("munder", "⃜"),
        "hat" | "widehat" => ("mover", "^"),
        "check" => ("mover", "ˇ"),
        "breve" => ("mover", "˘"),
        "acute" => ("mover", "´"),
        "grave" => ("mover", "`"),
        "mathring" => ("mover", "°"),
        "tilde" | "widetilde" => ("mover", "~"),
        "undertilde" => ("munder", "~"),
        "underhat" => ("munder", "^"),
        "undercheck" => ("munder", "ˇ"),
        "underbreve" => ("munder", "˘"),
        "underring" => ("munder", "°"),
        "bar" | "overline" => ("mover", "¯"),
        "underline" => ("munder", "¯"),
        "vec" | "overrightarrow" => ("mover", "→"),
        "overleftarrow" => ("mover", "←"),
        "overleftrightarrow" => ("mover", "↔"),
        "underrightarrow" => ("munder", "→"),
        "underleftarrow" => ("munder", "←"),
        "underleftrightarrow" => ("munder", "↔"),
        "overleftharpoon" => ("mover", "↼"),
        "overrightharpoon" => ("mover", "⇀"),
        "underleftharpoon" => ("munder", "↼"),
        "underrightharpoon" => ("munder", "⇀"),
        "wideparen" | "overparen" | "overgroup" => ("mover", "⏜"),
        "underparen" | "undergroup" => ("munder", "⏝"),
        "overbrace" => ("mover", "⏞"),
        "underbrace" => ("munder", "⏟"),
        "overbracket" => ("mover", "⎴"),
        "underbracket" => ("munder", "⎵"),
        _ => return None,
    })
}
