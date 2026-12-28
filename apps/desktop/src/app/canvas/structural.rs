//! Canvas structural behavior.

use super::*;

impl App {
    /// Recursively locates the vertically closest editable target inside `id` aligned with `x`.
    pub(in crate::app::canvas) fn directed_subtree_caret(
        &self,
        id: u64,
        x: f32,
        from_above: bool,
        stops: &[Caret],
    ) -> Option<Caret> {
        let node = self.document.editor.node(id)?;
        if is_vertical_target_node(node, stops) {
            let region = self
                .placeholder_region(id)
                .or_else(|| self.hit_region(id))?;
            let (offset, _) = nearest_offset_and_x(node, &region, x);
            return Some(Caret { node: id, offset });
        }
        match node.tag.as_str() {
            "mfrac" => {
                let order: &[usize] = if from_above { &[0, 1] } else { &[1, 0] };
                for &child_idx in order {
                    if let Some(child) = node.children.get(child_idx) {
                        if let Some(caret) =
                            self.directed_subtree_caret(child.id, x, from_above, stops)
                        {
                            return Some(caret);
                        }
                    }
                }
                None
            }
            "mtable" => {
                let mut rows: Vec<&eqntide_editor::Node> = node.children.iter().collect();
                if !from_above {
                    rows.reverse();
                }
                for row in rows {
                    let mut cells: Vec<(f32, &eqntide_editor::Node)> = row
                        .children
                        .iter()
                        .filter_map(|cell| {
                            let region = self.hit_region(cell.id)?;
                            Some((dx_to_region(&region, x), cell))
                        })
                        .collect();
                    cells.sort_by(|first, second| first.0.total_cmp(&second.0));
                    for (_, cell) in cells {
                        if let Some(caret) =
                            self.directed_subtree_caret(cell.id, x, from_above, stops)
                        {
                            return Some(caret);
                        }
                    }
                }
                None
            }
            "mover" | "munder" | "munderover" => {
                let order: &[usize] = match (node.tag.as_str(), from_above) {
                    ("mover", true) => &[1, 0],
                    ("mover", false) => &[0, 1],
                    ("munder", true) => &[0, 1],
                    ("munder", false) => &[1, 0],
                    ("munderover", true) => &[2, 0, 1],
                    ("munderover", false) => &[1, 0, 2],
                    _ => &[],
                };
                for &child_idx in order {
                    if let Some(child) = node.children.get(child_idx) {
                        if let Some(caret) =
                            self.directed_subtree_caret(child.id, x, from_above, stops)
                        {
                            return Some(caret);
                        }
                    }
                }
                None
            }
            _ => {
                let mut candidates: Vec<(f32, f32, &eqntide_editor::Node)> = node
                    .children
                    .iter()
                    .filter_map(|child| {
                        let region = self.hit_region(child.id)?;
                        let vertical_key = if from_above {
                            region.baseline
                        } else {
                            -region.baseline
                        };
                        Some((dx_to_region(&region, x), vertical_key, child))
                    })
                    .collect();
                candidates.sort_by(|first, second| {
                    first
                        .0
                        .total_cmp(&second.0)
                        .then_with(|| first.1.total_cmp(&second.1))
                });
                for (_, _, child) in candidates {
                    if let Some(caret) = self.directed_subtree_caret(child.id, x, from_above, stops)
                    {
                        return Some(caret);
                    }
                }
                if node.is_row() {
                    return stops.iter().find(|stop| stop.node == id).copied();
                }
                None
            }
        }
    }
}
