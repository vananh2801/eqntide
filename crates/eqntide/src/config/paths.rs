//! Stable EqnTide directory identity and managed state locations.

use std::path::PathBuf;

/// Default subdirectory for privacy-safe reports.
pub const ERROR_REPORTS_DIR_NAME: &str = "error-reports";

/// Platform configuration directory, retaining the original application identity.
pub fn config_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|directories| directories.config_dir().to_path_buf())
}

/// Platform local-data directory for tokens, logs, IPC and reports.
pub fn data_local_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|directories| directories.data_local_dir().to_path_buf())
}

/// Return the shared `settings.json` path used by Desktop, Bridge, and CLI.
pub fn settings_json_path() -> Option<PathBuf> {
    config_dir().map(|directory| directory.join("settings.json"))
}

/// Return the default per-user error report directory (`<data_local_dir>/error-reports`).
pub fn default_error_report_dir() -> Option<PathBuf> {
    data_local_dir().map(|directory| directory.join(ERROR_REPORTS_DIR_NAME))
}
