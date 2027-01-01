//! Decode OMML fractions, scripts, fences, operators, and wrappers.

use crate::error::Result;
use crate::mathml::MathNode;
use crate::symbols::prime_order;
use crate::xml::Element;

use super::{get_text, m_bool, m_val, mel, mrow, unwrap_mrow, OmmlConverter, NS_M};

impl OmmlConverter {
    /// Decode a subscript, superscript, or paired script, including prime marks.
    pub(super) fn handle_scripts(&mut self, node: &Element) -> Result<MathNode> {
        let mut base = self.get_e(node)?;
        let sub = if node.local == "sSup" {
            None
        } else {
            Some(self.get_child(node, "sub")?)
        };
        let sup = if node.local == "sSub" {
            None
        } else {
            let sup = self.get_child(node, "sup")?;
            let sup_text = collect_text(&sup);
            if let Some(order) = prime_order(&sup_text) {
                let primes = "'".repeat(usize::from(order.min(3)));
                base = mel("mrow", vec![base, MathNode::leaf("mo", &primes)]);
                None
            } else {
                Some(sup)
            }
        };
        Ok(match (sub, sup) {
            (Some(sub), Some(sup)) => mel("msubsup", vec![base, sub, sup]),
            (Some(sub), None) => mel("msub", vec![base, sub]),
            (None, Some(sup)) => mel("msup", vec![base, sup]),
            (None, None) => base,
        })
    }

    // ── Pre-Sub-Superscript (m:sPre) ──────────────────────────────────────

    /// Decode scripts preceding the base.
    pub(super) fn handle_s_pre(&mut self, node: &Element) -> Result<MathNode> {
        let base = self.get_e(node)?;
        let sub = match node.find(NS_M, "sub") {
            Some(child) if !get_text(child).trim().is_empty() => self.get_child(node, "sub")?,
            _ => MathNode::new("none"),
        };
        let sup = match node.find(NS_M, "sup") {
            Some(child) if !get_text(child).trim().is_empty() => self.get_child(node, "sup")?,
            _ => MathNode::new("none"),
        };
        Ok(mel(
            "mmultiscripts",
            vec![base, MathNode::new("mprescripts"), sub, sup],
        ))
    }

    // ── Border Box / Strikethrough (m:borderBox) ──────────────────────────

    /// Decode border boxes and strike-through marks.
    pub(super) fn handle_border_box(&mut self, node: &Element) -> Result<Option<MathNode>> {
        let Some(body) = node.find(NS_M, "e") else {
            return Ok(None);
        };
        let inner = self.children_to_mrow(body)?;
        let b_pr = node.find(NS_M, "borderBoxPr");

        let strike_bltr = m_bool(b_pr, "strikeBLTR");
        let strike_tlbr = m_bool(b_pr, "strikeTLBR");
        let strike_h = m_bool(b_pr, "strikeH");
        let strike_v = m_bool(b_pr, "strikeV");

        let mut notations = Vec::new();
        if strike_bltr {
            notations.push("updiagonalstrike");
        }
        if strike_tlbr {
            notations.push("downdiagonalstrike");
        }
        if strike_h {
            notations.push("horizontalstrike");
        }
        if strike_v {
            notations.push("verticalstrike");
        }

        if !notations.is_empty() {
            let mut enc = mel("menclose", inner.children);
            enc.set_attr("notation", &notations.join(" "));
            return Ok(Some(enc));
        }

        let hide_top = m_bool(b_pr, "hideTop");
        let hide_bot = m_bool(b_pr, "hideBot");
        let hide_left = m_bool(b_pr, "hideLeft");
        let hide_right = m_bool(b_pr, "hideRight");

        if !(hide_top && hide_bot && hide_left && hide_right) {
            let mut enc = mel("menclose", inner.children);
            if !hide_top && !hide_bot && !hide_left && !hide_right {
                enc.set_attr("notation", "box");
            } else if !hide_top && !hide_right && hide_bot && hide_left {
                enc.set_attr("notation", "actuarial");
            } else {
                let mut sides = Vec::new();
                if !hide_top {
                    sides.push("top");
                }
                if !hide_bot {
                    sides.push("bottom");
                }
                if !hide_left {
                    sides.push("left");
                }
                if !hide_right {
                    sides.push("right");
                }
                enc.set_attr("notation", &sides.join(" "));
            }
            return Ok(Some(enc));
        }

        Ok(Some(inner))
    }

    // ── Fraction ──────────────────────────────────────────────────────────

    /// Decode a stacked or linear fraction.
    pub(super) fn handle_f(&mut self, node: &Element) -> Result<MathNode> {
        let f_type = m_val(node.find(NS_M, "fPr"), "type", Some("bar")).unwrap_or_default();
        let num = self.child_mrow(node, "num")?;
        let den = self.child_mrow(node, "den")?;

        match f_type.as_str() {
            "lin" => {
                let mut row = mrow();
                row.children.push(unwrap_mrow(num));
                row.children.push(MathNode::leaf("mo", "/"));
                row.children.push(unwrap_mrow(den));
                Ok(row)
            }
            "skw" => {
                let mut frac = mel("mfrac", vec![unwrap_mrow(num), unwrap_mrow(den)]);
                frac.set_attr("bevelled", "true");
                Ok(frac)
            }
            "noBar" => {
                let mut frac = mel("mfrac", vec![unwrap_mrow(num), unwrap_mrow(den)]);
                frac.set_attr("linethickness", "0");
                Ok(frac)
            }
            _ => Ok(mel("mfrac", vec![unwrap_mrow(num), unwrap_mrow(den)])),
        }
    }

    // ── Radical ───────────────────────────────────────────────────────────

    /// Decode a square or indexed root.
    pub(super) fn handle_rad(&mut self, node: &Element) -> Result<MathNode> {
        let rad = self.child_mrow(node, "e")?;

        let rad_pr = node.find(NS_M, "radPr");
        let is_deg_hidden = m_bool(rad_pr, "degHide");

        if !is_deg_hidden {
            if let Some(deg_node) = node.find(NS_M, "deg") {
                let deg_text = get_text(deg_node);
                if !deg_text.trim().is_empty() {
                    let deg = self.children_to_mrow(deg_node)?;
                    return Ok(mel("mroot", vec![unwrap_mrow(rad), unwrap_mrow(deg)]));
                }
            }
        }

        Ok(mel("msqrt", vec![unwrap_mrow(rad)]))
    }

    // ── limLow / limUpp ───────────────────────────────────────────────────

    /// Decode lower and upper limits, merging compatible nested limits.
    pub(super) fn handle_lim(&mut self, node: &Element, tag: &str) -> Result<MathNode> {
        if let Some(e_node) = node.find(NS_M, "e") {
            let e_children: Vec<&Element> = e_node.elements().collect();
            if e_children.len() == 1 {
                let inner = e_children[0];
                if tag == "munder" && inner.is(NS_M, "limUpp") {
                    let base = self.get_e(inner)?;
                    let under = self.child_mrow(node, "lim")?;
                    let over = self.child_mrow(inner, "lim")?;
                    return Ok(mel(
                        "munderover",
                        vec![base, unwrap_mrow(under), unwrap_mrow(over)],
                    ));
                }
                if tag == "mover" && inner.is(NS_M, "limLow") {
                    let base = self.get_e(inner)?;
                    let under = self.child_mrow(inner, "lim")?;
                    let over = self.child_mrow(node, "lim")?;
                    return Ok(mel(
                        "munderover",
                        vec![base, unwrap_mrow(under), unwrap_mrow(over)],
                    ));
                }
                if tag == "munder" && inner.is(NS_M, "groupChr") {
                    let group = self.handle_group_chr(inner)?;
                    if group.tag == "mover"
                        && group.attr("accent").is_none()
                        && group.children.len() == 2
                        && group.children[0].tag == "mo"
                    {
                        let under = self.child_mrow(node, "lim")?;
                        return Ok(mel(
                            "munderover",
                            vec![
                                group.children[0].clone(),
                                unwrap_mrow(under),
                                group.children[1].clone(),
                            ],
                        ));
                    }
                }
                if tag == "mover" && inner.is(NS_M, "groupChr") {
                    let group = self.handle_group_chr(inner)?;
                    if group.tag == "munder"
                        && group.attr("accentunder").is_none()
                        && group.children.len() == 2
                        && group.children[0].tag == "mo"
                    {
                        let over = self.child_mrow(node, "lim")?;
                        return Ok(mel(
                            "munderover",
                            vec![
                                group.children[0].clone(),
                                group.children[1].clone(),
                                unwrap_mrow(over),
                            ],
                        ));
                    }
                }
            }
        }
        let base = self.get_e(node)?;
        let lim = self.child_mrow(node, "lim")?;
        Ok(mel(tag, vec![base, unwrap_mrow(lim)]))
    }

    // ── Delimiter ─────────────────────────────────────────────────────────

    /// Decode a fenced expression with optional separators.
    pub(super) fn handle_d(&mut self, node: &Element) -> Result<MathNode> {
        let d_pr = node.find(NS_M, "dPr");
        let beg = m_val(d_pr, "begChr", Some("(")).unwrap_or_default();
        let end = m_val(d_pr, "endChr", Some(")")).unwrap_or_default();
        let e_nodes = node.find_all(NS_M, "e");
        // Per ECMA-376 §22.1.2.93, default sepChr when multiple <m:e> elements are present is "|".
        let default_sep = if e_nodes.len() > 1 {
            Some("|")
        } else {
            Some("")
        };
        let sep = m_val(d_pr, "sepChr", default_sep).unwrap_or_default();

        let mut row = mrow();
        row.set_attr("data-omml-d", "true");
        if !beg.is_empty() {
            let mut mo = MathNode::leaf("mo", &beg);
            if !end.is_empty() && matches!(beg.as_str(), "〈" | "〉" | "⟨" | "⟩" | "|" | "‖" | "∥")
            {
                mo.set_attr("form", "prefix");
            }
            mo.set_attr("stretchy", "true");
            row.children.push(mo);
        }
        let mut first = true;
        for e_node in e_nodes {
            if !first && !sep.is_empty() {
                let mut mo = MathNode::leaf("mo", &sep);
                mo.set_attr("stretchy", "true");
                row.children.push(mo);
            }
            first = false;
            row.children.extend(self.children_to_mrow(e_node)?.children);
        }
        if !end.is_empty() {
            let mut mo = MathNode::leaf("mo", &end);
            if !beg.is_empty() && matches!(end.as_str(), "〈" | "〉" | "⟨" | "⟩" | "|" | "‖" | "∥")
            {
                mo.set_attr("form", "postfix");
            }
            mo.set_attr("stretchy", "true");
            row.children.push(mo);
        }
        Ok(row)
    }

    // ── Function ──────────────────────────────────────────────────────────

    /// Decode a named function and its argument.
    pub(super) fn handle_func(&mut self, node: &Element) -> Result<MathNode> {
        let mut row = mrow();
        if let Some(fname) = node.find(NS_M, "fName") {
            row.children.extend(self.children_to_mrow(fname)?.children);
        }
        row.children.push(MathNode::leaf("mo", "\u{2061}")); // invisible function application
        if let Some(e_node) = node.find(NS_M, "e") {
            row.children
                .push(unwrap_mrow(self.children_to_mrow(e_node)?));
        }
        Ok(row)
    }

    // ── N-ary operator ────────────────────────────────────────────────────

    /// Decode a large operator, its limits, and its body.
    pub(super) fn handle_nary(&mut self, node: &Element) -> Result<MathNode> {
        let nary_pr = node.find(NS_M, "naryPr");
        let op_char = m_val(nary_pr, "chr", Some("∫")).unwrap_or_default();
        let lim_loc = m_val(nary_pr, "limLoc", None);
        let sub_hide = m_bool(nary_pr, "subHide");
        let sup_hide = m_bool(nary_pr, "supHide");

        let sub_node = if sub_hide {
            None
        } else {
            node.find(NS_M, "sub")
        };
        let sup_node = if sup_hide {
            None
        } else {
            node.find(NS_M, "sup")
        };

        let lo_opt = match sub_node {
            Some(child) => {
                let row = self.children_to_mrow(child)?;
                (!row.children.is_empty()).then(|| unwrap_mrow(row))
            }
            None => None,
        };
        let hi_opt = match sup_node {
            Some(child) => {
                let row = self.children_to_mrow(child)?;
                (!row.children.is_empty()).then(|| unwrap_mrow(row))
            }
            None => None,
        };

        let op_el = MathNode::leaf("mo", &op_char);
        let base = self.child_mrow(node, "e")?;

        let mut op_with_limits = match (lo_opt, hi_opt) {
            (Some(lo), Some(hi)) => mel("munderover", vec![op_el, lo, hi]),
            (Some(lo), None) => mel("munder", vec![op_el, lo]),
            (None, Some(hi)) => mel("mover", vec![op_el, hi]),
            (None, None) => op_el,
        };
        if let Some(loc) = lim_loc.as_deref() {
            op_with_limits.set_attr("data-limloc", loc);
        }
        let mut row = mrow();
        row.children.push(op_with_limits);
        row.children.extend(base.children);
        Ok(row)
    }

    // ── Accent / bar / group character ────────────────────────────────────

    // ── Phantom & Box ─────────────────────────────────────────────────────

    /// Decode a box and preserve its operator semantics.
    pub(super) fn handle_box(&mut self, node: &Element) -> Result<Option<MathNode>> {
        let Some(e_node) = node.find(NS_M, "e") else {
            return Ok(None);
        };
        let inner = self.children_to_mrow(e_node)?;
        let box_pr = node.find(NS_M, "boxPr");
        if !m_bool(box_pr, "opEmu") {
            let mut unwrapped = unwrap_mrow(inner);
            if unwrapped.is_non_ordinary_single_mo() {
                unwrapped.make_ordinary_mo();
            }
            return Ok(Some(unwrapped));
        }
        Ok(Some(inner))
    }

    /// Decode phantom content.
    pub(super) fn handle_phant(&mut self, node: &Element) -> Result<Option<MathNode>> {
        match node.find(NS_M, "e") {
            None => Ok(None),
            Some(e_node) => {
                let inner = self.children_to_mrow(e_node)?;
                Ok(Some(mel("mphantom", vec![unwrap_mrow(inner)])))
            }
        }
    }
}

fn collect_text(node: &MathNode) -> String {
    let mut text = String::new();
    if !node.text.is_empty() {
        text.push_str(&node.text);
    }
    for child in &node.children {
        text.push_str(&collect_text(child));
    }
    text
}

// ── Helpers ───────────────────────────────────────────────────────────────────
