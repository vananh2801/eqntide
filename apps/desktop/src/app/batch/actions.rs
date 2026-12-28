//! Batch queue mutations, scheduling, and shared selection.

use crate::app::App;
use crate::i18n::TextKey;
use crate::status::StatusMessage;
use crate::{batch, settings};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc},
};

impl App {
    /// Return the number of selected queue entries in the folder tree.
    pub(in crate::app) fn selected_batch_count(&self) -> usize {
        self.batch
            .batch_entries
            .iter()
            .filter(|entry| entry.state.selected)
            .count()
    }

    /// Queue each path once, retaining row state when folder context is added later.
    pub(in crate::app) fn push_batch_item(&mut self, item: batch::BatchItem) -> bool {
        if let Some(entry) = self
            .batch
            .batch_entries
            .iter_mut()
            .find(|entry| entry.item.input == item.input)
        {
            if entry.item.source_root.is_none() && item.source_root.is_some() {
                entry.item.source_root = item.source_root;
            }
            return false;
        }
        self.batch.batch_entries.push(batch::BatchEntry::new(item));
        true
    }

    /// Expand supplied `.docx` file and directory paths into the batch queue.
    pub(in crate::app) fn add_files(&mut self, paths: Vec<PathBuf>) {
        if self.batch.batch_run.running {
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
                        self.status = crate::status::StatusMessage::format(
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
            self.status = TextKey::BatchNoDocuments.into();
        }
    }

    /// Clear transient queue and run feedback while retaining option preferences.
    pub(in crate::app) fn clear_batch(&mut self) {
        if self.batch.batch_run.running {
            return;
        }
        self.batch.batch_entries.clear();
        self.batch.batch_collapsed_dirs.clear();
        self.batch.batch_run = Default::default();
        self.batch.batch_details = None;
        self.status.clear();
    }

    /// Select all queued documents, including collapsed descendants.
    pub(in crate::app) fn select_batch(&mut self, selected: bool) {
        if self.batch.batch_run.running {
            return;
        }
        for entry in &mut self.batch.batch_entries {
            entry.state.selected = selected;
        }
    }

    /// Capture the selected subset and start the existing isolated worker.
    pub(in crate::app) fn start_batch(&mut self) {
        if self.batch.batch_run.running || self.selected_batch_count() == 0 {
            return;
        }
        let selected_items: Vec<_> = self
            .batch
            .batch_entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.state.selected)
            .map(|(index, entry)| (index, entry.item.clone()))
            .collect();
        self.batch.batch_run = super::state::BatchRun {
            running: true,
            total: selected_items.len(),
            target: batch::TARGETS[self.persisted.batch_target].0.into(),
            overwrite: self.persisted.batch_overwrite,
            timestamp: batch::timestamp_now(),
            ..Default::default()
        };
        for (index, _) in &selected_items {
            self.batch.batch_entries[*index].outcome = batch::BatchOutcome::Waiting;
            self.batch.batch_entries[*index].state.last_output = None;
        }
        let error_report_dir = self
            .persisted
            .error_report_dir
            .as_deref()
            .and_then(settings::sanitize_error_report_dir)
            .map(PathBuf::from);
        batch::run_items_with_error_report_dir(
            selected_items,
            self.batch.batch_run.target.clone(),
            self.persisted.batch_font_pt,
            self.persisted.symbol_notation,
            self.persisted.batch_overwrite,
            self.batch.batch_run.timestamp.clone(),
            Arc::clone(&self.batch.batch_run.stop),
            self.tx.clone(),
            error_report_dir,
        );
    }

    /// Request cooperative cancellation without unlocking queue mutations.
    pub(in crate::app) fn stop_batch(&self) {
        if self.batch.batch_run.running {
            self.batch.batch_run.stop.store(true, Ordering::Relaxed);
        }
    }
}

impl App {
    /// Applies a document result to the queue and totals.
    pub(in crate::app) fn handle_batch_item_event(
        &mut self,
        item_idx: usize,
        result: Result<batch::ConvertDocumentResponse, StatusMessage>,
    ) {
        self.batch.batch_run.completed += 1;
        let outcome = match result {
            Ok(outcome) => {
                for (total, value) in self.batch.batch_run.totals.iter_mut().zip([
                    outcome.found,
                    outcome.converted,
                    outcome.skipped,
                    outcome.errors,
                ]) {
                    *total += value;
                }
                if let Some(entry) = self.batch.batch_entries.get_mut(item_idx) {
                    entry.state.last_output = Some(batch::BatchRowOutput::from_conversion(
                        &entry.item,
                        Path::new(&outcome.output_path),
                        &self.batch.batch_run.target,
                        self.batch.batch_run.overwrite,
                        &self.batch.batch_run.timestamp,
                    ));
                }
                batch::BatchOutcome::Completed {
                    counts: [
                        outcome.found,
                        outcome.converted,
                        outcome.skipped,
                        outcome.errors,
                    ],
                    output_path: PathBuf::from(outcome.output_path),
                }
            }
            Err(err) => {
                self.batch.batch_run.document_failures += 1;
                if let Some(entry) = self.batch.batch_entries.get_mut(item_idx) {
                    entry.state.last_output = None;
                }
                batch::BatchOutcome::Failed(err)
            }
        };
        if let Some(entry) = self.batch.batch_entries.get_mut(item_idx) {
            entry.outcome = outcome;
        }
    }

    /// Completes the batch and marks unprocessed rows as stopped.
    pub(in crate::app) fn handle_batch_done(&mut self) {
        self.batch.batch_run.running = false;
        for entry in &mut self.batch.batch_entries {
            if entry.outcome == batch::BatchOutcome::Waiting {
                entry.outcome = batch::BatchOutcome::Stopped;
            }
        }
        let base_status = if self.batch.batch_run.stop.load(Ordering::Relaxed) {
            TextKey::BatchStoppedMessage
        } else {
            TextKey::BatchFinishedMessage
        };
        self.status = self.status_with_report(
            base_status,
            self.batch.batch_run.error_report_path.as_deref(),
        );
    }
}
