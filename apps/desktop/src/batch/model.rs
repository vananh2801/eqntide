//! Model conversion stages.

use super::*;
use crate::i18n::{self, Language, TextKey};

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

/// Per-item selection and latest conversion output state for the folder tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchRowState {
    /// Shared selection checkbox state for this document.
    pub(crate) selected: bool,
    /// Directory metadata populated once the item converts successfully.
    pub(crate) last_output: Option<BatchRowOutput>,
}

impl Default for BatchRowState {
    fn default() -> Self {
        Self {
            selected: true,
            last_output: None,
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

/// A queue row owns its source, shared selection, outcome, and output metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchEntry {
    /// Source file and optional selected folder root.
    pub(crate) item: BatchItem,
    /// Selection and last completed output metadata.
    pub(crate) state: BatchRowState,
    /// Structured current or last conversion outcome.
    pub(crate) outcome: BatchOutcome,
}

impl BatchEntry {
    /// Queue a selected source with no previous output.
    pub(crate) fn new(item: BatchItem) -> Self {
        Self {
            item,
            state: BatchRowState::default(),
            outcome: BatchOutcome::Ready,
        }
    }
}

/// Structured row feedback, independent of presentation and output actions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum BatchOutcome {
    /// Selected input has not yet been scheduled.
    #[default]
    Ready,
    /// Input is scheduled with no completed worker result yet.
    Waiting,
    /// Output was produced, possibly with equation errors.
    Completed {
        /// Equation counts ordered as found, converted, skipped, and errors.
        counts: [usize; 4],
        /// Written document path.
        output_path: PathBuf,
    },
    /// Whole-document conversion failed.
    Failed(String),
    /// Scheduled conversion did not complete before cancellation.
    Stopped,
}

impl BatchOutcome {
    /// Return the English status for compatibility with queue consumers.
    #[cfg(test)]
    pub(crate) fn label(&self) -> &'static str {
        self.localized_label(Language::En)
    }

    /// Return the concise status in the active interface language.
    pub(crate) fn localized_label(&self, language: Language) -> &'static str {
        let key = match self {
            Self::Ready => TextKey::BatchStatusReady,
            Self::Waiting => TextKey::BatchStatusWaiting,
            Self::Completed { counts, .. } if counts[3] > 0 => TextKey::BatchStatusCompletedErrors,
            Self::Completed { .. } => TextKey::BatchStatusCompleted,
            Self::Failed(_) => TextKey::BatchStatusFailed,
            Self::Stopped => TextKey::BatchStatusStopped,
        };
        i18n::text(language, key)
    }

    /// Translate known worker diagnostics while retaining unstructured engine errors.
    pub(crate) fn localized_error(&self, language: Language) -> Option<String> {
        let Self::Failed(error) = self else {
            return None;
        };
        for (key, argument) in [
            (TextKey::BatchWorkerFailed, "err"),
            (TextKey::BatchWorkerMissing, "status"),
            (TextKey::BatchOutputExists, "path"),
            (TextKey::BatchEquationsFailed, "count"),
        ] {
            let template = i18n::text(Language::En, key);
            let placeholder = format!("{{{argument}}}");
            if let Some((prefix, suffix)) = template.split_once(&placeholder) {
                if let Some(value) = error
                    .strip_prefix(prefix)
                    .and_then(|rest| rest.strip_suffix(suffix))
                {
                    return Some(i18n::format_text(language, key, &[(argument, value)]));
                }
            }
        }
        if error == i18n::text(Language::En, TextKey::BatchCancelled) {
            return Some(i18n::text(language, TextKey::BatchCancelled).into());
        }
        Some(error.clone())
    }

    /// Return whether the outcome needs error emphasis.
    pub(crate) fn has_errors(&self) -> bool {
        matches!(self, Self::Failed(_))
            || matches!(self, Self::Completed { counts, .. } if counts[3] > 0)
    }

    /// Return whether a terminal outcome can be inspected.
    pub(crate) fn has_details(&self) -> bool {
        !matches!(self, Self::Ready | Self::Waiting)
    }
}

/// Return a localized display label while preserving the stable target identifiers.
pub(crate) fn target_label(language: Language, index: usize) -> &'static str {
    let key = match TARGETS[index].0 {
        "omml" => TextKey::BatchToOmml,
        "mathtype" => TextKey::BatchToMathtype,
        _ => return TARGETS[index].1,
    };
    i18n::text(language, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_diagnostics_localize_without_changing_the_error_payload() {
        for (message, key, argument, value) in [
            (
                "Batch worker failed: example {err}",
                TextKey::BatchWorkerFailed,
                "err",
                "example {err}",
            ),
            (
                "Batch worker exited with missing results (exit status: 1)",
                TextKey::BatchWorkerMissing,
                "status",
                "exit status: 1",
            ),
            (
                "Output already exists: /tmp/example.docx",
                TextKey::BatchOutputExists,
                "path",
                "/tmp/example.docx",
            ),
            (
                "2 equation(s) failed to convert",
                TextKey::BatchEquationsFailed,
                "count",
                "2",
            ),
        ] {
            let outcome = BatchOutcome::Failed(message.into());
            assert_eq!(
                outcome.localized_error(Language::En).as_deref(),
                Some(message)
            );
            assert_eq!(
                outcome.localized_error(Language::Vi),
                Some(i18n::format_text(Language::Vi, key, &[(argument, value)]))
            );
            assert_eq!(outcome, BatchOutcome::Failed(message.into()));
        }
        let outcome = BatchOutcome::Failed("Engine diagnostic: raw details".into());
        assert_eq!(
            outcome.localized_error(Language::Vi).as_deref(),
            Some("Engine diagnostic: raw details")
        );
    }
}
