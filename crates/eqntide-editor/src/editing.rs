//! Editor state, snapshot transactions, selection queries, and text/math insertion.

mod selection;

use eqntide::mathml::{is_non_ordinary_single_mo, is_ordinary_operator_attrs};
use eqntide::MathNode;

use crate::navigation::Caret;
use crate::node::{
    clear_as_tag, import_math_node, is_effectively_empty, is_empty_fence_gap, is_fence_mrow,
    is_style_wrapper_tag, is_variable_arity_container, Node, NodeId,
};
use crate::source::{CommittedSourceState, LatexDraft};
use crate::structures::{adjacent_table_row_caret, cell_edge_caret};

/// Structural MathML editor managing tree state, caret/selection, and undo history.
#[derive(Clone, Debug)]
pub struct Editor {
    pub(crate) state: Snapshot,
    pub(crate) next_id: NodeId,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// Monotonic counter incremented whenever the root tree or undo/redo state changes.
    pub(crate) revision: u64,
    /// Pending or invalid LaTeX source draft excluded from committed source.
    pub(crate) draft: Option<LatexDraft>,
}

/// Immutable point-in-time editor state captured before and restored by undo/redo transactions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub(crate) root: Node,
    pub(crate) caret: Caret,
    pub(crate) anchor: Option<Caret>,
    pub(crate) source: Option<CommittedSourceState>,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new(&MathNode::new("math"))
    }
}

impl Editor {
    /// Checks untrusted [`MathNode`] imports against depth and node-count limits before creating an editor.
    pub fn try_new(math: &MathNode) -> Result<Self, &'static str> {
        validate_math_limits(math)?;
        Ok(Self::new(math))
    }

    /// Creates a new editor initialized with `math` and places the caret at the first canonical stop.
    pub fn new(math: &MathNode) -> Self {
        let mut next_id = 1;
        let root = import_math_node(math, &mut next_id);
        let fallback = Caret {
            node: root.id,
            offset: 0,
        };
        let (stops, _) = root.canonical_stops();
        let caret = stops.first().copied().unwrap_or(fallback);
        Self {
            state: Snapshot {
                root,
                caret,
                anchor: None,
                source: None,
            },
            next_id,
            undo: vec![],
            redo: vec![],
            revision: 0,
            draft: None,
        }
    }

    /// Monotonic revision advanced by edits, undo, and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Returns the root `<math>` [`Node`].
    pub fn root(&self) -> &Node {
        &self.state.root
    }

    /// Exports the current editor tree as a [`MathNode`].
    pub fn math(&self) -> MathNode {
        self.state.root.to_math_node()
    }

    /// Returns the current [`Caret`].
    pub fn caret(&self) -> Caret {
        self.state.caret
    }

    /// Returns the current selection anchor, or `None` when no selection is active.
    pub fn anchor(&self) -> Option<Caret> {
        self.state.anchor
    }

    /// Looks up a node by [`NodeId`].
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.state.root.find(id)
    }

    /// Resolves a child-index path to its [`NodeId`], if valid.
    pub fn id_at_path(&self, path: &[usize]) -> Option<NodeId> {
        let mut current = &self.state.root;
        for index in path {
            current = current.children.get(*index)?;
        }
        Some(current.id)
    }

    /// Returns the child-index path from the root to `id`, if `id` exists in the tree.
    pub fn path(&self, id: NodeId) -> Option<Vec<usize>> {
        let mut path = vec![];
        self.state.root.path(id, &mut path).then_some(path)
    }

    /// Returns the trailing caret inside `row_id`, descending trailing non-fence `<mrow>` children.
    pub fn trailing_caret_in(&self, row_id: NodeId) -> Option<Caret> {
        let mut current = self.node(row_id)?;
        if !current.is_row() {
            return None;
        }
        while let Some(last) = current.children.last() {
            if last.tag == "mrow" && !is_fence_mrow(last) {
                current = last;
            } else {
                break;
            }
        }
        Some(Caret {
            node: current.id,
            offset: current.children.len(),
        })
    }

    /// Restores the previous snapshot from the undo stack, if any.
    pub fn undo(&mut self) {
        if let Some(state) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.state, state));
            self.revision += 1;
            self.sync_restored_source_revision();
        }
    }

    /// Reapplies a snapshot previously reverted by [`Editor::undo`].
    pub fn redo(&mut self) {
        if let Some(state) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.state, state));
            self.revision += 1;
            self.sync_restored_source_revision();
        }
    }

    /// Replaces the entire equation tree with `math` as a single undoable transaction.
    pub fn replace(&mut self, math: &MathNode) {
        self.transact(|editor| {
            editor.state.root = import_math_node(math, &mut editor.next_id);
            let raw_end = Caret {
                node: editor.root().id,
                offset: editor.root().children.len(),
            };
            editor.state.caret = editor.canonicalize_caret(raw_end).unwrap_or(raw_end);
            editor.state.anchor = None;
            editor.state.source = None;
        });
        self.draft = None;
    }

    /// Inserts `text` at the caret, extending compatible tokens or splicing new token nodes.
    pub fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.transact(|editor| {
            editor.erase_selection();
            let caret = editor.caret();
            if let Some(node) = editor.state.root.find_mut(caret.node) {
                if node.is_token()
                    && !node.is_fence_delimiter()
                    && (matches!(node.tag.as_str(), "mtext" | "ms")
                        || (node.tag == "mn"
                            && text.chars().all(|ch| ch.is_numeric() || ch == '.')))
                {
                    let byte_idx = char_byte_offset(&node.text, caret.offset);
                    node.text.insert_str(byte_idx, text);
                    editor.state.caret.offset += text.chars().count();
                    return;
                }
            }
            let nodes = text
                .chars()
                .filter(|ch| !ch.is_control())
                .map(|ch| {
                    MathNode::leaf(
                        if ch.is_numeric() {
                            "mn"
                        } else if ch.is_alphabetic() {
                            "mi"
                        } else if ch.is_whitespace() {
                            "mtext"
                        } else {
                            "mo"
                        },
                        &ch.to_string(),
                    )
                })
                .collect();
            editor.splice(nodes);
            if text.contains('\'') {
                editor.join_typed_primes(text.chars().count());
            }
        });
    }

    /// Combine adjacent apostrophes without changing normal text or existing script slots.
    fn join_typed_primes(&mut self, count: usize) {
        let caret = self.state.caret;
        let Some(row) = self
            .state
            .root
            .find_mut(caret.node)
            .filter(|node| node.is_row())
        else {
            return;
        };
        let mut index = caret.offset.saturating_sub(count);
        while index < self.state.caret.offset {
            let token = &mut row.children[index];
            if token.tag == "mo" && token.text == "'" {
                token.text = "′".into();
                if index > 0 {
                    let prev = &mut row.children[index - 1];
                    if prev.tag == "mo" && matches!(prev.text.as_str(), "′" | "″") {
                        prev.text = if prev.text == "′" { "″" } else { "‴" }.into();
                        row.children.remove(index);
                        self.state.caret.offset -= 1;
                        continue;
                    }
                }
            }
            index += 1;
        }
    }

    /// Inserts `math` at the caret (unwrapping top-level `<math>` children) as one undoable step.
    pub fn insert_math(&mut self, math: &MathNode) {
        self.transact(|editor| {
            editor.erase_selection();
            let children = if math.tag == "math" {
                math.children.clone()
            } else {
                vec![math.clone()]
            };
            editor.splice(children);
        });
    }

    /// Collapses an immediately preceding literal `<mo>{</mo>` and single non-`Ord` `<mo>`
    /// into one ordinary `<mo lspace="0em" rspace="0em">` token in a single undoable edit.
    pub fn try_collapse_braced_ordinary_operator(&mut self) -> bool {
        if self.anchor().is_some() {
            return false;
        }
        let Some((row_id, first_idx, collapsed_math)) = self.braced_ordinary_collapse_target()
        else {
            return false;
        };
        self.transact(|editor| {
            let collapsed_node = import_math_node(&collapsed_math, &mut editor.next_id);
            if let Some(row) = editor.state.root.find_mut(row_id) {
                row.children
                    .splice(first_idx..=first_idx + 1, [collapsed_node]);
            }
            let raw_caret = Caret {
                node: row_id,
                offset: first_idx + 1,
            };
            editor.state.caret = editor.canonicalize_caret(raw_caret).unwrap_or(raw_caret);
            editor.state.anchor = None;
        });
        true
    }

    /// Resolves `(row_id, first_idx, collapsed_mo)` when the two nodes before the caret
    /// are a plain literal `<mo>{</mo>` and a single non-`Ord`, non-ordinary `<mo>`.
    fn braced_ordinary_collapse_target(&self) -> Option<(NodeId, usize, MathNode)> {
        let caret = self.caret();
        let node = self.node(caret.node)?;
        let (row, end_idx) = if node.is_token() {
            let char_len = node.text.chars().count();
            let mut path = self.path(caret.node)?;
            let child_idx = path.pop()?;
            let parent = self.state.root.at(&path);
            if !is_variable_arity_container(parent) {
                return None;
            }
            if caret.offset == char_len && char_len > 0 {
                (parent, child_idx + 1)
            } else if caret.offset == 0 {
                (parent, child_idx)
            } else {
                return None;
            }
        } else if is_variable_arity_container(node) {
            if caret.offset > node.children.len() {
                return None;
            }
            (node, caret.offset)
        } else {
            return None;
        };
        if end_idx < 2 {
            return None;
        }
        let first_idx = end_idx - 2;
        let first = &row.children[first_idx];
        let second = &row.children[end_idx - 1];
        if !is_plain_literal_open_brace(first) {
            return None;
        }
        if !is_non_ordinary_single_mo(second) || is_ordinary_operator_attrs(&second.attrs) {
            return None;
        }
        let mut collapsed = second.to_math_node();
        collapsed
            .attrs
            .retain(|(key, _)| key != "stretchy" && key != "form");
        collapsed.make_ordinary_mo();
        Some((row.id, first_idx, collapsed))
    }

    /// Executes `action` against a cloned [`Snapshot`], recording an undo entry only if the tree changed.
    pub(crate) fn transact(&mut self, action: impl FnOnce(&mut Self)) {
        let before = self.state.clone();
        action(self);
        if self.state.root != before.root {
            self.undo.push(before);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
            self.refresh_source_for_revision();
        }
    }

    /// Deletes the active selection while preserving matrix/row/fixed-arity structural invariants.
    pub(crate) fn erase_selection(&mut self) -> Option<MathNode> {
        let selected = self.selected_math()?;
        let selection = self.selection_details()?;
        let (id, start, end) = selection.bounds;
        let tag = self.node(id)?.tag.clone();
        if tag == "mtable" {
            let len = self.node(id)?.children.len();
            let start = start.min(len);
            let end = end.min(len);
            if start < end && end - start < len {
                let table = self.state.root.find_mut(id)?;
                table.children.drain(start..end);
                let target_row = start.min(table.children.len() - 1);
                let target_caret = table
                    .children
                    .get(target_row)
                    .and_then(|row| row.children.first())
                    .map(|cell| cell_edge_caret(cell, false))
                    .unwrap_or(Caret {
                        node: id,
                        offset: target_row,
                    });
                self.state.caret = target_caret;
                self.state.anchor = None;
                return Some(selected);
            } else if start == 0 && end == len && len > 0 {
                let target = self.enclosing_structure_for_table(id);
                self.remove_node_and_place_caret(target);
                return Some(selected);
            }
        } else if tag == "mtr" {
            let len = self.node(id)?.children.len();
            let start = start.min(len);
            let end = end.min(len);
            if start == 0 && end == len && len > 0 {
                let mut path = self.path(id)?;
                if let Some(row_idx) = path.pop() {
                    let table_id = self.id_at_path(&path)?;
                    if self.node(table_id)?.tag == "mtable" {
                        let old_len = self.node(table_id)?.children.len();
                        if old_len >= 2 {
                            let table = self.state.root.find_mut(table_id)?;
                            table.children.remove(row_idx);
                            if let Some(caret) =
                                adjacent_table_row_caret(table, row_idx, old_len, true)
                            {
                                self.state.caret = caret;
                            }
                            self.state.anchor = None;
                            return Some(selected);
                        } else if self.node(id)?.children.iter().all(is_effectively_empty) {
                            let target = self.enclosing_structure_for_table(table_id);
                            self.remove_node_and_place_caret(target);
                            return Some(selected);
                        } else {
                            let row = self.state.root.find_mut(id)?;
                            for child in &mut row.children {
                                clear_as_tag(child, "mtd");
                            }
                            self.state.caret = Caret {
                                node: row.children[0].id,
                                offset: 0,
                            };
                            self.state.anchor = None;
                            return Some(selected);
                        }
                    }
                }
            } else if start < end {
                let row = self.state.root.find_mut(id)?;
                for child in &mut row.children[start..end] {
                    clear_as_tag(child, "mtd");
                }
                self.state.caret = Caret {
                    node: row.children[start].id,
                    offset: 0,
                };
                self.state.anchor = None;
                return Some(selected);
            }
        }
        let node = self.state.root.find_mut(id)?;
        if node.is_token() {
            let char_count = node.text.chars().count();
            let start = start.min(char_count);
            let end = end.min(char_count);
            node.text = node
                .text
                .chars()
                .take(start)
                .chain(node.text.chars().skip(end))
                .collect();
            let now_empty = node.text.is_empty() && !node.is_fence_delimiter();
            self.state.caret = Caret {
                node: id,
                offset: start,
            };
            self.state.anchor = None;
            if now_empty {
                self.prune_empty_token(id, true);
            }
            return Some(selected);
        } else if is_variable_arity_container(node) {
            let start = start.min(node.children.len());
            let end = end.min(node.children.len());
            if start < end {
                node.children.drain(start..end);
            }
            self.cleanup_after_row_removal(id, start);
        } else {
            // Fixed-arity structures keep their slots, including unselected postscripts.
            let mut first_cleared = None;
            for index in selection.indices() {
                let child = &mut node.children[index];
                clear_as_tag(child, "mrow");
                first_cleared.get_or_insert(child.id);
            }
            self.state.caret = Caret {
                node: first_cleared?,
                offset: 0,
            };
        }
        self.state.anchor = None;
        Some(selected)
    }

    /// Prunes empty non-fence `<mrow>` and style wrappers left inside a variable-arity parent
    /// after removing a child, and enters any remaining empty `<mrow/>` placeholder at `offset`.
    pub(crate) fn cleanup_after_row_removal(&mut self, mut row_id: NodeId, mut offset: usize) {
        loop {
            let Some(row) = self.node(row_id) else {
                return;
            };
            if (row.tag == "mrow" || is_style_wrapper_tag(&row.tag))
                && !is_fence_mrow(row)
                && is_effectively_empty(row)
                && !self.is_preserved_row_placeholder(row_id)
            {
                let Some(mut path) = self.path(row_id) else {
                    break;
                };
                if let Some(child_idx) = path.pop() {
                    if let Some(parent_id) = self.id_at_path(&path) {
                        if self
                            .node(parent_id)
                            .is_some_and(is_variable_arity_container)
                        {
                            if let Some(parent) = self.state.root.find_mut(parent_id) {
                                parent.children.remove(child_idx);
                                row_id = parent_id;
                                offset = child_idx.min(parent.children.len());
                                continue;
                            }
                        }
                    }
                }
            }
            break;
        }
        if self
            .node(row_id)
            .is_some_and(|row| is_style_wrapper_tag(&row.tag) && is_effectively_empty(row))
        {
            if let Some(row) = self.state.root.find_mut(row_id) {
                clear_as_tag(row, "mrow");
            }
            self.state.caret = Caret {
                node: row_id,
                offset: 0,
            };
            return;
        }
        let Some(row) = self.node(row_id) else {
            return;
        };
        let is_style_container = is_style_wrapper_tag(&row.tag);
        let clamped = offset.min(row.children.len());
        let needs_fence_placeholder =
            is_fence_mrow(row) && is_empty_fence_gap(&row.children, clamped);
        if needs_fence_placeholder {
            let placeholder = import_math_node(&MathNode::new("mrow"), &mut self.next_id);
            let placeholder_id = placeholder.id;
            if let Some(row) = self.state.root.find_mut(row_id) {
                row.children.insert(clamped, placeholder);
                self.state.caret = Caret {
                    node: placeholder_id,
                    offset: 0,
                };
                return;
            }
        }
        let Some(row) = self.node(row_id) else {
            return;
        };
        if let Some(next) = row.children.get(clamped) {
            if (next.tag == "mrow" || is_style_wrapper_tag(&next.tag))
                && !is_fence_mrow(next)
                && is_effectively_empty(next)
            {
                let mut target = next;
                while let Some(first) = target.children.first() {
                    target = first;
                }
                if !is_style_wrapper_tag(&target.tag) {
                    self.state.caret = Caret {
                        node: target.id,
                        offset: 0,
                    };
                    return;
                }
            }
        }
        let fallback = Caret {
            node: row_id,
            offset: clamped,
        };
        self.state.caret = if is_style_container {
            self.canonicalize_caret(fallback).unwrap_or(fallback)
        } else {
            fallback
        };
    }

    /// Splices `math_nodes` at the current caret, splitting tokens or inserting into rows,
    /// then focuses the first empty placeholder inside the last inserted node if present.
    pub(crate) fn splice(&mut self, math_nodes: Vec<MathNode>) {
        let nodes: Vec<_> = math_nodes
            .iter()
            .map(|math_node| import_math_node(math_node, &mut self.next_id))
            .collect();
        self.splice_nodes(nodes);
    }

    /// Insert imported nodes without changing IDs used by verified source scopes.
    pub(crate) fn splice_nodes(&mut self, nodes: Vec<Node>) {
        let caret = self.caret();
        let last_inserted_id = nodes.last().map(|node| node.id);
        let token_in_row = self.node(caret.node).and_then(|node| {
            if !node.is_token() {
                return None;
            }
            let char_len = node.text.chars().count();
            let mut path = self.path(caret.node)?;
            let child_idx = path.pop()?;
            let parent = self.state.root.at(&path);
            parent
                .is_row()
                .then_some((parent.id, child_idx, char_len, node.to_math_node()))
        });
        if let Some((parent_id, child_idx, char_len, token_math)) = token_in_row {
            let count = nodes.len();
            if caret.offset > 0 && caret.offset < char_len {
                let mut prefix = token_math.clone();
                let mut suffix = token_math;
                prefix.text = prefix.text.chars().take(caret.offset).collect();
                suffix.text = suffix.text.chars().skip(caret.offset).collect();
                let mut replacement = Vec::with_capacity(count + 2);
                let has_prefix = !prefix.text.is_empty();
                if has_prefix {
                    replacement.push(import_math_node(&prefix, &mut self.next_id));
                }
                replacement.extend(nodes);
                if !suffix.text.is_empty() {
                    replacement.push(import_math_node(&suffix, &mut self.next_id));
                }
                let Some(parent) = self.state.root.find_mut(parent_id) else {
                    return;
                };
                parent.children.splice(child_idx..=child_idx, replacement);
                self.state.caret = Caret {
                    node: parent_id,
                    offset: child_idx + usize::from(has_prefix) + count,
                };
            } else if token_math.text.is_empty() {
                let Some(parent) = self.state.root.find_mut(parent_id) else {
                    return;
                };
                parent.children.splice(child_idx..=child_idx, nodes);
                self.state.caret = Caret {
                    node: parent_id,
                    offset: child_idx + count,
                };
            } else {
                let insert_at = if caret.offset == 0 {
                    child_idx
                } else {
                    child_idx + 1
                };
                let Some(parent) = self.state.root.find_mut(parent_id) else {
                    return;
                };
                parent.children.splice(insert_at..insert_at, nodes);
                self.state.caret = Caret {
                    node: parent_id,
                    offset: insert_at + count,
                };
            }
        } else {
            let Some(node) = self.state.root.find_mut(caret.node) else {
                return;
            };
            if node.is_token() {
                let mut prefix = node.to_math_node();
                let mut suffix = prefix.clone();
                prefix.text = node.text.chars().take(caret.offset).collect();
                suffix.text = node.text.chars().skip(caret.offset).collect();
                node.tag = "mrow".into();
                node.text.clear();
                node.attrs.clear();
                node.children.clear();
                if !prefix.text.is_empty() {
                    node.children
                        .push(import_math_node(&prefix, &mut self.next_id));
                }
                node.children.extend(nodes);
                let offset = node.children.len();
                if !suffix.text.is_empty() {
                    node.children
                        .push(import_math_node(&suffix, &mut self.next_id));
                }
                self.state.caret = Caret {
                    node: node.id,
                    offset,
                };
            } else if node.is_row() {
                let offset = caret.offset.min(node.children.len());
                let count = nodes.len();
                node.children.splice(offset..offset, nodes);
                self.state.caret = Caret {
                    node: node.id,
                    offset: offset + count,
                };
            } else {
                // Enter the chosen fixed-arity slot instead of adding invalid children.
                let index = caret.offset.min(node.children.len().saturating_sub(1));
                if let Some(child) = node.children.get(index) {
                    self.state.caret = Caret {
                        node: child.id,
                        offset: 0,
                    };
                    self.splice_nodes(nodes);
                }
            }
        }
        if let Some(id) = last_inserted_id {
            if let Some(node) = self.node(id) {
                let mut stops = vec![];
                node.stops(&mut stops);
                if let Some(placeholder_caret) = stops.into_iter().find(|stop_caret| {
                    self.node(stop_caret.node)
                        .is_some_and(|slot| slot.text.is_empty() && slot.children.is_empty())
                }) {
                    self.state.caret = placeholder_caret;
                }
            }
        }
    }
}

/// Validates untrusted [`MathNode`] imports against editor depth and node-count limits.
pub(crate) fn validate_math_limits(math: &MathNode) -> Result<(), &'static str> {
    let mut stack = vec![(math, 0usize)];
    let mut node_count = 0;
    while let Some((node, depth)) = stack.pop() {
        node_count += 1;
        if depth >= 256 || node_count > 100_000 {
            return Err("Equation exceeds editor depth or node limit");
        }
        stack.extend(node.children.iter().map(|child| (child, depth + 1)));
    }
    Ok(())
}

/// Returns `true` if `node` is a plain literal `<mo>{</mo>` (not a stretchy/edge fence or ordinary `<mo>`).
fn is_plain_literal_open_brace(node: &Node) -> bool {
    node.tag == "mo"
        && node.children.is_empty()
        && node.text.trim() == "{"
        && !node.is_fence_delimiter()
        && node.attr("stretchy") != Some("true")
        && !matches!(node.attr("form"), Some("prefix" | "postfix"))
        && !is_ordinary_operator_attrs(&node.attrs)
}

/// Converts a character index into a UTF-8 byte offset within `text`.
pub(crate) fn char_byte_offset(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte_idx, _)| byte_idx)
}
