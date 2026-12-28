//! Canvas navigation behavior.

use super::*;

impl App {
    /// Moves the caret up or down across stacked fractions, scripts, roots, matrix rows, or baselines.
    pub(in crate::app) fn move_caret_vertically(&mut self, down: bool, extend: bool) {
        let caret = self.document.editor.caret();
        let Some(node) = self.document.editor.node(caret.node) else {
            return;
        };
        let Some(current) = self
            .placeholder_region(caret.node)
            .or_else(|| self.hit_region(caret.node))
        else {
            return;
        };
        let x = self.resolve_caret_x(caret, node, &current);
        let stops = self.document.editor.canonical_stops();
        if let Some(mut path) = self.document.editor.path(caret.node) {
            while let Some(index) = path.pop() {
                let Some(parent_id) = self.document.editor.id_at_path(&path) else {
                    break;
                };
                let Some(parent) = self.document.editor.node(parent_id) else {
                    break;
                };
                let target_index = match (parent.tag.as_str(), index, down) {
                    ("mfrac", 0, true) => Some(1),
                    ("mfrac", 1, false) => Some(0),
                    ("mroot", 0, false) => Some(1),
                    ("mroot", 1, true) => Some(0),
                    ("msup" | "mover", 0, false) => Some(1),
                    ("msup" | "mover", 1, true) => Some(0),
                    ("msub" | "munder", 0, true) => Some(1),
                    ("msub" | "munder", 1, false) => Some(0),
                    ("msubsup" | "munderover", 0, true) => Some(1),
                    ("msubsup" | "munderover", 0, false) => Some(2),
                    ("msubsup" | "munderover", 1, false) | ("msubsup" | "munderover", 2, true) => {
                        Some(0)
                    }
                    ("mmultiscripts", _, _) => mmultiscripts_vertical_target(parent, index, down),
                    _ => None,
                };
                let is_mtr = parent.tag == "mtr";
                let alt_munderover_id = if parent.tag == "munderover" && target_index == Some(0) {
                    let opposite = match (index, down) {
                        (1, false) => Some(2),
                        (2, true) => Some(1),
                        _ => None,
                    };
                    opposite
                        .and_then(|alt_idx| parent.children.get(alt_idx))
                        .map(|child| child.id)
                } else {
                    None
                };
                if let Some(target) = target_index
                    .and_then(|target_idx| parent.children.get(target_idx))
                    .map(|child| child.id)
                {
                    if self.enter_subtree(target, x, Some(down), extend, &stops) {
                        return;
                    }
                    if let Some(alt_id) = alt_munderover_id {
                        if self.enter_subtree(alt_id, x, Some(down), extend, &stops) {
                            return;
                        }
                    }
                }
                if is_mtr {
                    let column = index;
                    if let Some(row) = path.pop() {
                        if let Some(table) = self
                            .document
                            .editor
                            .id_at_path(&path)
                            .and_then(|id| self.document.editor.node(id))
                        {
                            if table.tag == "mtable" {
                                let other = if down {
                                    row.checked_add(1)
                                } else {
                                    row.checked_sub(1)
                                };
                                if let Some(cell) = other
                                    .and_then(|row_idx| table.children.get(row_idx))
                                    .and_then(|row_node| row_node.children.get(column))
                                {
                                    let id = cell.id;
                                    if self.enter_subtree(id, x, Some(down), extend, &stops) {
                                        return;
                                    }
                                }
                            }
                        }
                        path.push(row);
                    }
                }
            }
        }
        let Some(rendered) = &self.canvas_render.rendered else {
            return;
        };
        let candidate = rendered
            .preview
            .regions
            .iter()
            .filter(|region| {
                if down {
                    region.baseline > current.baseline + 1.0
                } else {
                    region.baseline < current.baseline - 1.0
                }
            })
            .filter_map(|region| {
                let id = self.document.editor.id_at_path(&region.path)?;
                let target_node = self.document.editor.node(id)?;
                if !is_vertical_target_node(target_node, &stops) {
                    return None;
                }
                let active_region = self
                    .placeholder_region(id)
                    .unwrap_or_else(|| region.clone());
                let (offset, target_x) = nearest_offset_and_x(target_node, &active_region, x);
                let score =
                    (active_region.baseline - current.baseline).abs() * 3.0 + (target_x - x).abs();
                Some((score, Caret { node: id, offset }))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0));
        if let Some((_, next_caret)) = candidate {
            self.document.editor.set_caret(next_caret, extend);
        }
    }

    /// Places the caret at the closest stop inside subtree `id` aligned with `x`,
    /// preferring the vertically closest entry slot when `from_above` is set.
    pub(in crate::app) fn enter_subtree(
        &mut self,
        id: u64,
        x: f32,
        from_above: Option<bool>,
        extend: bool,
        stops: &[Caret],
    ) -> bool {
        if let Some(down) = from_above {
            if let Some(caret) = self.directed_subtree_caret(id, x, down, stops) {
                self.document.editor.set_caret(caret, extend);
                return true;
            }
        }
        let Some(path) = self.document.editor.path(id) else {
            return false;
        };
        let Some(rendered) = &self.canvas_render.rendered else {
            return false;
        };
        let target = rendered
            .preview
            .regions
            .iter()
            .filter(|region| region.path.starts_with(&path))
            .filter_map(|region| {
                let node_id = self.document.editor.id_at_path(&region.path)?;
                let node = self.document.editor.node(node_id)?;
                if !is_vertical_target_node(node, stops) {
                    return None;
                }
                let active_region = self
                    .placeholder_region(node_id)
                    .unwrap_or_else(|| region.clone());
                let (offset, target_x) = nearest_offset_and_x(node, &active_region, x);
                Some((
                    (target_x - x).abs(),
                    Caret {
                        node: node_id,
                        offset,
                    },
                ))
            })
            .min_by(|first, second| first.0.total_cmp(&second.0));
        if let Some((_, caret)) = target {
            self.document.editor.set_caret(caret, extend);
            true
        } else {
            false
        }
    }
}
