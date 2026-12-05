//! Privacy-safe error report bundle export shared by Desktop, HTTP Bridge, and CLI.
//!
//! ```text
//! Toggle TeX / Insert / Edit / DOCX Convert failure
//!   │
//!   ├── redact_pii + safe_document_name (basenames only, no tokens/$HOME/usernames)
//!   ├── ErrorReportRecorder (action:<id> / session:<id> / 5s legacy window)
//!   └── BatchReportSession  (single folder per CLI or Desktop Batch run)
//!         │
//!         ▼  (created lazily on first error)
//!   <error_report_dir>/eqntide-error_<YYYYMMDD_HHMMSS>_<operation>/
//!     ├── <bundle>.md        (atomic tempfile write)
//!     └── payloads/          (on-demand, deduplicated, size-capped)
//!   │
//!   └── prune_old_bundles (retains at most 50 `eqntide-error_*` folders)
//! ```

mod bundle;
mod recorder;
mod redact;

pub use bundle::{
    format_utc_iso8601, format_utc_timestamp, prune_old_bundles, sanitize_operation_slug,
    sanitize_payload_filename, ReportBundle, ReportContext, ReportEntry, MAX_BUNDLE_PAYLOAD_BYTES,
    MAX_PAYLOAD_BYTES,
};

pub use recorder::{
    correlation_key_for, report_entry_from_equation_diagnostic, BatchReportSession,
    ErrorReportRecorder,
};
pub use redact::{redact_pii, redact_pii_with, safe_document_name, safe_document_name_str};

/// Maximum retained diagnostic bundles per export root.
pub const MAX_RETAINED_BUNDLES: usize = 50;
/// Prefix recognized by diagnostic retention cleanup.
pub const BUNDLE_PREFIX: &str = "eqntide-error_";

#[cfg(test)]
mod tests;
