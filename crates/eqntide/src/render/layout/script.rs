//! Script templates: sub/superscripts, tensor prescripts, and limits.
//!
//! Applies OpenType MATH script shifts, italic corrections, math kerning,
//! and optical size selection (`ssty` feature).

use super::*;
use crate::mathml::{is_eval_bar_base, is_fenced_eval_bar_base};

impl Layout {
    /// Lay out `msub`, `msup`, `msubsup`, or script-positioned integral/eval-bar forms.
    pub(super) fn scripts(&mut self, node: &MathNode, em: f32, ctx: MathContext) -> Result<LBox> {
        let (sub_node, sup_node) = match node.tag.as_str() {
            "msub" | "munder" => (node.children.get(1), None),
            "msup" | "mover" => (None, node.children.get(1)),
            _ => (node.children.get(1), node.children.get(2)),
        };

        // Editable legacy trees can still expose the prime as a script slot.
        if let Some(mark) = sup_node.filter(|_| node.derivative().is_some()) {
            let base = self.row([&node.children[0], mark], em, ctx)?;
            let Some(lower) = sub_node else {
                return Ok(base);
            };
            let sub_ctx = ctx.for_subscript();
            let sub_em = em * ctx.rel_scale(sub_ctx, self.font_set.constants());
            let sub = self.node(lower, sub_em, sub_ctx)?;
            return Ok(self.attach_scripts(base, Some(sub), None, em, ctx));
        }
        if let Some(base_node) = node.children.first() {
            if node.attr("data-limloc") == Some("undOvr")
                && base_node.tag == "mo"
                && base_node
                    .text
                    .trim()
                    .chars()
                    .next()
                    .is_some_and(is_integral)
            {
                return self.integral_with_limits(base_node, sub_node, sup_node, em, ctx);
            }
            if is_eval_bar_base(base_node) {
                let (eval_box, _) = self.evaluation_bar_with_base(
                    Some(base_node),
                    sub_node,
                    sup_node,
                    0.85 * em,
                    0.65 * em,
                    em,
                    ctx,
                )?;
                return Ok(eval_box);
            }
            if is_fenced_eval_bar_base(base_node) {
                let last = &base_node.children[base_node.children.len() - 1];
                let inner_nodes = &base_node.children[1..base_node.children.len() - 1];
                let inner = self.row(inner_nodes, em, ctx)?;
                let axis = self.font_set.constants().axis_height * em;
                let half_span = (inner.asc - axis).max(inner.desc + axis).max(0.675 * em);
                let bar_asc = axis + half_span;
                let bar_desc = half_span - axis;
                let (eval_box, (bar_w, bar_actual_asc, bar_actual_desc)) = self
                    .evaluation_bar_with_base(
                        Some(last),
                        sub_node,
                        sup_node,
                        bar_asc,
                        bar_desc,
                        em,
                        ctx,
                    )?;
                let mut layout_box = LBox::default();
                layout_box.place(&inner, 0.0, 0.0);
                let gap = if inner.w > 0.0 { 0.06 * em } else { 0.0 };
                layout_box.place(&eval_box, inner.w + gap, 0.0);
                layout_box.w = inner.w + gap + eval_box.w;
                layout_box.hits.push(boxes::RawHit {
                    carets: Vec::new(),
                    key: base_node as *const _ as usize,
                    x: 0.0,
                    y: 0.0,
                    w: inner.w + gap + bar_w,
                    asc: inner.asc.max(bar_actual_asc),
                    desc: inner.desc.max(bar_actual_desc),
                });
                return Ok(layout_box);
            }
        }

        let base = match node.children.first() {
            Some(child) => self.node(child, em, ctx)?,
            None => LBox::default(),
        };
        let constants = self.font_set.constants();
        let sub_ctx = ctx.for_subscript();
        let sup_ctx = ctx.for_superscript();
        let sub_em = em * ctx.rel_scale(sub_ctx, constants);
        let sup_em = em * ctx.rel_scale(sup_ctx, constants);

        let sub = match sub_node {
            Some(child) => Some(self.node(child, sub_em, sub_ctx)?),
            None => None,
        };
        let sup = match sup_node {
            Some(child) => Some(self.node(child, sup_em, sup_ctx)?),
            None => None,
        };
        Ok(self.attach_scripts(base, sub, sup, em, ctx))
    }

    /// Lay out `<mmultiscripts>` tensor prescripts, base, and postscripts.
    pub(super) fn prescripts(
        &mut self,
        node: &MathNode,
        em: f32,
        ctx: MathContext,
    ) -> Result<LBox> {
        let has_prime = node.derivative().is_some();
        let base = match node.children.first() {
            Some(child) if has_prime => self.row([child, &node.children[2]], em, ctx)?,
            Some(child) => self.node(child, em, ctx)?,
            None => return Ok(LBox::default()),
        };
        let base_metrics = LBox {
            w: base.w,
            asc: base.asc,
            desc: base.desc,
            ..Default::default()
        };
        let constants = self.font_set.constants();
        let sub_ctx = ctx.for_subscript();
        let sup_ctx = ctx.for_superscript();
        let sub_em = em * ctx.rel_scale(sub_ctx, constants);
        let sup_em = em * ctx.rel_scale(sup_ctx, constants);

        let mp_idx = node
            .children
            .iter()
            .position(|child| child.tag == "mprescripts");
        let post_end = mp_idx.unwrap_or(node.children.len());
        let post_slice = if node.children.len() > 1 {
            &node.children[1..post_end]
        } else {
            &[]
        };
        let pre_slice = match mp_idx {
            Some(idx) => &node.children[idx + 1..],
            None => &[],
        };

        let mut layout_box = LBox::default();
        let mut cursor_x = 0.0;
        let mut has_prescripts = false;
        for pair in pre_slice.chunks(2) {
            let (pre_sub, empty_sub) = self.multiscript_slot(pair.first(), sub_em, sub_ctx)?;
            let (pre_sup, empty_sup) = self.multiscript_slot(pair.get(1), sup_em, sup_ctx)?;
            let pair_w = pre_sub
                .as_ref()
                .map_or(0.0, |sub_box| sub_box.w)
                .max(pre_sup.as_ref().map_or(0.0, |sup_box| sup_box.w));
            let (sub_y, sup_y) = self.script_vertical_offsets(
                &base_metrics,
                pre_sub.as_ref(),
                pre_sup.as_ref(),
                em,
                ctx,
                false,
            );
            if has_prescripts && (pre_sub.is_some() || pre_sup.is_some()) {
                cursor_x += 0.03 * em;
            }
            if let (Some(sub_box), Some(y)) = (&pre_sub, sub_y) {
                layout_box.place(sub_box, cursor_x + pair_w - sub_box.w, y);
                has_prescripts = true;
            } else if let Some(empty_box) = &empty_sub {
                layout_box.place(empty_box, cursor_x, 0.0);
            }
            if let (Some(sup_box), Some(y)) = (&pre_sup, sup_y) {
                layout_box.place(sup_box, cursor_x + pair_w - sup_box.w, y);
                has_prescripts = true;
            } else if let Some(empty_box) = &empty_sup {
                layout_box.place(empty_box, cursor_x, 0.0);
            }
            cursor_x += pair_w;
        }

        let base_x = if has_prescripts {
            cursor_x + 0.03 * em
        } else {
            cursor_x
        };

        let mut post_pairs = post_slice.chunks(2);
        let mut body = match post_pairs.next() {
            Some(pair) => {
                let (post_sub, empty_sub) = self.multiscript_slot(pair.first(), sub_em, sub_ctx)?;
                let (post_sup, empty_sup) =
                    self.multiscript_slot(pair.get(1).filter(|_| !has_prime), sup_em, sup_ctx)?;
                let mut attached = if post_sub.is_some() || post_sup.is_some() {
                    self.attach_scripts(base, post_sub, post_sup, em, ctx)
                } else {
                    base
                };
                if let Some(empty_box) = &empty_sub {
                    attached.place(empty_box, base_metrics.w, 0.0);
                }
                if let Some(empty_box) = &empty_sup {
                    attached.place(empty_box, base_metrics.w, 0.0);
                }
                attached
            }
            None => base,
        };

        for pair in post_pairs {
            let (post_sub, empty_sub) = self.multiscript_slot(pair.first(), sub_em, sub_ctx)?;
            let (post_sup, empty_sup) = self.multiscript_slot(pair.get(1), sup_em, sup_ctx)?;
            let pair_x = body.w;
            if let Some(empty_box) = &empty_sub {
                body.place(empty_box, pair_x, 0.0);
            }
            if let Some(empty_box) = &empty_sup {
                body.place(empty_box, pair_x, 0.0);
            }
            if post_sub.is_none() && post_sup.is_none() {
                continue;
            }
            let (sub_y, sup_y) = self.script_vertical_offsets(
                &base_metrics,
                post_sub.as_ref(),
                post_sup.as_ref(),
                em,
                ctx,
                false,
            );
            let pair_w = post_sub
                .as_ref()
                .map_or(0.0, |sub_box| sub_box.w)
                .max(post_sup.as_ref().map_or(0.0, |sup_box| sup_box.w));
            if let (Some(sub_box), Some(y)) = (&post_sub, sub_y) {
                body.place(sub_box, pair_x, y);
            }
            if let (Some(sup_box), Some(y)) = (&post_sup, sup_y) {
                body.place(sup_box, pair_x, y);
            }
            body.w = pair_x + pair_w + constants.space_after_script * em;
        }

        layout_box.place(&body, base_x, 0.0);
        layout_box.w = base_x + body.w;
        Ok(layout_box)
    }

    /// Position optional `sub` and `sup` boxes relative to `base` with OpenType kerning.
    pub(super) fn attach_scripts(
        &self,
        base: LBox,
        sub: Option<LBox>,
        sup: Option<LBox>,
        em: f32,
        ctx: MathContext,
    ) -> LBox {
        let constants = self.font_set.constants();
        let is_prime = sup.as_ref().is_some_and(|sup_box| {
            sup_box.items.first().is_some_and(|item| match item {
                Item::Glyph { ch, .. } => {
                    matches!(*ch, '\'' | '\u{2032}' | '\u{2033}' | '\u{2034}')
                }
                _ => false,
            })
        });

        let (sub_y, sup_y) =
            self.script_vertical_offsets(&base, sub.as_ref(), sup.as_ref(), em, ctx, is_prime);

        let ic = self.italic_correction_of_box(&base);
        let base_glyph = self.last_glyph_of_box(&base);
        let sub_glyph = sub
            .as_ref()
            .and_then(|sub_box| self.first_glyph_of_box(sub_box));
        let sup_glyph = sup
            .as_ref()
            .and_then(|sup_box| self.first_glyph_of_box(sup_box));

        let overhang = base_glyph.map_or(0.0, |(face, ch, glyph_em)| {
            let (_, x_max) = self.font_set.ink_x(face, ch, glyph_em);
            let adv = self.font_set.advance(face, ch, glyph_em);
            (x_max - adv).max(0.0)
        });
        let clearance = ic.max(overhang);

        // Tuck subscript under slanted bases using OpenType math kerning or TeX heuristic.
        let sub_kern = match (base_glyph, sub_glyph, sub_y) {
            (Some((b_face, b_ch, _)), Some((s_face, s_ch, _)), Some(sub_pos)) => {
                let kern = self
                    .font_set
                    .math_kern(b_face, b_ch, s_face, s_ch, true, sub_pos, em);
                if kern != 0.0 {
                    kern
                } else if ic > 0.0 {
                    -(0.35 * ic).min(0.04 * em)
                } else {
                    0.0
                }
            }
            _ => {
                if ic > 0.0 {
                    -(0.35 * ic).min(0.04 * em)
                } else {
                    0.0
                }
            }
        };
        let sub_x = (base.w + 0.02 * em + sub_kern).max(0.0);

        let sup_kern = match (base_glyph, sup_glyph, sup_y) {
            (Some((b_face, b_ch, _)), Some((s_face, s_ch, _)), Some(sup_pos)) => self
                .font_set
                .math_kern(b_face, b_ch, s_face, s_ch, false, sup_pos, em),
            _ => 0.0,
        };
        let sup_x = if is_prime {
            base.w + clearance.max(0.04 * em) + 0.03 * em
        } else {
            base.w + clearance + sup_kern + 0.02 * em
        };

        let mut layout_box = LBox::default();
        layout_box.place(&base, 0.0, 0.0);
        let mut width = base.w;

        if let (Some(sub_box), Some(y)) = (&sub, sub_y) {
            layout_box.place(sub_box, sub_x, y);
            width = width.max(sub_x + sub_box.w);
        }
        if let (Some(sup_box), Some(y)) = (&sup, sup_y) {
            layout_box.place(sup_box, sup_x, y);
            width = width.max(sup_x + sup_box.w);
        }
        layout_box.w = if is_prime {
            width + 0.02 * em
        } else {
            width + constants.space_after_script * em
        };
        layout_box
    }

    fn script_vertical_offsets(
        &self,
        base: &LBox,
        sub: Option<&LBox>,
        sup: Option<&LBox>,
        em: f32,
        ctx: MathContext,
        is_prime: bool,
    ) -> (Option<f32>, Option<f32>) {
        let constants = self.font_set.constants();
        let shift_up = if ctx.cramped {
            constants.superscript_shift_up_cramped * em
        } else {
            constants.superscript_shift_up * em
        };
        let shift_down = constants.subscript_shift_down * em;
        let gap_min = constants.sub_superscript_gap_min * em;

        let mut sub_y = sub.map(|sub_box| {
            shift_down
                .max(base.desc + 0.05 * em)
                .max(sub_box.asc - constants.subscript_top_max * em)
        });
        let mut sup_y = sup.map(|sup_box| {
            let y = -(shift_up
                .max(base.asc - constants.superscript_baseline_drop_max * em)
                .max(sup_box.desc + constants.superscript_bottom_min * em));
            if is_prime {
                // Lower primes moderately to align with letter tops without colliding.
                y + 0.04 * em
            } else {
                y
            }
        });

        if let (Some(sub_box), Some(sup_box), Some(sub_pos), Some(sup_pos)) =
            (sub, sup, sub_y, sup_y)
        {
            let gap = (sub_pos - sub_box.asc) - (sup_pos + sup_box.desc);
            if gap < gap_min {
                let needed = gap_min - gap;
                let sup_bottom_above_base = -(sup_pos + sup_box.desc);
                let max_raise = (constants.superscript_bottom_max_with_subscript * em
                    - sup_bottom_above_base)
                    .max(0.0);
                let raise = needed.min(max_raise);
                sup_y = Some(sup_pos - raise);
                let remainder = needed - raise;
                if remainder > 0.0 {
                    sub_y = Some(sub_pos + remainder);
                }
            }
        }

        (sub_y, sup_y)
    }

    /// Lay out one `<mmultiscripts>` script slot, separating visible scripts from empty non-`<none/>` rows.
    fn multiscript_slot(
        &mut self,
        slot: Option<&MathNode>,
        slot_em: f32,
        slot_ctx: MathContext,
    ) -> Result<(Option<LBox>, Option<LBox>)> {
        let Some(child) = slot else {
            return Ok((None, None));
        };
        if matches!(child.tag.as_str(), "none" | "mprescripts") {
            return Ok((None, None));
        }
        let slot_box = self.node(child, slot_em, slot_ctx)?;
        if child.children.is_empty() && child.text.trim().is_empty() {
            Ok((None, Some(slot_box)))
        } else {
            Ok((Some(slot_box), None))
        }
    }
}

#[cfg(test)]
mod tests;
