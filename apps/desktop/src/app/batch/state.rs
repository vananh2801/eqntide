//! Current batch-run counters, captured options, cancellation, and report state.

use crate::i18n::{self, Language, TextKey};
use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

/// Transient run state, separate from persisted defaults and queued entries.
#[derive(Default)]
pub(in crate::app) struct BatchRun {
    /// Active presentation language, refreshed when drawing batch controls.
    pub(in crate::app) language: Language,
    /// Aggregate batch counters `[found, converted, skipped, errors]`.
    pub(in crate::app) totals: [usize; 4],
    /// Whole-document failures, separate from equation errors.
    pub(in crate::app) document_failures: usize,
    /// Number of batch items completed in the current run.
    pub(in crate::app) completed: usize,
    /// Total items scheduled in the current or most recent batch run.
    pub(in crate::app) total: usize,
    /// Conversion target string captured when the batch run started.
    pub(in crate::app) target: String,
    /// Overwrite flag captured when the batch run started.
    pub(in crate::app) overwrite: bool,
    /// Timestamp directory suffix captured when the batch run started.
    pub(in crate::app) timestamp: String,
    /// True while a background batch conversion job is executing.
    pub(in crate::app) running: bool,
    /// Cooperative cancellation flag shared with the batch worker.
    pub(in crate::app) stop: Arc<AtomicBool>,
    /// Saved error report bundle directory from the latest batch conversion run, if any.
    pub(in crate::app) error_report_path: Option<PathBuf>,
}

impl BatchRun {
    /// Rebuild tab-local status text from retained counters, independent of transient app notices.
    pub(in crate::app) fn summary(&self) -> Option<String> {
        (self.total > 0).then(|| {
            i18n::format_text(
                self.language,
                TextKey::BatchSummary,
                &[
                    ("found", &self.totals[0].to_string()),
                    ("converted", &self.totals[1].to_string()),
                    ("skipped", &self.totals[2].to_string()),
                    ("errors", &self.totals[3].to_string()),
                    ("failures", &self.document_failures.to_string()),
                ],
            )
        })
    }
}
