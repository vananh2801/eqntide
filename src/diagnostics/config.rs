//! Shared configuration and path resolution for error report bundle export.

use std::path::{Path, PathBuf};

/// Default subdirectory name inside `data_local_dir` for exported error bundles.
pub const ERROR_REPORTS_DIR_NAME: &str = "error-reports";

/// Maximum number of `eqntide-error_*` bundle folders retained per export root.
pub const MAX_RETAINED_BUNDLES: usize = 50;

/// Prefix shared by all EqnTide-owned error report bundle directories.
pub const BUNDLE_PREFIX: &str = "eqntide-error_";

/// Return the shared `settings.json` path used by Desktop, Bridge, and CLI.
pub fn settings_json_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

/// Return the default per-user error report directory (`<data_local_dir>/error-reports`).
pub fn default_error_report_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "eqntide", "EqnTide")
        .map(|dirs| dirs.data_local_dir().join(ERROR_REPORTS_DIR_NAME))
}

/// Validate and normalize a raw `error_report_dir` string from `settings.json`.
///
/// Rejects empty/whitespace-only strings, embedded null bytes, and relative paths.
pub fn sanitize_error_report_dir(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return None;
    }
    Some(path)
}

/// Read and sanitize `"error_report_dir"` from the given `settings.json` file.
pub fn load_error_report_dir_from_settings(settings_path: &Path) -> Option<PathBuf> {
    let raw = std::fs::read_to_string(settings_path).ok()?;
    let parsed = serde_json::from_str::<serde_json::Value>(&raw).ok()?;
    let configured = parsed.get("error_report_dir")?.as_str()?;
    sanitize_error_report_dir(configured)
}

/// Resolve the active error report export directory.
///
/// Precedence: `override_dir` -> `settings.json` `"error_report_dir"` -> [`default_error_report_dir`].
pub fn resolve_error_report_dir(override_dir: Option<&Path>) -> Option<PathBuf> {
    let settings_path = settings_json_path();
    resolve_error_report_dir_with(
        override_dir,
        settings_path.as_deref(),
        default_error_report_dir(),
    )
}

/// Resolve the export directory from explicit inputs (for isolated unit testing).
pub fn resolve_error_report_dir_with(
    override_dir: Option<&Path>,
    settings_path: Option<&Path>,
    default_dir: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(dir) = override_dir {
        let raw = dir.to_string_lossy();
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !trimmed.contains('\0') {
            let candidate = PathBuf::from(trimmed);
            if candidate.is_absolute() {
                return Some(candidate);
            }
            if let Ok(cwd) = std::env::current_dir() {
                return Some(cwd.join(candidate));
            }
            return Some(candidate);
        }
    }

    if let Some(path) = settings_path {
        if let Some(configured) = load_error_report_dir_from_settings(path) {
            return Some(configured);
        }
    }

    default_dir
}
