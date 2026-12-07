//! Stable application directories and small read-only preference projections.
//!
//! platform identity -> config/data paths
//! settings.json -> requested field -> sanitized preference
//! invocation override -> settings -> platform default

mod paths;
mod preferences;

pub use paths::{
    config_dir, data_local_dir, default_error_report_dir, ensure_private_dir, settings_json_path,
    ERROR_REPORTS_DIR_NAME,
};
#[cfg(unix)]
pub use paths::{effective_uid, ensure_private_dir_with_owner};
pub use preferences::{
    load_error_report_dir_from_settings, load_target_mode_from_settings, resolve_error_report_dir,
    resolve_error_report_dir_with, sanitize_error_report_dir,
};

#[cfg(test)]
mod tests;
