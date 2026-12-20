//! Read-only shared preference projections and invocation-local report overrides.

use super::{
    default_error_report_dir, resolve_settings_path_for_read,
    resolve_settings_path_for_read_in_dir, SymbolNotation,
};
use std::path::{Path, PathBuf};

/// Validate and normalize a raw `error_report_dir` string from persisted settings.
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

/// Read and sanitize `"error_report_dir"` from the given settings JSON file.
pub fn load_error_report_dir_from_settings(settings_path: &Path) -> Option<PathBuf> {
    let parsed = read_preferences(settings_path)?;
    let configured = parsed.get("error_report_dir")?.as_str()?;
    sanitize_error_report_dir(configured)
}

/// Resolve the active error report export directory.
///
/// Precedence: `override_dir` -> active versioned settings `"error_report_dir"` -> [`default_error_report_dir`].
pub fn resolve_error_report_dir(override_dir: Option<&Path>) -> Option<PathBuf> {
    let settings_path = resolve_settings_path_for_read();
    resolve_error_report_dir_with(
        override_dir,
        settings_path.as_deref(),
        default_error_report_dir(),
    )
}

/// Resolve the export directory using read-only versioned settings discovery in `config_dir`.
pub fn resolve_error_report_dir_in_dir(
    override_dir: Option<&Path>,
    config_dir: &Path,
    current_version: &str,
    default_dir: Option<PathBuf>,
) -> Option<PathBuf> {
    let settings_path = resolve_settings_path_for_read_in_dir(config_dir, current_version);
    resolve_error_report_dir_with(override_dir, settings_path.as_deref(), default_dir)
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
/// Read only the standalone target preference, defaulting to native OMML.
pub fn load_target_mode_from_settings(settings_path: &Path) -> String {
    match read_preferences(settings_path)
        .and_then(|value| value.get("target")?.as_str().map(str::to_owned))
        .as_deref()
    {
        Some("mathtype") => "mathtype".to_owned(),
        _ => "omml".to_owned(),
    }
}

/// Read the standalone target preference read-only from `config_dir` for `current_version`.
pub fn load_target_mode_in_dir(config_dir: &Path, current_version: &str) -> String {
    resolve_settings_path_for_read_in_dir(config_dir, current_version)
        .map(|path| load_target_mode_from_settings(&path))
        .unwrap_or_else(|| "omml".to_owned())
}

/// Read symbol notation without changing the settings file; invalid values use International.
pub fn load_symbol_notation_from_settings(settings_path: &Path) -> SymbolNotation {
    read_preferences(settings_path)
        .and_then(|value| serde_json::from_value(value.get("symbol_notation")?.clone()).ok())
        .unwrap_or_default()
}

/// Discover and read symbol notation in a configuration directory without writing files.
pub fn load_symbol_notation_in_dir(config_dir: &Path, current_version: &str) -> SymbolNotation {
    resolve_settings_path_for_read_in_dir(config_dir, current_version)
        .map(|path| load_symbol_notation_from_settings(&path))
        .unwrap_or_default()
}

/// Read active symbol notation using read-only versioned settings discovery.
pub fn load_active_symbol_notation() -> SymbolNotation {
    resolve_settings_path_for_read()
        .map(|path| load_symbol_notation_from_settings(&path))
        .unwrap_or_default()
}

fn read_preferences(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}
