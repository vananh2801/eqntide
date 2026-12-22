//! Batch queue mutations, scheduling, and shared selection.

use crate::app::App;
use crate::i18n::TextKey;
use crate::{batch, settings};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
};

impl App {
    /// Return the number of selected queue entries in the folder tree.
    pub(in crate::app) fn selected_batch_count(&self) -> usize {
        self.batch_entries
            .iter()
            .filter(|entry| entry.state.selected)
            .count()
    }

    /// Queue each path once, retaining row state when folder context is added later.
    pub(in crate::app) fn push_batch_item(&mut self, item: batch::BatchItem) -> bool {
        if let Some(entry) = self
            .batch_entries
            .iter_mut()
            .find(|entry| entry.item.input == item.input)
        {
            if entry.item.source_root.is_none() && item.source_root.is_some() {
                entry.item.source_root = item.source_root;
            }
            return false;
        }
        self.batch_entries.push(batch::BatchEntry::new(item));
        true
    }

    /// Expand supplied `.docx` file and directory paths into the batch queue.
    pub(in crate::app) fn add_files(&mut self, paths: Vec<PathBuf>) {
        if self.batch_run.running {
            return;
        }
        let mut added = 0usize;
        let mut saw_empty_dir = false;
        for path in paths {
            if path.is_dir() {
                let mut found = Vec::new();
                match eqntide::docx::collect_docx_files_recursive(&path, None, &mut found) {
                    Ok(()) => {
                        if found.is_empty() {
                            saw_empty_dir = true;
                        }
                        for file in found {
                            if self
                                .push_batch_item(batch::BatchItem::from_folder(file, path.clone()))
                            {
                                added += 1;
                            }
                        }
                    }
                    Err(err) => {
                        self.status = self.tr_fmt(
                            TextKey::BatchScanError,
                            &[
                                ("path", &path.display().to_string()),
                                ("err", &err.to_string()),
                            ],
                        );
                    }
                }
            } else if eqntide::docx::is_docx_file(&path)
                && self.push_batch_item(batch::BatchItem::file(path))
            {
                added += 1;
            }
        }
        if added == 0 && saw_empty_dir {
            self.status = self.tr(TextKey::BatchNoDocuments).into();
        }
    }

    /// Clear transient queue and run feedback while retaining option preferences.
    pub(in crate::app) fn clear_batch(&mut self) {
        if self.batch_run.running {
            return;
        }
        self.batch_entries.clear();
        self.batch_collapsed_dirs.clear();
        self.batch_run = Default::default();
        self.batch_details = None;
        self.status.clear();
    }

    /// Select all queued documents, including collapsed descendants.
    pub(in crate::app) fn select_batch(&mut self, selected: bool) {
        if self.batch_run.running {
            return;
        }
        for entry in &mut self.batch_entries {
            entry.state.selected = selected;
        }
    }

    /// Capture the selected subset and start the existing isolated worker.
    pub(in crate::app) fn start_batch(&mut self) {
        if self.batch_run.running || self.selected_batch_count() == 0 {
            return;
        }
        let selected_items: Vec<_> = self
            .batch_entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.state.selected)
            .map(|(index, entry)| (index, entry.item.clone()))
            .collect();
        self.batch_run = super::state::BatchRun {
            running: true,
            language: self.language,
            total: selected_items.len(),
            target: batch::TARGETS[self.batch_target].0.into(),
            overwrite: self.batch_overwrite,
            timestamp: batch::timestamp_now(),
            ..Default::default()
        };
        for (index, _) in &selected_items {
            self.batch_entries[*index].outcome = batch::BatchOutcome::Waiting;
            self.batch_entries[*index].state.last_output = None;
        }
        let error_report_dir = self
            .persisted
            .error_report_dir
            .as_deref()
            .and_then(settings::sanitize_error_report_dir)
            .map(PathBuf::from);
        batch::run_items_with_error_report_dir(
            selected_items,
            self.batch_run.target.clone(),
            self.batch_font_pt,
            self.symbol_notation,
            self.batch_overwrite,
            self.batch_run.timestamp.clone(),
            Arc::clone(&self.batch_run.stop),
            self.tx.clone(),
            error_report_dir,
        );
    }

    /// Request cooperative cancellation without unlocking queue mutations.
    pub(in crate::app) fn stop_batch(&self) {
        if self.batch_run.running {
            self.batch_run.stop.store(true, Ordering::Relaxed);
        }
    }
}
