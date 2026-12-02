//! Caret placement, structural cursor movement, and selection commands.

use unicode_segmentation::UnicodeSegmentation;

use crate::editing::Editor;
use crate::node::{is_effectively_empty, Node, NodeId};

/// Logical cursor position within the editor tree: a target [`NodeId`] and character or child offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caret {
    /// Target node containing the caret.
    pub node: NodeId,
    /// Character offset inside a token node, or child index inside a container node.
    pub offset: usize,
}

/// Logical horizontal and placeholder navigation commands for [`Editor::move_caret`].
#[derive(Clone, Copy, Debug)]
pub enum Move {
    /// Move one canonical stop backward.
    Left,
    /// Move one canonical stop forward.
    Right,
    /// Jump to the first canonical stop in the root expression.
    Home,
    /// Jump to the last canonical stop in the root expression.
    End,
    /// Jump to the next empty placeholder slot (wrapping around).
    NextPlaceholder,
    /// Jump to the previous empty placeholder slot (wrapping around).
    PreviousPlaceholder,
}

impl Editor {
    /// Returns the ordered canonical caret stops of the root equation in visual left-to-right order.
    pub fn canonical_stops(&self) -> Vec<Caret> {
        let (stops, _) = self.root().canonical_stops();
        stops
    }

    /// Returns `true` if `caret` is one of the root equation's canonical stops.
    pub fn is_canonical_caret(&self, caret: Caret) -> bool {
        self.canonical_stops().contains(&caret)
    }

    /// Normalizes a valid `caret` to its corresponding canonical stop in the root equation.
    ///
    /// Returns `None` if `caret.node` does not exist or `caret.offset` exceeds the node's bounds.
    /// Carets on empty wrapper rows, structural containers, fence delimiters, or skipped
    /// decorative operators resolve to the nearest canonical stop in that subtree.
    pub fn canonicalize_caret(&self, caret: Caret) -> Option<Caret> {
        let node = self.node(caret.node)?;
        let max_offset = if node.is_token() {
            node.text.chars().count()
        } else {
            node.children.len()
        };
        if caret.offset > max_offset {
            return None;
        }
        let mut normalized = caret;
        if node.tag == "mtext" && normalized.offset > 0 && normalized.offset < max_offset {
            normalized.offset = snap_mtext_offset(&node.text, normalized.offset);
        }
        let (stops, caret_to_idx) = self.root().canonical_stops();
        if stops.is_empty() {
            return None;
        }
        if let Some((_, idx)) = caret_to_idx
            .iter()
            .find(|(entry_caret, _)| *entry_caret == normalized)
        {
            return stops.get(*idx).copied();
        }
        self.fallback_canonical_stop(normalized, node, &stops, &caret_to_idx)
    }

    /// Moves the caret to `caret` if valid and snaps `<mtext>` offsets to grapheme boundaries.
    ///
    /// Normalizes empty wrapper row boundaries (such as `<math><mrow/></math>`) to their
    /// canonical placeholder stop. When `extend` is `true`, preserves or initializes the
    /// selection anchor at the prior caret.
    pub fn set_caret(&mut self, mut caret: Caret, extend: bool) {
        let Some(node) = self.node(caret.node) else {
            return;
        };
        let max_offset = if node.is_token() {
            node.text.chars().count()
        } else {
            node.children.len()
        };
        if caret.offset > max_offset {
            return;
        }
        if node.tag == "mtext" && caret.offset > 0 && caret.offset < max_offset {
            caret.offset = snap_mtext_offset(&node.text, caret.offset);
        } else if node.is_row() && node.children.len() <= 1 && is_effectively_empty(node) {
            if let Some(canonical) = self.canonicalize_caret(caret) {
                caret = canonical;
            }
        }
        if extend {
            self.state.anchor.get_or_insert(self.state.caret);
        } else {
            self.state.anchor = None;
        }
        self.state.caret = caret;
    }

    /// Selects the entire top-level `<math>` expression.
    pub fn select_all(&mut self) {
        self.state.anchor = Some(Caret {
            node: self.root().id,
            offset: 0,
        });
        self.state.caret = Caret {
            node: self.root().id,
            offset: self.root().children.len(),
        };
    }

    /// Selects the node identified by `id` as a span in its parent container, or selects all if root.
    pub fn select_node(&mut self, id: NodeId) {
        let Some(mut path) = self.path(id) else {
            return;
        };
        if let Some(child_idx) = path.pop() {
            let parent_id = self.root().at(&path).id;
            self.state.anchor = Some(Caret {
                node: parent_id,
                offset: child_idx,
            });
            self.state.caret = Caret {
                node: parent_id,
                offset: child_idx + 1,
            };
        } else {
            self.select_all();
        }
    }

    /// Advances or rewinds the caret along deduplicated stops according to `movement`.
    pub fn move_caret(&mut self, movement: Move, extend: bool) {
        let (stops, caret_to_idx) = self.root().canonical_stops();
        let current_idx = caret_to_idx
            .iter()
            .find(|(caret, _)| *caret == self.caret())
            .map(|(_, idx)| *idx)
            .unwrap_or(0);
        let target_idx = match movement {
            Move::Left => current_idx.saturating_sub(1),
            Move::Right => (current_idx + 1).min(stops.len().saturating_sub(1)),
            Move::Home => 0,
            Move::End => stops.len().saturating_sub(1),
            Move::NextPlaceholder | Move::PreviousPlaceholder => {
                let placeholders: Vec<usize> = stops
                    .iter()
                    .enumerate()
                    .filter(|(_, stop_caret)| {
                        self.node(stop_caret.node).is_some_and(|node| {
                            node.text.is_empty()
                                && node.children.is_empty()
                                && (node.is_row() || node.is_token())
                        })
                    })
                    .map(|(index, _)| index)
                    .collect();
                if matches!(movement, Move::NextPlaceholder) {
                    placeholders
                        .iter()
                        .copied()
                        .find(|index| *index > current_idx)
                        .or_else(|| placeholders.first().copied())
                        .unwrap_or(current_idx)
                } else {
                    placeholders
                        .iter()
                        .copied()
                        .rev()
                        .find(|index| *index < current_idx)
                        .or_else(|| placeholders.last().copied())
                        .unwrap_or(current_idx)
                }
            }
        };
        if let Some(target_caret) = stops.get(target_idx) {
            self.set_caret(*target_caret, extend);
        }
    }

    /// Resolves a valid non-indexed caret (such as on a structural container or skipped operator)
    /// to the nearest canonical stop in its subtree or enclosing container.
    fn fallback_canonical_stop(
        &self,
        normalized: Caret,
        node: &Node,
        stops: &[Caret],
        caret_to_idx: &[(Caret, usize)],
    ) -> Option<Caret> {
        let node_path = self.path(normalized.node)?;
        if !node.is_token() && !node.children.is_empty() {
            if node.is_row() && is_effectively_empty(node) {
                if let Some(stop) = self.subtree_canonical_stop(&node_path, stops, false) {
                    return Some(stop);
                }
            } else if normalized.offset < node.children.len() {
                let mut child_path = node_path.clone();
                child_path.push(normalized.offset);
                if let Some(stop) = self
                    .subtree_canonical_stop(&child_path, stops, false)
                    .or_else(|| self.subtree_canonical_stop(&node_path, stops, false))
                {
                    return Some(stop);
                }
            } else if let Some(stop) = self.subtree_canonical_stop(&node_path, stops, true) {
                return Some(stop);
            }
        }
        let mut ancestor_path = node_path;
        while let Some(child_idx) = ancestor_path.pop() {
            let parent = self.root().at(&ancestor_path);
            for candidate_offset in [child_idx, child_idx + 1] {
                let candidate = Caret {
                    node: parent.id,
                    offset: candidate_offset,
                };
                if let Some((_, idx)) = caret_to_idx
                    .iter()
                    .find(|(entry_caret, _)| *entry_caret == candidate)
                {
                    return stops.get(*idx).copied();
                }
            }
            if let Some(stop) = self.subtree_canonical_stop(&ancestor_path, stops, child_idx > 0) {
                return Some(stop);
            }
        }
        stops.first().copied()
    }

    /// Returns the first (or last when `from_end` is `true`) canonical stop inside `prefix_path`.
    fn subtree_canonical_stop(
        &self,
        prefix_path: &[usize],
        stops: &[Caret],
        from_end: bool,
    ) -> Option<Caret> {
        let matches_prefix = |stop: &&Caret| {
            self.path(stop.node)
                .is_some_and(|path| path.starts_with(prefix_path))
        };
        if from_end {
            stops.iter().rev().find(matches_prefix).copied()
        } else {
            stops.iter().find(matches_prefix).copied()
        }
    }
}

/// Snaps `offset` inside `<mtext>` `text` to the enclosing grapheme cluster end.
fn snap_mtext_offset(text: &str, offset: usize) -> usize {
    let mut grapheme_end = 0;
    for grapheme in text.graphemes(true) {
        grapheme_end += grapheme.chars().count();
        if grapheme_end >= offset {
            return grapheme_end;
        }
    }
    offset
}
