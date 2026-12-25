//! Tables conversion stages.

use super::*;

impl Serializer<'_> {
    /// Internal conversion stage helper.
    pub(super) fn format_fenced(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let open_raw = node.attr("open").unwrap_or("(").trim();
        let close_raw = node.attr("close").unwrap_or(")").trim();
        if open_raw == "("
            && close_raw == ")"
            && node.children.len() == 1
            && node.children[0].tag == "mfrac"
            && is_binomial(&node.children[0])
            && node.children[0].attr("bevelled") != Some("true")
            && !self.overrides.has_boundary_at(&self.path, 0)
        {
            self.at_child(0, |ser| {
                ser.format_binom(&node.children[0], active_variant, out);
            });
            return;
        }
        let open = map_fence_delimiter(open_raw, true);
        let close = map_fence_delimiter(close_raw, false);
        out.push_str(&open);
        for (index, child) in node.children.iter().enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            self.at_child(index, |ser| ser.format_node(child, active_variant, out));
        }
        out.push_str(&close);
    }

    /// Internal conversion stage helper.
    pub(super) fn format_matrix(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let align = node.attr("columnalign");
        let use_aligned = align.is_some_and(is_all_left_aligned);
        if use_aligned {
            out.push_str("\\begin{aligned} ");
        } else if let Some(align) = align {
            let cols = node
                .children
                .iter()
                .map(|row| row.children.len())
                .max()
                .unwrap_or(1);
            let values: Vec<_> = align.split_whitespace().collect();
            out.push_str("\\begin{array}{");
            for i in 0..cols {
                out.push(
                    match values
                        .get(i)
                        .or_else(|| values.last())
                        .copied()
                        .unwrap_or("center")
                    {
                        "left" => 'l',
                        "right" => 'r',
                        _ => 'c',
                    },
                );
            }
            out.push_str("} ");
        } else {
            out.push_str("\\begin{matrix} ");
        }
        for (row_index, row) in node.children.iter().enumerate() {
            if row_index > 0 {
                out.push_str(" \\\\ ");
            }
            self.at_child(row_index, |ser| {
                ser.format_matrix_row(row, active_variant, out);
            });
        }
        out.push_str(if use_aligned {
            " \\end{aligned}"
        } else if align.is_some() {
            " \\end{array}"
        } else {
            " \\end{matrix}"
        });
    }

    /// Internal conversion stage helper.
    fn format_matrix_row(
        &mut self,
        row: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        for (cell_index, cell) in row.children.iter().enumerate() {
            if cell_index > 0 {
                out.push_str(" & ");
            }
            self.at_child(cell_index, |ser| ser.format_node(cell, active_variant, out));
        }
    }

    /// Internal conversion stage helper.
    pub(super) fn format_enclosure(
        &mut self,
        node: &MathNode,
        active_variant: Option<&str>,
        out: &mut String,
    ) {
        let notation = node.attr("notation").unwrap_or("box");
        match notation {
            "box" => out.push_str("\\boxed{"),
            "updiagonalstrike" => out.push_str("\\cancel{"),
            "downdiagonalstrike" => out.push_str("\\bcancel{"),
            "updiagonalstrike downdiagonalstrike" => out.push_str("\\xcancel{"),
            _ => {
                out.push_str("\\enclose{");
                out.push_str(notation);
                out.push_str("}{");
            }
        }
        self.format_children(node, active_variant, out);
        out.push('}');
    }
}
