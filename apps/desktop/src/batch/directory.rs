//! Batch input path identity and folder grouping.

use super::*;

pub(super) struct DirNode {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) hover_path: Option<String>,
    pub(super) children: BTreeMap<String, DirNode>,
    pub(super) direct_files: Vec<(String, usize)>,
    pub(super) descendants: Vec<usize>,
}

impl DirNode {
    pub(super) fn new(key: String, label: String, hover_path: Option<String>) -> Self {
        Self {
            key,
            label,
            hover_path,
            children: BTreeMap::new(),
            direct_files: Vec::new(),
            descendants: Vec::new(),
        }
    }

    pub(super) fn emit(
        &mut self,
        depth: usize,
        collapsed: &HashSet<String>,
        out: &mut Vec<TreeRow>,
    ) {
        let is_collapsed = collapsed.contains(&self.key);
        out.push(TreeRow::Group {
            key: self.key.clone(),
            label: self.label.clone(),
            hover_path: self.hover_path.clone(),
            depth,
            collapsed: is_collapsed,
            descendant_indices: self.descendants.clone(),
        });
        if is_collapsed {
            return;
        }
        for child in self.children.values_mut() {
            child.emit(depth + 1, collapsed, out);
        }
        self.direct_files
            .sort_by(|first, second| first.0.cmp(&second.0).then_with(|| first.1.cmp(&second.1)));
        for (filename, item_index) in &self.direct_files {
            out.push(TreeRow::File {
                item_index: *item_index,
                label: filename.clone(),
                depth: depth + 1,
            });
        }
    }
}
