//! Lay out a single horizontal row (`<mrow>`) of math tokens.
//!
//! Applies TeX-like inter-element spacing based on symbol classification
//! (`Ord`, `Op`, `Bin`, `Rel`, `Open`, `Close`, `Punct`) and standard math
//! spacing constants (thin = 3/18 em, med = 4/18 em, thick = 5/18 em).

use super::*;
use crate::mathml::is_eval_bar_base;
use crate::symbols::arrows::extensible_arrow_kind;
use crate::symbols::fences::is_delimiter_glyph;
use crate::symbols::operators::is_big_op_glyph;
use crate::symbols::styled::{styled_letter, StyledAlphabet};

const PLACEHOLDER_CAP_EM: f32 = 0.66;
const PLACEHOLDER_CAP_SCRIPT_EM: f32 = 0.71;
const PLACEHOLDER_CAP_SCRIPTSCRIPT_EM: f32 = 0.74;
const PLACEHOLDER_BEARING_EM: f32 = 0.04;

impl Layout {
    /// Lay out a run of siblings on one baseline with TeX-style spacing.
    pub(super) fn row<'a>(
        &mut self,
        kids: impl IntoIterator<Item = &'a MathNode>,
        em: f32,
        ctx: MathContext,
    ) -> Result<LBox> {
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
                        && kid.children.first().is_some_and(is_eval_bar_base)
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
        if atoms.len() == 1 {
            out.top_accent_x = atoms[0].layout_box.top_accent_x;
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
            } else if is_delimiter_glyph(ch) {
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
                    top_accent_x: None,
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
            } else if is_latin_letter(ch) || (is_greek_lower(ch) && variant == Some("normal")) {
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
                        if extensible_arrow_kind(ch).is_some() {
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

/// Find the font glyph for a styled letter or digit.
fn unicode_math_styled_char(ch: char, mathvariant: Option<&str>) -> Option<char> {
    if mathvariant == Some("bold-italic") {
        let code = match ch {
            'A'..='Z' => 0x1D468 + (ch as u32 - 'A' as u32),
            'a'..='z' => 0x1D482 + (ch as u32 - 'a' as u32),
            'Α'..='Ω' if ch != '\u{03A2}' => 0x1D71C + (ch as u32 - 'Α' as u32),
            'α'..='ω' => 0x1D736 + (ch as u32 - 'α' as u32),
            'ϵ' => 0x1D750,
            'ϑ' => 0x1D751,
            'ϰ' => 0x1D752,
            'ϕ' => 0x1D753,
            'ϱ' => 0x1D754,
            'ϖ' => 0x1D755,
            _ => return None,
        };
        return char::from_u32(code);
    }
    let alphabet = match mathvariant? {
        "double-struck" => StyledAlphabet::DoubleStruck,
        "fraktur" | "bold-fraktur" => StyledAlphabet::Fraktur,
        "script" | "bold-script" => StyledAlphabet::Script,
        _ => return None,
    };
    // The renderer prefers the dedicated mathematical script small L.
    if !(alphabet == StyledAlphabet::Script && ch == 'l') {
        if let Some(glyph) = styled_letter(alphabet, ch) {
            return Some(glyph);
        }
    }
    let cp = match alphabet {
        StyledAlphabet::DoubleStruck => match ch {
            'A'..='Z' => 0x1D538 + (ch as u32 - 'A' as u32),
            'a'..='z' => 0x1D552 + (ch as u32 - 'a' as u32),
            '0'..='9' => 0x1D7D8 + (ch as u32 - '0' as u32),
            _ => return None,
        },
        StyledAlphabet::Fraktur => match ch {
            'A'..='Z' => 0x1D504 + (ch as u32 - 'A' as u32),
            'a'..='z' => 0x1D51E + (ch as u32 - 'a' as u32),
            _ => return None,
        },
        StyledAlphabet::Script => match ch {
            'A'..='Z' => 0x1D49C + (ch as u32 - 'A' as u32),
            'a'..='z' => 0x1D4B6 + (ch as u32 - 'a' as u32),
            _ => return None,
        },
    };
    char::from_u32(cp)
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
    let operator = if matches!(
        node.tag.as_str(),
        "munder" | "mover" | "munderover" | "msub" | "msup" | "msubsup"
    ) {
        node.children.first()
    } else {
        Some(node)
    };
    operator.is_some_and(|base| base.tag == "mo" && is_big_op_glyph(&base.text))
}

#[cfg(test)]
mod tests;
