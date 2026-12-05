//! Current batch-run counters, captured options, cancellation, and report state.

use std::{
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
};

/// Transient run state, separate from persisted defaults and queued entries.
#[derive(Default)]
pub(super) struct BatchRun {
    /// Aggregate batch counters `[found, converted, skipped, errors]`.
    pub(super) totals: [usize; 4],
    /// Number of batch items completed in the current run.
    pub(super) completed: usize,
    /// Total items scheduled in the current or most recent batch run.
    pub(super) total: usize,
    /// Conversion target string captured when the batch run started.
    pub(super) target: String,
    /// Overwrite flag captured when the batch run started.
    pub(super) overwrite: bool,
    /// Timestamp directory suffix captured when the batch run started.
    pub(super) timestamp: String,
    /// True while a background batch conversion job is executing.
    pub(super) running: bool,
    /// Cooperative cancellation flag shared with the batch worker.
    pub(super) stop: Arc<AtomicBool>,
    /// Saved error report bundle directory from the latest batch conversion run, if any.
    pub(super) error_report_path: Option<PathBuf>,
}
