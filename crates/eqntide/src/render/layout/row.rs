//! Lay out a single horizontal row (`<mrow>`) of math tokens.
//!
//! Applies TeX-like inter-element spacing based on symbol classification
//! (`Ord`, `Op`, `Bin`, `Rel`, `Open`, `Close`, `Punct`) and standard math
//! spacing constants (thin = 3/18 em, med = 4/18 em, thick = 5/18 em).

use super::*;

const PLACEHOLDER_CAP_EM: f32 = 0.66;
const PLACEHOLDER_CAP_SCRIPT_EM: f32 = 0.71;
const PLACEHOLDER_CAP_SCRIPTSCRIPT_EM: f32 = 0.74;
const PLACEHOLDER_BEARING_EM: f32 = 0.04;

pub(super) fn unicode_math_styled_char(ch: char, mathvariant: Option<&str>) -> Option<char> {
    let cp = match mathvariant? {
        "double-struck" => match ch {
            'C' => 0x2102,
            'H' => 0x210D,
            'N' => 0x2115,
            'P' => 0x2119,
            'Q' => 0x211A,
            'R' => 0x211D,
            'Z' => 0x2124,
            'A'..='Z' => 0x1D538 + (ch as u32 - 'A' as u32),
            'a'..='z' => 0x1D552 + (ch as u32 - 'a' as u32),
            '0'..='9' => 0x1D7D8 + (ch as u32 - '0' as u32),
            _ => return None,
        },
        "fraktur" | "bold-fraktur" => match ch {
            'C' => 0x212D,
            'H' => 0x210C,
            'I' => 0x2111,
            'R' => 0x211C,
            'Z' => 0x2128,
            'A'..='Z' => 0x1D504 + (ch as u32 - 'A' as u32),
            'a'..='z' => 0x1D51E + (ch as u32 - 'a' as u32),
            _ => return None,
        },
        "script" | "bold-script" => match ch {
            'B' => 0x212C,
            'E' => 0x2130,
            'F' => 0x2131,
            'H' => 0x210B,
            'I' => 0x2110,
            'L' => 0x2112,
            'M' => 0x2133,
            'R' => 0x211B,
            'A'..='Z' => 0x1D49C + (ch as u32 - 'A' as u32),
            'e' => 0x212F,
            'g' => 0x210A,
            'o' => 0x2134,
            'a'..='z' => 0x1D4B6 + (ch as u32 - 'a' as u32),
            _ => return None,
        },
        _ => return None,
    };
    char::from_u32(cp)
}

impl Layout {
    /// Lay out a run of siblings on one baseline with TeX-style spacing.
    pub(super) fn row(&mut self, kids: &[MathNode], em: f32, ctx: MathContext) -> Result<LBox> {
        let mut atoms: Vec<Atom> = Vec::new();
        for kid in kids {
            let atom_start = atoms.len();
            // Skip empty tokens while keeping explicit text and math spaces.
            let text_clean: String = kid
                .text
                .chars()
                .filter(|ch| !ch.is_whitespace() && *ch != '\u{00A0}' && *ch != '\u{200B}')
                .collect();
            if (kid.tag == "mo" || kid.tag == "mtext")
                && text_clean.is_empty()
                && !(kid.tag == "mtext" && kid.text.contains([' ', '\u{00A0}']))
                && !kid
                    .text
                    .chars()
                    .any(|ch| crate::symbols::misc::unicode_space_em(ch).is_some())
            {
                continue;
            }

            let ssty = ctx.ssty_level();
            match kid.tag.as_str() {
                "mspace" => {
                    atoms.push(Atom {
                        class: Class::Ord,
                        layout_box: self.node(kid, em, ctx)?,
                        delim: None,
                        fence_role: FenceRole::Neutral,
                        stretch: StretchPolicy::None,
                        is_table: false,
                        is_large_op: false,
                    });
                }
                "mtext" if !kid.text.is_empty() && text_clean.is_empty() => {
                    let face = if kid.attr("mathvariant") == Some("bold") {
                        Face::VectorMatrix
                    } else {
                        Face::Text
                    };
                    let mut x = 0.0;
                    let mut carets = vec![x];
                    for ch in kid.text.chars() {
                        x += crate::symbols::misc::unicode_space_em(ch).map_or_else(
                            || self.font_set.advance_styled(face, ch, em, ssty),
                            |space_em| space_em * em,
                        );
                        carets.push(x);
                    }
                    let mut layout_box = LBox {
                        w: x,
                        ..Default::default()
                    };
                    layout_box.mark_with_carets(kid, carets);
                    if let Some(hit) = layout_box.hits.last_mut() {
                        hit.asc = 0.72 * em;
                        hit.desc = 0.22 * em;
                    }
                    atoms.push(Atom {
                        class: Class::Ord,
                        layout_box,
                        delim: None,
                        fence_role: FenceRole::Neutral,
                        stretch: StretchPolicy::None,
                        is_table: false,
                        is_large_op: false,
                    });
                }
                "mo" => self.atoms_mo(
                    &kid.text,
                    kid.attr("form"),
                    kid.attr("stretchy"),
                    kid.attr(crate::notation::TEXTBOOK_BACKSIM_ATTR) == Some("true"),
                    kid.is_ordinary_mo(),
                    em,
                    &mut atoms,
                    ssty,
                ),
                "mi" => self.atoms_mi(kid, em, &mut atoms, ssty),
                "mn" => {
                    // Strip embedded whitespace inside number runs (e.g. "3 5" -> "35").
                    if !text_clean.is_empty() {
                        let face = if kid.attr("mathvariant") == Some("bold") {
                            Face::VectorMatrix
                        } else {
                            Face::Number
                        };
                        atoms.push(Atom {
                            class: Class::Ord,
                            layout_box: self.text_styled(&text_clean, face, em, ssty),
                            delim: None,
                            fence_role: FenceRole::Neutral,
                            stretch: StretchPolicy::None,
                            is_table: false,
                            is_large_op: false,
                        });
                    }
                }
                "mtext" => {
                    let text = &kid.text;
                    let digits = text.chars().all(|ch| ch.is_ascii_digit());
                    let face = if kid.attr("mathvariant") == Some("bold") {
                        Face::VectorMatrix
                    } else if digits {
                        Face::Number
                    } else {
                        Face::Text
                    };
                    let mut layout_box = self.text_styled(text, face, em, ssty);
                    let mut x = 0.0;
                    let mut carets = vec![x];
                    for ch in text.chars() {
                        x += self.font_set.advance_styled(face, ch, em, ssty);
                        carets.push(x);
                    }
                    layout_box.mark_with_carets(kid, carets);
                    if layout_box.asc == 0.0 && layout_box.desc == 0.0 {
                        if let Some(hit) = layout_box.hits.last_mut() {
                            hit.asc = 0.72 * em;
                            hit.desc = 0.22 * em;
                        }
                    }
                    atoms.push(Atom {
                        class: Class::Ord,
                        layout_box,
                        delim: None,
                        fence_role: FenceRole::Neutral,
                        stretch: StretchPolicy::None,
                        is_table: false,
                        is_large_op: false,
                    });
                }
                _ => {
                    let layout_box = if matches!(kid.tag.as_str(), "msub" | "msup" | "msubsup")
                        && kid
                            .children
                            .first()
                            .is_some_and(delimiter::is_eval_bar_base)
                        && !atoms.is_empty()
                    {
                        let start_idx = atoms
                            .iter()
                            .rposition(|atom| matches!(atom.class, Class::Rel | Class::Open))
                            .map_or(0, |idx| idx + 1);
                        let expr_atoms = if start_idx < atoms.len() {
                            &atoms[start_idx..]
                        } else {
                            &atoms[..]
                        };
                        let prev_asc = expr_atoms
                            .iter()
                            .map(|atom| atom.layout_box.asc)
                            .fold(0.0f32, f32::max);
                        let prev_desc = expr_atoms
                            .iter()
                            .map(|atom| atom.layout_box.desc)
                            .fold(0.0f32, f32::max);
                        let axis = self.font_set.constants().axis_height * em;
                        let half_span = (prev_asc - axis).max(prev_desc + axis);
                        let bar_asc = axis + half_span;
                        let bar_desc = half_span - axis;
                        let (sub_node, sup_node) = match kid.tag.as_str() {
                            "msub" => (kid.children.get(1), None),
                            "msup" => (None, kid.children.get(1)),
                            _ => (kid.children.get(1), kid.children.get(2)),
                        };
                        self.evaluation_bar_with_base(
                            kid.children.first(),
                            sub_node,
                            sup_node,
                            bar_asc,
                            bar_desc,
                            em,
                            ctx,
                        )?
                        .0
                    } else {
                        self.node(kid, em, ctx)?
                    };
                    let class = self.class_of_node(kid);
                    atoms.push(Atom {
                        class,
                        layout_box,
                        delim: None,
                        fence_role: FenceRole::Neutral,
                        stretch: StretchPolicy::None,
                        is_table: is_wrapped_table(kid),
                        is_large_op: is_large_op_node(kid),
                    });
                }
            }
            for atom in &mut atoms[atom_start..] {
                if !atom
                    .layout_box
                    .hits
                    .iter()
                    .any(|hit| hit.key == kid as *const _ as usize)
                {
                    atom.layout_box.mark(kid);
                }
            }
        }
        self.stretch_delims(&mut atoms, em);

        // Downgrade Bin -> Ord where TeX spacing requires it.
        let count = atoms.len();
        let mut classes: Vec<Class> = atoms.iter().map(|atom| atom.class).collect();
        for i in 0..count {
            if classes[i] == Class::Bin {
                let prev_disallows = i == 0
                    || matches!(
                        classes[i - 1],
                        Class::Bin | Class::Rel | Class::Open | Class::Punct | Class::Op
                    );
                let next_disallows = i + 1 == count
                    || matches!(classes[i + 1], Class::Rel | Class::Close | Class::Punct);
                if prev_disallows || next_disallows {
                    classes[i] = Class::Ord;
                }
            }
        }

        let mut out = LBox::default();
        let mut x = 0.0;
        for i in 0..count {
            if i > 0 {
                let mut gap = self.spacing(classes[i - 1], classes[i], em, ctx);
                if gap == 0.0
                    && atoms[i - 1].is_large_op
                    && classes[i] == Class::Open
                    && !ctx.is_script()
                {
                    gap = 3.0 / 18.0 * em;
                }
                x += gap;

                // Ensure prime marks clear slanted ascenders or italic hooks.
                let is_prime = atoms[i]
                    .layout_box
                    .items
                    .first()
                    .is_some_and(|item| match item {
                        Item::Glyph { ch, .. } => is_prime_char(*ch),
                        _ => false,
                    });
                if is_prime {
                    let last_glyph = self.last_glyph_of_box(&atoms[i - 1].layout_box);
                    let (overhang, ic) = last_glyph.map_or((0.0, 0.0), |(face, ch, glyph_em)| {
                        let (_, x_max) = self.font_set.ink_x(face, ch, glyph_em);
                        let adv = self.font_set.advance(face, ch, glyph_em);
                        (
                            (x_max - adv).max(0.0),
                            self.font_set.italic_correction(face, ch, glyph_em),
                        )
                    });
                    let clearance = ic.max(overhang);
                    x += clearance.max(0.04 * em) + 0.03 * em;
                }
            }
            out.place(&atoms[i].layout_box, x, 0.0);
            x += atoms[i].layout_box.w;
        }
        out.w = x;
        Ok(out)
    }

    /// Push laid-out operator/delimiter atoms for an `<mo>` text string.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn atoms_mo(
        &self,
        text: &str,
        form: Option<&str>,
        stretchy: Option<&str>,
        textbook_backsim: bool,
        ordinary: bool,
        em: f32,
        out: &mut Vec<Atom>,
        ssty: u8,
    ) {
        for ch in text.trim().chars() {
            if ch == '\u{2061}' || ch.is_whitespace() {
                continue;
            }
            let delim = if ordinary {
                None
            } else if is_open(ch) || is_close(ch) || is_bar(ch) {
                Some(ch)
            } else {
                None
            };
            let (fence_role, class) = if ordinary {
                (FenceRole::Neutral, Class::Ord)
            } else if delim.is_some() {
                match form {
                    Some("prefix") => (FenceRole::Prefix, Class::Open),
                    Some("postfix") => (FenceRole::Postfix, Class::Close),
                    _ => (FenceRole::Neutral, class_of(ch)),
                }
            } else {
                (FenceRole::Neutral, class_of(ch))
            };
            let stretch = if ordinary || delim.is_none() || stretchy == Some("false") {
                StretchPolicy::None
            } else if stretchy == Some("true") || matches!(form, Some("prefix" | "postfix")) {
                StretchPolicy::Fence
            } else if matches!(ch, '{' | '}') {
                StretchPolicy::TableOnly
            } else {
                StretchPolicy::None
            };
            let is_large_op = is_integral(ch) || is_big_op(ch);
            let glyph_char = if ch == '∽' && textbook_backsim {
                crate::render::font::TEXTBOOK_BACKSIM_GLYPH
            } else {
                display_char(ch)
            };
            let layout_box = if is_integral(ch) {
                self.integral_without_limits(ch, 1.45 * em, em)
                    .unwrap_or_else(|| self.glyph_styled(display_char(ch), Face::Symbol, em, ssty))
            } else if is_big_op(ch) {
                self.big_glyph(ch, Face::ExtraMath, em, 1.45)
            } else {
                self.glyph_styled(glyph_char, Face::Symbol, em, ssty)
            };
            out.push(Atom {
                class,
                layout_box,
                delim,
                fence_role,
                stretch,
                is_table: false,
                is_large_op,
            });
        }
    }

    /// Push laid-out identifier, function-name, or text atoms for an `<mi>` node.
    pub(super) fn atoms_mi(&self, kid: &MathNode, em: f32, out: &mut Vec<Atom>, ssty: u8) {
        if kid.attr(crate::render::PLACEHOLDER_ATTR).is_some() {
            let cap_em = match ssty {
                0 => PLACEHOLDER_CAP_EM,
                1 => PLACEHOLDER_CAP_SCRIPT_EM,
                _ => PLACEHOLDER_CAP_SCRIPTSCRIPT_EM,
            };
            let cap_height = cap_em * em;
            let width = (cap_em + 2.0 * PLACEHOLDER_BEARING_EM) * em;
            out.push(Atom {
                class: Class::Ord,
                layout_box: LBox {
                    hits: Vec::new(),
                    w: width,
                    asc: cap_height,
                    desc: 0.0,
                    items: Vec::new(),
                },
                delim: None,
                fence_role: FenceRole::Neutral,
                stretch: StretchPolicy::None,
                is_table: false,
                is_large_op: false,
            });
            return;
        }
        let text = kid.text.trim();
        if text.is_empty() {
            return;
        }
        let variant = kid.attr("mathvariant");
        let bold = matches!(variant, Some("bold") | Some("bold-italic"));
        if text.chars().count() > 1 && is_function(text) {
            let face = if bold {
                Face::VectorMatrix
            } else {
                Face::Function
            };
            out.push(Atom {
                class: Class::Op,
                layout_box: self.text_styled(text, face, em, ssty),
                delim: None,
                fence_role: FenceRole::Neutral,
                stretch: StretchPolicy::None,
                is_table: false,
                is_large_op: false,
            });
            return;
        }
        if has_foreign_letters(text) {
            let face = if bold { Face::VectorMatrix } else { Face::Text };
            out.push(Atom {
                class: Class::Ord,
                layout_box: self.text_styled(text, face, em, ssty),
                delim: None,
                fence_role: FenceRole::Neutral,
                stretch: StretchPolicy::None,
                is_table: false,
                is_large_op: false,
            });
            return;
        }
        for ch in text.chars() {
            if ch.is_whitespace() || ch == '\u{00A0}' || ch == '\u{200B}' {
                continue;
            }
            if let Some(styled_ch) = unicode_math_styled_char(ch, variant) {
                out.push(Atom {
                    class: Class::Ord,
                    layout_box: self.glyph_styled(styled_ch, Face::Symbol, em, ssty),
                    delim: None,
                    fence_role: FenceRole::Neutral,
                    stretch: StretchPolicy::None,
                    is_table: false,
                    is_large_op: false,
                });
            } else if bold {
                out.push(Atom {
                    class: Class::Ord,
                    layout_box: self.glyph_styled(ch, Face::VectorMatrix, em, ssty),
                    delim: None,
                    fence_role: FenceRole::Neutral,
                    stretch: StretchPolicy::None,
                    is_table: false,
                    is_large_op: false,
                });
            } else if ch.is_ascii_digit() {
                // Digits inside <mi> runs must be upright numbers, not math operators.
                out.push(Atom {
                    class: Class::Ord,
                    layout_box: self.glyph_styled(ch, Face::Number, em, ssty),
                    delim: None,
                    fence_role: FenceRole::Neutral,
                    stretch: StretchPolicy::None,
                    is_table: false,
                    is_large_op: false,
                });
            } else if is_latin_letter(ch) {
                let face = if variant == Some("normal") {
                    Face::Function
                } else {
                    Face::Variable
                };
                out.push(Atom {
                    class: Class::Ord,
                    layout_box: self.glyph_styled(ch, face, em, ssty),
                    delim: None,
                    fence_role: FenceRole::Neutral,
                    stretch: StretchPolicy::None,
                    is_table: false,
                    is_large_op: false,
                });
            } else if is_greek_lower(ch) {
                out.push(Atom {
                    class: Class::Ord,
                    layout_box: self.glyph_styled(ch, Face::LcGreek, em, ssty),
                    delim: None,
                    fence_role: FenceRole::Neutral,
                    stretch: StretchPolicy::None,
                    is_table: false,
                    is_large_op: false,
                });
            } else if is_greek_upper(ch) {
                out.push(Atom {
                    class: Class::Ord,
                    layout_box: self.glyph_styled(ch, Face::UcGreek, em, ssty),
                    delim: None,
                    fence_role: FenceRole::Neutral,
                    stretch: StretchPolicy::None,
                    is_table: false,
                    is_large_op: false,
                });
            } else {
                self.atoms_mo(&ch.to_string(), None, None, false, false, em, out, ssty);
            }
        }
    }

    fn class_of_node(&self, node: &MathNode) -> Class {
        if node.tag == "mo" {
            if node.is_ordinary_mo() {
                return Class::Ord;
            }
            if let Some(ch) = node.text.trim().chars().next() {
                return class_of(ch);
            }
        }
        if matches!(
            node.tag.as_str(),
            "munder" | "mover" | "munderover" | "msub" | "msup" | "msubsup"
        ) {
            if let Some(base) = node.children.first() {
                if base.tag == "mo" {
                    if let Some(ch) = base.text.trim().chars().next() {
                        if is_big_op(ch) || is_integral(ch) {
                            return Class::Op;
                        }
                        if arrow::arrow_dir(ch).is_some() {
                            return Class::Rel;
                        }
                    }
                } else if base.tag == "mi" && is_function(base.text.trim()) {
                    return Class::Op;
                }
            }
        }
        Class::Ord
    }

    /// TeX spacing table in units of `em` (The TeXbook, Ch. 18, p. 170).
    ///
    /// In `Script` and `ScriptScript` contexts (Rule 20), `MED`, `THICK`, and
    /// non-`Op` `THIN` spacing are suppressed while retaining `THIN` next to `Op`.
    fn spacing(&self, left: Class, right: Class, em: f32, ctx: MathContext) -> f32 {
        const THIN: f32 = 3.0 / 18.0;
        const MED: f32 = 4.0 / 18.0;
        const THICK: f32 = 5.0 / 18.0;
        use Class::*;
        let units = if ctx.is_script() {
            match (left, right) {
                (Ord | Close, Op) | (Op, Ord | Op) => THIN,
                _ => 0.0,
            }
        } else {
            match (left, right) {
                (Ord | Close, Op) | (Op, Ord | Op) => THIN,
                (Ord | Close, Bin) | (Bin, Ord | Op | Open) => MED,
                (Ord | Close | Op, Rel) | (Rel, Ord | Op | Open) => THICK,
                (Punct, Ord | Op | Rel | Open | Punct) => THIN,
                _ => 0.0,
            }
        };
        units * em
    }
}

fn is_wrapped_table(mut node: &MathNode) -> bool {
    while matches!(node.tag.as_str(), "mrow" | "mstyle" | "mpadded" | "math")
        && node.children.len() == 1
    {
        node = &node.children[0];
    }
    node.tag == "mtable"
}

fn is_large_op_node(node: &MathNode) -> bool {
    if node.tag == "mo" {
        return node
            .text
            .trim()
            .chars()
            .next()
            .is_some_and(|ch| is_big_op(ch) || is_integral(ch));
    }
    matches!(
        node.tag.as_str(),
        "munder" | "mover" | "munderover" | "msub" | "msup" | "msubsup"
    ) && node.children.first().is_some_and(|base| {
        base.tag == "mo"
            && base
                .text
                .trim()
                .chars()
                .next()
                .is_some_and(|ch| is_big_op(ch) || is_integral(ch))
    })
}

#[cfg(test)]
mod wrapped_table_tests {
    use super::*;
    use crate::latex::parse_latex_to_mathml;
    use crate::render::render_interactive;

    #[test]
    fn textbook_geometry_symbols_use_relational_spacing() {
        let mut layout = Layout {
            font_set: fonts(),
            depth: 0,
        };
        let em = 18.0;
        let contexts = [
            MathContext::DISPLAY,
            MathContext::TEXT,
            MathContext {
                style: MathVariantStyle::Script,
                cramped: false,
            },
            MathContext {
                style: MathVariantStyle::ScriptScript,
                cramped: true,
            },
        ];
        for (symbol, ams_symbol) in [('∽', '∽'), ('∼', '∼'), ('⫽', '∥')] {
            for context in contexts {
                let expected_spacing = if context.is_script() {
                    0.0
                } else {
                    5.0 / 18.0 * em
                };
                assert_eq!(
                    layout.spacing(Class::Ord, Class::Rel, em, context),
                    expected_spacing
                );
                assert_eq!(
                    layout.spacing(Class::Rel, Class::Ord, em, context),
                    expected_spacing
                );
                for (relation, textbook) in [(symbol, true), (ams_symbol, false)] {
                    let mut operator = MathNode::leaf("mo", &relation.to_string());
                    if textbook && relation == '∽' {
                        operator.set_attr(crate::notation::TEXTBOOK_BACKSIM_ATTR, "true");
                    }
                    assert!(crate::symbols::relations::contains(relation));
                    assert!(!crate::symbols::operators::is_binary(relation));
                    assert_eq!(class_of(relation), Class::Rel);
                    assert_eq!(layout.class_of_node(&operator), Class::Rel);
                    let nodes = [
                        MathNode::leaf("mi", "a"),
                        operator,
                        MathNode::leaf("mi", "b"),
                    ];
                    let widths: Vec<f32> = nodes
                        .iter()
                        .map(|node| {
                            layout
                                .row(std::slice::from_ref(node), em, context)
                                .unwrap()
                                .w
                        })
                        .collect();
                    let left_spacing =
                        layout.row(&nodes[..2], em, context).unwrap().w - widths[0] - widths[1];
                    let right_spacing =
                        layout.row(&nodes[1..], em, context).unwrap().w - widths[1] - widths[2];
                    let whole = layout.row(&nodes, em, context).unwrap();
                    let expected_glyph = if textbook && relation == '∽' {
                        crate::render::font::TEXTBOOK_BACKSIM_GLYPH
                    } else {
                        relation
                    };
                    assert!(whole.items.iter().any(
                        |item| matches!(item, Item::Glyph { ch, .. } if *ch == expected_glyph)
                    ));

                    assert!((left_spacing - expected_spacing).abs() < 1e-4);
                    assert!((right_spacing - expected_spacing).abs() < 1e-4);
                    assert!(
                        (whole.w - widths.iter().sum::<f32>() - 2.0 * expected_spacing).abs()
                            < 1e-4
                    );
                }
            }
        }
    }

    #[test]
    fn lone_brace_stretches_identically_around_wrapped_and_direct_tables() {
        let table = "<mtable><mtr><mtd><mfrac><mi>x</mi><mn>2</mn></mfrac></mtd></mtr><mtr><mtd><mn>4</mn></mtd></mtr></mtable>";
        let direct = MathNode::parse(&format!("<math><mo>{{</mo>{table}</math>")).unwrap();
        let wrapped = MathNode::parse(&format!(
            "<math><mo>{{</mo><mrow><mrow>{table}</mrow></mrow></math>"
        ))
        .unwrap();
        let (direct_box, _) = layout_math(&direct, 12.0).unwrap();
        let (wrapped_box, _) = layout_math(&wrapped, 12.0).unwrap();
        assert!(
            (direct_box.w - wrapped_box.w).abs() < 0.01,
            "wrapper must not leave a small brace"
        );
        assert_eq!(direct_box.items.len(), wrapped_box.items.len());
    }

    #[test]
    fn closing_and_opening_fences_receive_tex_operator_spacing() {
        let layout = Layout {
            font_set: fonts(),
            depth: 0,
        };
        let em = 18.0;
        let med = 4.0 / 18.0 * em;
        let thick = 5.0 / 18.0 * em;
        let thin = 3.0 / 18.0 * em;
        for ctx in [MathContext::DISPLAY, MathContext::TEXT] {
            assert!((layout.spacing(Class::Close, Class::Bin, em, ctx) - med).abs() < 1e-4);
            assert!((layout.spacing(Class::Bin, Class::Open, em, ctx) - med).abs() < 1e-4);
            assert!((layout.spacing(Class::Close, Class::Rel, em, ctx) - thick).abs() < 1e-4);
            assert!((layout.spacing(Class::Rel, Class::Open, em, ctx) - thick).abs() < 1e-4);
            assert!((layout.spacing(Class::Close, Class::Op, em, ctx) - thin).abs() < 1e-4);
            assert!((layout.spacing(Class::Punct, Class::Open, em, ctx) - thin).abs() < 1e-4);
        }
    }

    #[test]
    fn script_contexts_suppress_bin_rel_punct_spacing_while_keeping_op_thin() {
        let layout = Layout {
            font_set: fonts(),
            depth: 0,
        };
        let em = 18.0;
        let thin = 3.0 / 18.0 * em;
        let script_ctx = MathContext {
            style: MathVariantStyle::Script,
            cramped: false,
        };
        let script_script_ctx = MathContext {
            style: MathVariantStyle::ScriptScript,
            cramped: true,
        };
        for ctx in [script_ctx, script_script_ctx] {
            for (left, right) in [
                (Class::Ord, Class::Bin),
                (Class::Bin, Class::Ord),
                (Class::Close, Class::Bin),
                (Class::Bin, Class::Open),
                (Class::Bin, Class::Op),
                (Class::Ord, Class::Rel),
                (Class::Rel, Class::Ord),
                (Class::Close, Class::Rel),
                (Class::Rel, Class::Open),
                (Class::Op, Class::Rel),
                (Class::Rel, Class::Op),
                (Class::Punct, Class::Ord),
                (Class::Punct, Class::Op),
                (Class::Punct, Class::Rel),
                (Class::Punct, Class::Open),
                (Class::Punct, Class::Punct),
            ] {
                assert_eq!(
                    layout.spacing(left, right, em, ctx),
                    0.0,
                    "expected zero spacing for ({left:?}, {right:?}) in {ctx:?}"
                );
            }
            for (left, right) in [
                (Class::Ord, Class::Op),
                (Class::Close, Class::Op),
                (Class::Op, Class::Ord),
                (Class::Op, Class::Op),
            ] {
                assert!(
                    (layout.spacing(left, right, em, ctx) - thin).abs() < 1e-4,
                    "expected thin spacing for ({left:?}, {right:?}) in {ctx:?}"
                );
            }
        }
    }

    #[test]
    fn script_expressions_render_compactly_for_bin_rel_and_punct() {
        fn hit_for<'a>(lbox: &'a LBox, node: &MathNode) -> &'a boxes::RawHit {
            let key = node as *const _ as usize;
            lbox.hits
                .iter()
                .find(|hit| hit.key == key)
                .unwrap_or_else(|| panic!("missing hit for <{}> {}", node.tag, node.text))
        }

        for latex in [r"x^{a+b}", r"x_{i=1}", r"A_{i,j}"] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let (lbox, _) = layout_math(&math, 14.0).unwrap();
            let script_box = &math.children[0].children[1];
            let tokens = &script_box.children;
            assert_eq!(
                tokens.len(),
                3,
                "{latex}: expected 3 script tokens, got {tokens:?}"
            );
            let first = hit_for(&lbox, &tokens[0]);
            let middle = hit_for(&lbox, &tokens[1]);
            let last = hit_for(&lbox, &tokens[2]);
            let left_gap = middle.x - (first.x + first.w);
            let right_gap = last.x - (middle.x + middle.w);
            assert!(
                left_gap.abs() < 1e-3 && right_gap.abs() < 1e-3,
                "{latex}: expected compact script spacing, got left_gap={left_gap}, right_gap={right_gap}"
            );
        }

        let sin_sub = parse_latex_to_mathml(r"A_{\sin x}").unwrap();
        let (lbox, em) = layout_math(&sin_sub, 14.0).unwrap();
        let tokens = &sin_sub.children[0].children[1].children;
        let func = hit_for(&lbox, &tokens[0]);
        let arg = hit_for(&lbox, &tokens[1]);
        let sub_em = em * fonts().constants().script_percent_scale_down;
        let expected_thin = 3.0 / 18.0 * sub_em;
        let actual_gap = arg.x - (func.x + func.w);
        assert!(
            (actual_gap - expected_thin).abs() < 1e-2,
            "expected thin Op spacing ({expected_thin}) inside script row, got {actual_gap}"
        );
    }

    #[test]
    fn limit_function_receives_thin_op_spacing_and_math_f_clears_parens() {
        let font_set = fonts();
        let math = parse_latex_to_mathml(r"\lim_{x \to +\infty} f(x)").unwrap();
        let (lbox, em) = layout_math(&math, 14.0).unwrap();
        let row_children = if math.children.len() == 1 && math.children[0].tag == "mrow" {
            &math.children[0].children
        } else {
            &math.children
        };
        let lim_key = &row_children[0] as *const _ as usize;
        let f_key = &row_children[1] as *const _ as usize;
        let lim_hit = lbox
            .hits
            .iter()
            .find(|hit| hit.key == lim_key)
            .expect("lim hit");
        let f_hit = lbox
            .hits
            .iter()
            .find(|hit| hit.key == f_key)
            .expect("f hit");
        let gap = f_hit.x - (lim_hit.x + lim_hit.w);
        let expected_thin = 3.0 / 18.0 * em;
        assert!(
            (gap - expected_thin).abs() < 0.05,
            "expected thin Op spacing after \\lim_{{...}}, got gap={gap}, expected={expected_thin}"
        );

        let glyph_ink_span = |target_char: char| -> (f32, f32) {
            lbox.items
                .iter()
                .rev()
                .find_map(|item| match item {
                    Item::Glyph {
                        ch, face, em, x, ..
                    } if *ch == target_char => {
                        let (ink_min, ink_max) = font_set.ink_x(*face, *ch, *em);
                        Some((x + ink_min, x + ink_max))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing glyph '{target_char}'"))
        };
        let (f_min, f_max) = glyph_ink_span('f');
        let (open_min, open_max) = glyph_ink_span('(');
        let (x_min, x_max) = glyph_ink_span('x');
        let (close_min, _) = glyph_ink_span(')');
        let (_, inf_max) = glyph_ink_span('∞');
        assert!(
            inf_max < f_min,
            "expected ∞ (max={inf_max}) to clear f (min={f_min})"
        );
        assert!(
            f_max < open_min,
            "expected math italic f (max={f_max}) to clear '(' (min={open_min})"
        );
        assert!(
            open_max < x_min && x_max < close_min,
            "expected x ({x_min}..{x_max}) to sit cleanly inside ({open_max}..{close_min})"
        );
    }

    #[test]
    fn large_operator_receives_thin_space_before_open_paren_while_sin_stays_tight() {
        let prod_math = parse_latex_to_mathml(r"\prod_{j=1}^{m} \left(\frac{x}{y}\right)").unwrap();
        let (prod_box, em) = layout_math(&prod_math, 14.0).unwrap();
        let children = if prod_math.children.len() == 1 && prod_math.children[0].tag == "mrow" {
            &prod_math.children[0].children
        } else {
            &prod_math.children
        };
        let prod_key = &children[0] as *const _ as usize;
        let open_key = &children[1] as *const _ as usize;
        let prod_hit = prod_box
            .hits
            .iter()
            .find(|hit| hit.key == prod_key)
            .expect("prod hit");
        let open_hit = prod_box
            .hits
            .iter()
            .find(|hit| hit.key == open_key)
            .expect("open paren hit");
        let gap = open_hit.x - (prod_hit.x + prod_hit.w);
        let expected_thin = 3.0 / 18.0 * em;
        assert!(
            (gap - expected_thin).abs() < 0.05,
            "expected thin space before '(' after \\prod, got gap={gap}, expected={expected_thin}"
        );

        let sin_math = parse_latex_to_mathml(r"\sin(x)").unwrap();
        let (sin_box, _) = layout_math(&sin_math, 14.0).unwrap();
        let sin_children = if sin_math.children.len() == 1 && sin_math.children[0].tag == "mrow" {
            &sin_math.children[0].children
        } else {
            &sin_math.children
        };
        let sin_key = &sin_children[0] as *const _ as usize;
        let sin_open_key = &sin_children[1] as *const _ as usize;
        let sin_hit = sin_box
            .hits
            .iter()
            .find(|hit| hit.key == sin_key)
            .expect("sin hit");
        let sin_open_hit = sin_box
            .hits
            .iter()
            .find(|hit| hit.key == sin_open_key)
            .expect("sin open hit");
        assert!(
            (sin_open_hit.x - (sin_hit.x + sin_hit.w)).abs() < 0.05,
            "expected zero space between \\sin and '('"
        );
    }

    #[test]
    fn double_bar_fences_use_open_close_class_without_relation_gap() {
        let layout = Layout {
            font_set: fonts(),
            depth: 0,
        };
        let mut atoms = Vec::new();
        layout.atoms_mo(
            "∥",
            Some("prefix"),
            Some("true"),
            false,
            false,
            18.0,
            &mut atoms,
            0,
        );
        layout.atoms_mo(
            "∥",
            Some("postfix"),
            Some("true"),
            false,
            false,
            18.0,
            &mut atoms,
            0,
        );
        assert_eq!(atoms[0].fence_role, FenceRole::Prefix);
        assert_eq!(atoms[0].class, Class::Open);
        assert_eq!(atoms[1].fence_role, FenceRole::Postfix);
        assert_eq!(atoms[1].class, Class::Close);

        let norm_math = parse_latex_to_mathml(r"\left\Vert \frac{1}{2}x \right\Vert").unwrap();
        let preview = render_interactive(&norm_math, 12.0).unwrap();
        let left = preview
            .regions
            .iter()
            .find(|region| region.path == [0, 0])
            .unwrap();
        let inner = preview
            .regions
            .iter()
            .find(|region| region.path == [0, 1])
            .unwrap();
        let right = preview
            .regions
            .iter()
            .find(|region| region.path == [0, 2])
            .unwrap();
        let left_gap = inner.x - (left.x + left.width);
        let right_gap = right.x - (inner.x + inner.width);
        assert!(
            left_gap < 0.05 && right_gap < 0.05,
            "unexpected gap inside norm fences: left={left_gap}, right={right_gap}"
        );
    }

    #[test]
    fn ordinary_mo_removes_inter_atom_spacing_and_stretching() {
        let mut layout = Layout {
            font_set: fonts(),
            depth: 0,
        };
        let em = 18.0;
        let thin = 3.0 / 18.0 * em;
        let med = 4.0 / 18.0 * em;
        let thick = 5.0 / 18.0 * em;

        let ordinary_comma = MathNode::ordinary_mo(",");
        assert_eq!(layout.class_of_node(&ordinary_comma), Class::Ord);

        let mut ordinary_atoms = Vec::new();
        layout.atoms_mo("]", None, None, false, true, em, &mut ordinary_atoms, 0);
        assert_eq!(ordinary_atoms[0].class, Class::Ord);
        assert_eq!(ordinary_atoms[0].delim, None);
        assert_eq!(ordinary_atoms[0].fence_role, FenceRole::Neutral);
        assert_eq!(ordinary_atoms[0].stretch, StretchPolicy::None);

        for ctx in [MathContext::DISPLAY, MathContext::TEXT] {
            for (left, sym, right, expected_unbraced_gap) in [
                ("3", ",", "14", thin),
                ("a", ";", "b", thin),
                ("2", ":", "3", 2.0 * thick),
                ("a", "+", "b", 2.0 * med),
                ("a", "=", "b", 2.0 * thick),
            ] {
                let left_node = MathNode::leaf("mi", left);
                let right_node = MathNode::leaf("mi", right);
                let plain_op = MathNode::leaf("mo", sym);
                let ord_op = MathNode::ordinary_mo(sym);

                let left_w = layout
                    .row(std::slice::from_ref(&left_node), em, ctx)
                    .unwrap()
                    .w;
                let op_w = layout
                    .row(std::slice::from_ref(&ord_op), em, ctx)
                    .unwrap()
                    .w;
                let right_w = layout
                    .row(std::slice::from_ref(&right_node), em, ctx)
                    .unwrap()
                    .w;
                let sum_w = left_w + op_w + right_w;

                let ord_row = layout
                    .row(&[left_node.clone(), ord_op, right_node.clone()], em, ctx)
                    .unwrap();
                assert!(
                    (ord_row.w - sum_w).abs() < 1e-4,
                    "ordinary {sym} should have zero spacing in {ctx:?}: got {}, expected {sum_w}",
                    ord_row.w
                );

                let plain_row = layout
                    .row(&[left_node, plain_op, right_node], em, ctx)
                    .unwrap();
                assert!(
                    (plain_row.w - (sum_w + expected_unbraced_gap)).abs() < 1e-4,
                    "unbraced {sym} should keep TeX spacing in {ctx:?}: got {}, expected {}",
                    plain_row.w,
                    sum_w + expected_unbraced_gap
                );
            }
        }

        fn row_kids(math: &MathNode) -> &[MathNode] {
            if math.children.len() == 1 && math.children[0].tag == "mrow" {
                &math.children[0].children
            } else {
                &math.children
            }
        }
        fn hit_for_node<'a>(lbox: &'a LBox, node: &MathNode) -> &'a boxes::RawHit {
            let key = node as *const _ as usize;
            lbox.hits
                .iter()
                .find(|hit| hit.key == key)
                .expect("hit for ordinary bracket")
        }

        let natural_close = layout_math(
            &MathNode::with_children("math", vec![MathNode::leaf("mo", "]")]),
            em,
        )
        .unwrap()
        .0;
        let natural_open = layout_math(
            &MathNode::with_children("math", vec![MathNode::leaf("mo", "[")]),
            em,
        )
        .unwrap()
        .0;
        let interval = parse_latex_to_mathml("{]}-1; 1{[}").unwrap();
        let (interval_box, _) = layout_math(&interval, em).unwrap();
        let interval_kids = row_kids(&interval);
        let interval_left_hit = hit_for_node(&interval_box, &interval_kids[0]);
        let interval_right_hit =
            hit_for_node(&interval_box, interval_kids.last().expect("closing ["));
        assert!(
            (interval_left_hit.asc - natural_close.asc).abs() < 1e-3
                && (interval_left_hit.desc - natural_close.desc).abs() < 1e-3
                && (interval_right_hit.asc - natural_open.asc).abs() < 1e-3
                && (interval_right_hit.desc - natural_open.desc).abs() < 1e-3,
            "ordinary brackets must keep natural height"
        );

        let tall_ordinary = parse_latex_to_mathml(r"{]}\frac{1}{2}{[}").unwrap();
        let (tall_ord_box, _) = layout_math(&tall_ordinary, em).unwrap();
        let tall_kids = row_kids(&tall_ordinary);
        let left_ord_hit = hit_for_node(&tall_ord_box, &tall_kids[0]);
        let right_ord_hit = hit_for_node(&tall_ord_box, tall_kids.last().expect("closing ["));
        assert!(
            (left_ord_hit.asc - natural_close.asc).abs() < 1e-3
                && (left_ord_hit.desc - natural_close.desc).abs() < 1e-3
                && (right_ord_hit.asc - natural_open.asc).abs() < 1e-3
                && (right_ord_hit.desc - natural_open.desc).abs() < 1e-3,
            "ordinary {{]}} and {{[}} must not stretch around tall fraction"
        );
    }

    #[test]
    fn single_char_mtext_punctuation_uses_ord_spacing_without_operator_gaps() {
        let mut layout = Layout {
            font_set: fonts(),
            depth: 0,
        };
        let font_pt = 18.0;

        for (latex, unbraced_latex, left_latex, punct_text, right_latex) in [
            (r"1\text{,}21", "1,21", "1", ",", "21"),
            (r"2\text{:}3", "2:3", "2", ":", "3"),
            (r"a\text{;}b", "a;b", "a", ";", "b"),
            (r"a\text{+}b", "a+b", "a", "+", "b"),
        ] {
            let math = parse_latex_to_mathml(latex).unwrap();
            let (whole, em_px) = layout_math(&math, font_pt).unwrap();
            let unbraced = layout_math(&parse_latex_to_mathml(unbraced_latex).unwrap(), font_pt)
                .unwrap()
                .0;
            let left_w = layout_math(&parse_latex_to_mathml(left_latex).unwrap(), font_pt)
                .unwrap()
                .0
                .w;
            let punct_node = MathNode::leaf("mtext", punct_text);
            let punct_box = layout
                .row(
                    std::slice::from_ref(&punct_node),
                    em_px,
                    MathContext::DISPLAY,
                )
                .unwrap();
            let right_w = layout_math(&parse_latex_to_mathml(right_latex).unwrap(), font_pt)
                .unwrap()
                .0
                .w;

            assert!(
                (whole.w - (left_w + punct_box.w + right_w)).abs() < 1e-3,
                "{latex}: expected tight Ord layout {}, got {}",
                left_w + punct_box.w + right_w,
                whole.w
            );
            assert!(
                whole.w < unbraced.w,
                "{latex} ({}) must be narrower than {unbraced_latex} ({})",
                whole.w,
                unbraced.w
            );
            assert!(matches!(
                punct_box.items.first(),
                Some(Item::Glyph {
                    face: Face::Text,
                    ..
                })
            ));
            assert_eq!(
                punct_box.hits.last().map(|hit| hit.carets.len()),
                Some(2),
                "{latex}: single-char <mtext> must keep caret stops"
            );
        }
    }
}
