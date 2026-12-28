//! Folder tree construction and row expansion for the batch view.

use super::*;

/// Compute per-row tree connector topology (`|-`, `└-`, and continuing ancestor trunks).
pub(crate) fn compute_tree_guides(rows: &[TreeRow]) -> Vec<TreeGuide> {
    let mut guides = vec![TreeGuide::default(); rows.len()];
    let mut active_depths: HashSet<usize> = HashSet::new();

    for (idx, row) in rows.iter().enumerate().rev() {
        let depth = row.depth();
        active_depths.retain(|&active_depth| active_depth <= depth);
        if depth > 0 {
            let is_last_sibling = !active_depths.contains(&depth);
            let ancestor_continues = (1..depth)
                .map(|ancestor_depth| active_depths.contains(&ancestor_depth))
                .collect();
            guides[idx] = TreeGuide {
                ancestor_continues,
                is_last_sibling,
            };
        }
        active_depths.insert(depth);
    }

    guides
}

/// Build flattened visible rows for the Folder Tree view while preserving deterministic order.
pub(crate) fn build_tree_rows<'item>(
    items: impl IntoIterator<Item = &'item BatchItem>,
    collapsed: &HashSet<String>,
) -> Vec<TreeRow> {
    let items: Vec<_> = items.into_iter().collect();
    let mut root_order: Vec<PathBuf> = Vec::new();
    let mut standalone_indices: Vec<usize> = Vec::new();
    for item in &items {
        if let Some(root) = &item.source_root {
            if !root_order.contains(root) {
                root_order.push(root.clone());
            }
        }
    }
    for (idx, item) in items.iter().enumerate() {
        if item.source_root.is_none() {
            standalone_indices.push(idx);
        }
    }

    let mut out = Vec::new();
    for root in root_order {
        let root_label = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| root.display().to_string());
        let root_key = format!("root:{}", root.display());
        let mut root_node = DirNode::new(root_key, root_label, Some(root.display().to_string()));

        for (idx, item) in items.iter().enumerate() {
            if item.source_root.as_ref() != Some(&root) {
                continue;
            }
            root_node.descendants.push(idx);
            let rel = item
                .input
                .strip_prefix(&root)
                .unwrap_or(item.input.as_path());
            let mut cur = &mut root_node;
            if let Some(parent) = rel.parent() {
                for comp in parent.components() {
                    if let Component::Normal(seg) = comp {
                        let name = seg.to_string_lossy().into_owned();
                        let child_key = format!("{}/{}", cur.key, name);
                        let child_hover = cur
                            .hover_path
                            .as_ref()
                            .map(|path| Path::new(path).join(&name).display().to_string());
                        cur = cur
                            .children
                            .entry(name.clone())
                            .or_insert_with(|| DirNode::new(child_key, name, child_hover));
                        cur.descendants.push(idx);
                    }
                }
            }
            let filename = rel
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| item.display_label());
            cur.direct_files.push((filename, idx));
        }

        root_node.emit(0, collapsed, &mut out);
    }

    if !standalone_indices.is_empty() {
        let key = "group:individual".to_owned();
        let is_collapsed = collapsed.contains(&key);
        out.push(TreeRow::Group {
            key,
            label: "Individual files".to_owned(),
            hover_path: None,
            depth: 0,
            collapsed: is_collapsed,
            descendant_indices: standalone_indices.clone(),
        });
        if !is_collapsed {
            for idx in standalone_indices {
                out.push(TreeRow::File {
                    item_index: idx,
                    label: items[idx].display_label(),
                    depth: 1,
                });
            }
        }
    }

    out
}
