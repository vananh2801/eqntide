//! Canvas selection behavior.

use super::*;

impl App {
    /// Snaps the caret bar to the moving edge of an active selection when the caret lies on
    /// that outer boundary, preventing inter-element spacing jumps while dragging.
    pub(in crate::app::canvas) fn selection_caret_x(
        &self,
        origin: Pos2,
        scale: f32,
    ) -> Option<f32> {
        let anchor = self.document.editor.anchor()?;
        let head = self.document.editor.caret();
        if anchor == head {
            return None;
        }
        let (container_id, start, end) = self.document.editor.selection_span()?;
        let selection_rect = self.selection_rect(origin, scale)?;
        let anchor_path = self.document.editor.path(anchor.node)?;
        let head_path = self.document.editor.path(head.node)?;
        let container_depth = self.document.editor.path(container_id)?.len();
        let is_forward = self.is_caret_at_or_before(anchor, &anchor_path, head, &head_path);
        let is_on_outer_boundary = if head.node == container_id {
            true
        } else if let Some(&child_idx) = head_path.get(container_depth) {
            if is_forward {
                child_idx == end || child_idx + 1 == end
            } else {
                child_idx == start || child_idx + 1 == start
            }
        } else {
            false
        };
        if !is_on_outer_boundary {
            return None;
        }
        if head.node != container_id {
            let container = self.document.editor.node(container_id)?;
            if let Some(child_idx) = head_path.get(container_depth).copied() {
                if let Some(child) = container.children.get(child_idx) {
                    if matches!(
                        child.tag.as_str(),
                        "mfrac"
                            | "mroot"
                            | "msqrt"
                            | "msup"
                            | "msub"
                            | "msubsup"
                            | "munder"
                            | "mover"
                            | "munderover"
                            | "mmultiscripts"
                            | "mtable"
                    ) && head_path.len() > container_depth + 1
                    {
                        return None;
                    }
                }
            }
        }
        let target_screen_x = if is_forward {
            selection_rect.right()
        } else {
            selection_rect.left()
        };
        Some((target_screen_x - origin.x) / scale)
    }

    /// Returns `true` if `left` precedes or equals `right` in visual left-to-right order.
    pub(in crate::app::canvas) fn is_caret_at_or_before(
        &self,
        left: Caret,
        left_path: &[usize],
        right: Caret,
        right_path: &[usize],
    ) -> bool {
        if left.node == right.node {
            return left.offset <= right.offset;
        }
        let common = left_path
            .iter()
            .zip(right_path)
            .take_while(|(first, second)| first == second)
            .count();
        match (left_path.get(common), right_path.get(common)) {
            (Some(&left_idx), Some(&right_idx)) => {
                if let Some(parent) = self
                    .document
                    .editor
                    .id_at_path(&left_path[..common])
                    .and_then(|id| self.document.editor.node(id))
                {
                    visual_child_order(parent, left_idx) <= visual_child_order(parent, right_idx)
                } else {
                    left_idx <= right_idx
                }
            }
            (None, Some(&right_idx)) => left.offset <= right_idx,
            (Some(&left_idx), None) => left_idx < right.offset,
            (None, None) => left.offset <= right.offset,
        }
    }

    /// Returns the injected placeholder `HitRegion` for an empty slot node `id`, if any.
    pub(in crate::app::canvas) fn placeholder_region(
        &self,
        id: u64,
    ) -> Option<eqntide::render::HitRegion> {
        let node = self.document.editor.node(id)?;
        if !node.text.is_empty() || !node.children.is_empty() {
            return None;
        }
        let path = self.document.editor.path(id)?;
        let rendered = self.canvas_render.rendered.as_ref()?;
        rendered
            .placeholders
            .iter()
            .find(|slot| {
                slot.path == path
                    || (slot.path.len() == path.len() + 1
                        && slot.path.starts_with(&path)
                        && slot.path.last() == Some(&0))
            })
            .cloned()
    }

    /// Resolves the horizontal caret coordinate (in equation points) within `node` and `region`.
    pub(in crate::app::canvas) fn resolve_caret_x(
        &self,
        caret: Caret,
        node: &eqntide_editor::Node,
        region: &eqntide::render::HitRegion,
    ) -> f32 {
        if let Some(slot_region) = self.placeholder_region(caret.node) {
            let scale = self.persisted.zoom * 96.0 / 72.0;
            return Self::placeholder_caret_rect(&slot_region, Pos2::ZERO, scale).left() / scale;
        }
        if node.is_token() {
            let char_count = node.text.chars().count();
            return if region.carets.len() == char_count + 1 {
                region.carets[caret.offset.min(region.carets.len() - 1)]
            } else {
                region.x + region.width * caret.offset as f32 / char_count.max(1) as f32
            };
        }
        if let Some(previous_text) = caret
            .offset
            .checked_sub(1)
            .and_then(|index| node.children.get(index))
            .filter(|child| child.tag == "mtext")
            .and_then(|child| self.hit_region(child.id))
        {
            return previous_text.x + previous_text.width;
        }
        let clamped_offset = caret.offset.min(node.children.len());
        if let Some(child_region) = node
            .children
            .get(clamped_offset)
            .and_then(|child| self.hit_region(child.id))
        {
            return child_region.x;
        }
        if let Some(prev_region) = node.children[..clamped_offset]
            .iter()
            .rev()
            .find_map(|child| self.hit_region(child.id))
        {
            return prev_region.x + prev_region.width;
        }
        if let Some(next_region) = node
            .children
            .get(clamped_offset + 1..)
            .into_iter()
            .flatten()
            .find_map(|child| self.hit_region(child.id))
        {
            return next_region.x;
        }
        if clamped_offset >= node.children.len() && !node.children.is_empty() {
            region.x + region.width
        } else {
            region.x
        }
    }
}
