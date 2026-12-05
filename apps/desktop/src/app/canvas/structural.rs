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
        let node = self.editor.node(id)?;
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

    /// Clamps `[top, bottom]` inside any rendered decorative over/under regions relative to `baseline`.
    pub(in crate::app::canvas) fn clamp_vertical_to_embellishment(
        &self,
        emb: &ActiveEmbellishment<'_>,
        baseline: f32,
        scale: f32,
        mut top: f32,
        mut bottom: f32,
    ) -> (f32, f32) {
        if let Some(over_region) = emb.over.and_then(|over| self.hit_region(over.id)) {
            if over_region.y + over_region.height < baseline {
                top = top.max(over_region.y + over_region.height + 0.5 / scale);
            }
        }
        if let Some(under_region) = emb.under.and_then(|under| self.hit_region(under.id)) {
            if under_region.y > baseline {
                bottom = bottom.min(under_region.y - 0.5 / scale);
            }
        }
        (top, bottom)
    }

    /// Returns `true` when `id` denotes a non-root empty placeholder node.
    pub(in crate::app::canvas) fn is_placeholder_node(&self, id: u64) -> bool {
        id != self.editor.root().id
            && self
                .editor
                .node(id)
                .is_some_and(|node| node.text.is_empty() && node.children.is_empty())
    }

    /// Returns the union `(min_y, max_y)` of any decorative embellishments immediately
    /// adjacent to `caret` in equation coordinates.
    pub(in crate::app::canvas) fn adjacent_embellishment_vertical_bounds(
        &self,
        caret: Caret,
        node: &eqntide_editor::Node,
    ) -> Option<(f32, f32)> {
        let mut siblings: [Option<&eqntide_editor::Node>; 2] = [None, None];
        if !node.is_token() {
            siblings[0] = caret
                .offset
                .checked_sub(1)
                .and_then(|idx| node.children.get(idx));
            siblings[1] = node.children.get(caret.offset);
        } else if let Some(mut path) = self.editor.path(caret.node) {
            if let Some(child_idx) = path.pop() {
                if let Some(parent) = self
                    .editor
                    .id_at_path(&path)
                    .and_then(|parent_id| self.editor.node(parent_id))
                {
                    if caret.offset == 0 {
                        siblings[0] = child_idx
                            .checked_sub(1)
                            .and_then(|idx| parent.children.get(idx));
                    }
                    if caret.offset == node.text.chars().count() {
                        siblings[1] = parent.children.get(child_idx + 1);
                    }
                }
            }
        }
        let mut bounds: Option<(f32, f32)> = None;
        for sibling in siblings.into_iter().flatten() {
            if !is_decorative_embellishment(sibling) {
                continue;
            }
            let Some(emb_region) = self.hit_region(sibling.id) else {
                continue;
            };
            let emb_top = emb_region.y;
            let emb_bottom = emb_region.y + emb_region.height;
            bounds = Some(match bounds {
                Some((min_y, max_y)) => (min_y.min(emb_top), max_y.max(emb_bottom)),
                None => (emb_top, emb_bottom),
            });
        }
        bounds
    }

    /// Finds the innermost enclosing `mover`/`munder`/`munderover` ancestor whose base contains
    /// the active caret and carries at least one decorative accent/bar/brace script.
    pub(in crate::app::canvas) fn active_embellishment_base(
        &self,
    ) -> Option<ActiveEmbellishment<'_>> {
        let caret = self.editor.caret();
        let path = self.editor.path(caret.node)?;
        for depth in (0..path.len()).rev() {
            let parent_id = self.editor.id_at_path(&path[..depth])?;
            let parent = self.editor.node(parent_id)?;
            if path[depth] != 0 || !is_decorative_embellishment(parent) {
                continue;
            }
            let (under_idx, over_idx) = match parent.tag.as_str() {
                "munder" => (Some(1), None),
                "mover" => (None, Some(1)),
                "munderover" => (Some(1), Some(2)),
                _ => (None, None),
            };
            let under = under_idx
                .filter(|&idx| parent.is_decorative_under_over_child(idx))
                .and_then(|idx| parent.children.get(idx));
            let over = over_idx
                .filter(|&idx| parent.is_decorative_under_over_child(idx))
                .and_then(|idx| parent.children.get(idx));
            if over.is_some() || under.is_some() {
                return Some(ActiveEmbellishment { over, under });
            }
        }
        None
    }
}
