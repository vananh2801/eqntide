//! Model conversion stages.

use super::*;

/// Presentation mode used to list and select queued batch documents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BatchSelectionMode {
    /// Flat list of all queued files.
    FlatList,
    /// Hierarchical tree grouped by source folder root.
    #[default]
    FolderTree,
}

/// A queued batch document along with its optional source folder root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BatchItem {
    /// Path to the source `.docx` file.
    pub(crate) input: PathBuf,
    /// Ancestor folder selected by the user when adding a directory, if any.
    pub(crate) source_root: Option<PathBuf>,
}

impl BatchItem {
    /// Create a standalone batch item without a parent folder root.
    pub(crate) fn file(input: PathBuf) -> Self {
        Self {
            input,
            source_root: None,
        }
    }

    /// Create a batch item belonging to a selected source folder `root`.
    pub(crate) fn from_folder(input: PathBuf, root: PathBuf) -> Self {
        Self {
            input,
            source_root: Some(root),
        }
    }

    /// Format the item path relative to its folder root when available.
    pub(crate) fn display_label(&self) -> String {
        if let Some(root) = &self.source_root {
            if let Ok(rel) = self.input.strip_prefix(root) {
                if let Some(root_name) = root.file_name() {
                    return Path::new(root_name).join(rel).display().to_string();
                }
                return rel.display().to_string();
            }
        }
        self.input.display().to_string()
    }
}

/// Output directory metadata recorded after converting a batch item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchRowOutput {
    /// Immediate parent directory of the written output file.
    pub(crate) file_dir: PathBuf,
    /// Top-level timestamped output folder when the item came from a directory.
    pub(crate) root_output_dir: Option<PathBuf>,
}

impl BatchRowOutput {
    /// Compute output directory metadata from a completed conversion path.
    pub(crate) fn from_conversion(
        item: &BatchItem,
        output_path: &Path,
        target: &str,
        overwrite: bool,
        timestamp: &str,
    ) -> Self {
        let file_dir = output_path
            .parent()
            .filter(|parent_path| !parent_path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let root_output_dir = item.source_root.as_deref().map(|root| {
            if overwrite {
                root.to_path_buf()
            } else {
                folder_output_dir(root, target, timestamp)
            }
        });
        Self {
            file_dir,
            root_output_dir,
        }
    }
}

/// Per-item selection and latest conversion output state across both UI views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchRowState {
    /// Selection checkbox state in flat-list mode.
    pub(crate) flat_selected: bool,
    /// Selection checkbox state in folder-tree mode.
    pub(crate) tree_selected: bool,
    /// Directory metadata populated once the item converts successfully.
    pub(crate) last_output: Option<BatchRowOutput>,
}

impl Default for BatchRowState {
    fn default() -> Self {
        Self {
            flat_selected: true,
            tree_selected: true,
            last_output: None,
        }
    }
}

impl BatchRowState {
    /// Return whether this row is selected in the active presentation `mode`.
    pub(crate) fn is_selected(&self, mode: BatchSelectionMode) -> bool {
        match mode {
            BatchSelectionMode::FlatList => self.flat_selected,
            BatchSelectionMode::FolderTree => self.tree_selected,
        }
    }

    /// Update the selection state for the given presentation `mode`.
    pub(crate) fn set_selected(&mut self, mode: BatchSelectionMode, selected: bool) {
        match mode {
            BatchSelectionMode::FlatList => self.flat_selected = selected,
            BatchSelectionMode::FolderTree => self.tree_selected = selected,
        }
    }
}

/// Flattened visible row produced for the folder-tree view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TreeRow {
    /// Collapsible directory or individual-files group header.
    Group {
        key: String,
        label: String,
        hover_path: Option<String>,
        depth: usize,
        collapsed: bool,
        descendant_indices: Vec<usize>,
    },
    /// Leaf document row referencing an index in the batch item list.
    File {
        item_index: usize,
        label: String,
        depth: usize,
    },
}

impl TreeRow {
    /// Return the indentation depth of this tree row.
    pub(crate) fn depth(&self) -> usize {
        match self {
            Self::Group { depth, .. } | Self::File { depth, .. } => *depth,
        }
    }
}

/// Box-drawing connector metadata for a single visible [`TreeRow`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TreeGuide {
    /// For each ancestor column `0..depth.saturating_sub(1)`, whether a vertical trunk continues past this row.
    pub(crate) ancestor_continues: Vec<bool>,
    /// Whether this row (`depth > 0`) is the last sibling under its parent.
    pub(crate) is_last_sibling: bool,
}

/// A queue row owns its source, independent selections, outcome, and output metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchEntry {
    /// Source file and optional selected folder root.
    pub(crate) item: BatchItem,
    /// Selection and last completed output metadata.
    pub(crate) state: BatchRowState,
    /// Current or last conversion status shown in the queue.
    pub(crate) log: String,
}

impl BatchEntry {
    /// Queue a source with both views selected and no previous output.
    pub(crate) fn new(item: BatchItem) -> Self {
        Self {
            item,
            state: BatchRowState::default(),
            log: "Ready".into(),
        }
    }
}
