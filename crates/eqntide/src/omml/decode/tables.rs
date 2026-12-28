//! Decode OMML matrices and equation arrays.

use crate::error::Result;
use crate::mathml::MathNode;
use crate::xml::Element;

use super::{m_val, mel, OmmlConverter, NS_M};

impl OmmlConverter {
    // ── Matrix / equation array ───────────────────────────────────────────

    /// Decode matrix cells and column alignment.
    pub(super) fn handle_matrix(&mut self, node: &Element) -> Result<MathNode> {
        let mut table = MathNode::new("mtable");
        if let Some(mcs) = node.find(NS_M, "mPr").and_then(|pr| pr.find(NS_M, "mcs")) {
            let mut aligns = Vec::new();
            for mc in mcs.find_all(NS_M, "mc") {
                let pr = mc.find(NS_M, "mcPr");
                let align = m_val(pr, "mcJc", Some("center")).unwrap_or_default();
                let count = m_val(pr, "count", Some("1"))
                    .and_then(|value| value.parse::<usize>().ok())
                    .unwrap_or(1)
                    .min(256);
                aligns.extend(std::iter::repeat_n(align, count));
            }
            if !aligns.is_empty() {
                let alignment = if aligns.iter().all(|align| align == &aligns[0]) {
                    aligns[0].clone()
                } else {
                    aligns.join(" ")
                };
                table.set_attr("columnalign", &alignment);
            }
        }
        for mr in node.find_all(NS_M, "mr") {
            let mut mtr = MathNode::new("mtr");
            // In ECMA-376 (standard Word OMML), <m:mr> directly contains <m:e> elements.
            let e_cells = mr.find_all(NS_M, "e");
            if !e_cells.is_empty() {
                for e_node in e_cells {
                    let mut mtd = MathNode::new("mtd");
                    mtd.children.extend(self.children_to_mrow(e_node)?.children);
                    mtr.children.push(mtd);
                }
            } else {
                // Fallback for non-standard XML where cells are wrapped in <m:mc>
                for mc in mr.find_all(NS_M, "mc") {
                    let mut mtd = MathNode::new("mtd");
                    if let Some(e_node) = mc.find(NS_M, "e") {
                        mtd.children.extend(self.children_to_mrow(e_node)?.children);
                    }
                    mtr.children.push(mtd);
                }
            }
            table.children.push(mtr);
        }
        Ok(table)
    }

    /// Decode a single-column equation array.
    pub(super) fn handle_eq_arr(&mut self, node: &Element) -> Result<MathNode> {
        let mut table = MathNode::new("mtable");
        for e_node in node.find_all(NS_M, "e") {
            let mut mtd = MathNode::new("mtd");
            mtd.children.extend(self.children_to_mrow(e_node)?.children);
            table.children.push(mel("mtr", vec![mtd]));
        }
        Ok(table)
    }
}
