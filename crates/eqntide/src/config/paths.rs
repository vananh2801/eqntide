//! Stable EqnTide directory identity and managed state locations.

use crate::version::{release_version, SemVer};
use std::path::{Path, PathBuf};

/// Default subdirectory for privacy-safe reports.
pub const ERROR_REPORTS_DIR_NAME: &str = "error-reports";
/// Legacy unversioned settings filename used prior to `1.10.0`.
pub const LEGACY_SETTINGS_FILENAME: &str = "settings.json";
/// Synthetic SemVer assigned to legacy unversioned `settings.json` files.
pub const LEGACY_SETTINGS_VERSION: &str = "1.9.0";
/// Filename of the offline UI language indicator.
pub const UI_LANGUAGE_FILENAME: &str = "ui.language";

const SETTINGS_FILENAME_PREFIX: &str = "settings.";
const SETTINGS_FILENAME_SUFFIX: &str = ".json";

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

/// Return the per-user offline UI language indicator path.
pub fn ui_language_path() -> Option<PathBuf> {
    data_local_dir().map(|directory| directory.join(UI_LANGUAGE_FILENAME))
}

/// Build the versioned settings filename (`settings.<version>.json`) for `version`.
pub fn settings_filename_for_version(version: &str) -> String {
    format!("{SETTINGS_FILENAME_PREFIX}{version}{SETTINGS_FILENAME_SUFFIX}")
}

/// Parse `settings.<ver>.json` into a strict SemVer 2.0.0 version, ignoring non-matching names.
pub fn parse_versioned_settings_filename(filename: &str) -> Option<SemVer> {
    let version_part = filename
        .strip_prefix(SETTINGS_FILENAME_PREFIX)?
        .strip_suffix(SETTINGS_FILENAME_SUFFIX)?;
    SemVer::parse(version_part)
}

/// Discover all `settings.<ver>.json` files in `dir`, sorted by SemVer 2.0.0 descending.
pub fn discover_versioned_settings_files(dir: &Path) -> Vec<(SemVer, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut discovered = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(filename) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if let Some(version) = parse_versioned_settings_filename(&filename) {
            discovered.push((version, path));
        }
    }
    discovered.sort_by(|lhs, rhs| rhs.0.cmp(&lhs.0).then_with(|| lhs.1.cmp(&rhs.1)));
    discovered
}

/// Resolve the active settings path in `dir` for read-only consumers without mutating files.
///
/// Checks `settings.<current_version>.json` first, then falls back to the highest SemVer
/// `settings.<ver>.json` file, treating unrenamed `settings.json` as virtual `1.9.0` with
/// lower tie-break priority than an explicit `settings.1.9.0.json`.
pub fn resolve_settings_path_for_read_in_dir(dir: &Path, current_version: &str) -> Option<PathBuf> {
    let active_path = dir.join(settings_filename_for_version(current_version));
    if active_path.is_file() {
        return Some(active_path);
    }

    let discovered = discover_versioned_settings_files(dir);
    let legacy_path = dir.join(LEGACY_SETTINGS_FILENAME);
    let legacy_version = SemVer::new(1, 9, 0);
    if let Some((newest_version, newest_path)) = discovered.into_iter().next() {
        if newest_version >= legacy_version || !legacy_path.is_file() {
            return Some(newest_path);
        }
        return Some(legacy_path);
    }

    legacy_path.is_file().then_some(legacy_path)
}

/// Resolve the active settings path read-only inside the platform configuration directory.
pub fn resolve_settings_path_for_read() -> Option<PathBuf> {
    config_dir()
        .and_then(|directory| resolve_settings_path_for_read_in_dir(&directory, release_version()))
}

/// Return the active versioned settings path (`settings.<release_version>.json`).
pub fn settings_json_path() -> Option<PathBuf> {
    config_dir().map(|directory| directory.join(settings_filename_for_version(release_version())))
}

/// Return the default per-user error report directory (`<data_local_dir>/error-reports`).
pub fn default_error_report_dir() -> Option<PathBuf> {
    data_local_dir().map(|directory| directory.join(ERROR_REPORTS_DIR_NAME))
}

/// Return the effective Unix user ID of the current process.
#[cfg(unix)]
pub fn effective_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// Create a private application directory and verify the opened directory before use.
pub fn ensure_private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        ensure_private_dir_with_owner(dir, effective_uid())
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(dir)
}

/// Create or open `dir` without following symlinks, verify `expected_uid`, and enforce mode `0700`.
#[cfg(unix)]
pub fn ensure_private_dir_with_owner(
    dir: &std::path::Path,
    expected_uid: u32,
) -> std::io::Result<()> {
    use rustix::fs::{open, Mode, OFlags};
    use std::os::unix::fs::DirBuilderExt;

    if let Ok(metadata) = std::fs::symlink_metadata(dir) {
        if metadata.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "private directory path must not be a symlink",
            ));
        }
        if !metadata.file_type().is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "private directory path is not a directory",
            ));
        }
    }

    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let directory = std::fs::File::from(open(
        dir,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    restrict_owned_directory(&directory, rustix::process::Uid::from_raw(expected_uid))
}

#[cfg(unix)]
fn restrict_owned_directory(
    directory: &std::fs::File,
    owner: rustix::process::Uid,
) -> std::io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if directory.metadata()?.uid() != owner.as_raw() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "private directory belongs to another user",
        ));
    }
    directory.set_permissions(std::fs::Permissions::from_mode(0o700))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn mismatched_owner_is_rejected_before_chmod() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let directory = std::fs::File::open(temp.path()).unwrap();
        let metadata = directory.metadata().unwrap();
        let other = if metadata.uid() == 0 {
            rustix::process::Uid::from_raw(1)
        } else {
            rustix::process::Uid::ROOT
        };
        directory
            .set_permissions(std::fs::Permissions::from_mode(0o750))
            .unwrap();
        assert_eq!(
            restrict_owned_directory(&directory, other)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(directory.metadata().unwrap().mode() & 0o777, 0o750);
    }
}
