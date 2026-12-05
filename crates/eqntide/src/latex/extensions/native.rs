//! Native structures, environments, accents, and operators.

use super::*;

impl Scanner<'_> {
    pub(super) fn native(&mut self, name: &str) -> Result<Option<MathNode>> {
        if let Some((glyph, tag)) = big_operator(name) {
            let mut node = MathNode::leaf(tag, glyph);
            let before = self.pos;
            self.whitespace();
            let mut side = false;
            if self.source[self.pos..].starts_with("\\nolimits")
                && command_end(self.source, self.pos + 9)
            {
                self.pos += 9;
                side = true;
            } else if self.source[self.pos..].starts_with("\\limits")
                && command_end(self.source, self.pos + 7)
            {
                self.pos += 7;
            }
            let (mut sub, mut sup) = (None, None);
            loop {
                self.whitespace();
                if self.source[self.pos..].starts_with('_') && sub.is_none() {
                    self.next();
                    sub = Some(self.math_argument()?);
                } else if self.source[self.pos..].starts_with('^') && sup.is_none() {
                    self.next();
                    sup = Some(self.math_argument()?);
                } else {
                    break;
                }
            }
            node = match (sub, sup) {
                (Some(lower), Some(upper)) => MathNode::with_children(
                    if side { "msubsup" } else { "munderover" },
                    vec![node, lower, upper],
                ),
                (Some(lower), None) => {
                    MathNode::with_children(if side { "msub" } else { "munder" }, vec![node, lower])
                }
                (None, Some(upper)) => {
                    MathNode::with_children(if side { "msup" } else { "mover" }, vec![node, upper])
                }
                _ => {
                    self.pos = if side { self.pos } else { before };
                    node
                }
            };
            if side {
                node.set_attr("data-limloc", "subSup");
            }
            return Ok(Some(node));
        }
        let node = match name {
            "text" => MathNode::leaf("mtext", &unescape_text(self.argument()?)),
            "frac" | "dfrac" | "tfrac" | "sfrac" | "tsfrac" | "atopfrac" => {
                let num = self.math_argument()?;
                let den = self.math_argument()?;
                let mut frac = MathNode::with_children("mfrac", vec![num, den]);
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
                frac
            }
            "binom" | "dbinom" | "tbinom" => {
                let num = self.math_argument()?;
                let den = self.math_argument()?;
                let mut frac = MathNode::with_children("mfrac", vec![num, den]);
                frac.set_attr("linethickness", "0");
                match name {
                    "dbinom" => frac.set_attr("displaystyle", "true"),
                    "tbinom" => frac.set_attr("displaystyle", "false"),
                    _ => {}
                }
                wrap_fenced_frac("(", ")", frac)
            }
            "genfrac" => {
                let left = self.argument()?.trim();
                let right = self.argument()?.trim();
                let thickness = self.argument()?.trim();
                let style = self.argument()?.trim();
                let num = self.math_argument()?;
                let den = self.math_argument()?;
                let mut frac = MathNode::with_children("mfrac", vec![num, den]);
                if matches!(thickness, "0" | "0pt" | "0px" | "none") {
                    frac.set_attr("linethickness", "0");
                }
                match style {
                    "0" => frac.set_attr("displaystyle", "true"),
                    "1" => frac.set_attr("displaystyle", "false"),
                    _ => {}
                }
                if left.is_empty() && right.is_empty() {
                    frac
                } else {
                    wrap_fenced_frac(
                        normalize_genfrac_delim(left),
                        normalize_genfrac_delim(right),
                        frac,
                    )
                }
            }
            "textstyle" | "displaystyle" => {
                self.whitespace();
                let body = if self.source[self.pos..].starts_with('{') {
                    let save = self.pos;
                    let arg = self.argument()?;
                    if self.source[self.pos..].trim().is_empty() {
                        parse_fragment_at(arg, self.depth + 1)?
                    } else {
                        let tail = &self.source[save..];
                        self.pos = self.source.len();
                        parse_fragment_at(tail, self.depth + 1)?
                    }
                } else {
                    let tail = &self.source[self.pos..];
                    self.pos = self.source.len();
                    parse_fragment_at(tail, self.depth + 1)?
                };
                let mut style = MathNode::with_children("mstyle", vec![body]);
                style.set_attr(
                    "displaystyle",
                    if name == "textstyle" { "false" } else { "true" },
                );
                style
            }
            "prescript" => {
                let sup = self.prescript_argument()?;
                let sub = self.prescript_argument()?;
                let base = self.math_argument()?;
                MathNode::with_children(
                    "mmultiscripts",
                    vec![base, MathNode::new("mprescripts"), sub, sup],
                )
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
                let mut enclose = MathNode::with_children("menclose", vec![body]);
                enclose.set_attr("notation", &notation);
                enclose
            }
            "mathbb" | "mathfrak" | "mathcal" | "mathscr" | "mathrm" | "mathbf" | "mathit"
            | "boldsymbol" => {
                let mut node = self.math_argument()?;
                let style = match name {
                    "mathbb" => "double-struck",
                    "mathfrak" => "fraktur",
                    "mathcal" | "mathscr" => "script",
                    "mathrm" => "normal",
                    "mathbf" => "bold",
                    "boldsymbol" => "bold-italic",
                    _ => "italic",
                };
                fn apply(target: &mut MathNode, value: &str) {
                    if matches!(target.tag.as_str(), "mi" | "mo" | "mn") {
                        target.set_attr("mathvariant", value);
                    }
                    for child in &mut target.children {
                        apply(child, value);
                    }
                }
                apply(&mut node, style);
                node
            }
            "overset" | "underset" => {
                let mark = self.math_argument()?;
                let base = self.math_argument()?;
                if name == "overset" && base.tag == "munder" {
                    let mut children = base.children;
                    children.push(mark);
                    MathNode::with_children("munderover", children)
                } else if name == "underset" && base.tag == "mover" {
                    MathNode::with_children(
                        "munderover",
                        vec![base.children[0].clone(), mark, base.children[1].clone()],
                    )
                } else {
                    MathNode::with_children(
                        if name == "overset" { "mover" } else { "munder" },
                        vec![base, mark],
                    )
                }
            }
            "xrightarrow" | "xleftarrow" => {
                let below_raw = self.optional_bracket_argument()?;
                let above_raw = self.argument()?;
                let arrow = MathNode::leaf("mo", if name == "xrightarrow" { "→" } else { "←" });
                if let Some(below_src) = below_raw.filter(|text| !text.trim().is_empty()) {
                    let below = parse_fragment_at(below_src, self.depth + 1)?;
                    if above_raw.trim().is_empty() {
                        MathNode::with_children("munder", vec![arrow, below])
                    } else {
                        let above = parse_fragment_at(above_raw, self.depth + 1)?;
                        MathNode::with_children("munderover", vec![arrow, below, above])
                    }
                } else {
                    let above = parse_fragment_at(above_raw, self.depth + 1)?;
                    MathNode::with_children("mover", vec![arrow, above])
                }
            }
            "overaccent" | "underaccent" => {
                let raw_mark = self.argument()?;
                let mut mark = if raw_mark.chars().count() == 1 {
                    MathNode::leaf("mo", raw_mark)
                } else {
                    let mut parsed = parse_at(raw_mark, self.depth + 1)?;
                    if parsed.children.len() == 1 {
                        parsed.children.remove(0)
                    } else {
                        parsed.tag = "mrow".into();
                        parsed.attrs.clear();
                        parsed
                    }
                };
                mark.set_attr("stretchy", "true");
                let base = self.math_argument()?;
                let mut scripted = MathNode::with_children(
                    if name == "overaccent" {
                        "mover"
                    } else {
                        "munder"
                    },
                    vec![base, mark],
                );
                scripted.set_attr(
                    if name == "overaccent" {
                        "accent"
                    } else {
                        "accentunder"
                    },
                    "true",
                );
                scripted
            }
            "doubleoverline" | "doubleunderline" => {
                let body = self.math_argument()?;
                let tag = if name == "doubleoverline" {
                    "mover"
                } else {
                    "munder"
                };
                let inner = accent(tag, body, "¯");
                accent(tag, inner, "¯")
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
                space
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
                space
            }
            "begin" => {
                let start = self.pos;
                let environment = self.argument()?;
                if matches!(environment, "Bmatrix" | "Vmatrix" | "cases") {
                    let body = self.environment_body(environment)?;
                    let matrix = format!("\\begin{{matrix}}{body}\\end{{matrix}}");
                    let mut parsed = parse_at(&matrix, self.depth + 1)?;
                    if environment == "cases" {
                        set_table_alignment(&mut parsed, "left");
                    }
                    let table = if parsed.children.len() == 1 {
                        parsed.children.remove(0)
                    } else {
                        parsed.tag = "mrow".into();
                        parsed.attrs.clear();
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
                    let mut right = MathNode::leaf("mo", close);
                    right.set_attr("stretchy", "true");
                    right.set_attr("form", "postfix");
                    MathNode::with_children("mrow", vec![left, table, right])
                } else if environment == "aligned" {
                    let body = self.environment_body("aligned")?;
                    let matrix = format!("\\begin{{matrix}}{body}\\end{{matrix}}");
                    let mut parsed = parse_at(&matrix, self.depth + 1)?;
                    set_table_alignment(&mut parsed, "left");
                    if parsed.children.len() == 1 {
                        parsed.children.remove(0)
                    } else {
                        parsed.tag = "mrow".into();
                        parsed.attrs.clear();
                        parsed
                    }
                } else if environment != "array" {
                    self.pos = start;
                    return Ok(None);
                } else {
                    let columns = self.argument()?.trim();
                    if columns.is_empty()
                        || columns.chars().any(|ch| !matches!(ch, 'l' | 'c' | 'r'))
                    {
                        return Err(error("array columns must contain l, c or r"));
                    }
                    let body = self.environment_body("array")?;
                    let matrix = format!("\\begin{{matrix}}{body}\\end{{matrix}}");
                    let mut parsed = parse_at(&matrix, self.depth + 1)?;
                    let aligns = columns
                        .chars()
                        .map(|ch| match ch {
                            'l' => "left",
                            'r' => "right",
                            _ => "center",
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    set_table_alignment(&mut parsed, &aligns);
                    if parsed.children.len() == 1 {
                        parsed.children.remove(0)
                    } else {
                        parsed.tag = "mrow".into();
                        parsed.attrs.clear();
                        parsed
                    }
                }
            }
            "limits" | "nolimits" => return Err(error("limits must follow a large operator")),
            _ => {
                if let Some((tag, glyph)) = accent_spec(name) {
                    let body = self.math_argument()?;
                    let mut result = accent(tag, body, glyph);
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
                        let before = self.pos;
                        self.whitespace();
                        let script = if tag == "mover" { '^' } else { '_' };
                        if self.source[self.pos..].starts_with(script) {
                            self.next();
                            let label = self.math_argument()?;
                            result = MathNode::with_children(tag, vec![result, label]);
                        } else {
                            self.pos = before;
                        }
                    }
                    result
                } else if name == "dots" {
                    MathNode::leaf("mo", "…")
                } else if let Some(symbol) = symbol_or_alias(name) {
                    symbol
                } else if let Some(symbol) = crate::catalog::lookup::symbol(name) {
                    symbol
                } else {
                    return Ok(None);
                }
            }
        };
        Ok(Some(node))
    }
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

fn wrap_fenced_frac(open_delim: &str, close_delim: &str, frac: MathNode) -> MathNode {
    let mut open = MathNode::leaf("mo", open_delim);
    open.set_attr("stretchy", "true");
    open.set_attr("form", "prefix");
    let mut close = MathNode::leaf("mo", close_delim);
    close.set_attr("stretchy", "true");
    close.set_attr("form", "postfix");
    MathNode::with_children("mrow", vec![open, frac, close])
}

fn accent(tag: &str, base: MathNode, glyph: &str) -> MathNode {
    let mut mark = MathNode::leaf("mo", glyph);
    mark.set_attr("stretchy", "true");
    let mut node = MathNode::with_children(tag, vec![base, mark]);
    node.set_attr(
        if tag == "mover" {
            "accent"
        } else {
            "accentunder"
        },
        "true",
    );
    node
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

fn big_operator(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name {
        "sum" => ("∑", "mo"),
        "prod" => ("∏", "mo"),
        "coprod" => ("∐", "mo"),
        "bigcup" => ("⋃", "mo"),
        "bigcap" => ("⋂", "mo"),
        "bigvee" => ("⋁", "mo"),
        "bigwedge" => ("⋀", "mo"),
        "bigodot" => ("⨀", "mo"),
        "bigotimes" => ("⨂", "mo"),
        "bigoplus" => ("⨁", "mo"),
        "bigsqcup" => ("⨆", "mo"),
        "biguplus" => ("⨄", "mo"),
        "int" => ("∫", "mo"),
        "iint" => ("∬", "mo"),
        "iiint" => ("∭", "mo"),
        "oint" => ("∮", "mo"),
        "oiint" => ("∯", "mo"),
        "oiiint" => ("∰", "mo"),
        "varointclockwise" | "ointclockwise" => ("∲", "mo"),
        "ointctrclockwise" => ("∳", "mo"),
        "lim" => ("lim", "mi"),
        "liminf" => ("lim inf", "mi"),
        "limsup" => ("lim sup", "mi"),
        "min" => ("min", "mi"),
        "max" => ("max", "mi"),
        "inf" => ("inf", "mi"),
        "sup" => ("sup", "mi"),
        _ => return None,
    })
}
