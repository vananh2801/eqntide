//! Revision-bound committed LaTeX source, explicit scope tracking, and draft exclusion.

use eqntide::latex::{
    align_scopes_to_math, parse_latex_with_scopes, verified_export_source, AlignedScope,
    ParsedLatex,
};
use eqntide::mathml_to_latex::{mathml_to_latex_with_overrides, LatexOverrides};
use eqntide::MathNode;

use crate::editing::{validate_math_limits, Editor};
use crate::navigation::Caret;
use crate::node::{import_math_node, Node, NodeId};

/// Explicit command or group scope bound to unchanged sibling nodes in [`Editor`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreservedScope {
    pub(crate) node_ids: Vec<NodeId>,
    pub(crate) snapshots: Vec<MathNode>,
    pub(crate) source: String,
}

/// Revision-bound committed LaTeX source and surviving explicit subtree scopes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CommittedSourceState {
    pub(crate) revision: u64,
    pub(crate) whole_source: Option<String>,
    pub(crate) scopes: Vec<PreservedScope>,
}

/// Uncommitted or invalid LaTeX draft kept separate from committed editor state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LatexDraft {
    pub(crate) text: String,
    pub(crate) error: Option<String>,
}

impl Editor {
    /// Parses `source` into an editor while preserving verified explicit scopes and committed source.
    pub fn try_from_latex(source: &str) -> Result<Self, String> {
        let parsed = parse_latex_with_scopes(source).map_err(|err| err.to_string())?;
        Self::try_from_parsed(&parsed).map_err(str::to_owned)
    }

    /// Creates an editor from a [`ParsedLatex`] result while binding explicit scopes to the initial revision.
    pub fn try_from_parsed(parsed: &ParsedLatex) -> Result<Self, &'static str> {
        let mut editor = Self::try_new(&parsed.math)?;
        editor.state.source =
            build_source_state_from_parsed(&editor.state.root, parsed, editor.revision);
        Ok(editor)
    }

    /// Creates an editor from `math` and binds `verified_source` only if it parses and matches `math`.
    pub fn try_new_with_source(
        math: &MathNode,
        verified_source: Option<&str>,
    ) -> Result<Self, &'static str> {
        let mut editor = Self::try_new(math)?;
        if let Some(source) = verified_source {
            let _ = editor.try_commit_source(source);
        }
        Ok(editor)
    }

    /// Verifies and binds `source` to the current editor revision without modifying the equation tree.
    pub fn try_commit_source(&mut self, source: &str) -> Result<(), &'static str> {
        let Ok(parsed) = parse_latex_with_scopes(source) else {
            return Err("Source does not parse as valid LaTeX");
        };
        let exported = self.math();
        let Some(canonical) = verified_export_source(&parsed.source, &exported) else {
            return Err("Source does not match the current equation body");
        };
        let Some(aligned) = align_scopes_to_math(&parsed, &exported) else {
            return Err("Source does not match the current equation body");
        };
        self.state.source = Some(build_source_state_from_aligned(
            &self.state.root,
            &aligned,
            Some(canonical),
            self.revision,
        ));
        Ok(())
    }

    /// Insert parsed LaTeX and bind verified source to inserted nodes in one undo step.
    pub fn insert_parsed(&mut self, parsed: &ParsedLatex) -> Result<(), &'static str> {
        validate_math_limits(&parsed.math)?;
        self.transact(|editor| {
            editor.erase_selection();
            let fragment = import_math_node(&parsed.math, &mut editor.next_id);
            let source = build_source_state_from_parsed(&fragment, parsed, editor.revision);
            editor.splice_nodes(fragment.children);
            if let Some(mut source) = source {
                // Canvas insertion serializes ordinary nodes normally. Retain only
                // command expansions that the resulting tree cannot name again.
                source
                    .scopes
                    .retain(|scope| eqntide::latex::is_command_expansion(&scope.source));
                if let Some(existing) = &mut editor.state.source {
                    existing.scopes.extend(source.scopes);
                } else if !source.scopes.is_empty() {
                    editor.state.source = Some(source);
                }
            }
        });
        Ok(())
    }

    /// Replaces the equation tree from `source` as an undoable transaction, rejecting invalid LaTeX
    /// without altering the existing tree, revision, or committed source.
    pub fn replace_from_latex(&mut self, source: &str) -> Result<(), String> {
        let parsed = parse_latex_with_scopes(source).map_err(|err| err.to_string())?;
        self.replace_from_parsed(&parsed).map_err(str::to_owned)
    }

    /// Replaces the equation tree from `parsed` as an undoable transaction and binds its scopes.
    pub fn replace_from_parsed(&mut self, parsed: &ParsedLatex) -> Result<(), &'static str> {
        validate_math_limits(&parsed.math)?;
        let target_revision = self.revision + 1;
        let next_source =
            |root: &Node| build_source_state_from_parsed(root, parsed, target_revision);
        self.transact(|editor| {
            editor.state.root = import_math_node(&parsed.math, &mut editor.next_id);
            let raw_end = Caret {
                node: editor.root().id,
                offset: editor.root().children.len(),
            };
            editor.state.caret = editor.canonicalize_caret(raw_end).unwrap_or(raw_end);
            editor.state.anchor = None;
            editor.state.source = next_source(&editor.state.root);
        });
        self.draft = None;
        Ok(())
    }

    /// Returns committed LaTeX bound to the current editor revision, excluding pending or invalid drafts.
    pub fn committed_source(&self) -> Option<&str> {
        self.state
            .source
            .as_ref()
            .filter(|source| source.revision == self.revision)
            .and_then(|source| source.whole_source.as_deref())
    }

    /// Serializes the committed equation using preserved unchanged scopes and regenerated changed parts,
    /// falling back to the ordinary MathML-to-LaTeX serializer and never emitting pending or invalid drafts.
    pub fn to_latex(&self) -> String {
        if let Some(committed) = self.committed_source() {
            return committed.to_owned();
        }
        if let Some(source_state) = self
            .state
            .source
            .as_ref()
            .filter(|source| source.revision == self.revision)
        {
            let (_, overrides) = prune_and_resolve_scopes(&self.state.root, &source_state.scopes);
            return mathml_to_latex_with_overrides(&self.math(), &overrides);
        }
        self.math().to_latex()
    }

    /// Records a pending LaTeX source draft without modifying the committed tree or committed source.
    pub fn set_draft(&mut self, text: impl Into<String>) {
        self.draft = Some(LatexDraft {
            text: text.into(),
            error: None,
        });
    }

    /// Records an invalid LaTeX draft alongside its validation error without altering committed state.
    pub fn set_invalid_draft(&mut self, text: impl Into<String>, error: impl Into<String>) {
        self.draft = Some(LatexDraft {
            text: text.into(),
            error: Some(error.into()),
        });
    }

    /// Returns the pending or invalid draft buffer if one is active.
    pub fn draft(&self) -> Option<&str> {
        self.draft.as_ref().map(|draft| draft.text.as_str())
    }

    /// Returns the validation error for an active invalid draft, if any.
    pub fn draft_error(&self) -> Option<&str> {
        self.draft.as_ref().and_then(|draft| draft.error.as_deref())
    }

    /// Returns `true` when an uncommitted or invalid draft is active.
    pub fn has_pending_draft(&self) -> bool {
        self.draft.is_some()
    }

    /// Discards any pending or invalid draft without touching the committed equation.
    pub fn clear_draft(&mut self) {
        self.draft = None;
    }

    /// Attempts to parse and commit the active draft; leaves committed state untouched on error.
    pub fn commit_draft(&mut self) -> Result<(), String> {
        let Some(text) = self.draft.as_ref().map(|draft| draft.text.clone()) else {
            return Ok(());
        };
        match self.replace_from_latex(&text) {
            Ok(()) => {
                self.draft = None;
                Ok(())
            }
            Err(err) => {
                self.draft = Some(LatexDraft {
                    text,
                    error: Some(err.clone()),
                });
                Err(err)
            }
        }
    }

    /// Recomputes surviving scopes and committed source after a root mutation.
    pub(crate) fn refresh_source_for_revision(&mut self) {
        let Some(source_state) = self.state.source.as_mut() else {
            return;
        };
        if source_state.revision == self.revision {
            return;
        }
        let (surviving, overrides) =
            prune_and_resolve_scopes(&self.state.root, &source_state.scopes);
        let exported = self.state.root.to_math_node();
        let serialized = mathml_to_latex_with_overrides(&exported, &overrides);
        let whole_source = verified_export_source(&serialized, &exported);
        source_state.revision = self.revision;
        source_state.scopes = surviving;
        source_state.whole_source = whole_source;
    }

    /// Updates a restored snapshot's source revision marker to match the new undo/redo revision.
    pub(crate) fn sync_restored_source_revision(&mut self) {
        if let Some(source_state) = self.state.source.as_mut() {
            source_state.revision = self.revision;
        }
    }
}

fn build_source_state_from_parsed(
    root: &Node,
    parsed: &ParsedLatex,
    revision: u64,
) -> Option<CommittedSourceState> {
    let exported = root.to_math_node();
    let whole_source = Some(verified_export_source(&parsed.source, &exported)?);
    if parsed.math == exported {
        let mut scopes = Vec::new();
        for scope in parsed.scopes.iter().filter(|scope| scope.self_contained) {
            let Some(snippet) = parsed.source.get(scope.start..scope.end) else {
                continue;
            };
            if let Some(node) = node_at_path(root, &scope.path) {
                push_unique_scope(
                    &mut scopes,
                    PreservedScope {
                        node_ids: vec![node.id],
                        snapshots: vec![node.to_math_node()],
                        source: snippet.to_owned(),
                    },
                );
                if node.tag == "mrow" && !node.children.is_empty() {
                    push_unique_scope(
                        &mut scopes,
                        PreservedScope {
                            node_ids: node.children.iter().map(|child| child.id).collect(),
                            snapshots: node.children.iter().map(Node::to_math_node).collect(),
                            source: snippet.to_owned(),
                        },
                    );
                }
            }
        }
        return Some(CommittedSourceState {
            revision,
            whole_source,
            scopes,
        });
    }
    let aligned = align_scopes_to_math(parsed, &exported)?;
    Some(build_source_state_from_aligned(
        root,
        &aligned,
        whole_source,
        revision,
    ))
}

fn build_source_state_from_aligned(
    root: &Node,
    aligned: &[AlignedScope],
    whole_source: Option<String>,
    revision: u64,
) -> CommittedSourceState {
    let mut scopes = Vec::new();
    for entry in aligned {
        let Some(parent) = node_at_path(root, &entry.parent_path) else {
            continue;
        };
        let Some(children) = parent.children.get(entry.start_child..entry.end_child) else {
            continue;
        };
        if children.is_empty() {
            continue;
        }
        push_unique_scope(
            &mut scopes,
            PreservedScope {
                node_ids: children.iter().map(|child| child.id).collect(),
                snapshots: children.iter().map(Node::to_math_node).collect(),
                source: entry.source.clone(),
            },
        );
        if children.len() == 1 && children[0].tag == "mrow" && !children[0].children.is_empty() {
            let row = &children[0];
            push_unique_scope(
                &mut scopes,
                PreservedScope {
                    node_ids: row.children.iter().map(|child| child.id).collect(),
                    snapshots: row.children.iter().map(Node::to_math_node).collect(),
                    source: entry.source.clone(),
                },
            );
        }
    }
    CommittedSourceState {
        revision,
        whole_source,
        scopes,
    }
}

fn push_unique_scope(scopes: &mut Vec<PreservedScope>, candidate: PreservedScope) {
    if !scopes
        .iter()
        .any(|existing| existing.node_ids == candidate.node_ids)
    {
        scopes.push(candidate);
    }
}

fn node_at_path<'a>(root: &'a Node, path: &[usize]) -> Option<&'a Node> {
    let mut current = root;
    for &index in path {
        current = current.children.get(index)?;
    }
    Some(current)
}

fn prune_and_resolve_scopes(
    root: &Node,
    scopes: &[PreservedScope],
) -> (Vec<PreservedScope>, LatexOverrides) {
    if scopes.is_empty() {
        return (Vec::new(), LatexOverrides::default());
    }
    let mut matched = vec![false; scopes.len()];
    let mut overrides = LatexOverrides::default();
    let mut path = Vec::new();
    collect_surviving_scopes(root, scopes, &mut matched, &mut overrides, &mut path);
    let surviving = scopes
        .iter()
        .enumerate()
        .filter(|&(idx, _)| matched[idx])
        .map(|(_, scope)| scope.clone())
        .collect();
    (surviving, overrides)
}

fn collect_surviving_scopes(
    node: &Node,
    scopes: &[PreservedScope],
    matched: &mut [bool],
    overrides: &mut LatexOverrides,
    path: &mut Vec<usize>,
) {
    for (scope_idx, scope) in scopes.iter().enumerate() {
        if matched[scope_idx] || scope.node_ids.is_empty() {
            continue;
        }
        let len = scope.node_ids.len();
        if len > node.children.len() {
            continue;
        }
        for start_idx in 0..=node.children.len() - len {
            let slice = &node.children[start_idx..start_idx + len];
            if slice
                .iter()
                .zip(scope.node_ids.iter())
                .all(|(child, target_id)| child.id == *target_id)
                && slice
                    .iter()
                    .zip(scope.snapshots.iter())
                    .all(|(child, snapshot)| child.to_math_node() == *snapshot)
            {
                matched[scope_idx] = true;
                overrides.slices.push((
                    path.clone(),
                    start_idx,
                    start_idx + len,
                    scope.source.clone(),
                ));
                break;
            }
        }
    }
    for (child_idx, child) in node.children.iter().enumerate() {
        path.push(child_idx);
        collect_surviving_scopes(child, scopes, matched, overrides, path);
        path.pop();
    }
}
